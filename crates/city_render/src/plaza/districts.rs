//! El decorado, distrito a distrito: lo que comparten todos ([`Kit`]), el montaje por pasos de uno
//! ([`Work`]) y lo que se ve de los que están dormidos ([`StandIn`]).
//!
//! Una ciudad pequeña se monta entera de una vez ([`super::spawn_scenery`]). De una grande, el juego
//! llama a [`Work::step`] mientras le queda tiempo en el fotograma (`city_stream::districts`).

use super::*;
use crate::shape::{chance, linear, Shape};
use bevy::light::NotShadowCaster;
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
    /// Casas en las que se entra de cada distrito, si se cargan por partes.
    rooms: Vec<Vec<usize>>,
    /// La ciudad se monta entera: no hay distritos dormidos.
    whole: bool,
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
    /// Lo que no es de ningún distrito: horizonte, huecos, pasos inferiores, muebles de encargo y, si se
    /// carga por partes (`whole` a `false`), los modelos de fondo y los sustitutos. Devuelve también sus
    /// cajas fijas.
    pub fn new(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, assets: &AssetServer, city: &City, whole: bool) -> (Self, Vec<(Vec3, Vec3, Quat)>) {
        let mut rooms = vec![Vec::new(); city.zones.len()];
        for (i, r) in city.rooms.iter().enumerate().filter(|_| !whole) {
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
            whole,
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
            for p in city.zones.iter().flat_map(|z| z.pieces()).filter(|p| !whole && always(p)) {
                place(b, p);
            }
        });
        for f in &city.file.furnished {
            match f.room {
                city::Room::LivingRoom => crate::polyhaven::spawn_habitacion_piloto(commands, meshes, materials, assets, f.center.into()),
                city::Room::KitchenAndBath => crate::interior::spawn_piso_hero(commands, meshes, materials, assets, f),
            }
        }
        if !whole {
            kit.stand_ins(commands, meshes, materials, assets, city);
        }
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
        };
        let out = f(&mut b);
        raised.append(&mut b.raised);
        if let Some(w) = work {
            w.trees = b.trees;
            w.later.extend(b.later.into_iter().flatten());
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

/// Se esconde lo de los distritos montados. Uno a medio montar o a medio quitar sigue teniendo el suyo.
pub(crate) fn show_stand_ins(districts: Option<Res<city_stream::Districts>>, mut all: Query<(&StandIn, &mut Visibility)>) {
    let Some(districts) = districts.filter(|d| d.is_changed()) else { return };
    for (s, mut vis) in &mut all {
        vis.set_if_neq(if districts.is_awake(s.0) { Visibility::Hidden } else { Visibility::Inherited });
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

/// El parque número `n` de un distrito.
fn nth_park(city: &City, zone: usize, n: usize) -> Option<park::Park<'_>> {
    let Piece::Park { ground, lawns, promenade, paths, path_width, no_grass, bald, dry } = city.zones[zone].pieces().filter(|p| matches!(p, Piece::Park { .. })).nth(n)? else { return None };
    let paths = paths.iter().map(|w| w.iter().map(|p| Vec2::from(*p)).collect()).collect();
    Some(park::Park { ground: *ground, lawns, promenade: *promenade, paths, path_width: *path_width, no_grass, bald, dry })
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
    /// Los parques, que también se hacen aparte, y sus trozos por poner.
    growing: Vec<Task<Vec<park::Grown>>>,
    grown: Vec<park::Grown>,
    blades: Option<Handle<StandardMaterial>>,
    /// Ya se ha pedido todo: solo queda recoger.
    all_asked: bool,
}

impl Work {
    pub fn new(city: &City, zone: usize) -> Self {
        Self { zone, graph: LaneGraph::of(&city.zones[zone]), trees: Vec::new(), next: 0, aside: false, later: Vec::new(), draping: None, draped: Vec::new(), growing: Vec::new(), grown: Vec::new(), blades: None, all_asked: false }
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
        let whole = kit.whole;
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
        if let Some(p) = zone.pieces().nth(next) {
            let skip = stands_in(p) || (!whole && always(p));
            // Lo que cae en la calzada no se pone; `city_tools validate` dice dónde está.
            if let Some((name, at, margin)) = p.rooted()
                && let Some(road) = kit.layouts[self.zone].blocked(at.into(), margin)
            {
                warn!("«{name}» en ({:.1}, {:.1}) cae en {road}: no se pone", at[0], at[1]);
            } else if !skip {
                kit.with(commands, meshes, materials, assets, city, Some(self), raised, |b| match p.stands_on() {
                    Some(at) => b.rigidly(at, |b| place(b, p)),
                    None => place(b, p),
                });
            }
            return false;
        }
        next -= zone.pieces().count();
        // Al final: la hierba clarea al pie de los árboles.
        let parks = zone.pieces().filter(|p| matches!(p, Piece::Park { .. })).count();
        if next < parks {
            let blades = self.blades.get_or_insert_with(|| park::blade_material(materials)).clone();
            if self.aside {
                let (zone, trees, openings) = (self.zone, self.trees.clone(), kit.openings.clone());
                self.growing.push(AsyncComputeTaskPool::get().spawn(async move { nth_park(city::current(), zone, next).map_or(Vec::new(), |p| park::grow(&p, &trees, city::current(), &openings)) }));
            } else if let Some(plan) = nth_park(city, self.zone, next) {
                park::grow(&plan, &self.trees, city, &kit.openings).into_iter().for_each(|g| g.plant(commands, meshes, &blades));
            }
            return false;
        }
        next -= parks;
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
        self.all_asked = true;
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
        for mut task in std::mem::take(&mut self.growing) {
            match check_ready(&mut task) {
                Some(done) => self.grown.extend(done),
                None => self.growing.push(task),
            }
        }
        if let (Some(g), Some(blades)) = (self.grown.pop(), &self.blades) {
            g.plant(commands, meshes, blades);
            return false;
        }
        if !self.growing.is_empty() {
            return false;
        }
        if let Some((mesh, material, tf)) = self.draped.pop() {
            commands.spawn((PlazaPiece, Mesh3d(meshes.add(mesh)), MeshMaterial3d(material), tf));
        }
        self.draped.is_empty()
    }

    /// Está esperando a otro hilo: por ahora no hay nada que hacer.
    pub fn waiting(&self) -> bool {
        let growing = self.grown.is_empty() && !self.growing.is_empty() && self.growing.iter().all(|t| !t.is_finished());
        self.draping.as_ref().is_some_and(|t| !t.is_finished()) || (growing && self.all_asked)
    }
}
