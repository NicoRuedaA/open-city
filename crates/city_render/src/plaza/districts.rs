//! El decorado, distrito a distrito: lo que comparten todos ([`Kit`]), el montaje por pasos de uno
//! ([`Work`]) y lo que se ve de los que están dormidos ([`StandIn`]).
//!
//! El juego llama a [`Work::step`] mientras le queda tiempo en el fotograma (`city_stream::districts`).

use super::*;
use crate::shape::{chance, linear, Shape};
use bevy::light::NotShadowCaster;
use city_stream::{level_at, Level};
use bevy::tasks::{futures::check_ready, AsyncComputeTaskPool, Task};

/// Lo que comparten los distritos: materiales, mallas repetidas y plantas. Se hace una vez y dura toda
/// la partida.
#[derive(Resource)]
pub struct Kit {
    pal: Option<Palette>,
    facades: FacadeKit,
    kit_meshes: std::collections::HashMap<&'static str, Handle<Mesh>>,
    shared_meshes: std::collections::HashMap<String, Handle<Mesh>>,
    signs: std::collections::HashMap<String, Handle<StandardMaterial>>,
    grime: Option<Handle<StandardMaterial>>,
    openings: Vec<[Point; 4]>,
    layouts: Vec<Layout>,
    /// Casas en las que se entra de cada distrito.
    rooms: Vec<Vec<usize>>,
}

/// Modelo de fondo: está siempre, se vea desde donde se vea.
fn always(p: &Piece) -> bool {
    matches!(p, Piece::Model { backdrop: true, stand_in: false, .. })
}

/// Lo que sustituye a un distrito dormido.
fn stands_in(p: &Piece) -> bool {
    matches!(p, Piece::Model { stand_in: true, .. })
}

impl Kit {
    /// Lo que no es de ningún distrito: horizonte, huecos, pasos inferiores, muebles de encargo, modelos de
    /// fondo y sustitutos. Devuelve también sus
    /// cajas fijas.
    pub fn new(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, assets: &AssetServer, city: &City) -> (Self, Vec<(Vec3, Vec3, Quat)>) {
        let mut rooms = vec![Vec::new(); city.zones.len()];
        for (i, r) in city.rooms.iter().enumerate() {
            let mid = [0, 1].map(|k| r.corners.iter().map(|c| c[k]).sum::<f32>() / 4.0);
            rooms[city.nearest_zone(mid)].push(i);
        }
        let mut kit = Self {
            pal: Some(Palette::new(materials, assets)),
            facades: FacadeKit::default(),
            kit_meshes: default(),
            shared_meshes: default(),
            signs: default(),
            grime: None,
            openings: city.holes(),
            layouts: Layout::all(city),
            rooms,
        };
        let mut raised = Vec::new();
        let hollows = kit.layouts.first().map_or(Vec::new(), |l| l.hollows.clone());
        kit.with(commands, meshes, materials, assets, city, None, &mut raised, |b| {
            crate::glass::Panes::note(b.commands, &b.pal.glass_deep);
            let p = &b.pal;
            let grounds = [&p.asfalto, &p.baldosa, &p.baldosa_oscura, &p.bordillo, &p.tactil, &p.pintura_bus, &p.acera, &p.losas, &p.franja_roja];
            for ground in grounds.into_iter().chain(&p.asfalto_parche).chain(&p.pintura) {
                crate::weather::Wettable::note(b.commands, ground);
            }
            crate::weather::note_bulb(b.commands, &p.furniture.lens, LinearRgba::BLACK, LinearRgba::rgb(9000.0, 6200.0, 3400.0));
            skyline::skyline(b, city.file.skyline.as_ref(), city.file.sea.as_ref(), &hollows);
            for h in city.zones.iter().flat_map(|z| &z.scenery.hollows) {
                dig(b, h);
            }
            underpass::underpasses(b);
            bridge::bridges(b);
            for p in city.zones.iter().flat_map(|z| z.pieces()).filter(|p| always(p)) {
                place(b, p);
            }
        });
        for f in &city.file.furnished {
            match f.room {
                city::Room::LivingRoom => crate::polyhaven::spawn_habitacion_piloto(commands, meshes, materials, assets, f.center.into()),
                city::Room::KitchenAndBath => crate::interior::spawn_piso_hero(commands, meshes, materials, assets, f),
            }
        }
        kit.stand_ins(commands, meshes, materials, assets, city);
        (kit, raised)
    }

    /// Abre el taller, con la planta del distrito `zone` si es de uno, y lo deja como estaba.
    #[allow(clippy::too_many_arguments)]
    fn with<T>(&mut self, commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, assets: &AssetServer, city: &City, work: Option<&mut Work>, raised: &mut Vec<(Vec3, Vec3, Quat)>, f: impl FnOnce(&mut Builder) -> T) -> T {
        let nowhere = Layout::default();
        let mut work = work;
        let mut b = Builder {
            openings: std::mem::take(&mut self.openings),
            city,
            rigid: None,
            layout: work.as_ref().map_or(&nowhere, |w| &self.layouts[w.zone]),
            commands,
            meshes,
            materials,
            assets,
            pal: self.pal.take().expect("taller abierto dos veces"),
            facades: std::mem::take(&mut self.facades),
            raised: Vec::new(),
            trees: work.as_mut().map_or(Vec::new(), |w| std::mem::take(&mut w.trees)),
            group: None,
            kit_meshes: std::mem::take(&mut self.kit_meshes),
            shared_meshes: std::mem::take(&mut self.shared_meshes),
            signs: std::mem::take(&mut self.signs),
            grime: self.grime.take(),
            later: work.as_ref().filter(|w| w.aside).map(|_| Vec::new()),
            brewing: Vec::new(),
        };
        let out = f(&mut b);
        raised.append(&mut b.raised);
        if let Some(w) = work {
            w.trees = b.trees;
            w.later.extend(b.later.into_iter().flatten());
            // Se pone con quien la pidió, también si es del taller y la usan más distritos.
            w.brewing.extend(b.brewing.into_iter().map(|(h, make)| (h, AsyncComputeTaskPool::get().spawn(async move { make(city::current()) }))));
        }
        (self.openings, self.pal, self.facades, self.kit_meshes, self.shared_meshes, self.signs, self.grime) = (b.openings, Some(b.pal), b.facades, b.kit_meshes, b.shared_meshes, b.signs, b.grime);
        out
    }

    /// Lo que se ve de cada distrito mientras duerme: sus modelos `stand_in` o, si no trae, el suelo y los
    /// volúmenes de sus casas en una sola malla de colores lisos.
    fn stand_ins(&self, commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, assets: &AssetServer, city: &City) {
        let plain = materials.add(StandardMaterial { perceptual_roughness: 0.95, reflectance: 0.2, ..default() });
        for (i, (zone, layout)) in city.zones.iter().zip(&self.layouts).enumerate() {
            let mut own = zone.pieces().filter(|p| stands_in(p)).peekable();
            if own.peek().is_none() {
                let mesh = meshes.add(silhouette(city, zone, layout));
                commands.spawn((PlazaPiece, Name::new("distrito dormido"), StandIn(i), NotShadowCaster, Mesh3d(mesh), MeshMaterial3d(plain.clone()), Transform::default(), Visibility::Inherited));
                continue;
            }
            for (file, tf) in own.filter_map(|p| model_place(city, p)) {
                let scene = assets.load(bevy::gltf::GltfAssetLabel::Scene(0).from_asset(format!("{CITY_SOURCE}://models/{file}")));
                commands.spawn((Name::new(format!("modelo {file}")), StandIn(i), crate::scenic::Scenic { hide_beyond: 0.0, backdrop: true }, WorldAssetRoot(scene), tf, Visibility::Inherited));
            }
        }
    }
}

/// Fichero y sitio de un modelo de la ciudad.
pub(super) fn model_place<'a>(city: &City, p: &'a Piece) -> Option<(&'a str, Transform)> {
    let Piece::Model { file, at: [x, z], y, yaw_deg, scale, absolute, .. } = p else { return None };
    let ground = if *absolute { 0.0 } else { city.ground(*x, *z) };
    Some((file, Transform::from_xyz(*x, *y + ground, *z).with_rotation(Quat::from_rotation_y(yaw_deg.to_radians())).with_scale(Vec3::splat(*scale))))
}

/// Hace las veces del distrito mientras está dormido.
#[derive(Component)]
pub(crate) struct StandIn(usize);

/// Se esconde lo de los distritos montados y lo que queda más lejos que ningún bulto. Uno a medio montar o a
/// medio quitar sigue teniendo el suyo.
pub(crate) fn show_stand_ins(districts: Option<Res<city_stream::Districts>>, mut all: Query<(&StandIn, &mut Visibility)>) {
    let Some(districts) = districts.filter(|d| d.is_changed()) else { return };
    for (s, mut vis) in &mut all {
        let now = (*vis != Visibility::Hidden).then_some(Level::Far);
        let shown = !districts.is_awake(s.0) && level_at(districts.distance(s.0), now).is_some();
        vis.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// Lado de los cuadros del suelo de un distrito dormido (m) y lo que baja por el borde, para que no se vea
/// el corte con el de al lado.
const FAR_CELL_M: f32 = 16.0;
const SKIRT_M: f32 = 4.0;

/// Suelo y volúmenes de un distrito, con un color por punto.
fn silhouette(city: &City, zone: &city::Zone, layout: &Layout) -> Mesh {
    let mut s = Shape::default();
    let [x0, z0, x1, _] = zone.rect();
    let n = ((x1 - x0) / FAR_CELL_M) as i32;
    let at = |i: i32, j: i32| {
        let (x, z) = (x0 + i as f32 * FAR_CELL_M, z0 + j as f32 * FAR_CELL_M);
        Vec3::new(x, city.ground(x, z) - 0.1, z)
    };
    let park = |p: Vec2| zone.pieces().any(|q| matches!(q, Piece::Park { ground: [a, b, c, d], .. } if (*a..*c).contains(&p.x) && (*b..*d).contains(&p.y)));
    for (i, j) in (0..n).flat_map(|i| (0..n).map(move |j| (i, j))) {
        let mid = Vec2::new(x0, z0) + (Vec2::new(i as f32, j as f32) + 0.5) * FAR_CELL_M;
        let color = match () {
            _ if layout.in_hollow(mid, 0.0) => linear(0.16, 0.22, 0.24),
            _ if park(mid) => linear(0.30, 0.38, 0.20),
            _ if layout.on_pavement(mid, 0.0) => linear(0.55, 0.54, 0.52),
            _ => linear(0.27, 0.27, 0.28),
        };
        s.quad([at(i, j + 1), at(i + 1, j + 1), at(i + 1, j), at(i, j)], None, color);
        let down = Vec3::NEG_Y * SKIRT_M;
        for (a, b, edge) in [(at(i, j), at(i + 1, j), j == 0), (at(i + 1, j + 1), at(i, j + 1), j == n - 1), (at(i, j + 1), at(i, j), i == 0), (at(i + 1, j), at(i + 1, j + 1), i == n - 1)] {
            if edge {
                s.quad([b + down, a + down, a, b], None, color);
            }
        }
    }
    let mut k = 0;
    let mut volume = |tf: Transform, size: Vec3| {
        k += 1;
        let c = [(0.78, 0.70, 0.57), (0.72, 0.60, 0.47), (0.80, 0.77, 0.70), (0.66, 0.57, 0.48)][(chance(k) * 4.0) as usize % 4];
        s.block(tf, size, linear(c.0, c.1, c.2));
    };
    for p in zone.pieces() {
        match p {
            Piece::Building { at: [x, z], size: [w, d], height, .. } => volume(Transform::from_xyz(*x, city.ground(*x, *z) + height / 2.0, *z), Vec3::new(*w, *height, *d)),
            // Lo alto de sus choques: muros y volúmenes, no bancos ni peldaños.
            Piece::Model { solid, scale, .. } => {
                let (_, tf) = model_place(city, p).expect("es un modelo");
                for b in solid.iter().filter(|b| b.size[1] * scale > 2.5 && b.tilt_deg == 0.0) {
                    let place = Transform::from_translation(tf.transform_point(b.center.into())).with_rotation(tf.rotation * Quat::from_rotation_y(b.yaw_deg.to_radians()));
                    volume(place, Vec3::from(b.size) * *scale);
                }
            }
            _ => {}
        }
    }
    s.into_mesh()
}

/// Un distrito a medio montar.
pub struct Work {
    pub zone: usize,
    graph: LaneGraph,
    /// Pies de los árboles ya puestos.
    trees: Vec<(f32, f32)>,
    next: usize,
    /// Lo que se tiende sobre la cuesta va aparte, en otro hilo. Lo pide quien monta en plena partida.
    aside: bool,
    later: Vec<Draped>,
    draping: Option<Task<Vec<(Mesh, Handle<StandardMaterial>, Transform)>>>,
    draped: Vec<(Mesh, Handle<StandardMaterial>, Transform)>,
    /// Mallas que se están calculando en otro hilo ([`Builder::brew`]).
    brewing: Vec<(Handle<Mesh>, Task<Mesh>)>,
    /// Ya no queda nada que poner, solo mallas que esperar.
    placed: bool,
    /// Bytes de malla entregados en este fotograma.
    given: usize,
}

/// Bytes de malla que se entregan en un fotograma: subirlos a la gráfica también cuesta.
const GIVE_BYTES: usize = 3 << 20;

impl Work {
    pub fn new(city: &City, zone: usize) -> Self {
        Self { zone, graph: LaneGraph::of(&city.zones[zone]), trees: Vec::new(), next: 0, aside: false, later: Vec::new(), draping: None, draped: Vec::new(), brewing: Vec::new(), placed: false, given: 0 }
    }

    /// Lo más lento, en otro hilo. Solo con la ciudad en marcha ([`city::current`]).
    pub fn aside(mut self) -> Self {
        self.aside = true;
        self
    }

    /// Da un paso; `true` si ya no queda nada. Las cajas fijas de lo que pone se añaden a `raised`.
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, kit: &mut Kit, commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, assets: &AssetServer, city: &City, raised: &mut Vec<(Vec3, Vec3, Quat)>) -> bool {
        let zone = &city.zones[self.zone];
        let mut next = self.next;
        self.next += 1;
        // Un paso por lo de abajo; el primero que toque se da y se vuelve.
        let mut turn = |n: usize| {
            let mine = next < n;
            if !mine {
                next -= n;
            }
            mine
        };
        if turn(1) {
            if let Some(map) = zone.streets.as_ref().filter(|m| !m.hidden) {
                let graph = std::mem::take(&mut self.graph);
                kit.with(commands, meshes, materials, assets, city, Some(self), raised, |b| streets::streets(b, map, &graph));
                self.graph = graph;
            }
            return false;
        }
        if let Some((p, floor)) = zone.placed().nth(next) {
            let skip = stands_in(p) || always(p);
            // Lo que cae en la calzada no se pone; `city_tools validate` dice dónde está.
            if let Some((name, at, margin)) = p.rooted()
                && let Some(road) = kit.layouts[self.zone].blocked(at.into(), margin)
            {
                warn!("«{name}» en ({:.1}, {:.1}) cae en {road}: no se pone", at[0], at[1]);
            } else if !skip {
                kit.with(commands, meshes, materials, assets, city, Some(self), raised, |b| match (floor, p.stands_on()) {
                    (Some(y), _) => b.at_height(y, |b| place(b, p)),
                    (None, Some(at)) => b.rigidly(at, |b| place(b, p)),
                    (None, None) => place(b, p),
                });
            }
            return false;
        }
        next -= zone.pieces().count();
        // Al final: la hierba clarea al pie de los árboles.
        let parks: Vec<&Piece> = zone.pieces().filter(|p| matches!(p, Piece::Park { .. })).collect();
        if let Some(Piece::Park { ground, lawns, promenade, paths, path_width, no_grass, bald, dry }) = parks.get(next) {
            let paths = paths.iter().map(|w| w.iter().map(|p| Vec2::from(*p)).collect()).collect();
            let plan = park::Park { ground: *ground, lawns: lawns.clone(), promenade: *promenade, paths, path_width: *path_width, no_grass: no_grass.clone(), bald: bald.clone(), dry: dry.clone() };
            kit.with(commands, meshes, materials, assets, city, Some(self), raised, |b| park::park(b, plan));
            return false;
        }
        next -= parks.len();
        if next == 0 {
            if let Some(map) = zone.streets.as_ref().filter(|m| !m.hidden) {
                let graph = std::mem::take(&mut self.graph);
                kit.with(commands, meshes, materials, assets, city, Some(self), raised, |b| streets::grime(b, map, &graph, zone.scenery.grime.as_ref()));
                self.graph = graph;
            }
            for r in kit.rooms[self.zone].iter().map(|r| &city.rooms[*r]) {
                crate::scenic::room_lights(commands, std::slice::from_ref(r));
            }
            return false;
        }
        self.placed = true;
        if let Some(i) = self.brewing.iter().position(|(_, t)| t.is_finished()) {
            let (h, mut task) = self.brewing.swap_remove(i);
            if let Some(mesh) = check_ready(&mut task) {
                self.given += mesh.get_vertex_buffer_size();
                // Un cuadro de césped puede salir sin briznas; y si ya no la quiere nadie, su hueco no existe.
                if mesh.count_vertices() > 0 {
                    let _ = meshes.insert(&h, mesh);
                }
            }
            return false;
        }
        // Lo tendido aparte llega cuando llega, y se pone malla a malla.
        if !self.later.is_empty() {
            let todo = std::mem::take(&mut self.later);
            let (relief, holes) = (&city::current().relief, kit.openings.clone());
            self.draping = Some(AsyncComputeTaskPool::get().spawn(async move {
                let finish = |(mesh, material, tf, tangents): Draped| {
                    let mesh = if tangents { with_tangents(mesh) } else { mesh };
                    match relief {
                        Some(relief) => (boxed(crate::drape::drape(&mesh, tf, relief, &holes)), material, Transform::default()),
                        None => (boxed(mesh), material, tf),
                    }
                };
                todo.into_iter().map(finish).collect()
            }));
        }
        if let Some(task) = &mut self.draping {
            match check_ready(task) {
                Some(done) => (self.draped, self.draping) = (done, None),
                None => return false,
            }
        }
        if let Some((mesh, material, tf)) = self.draped.pop() {
            self.given += mesh.get_vertex_buffer_size();
            commands.spawn((PlazaPiece, Mesh3d(meshes.add(mesh)), MeshMaterial3d(material), tf));
        }
        self.draped.is_empty() && self.brewing.is_empty()
    }

    /// Está esperando a otro hilo, o ya ha entregado bastante en este fotograma: por ahora no hay nada que
    /// hacer.
    pub fn waiting(&self) -> bool {
        let draping = self.draping.as_ref().is_some_and(|t| !t.is_finished());
        let ready = !self.draped.is_empty() || !self.later.is_empty() || self.draping.is_some() && !draping || self.brewing.iter().any(|(_, t)| t.is_finished());
        self.given >= GIVE_BYTES || self.placed && !ready && (draping || !self.brewing.is_empty())
    }

    /// Fotograma nuevo: se puede volver a entregar.
    pub fn refresh(&mut self) {
        self.given = 0;
    }
}
