//! Une las piezas intactas de fachada que comparten material.
//!
//! Cada edificio trae miles de mallas pequeñas (una por pieza y color) y la
//! sombra las recorre todas una vez por cascada: era lo más caro de la
//! plaza. Aquí se juntan por grupos de piezas vecinas, con los mismos
//! triángulos y materiales, así que se ve igual. Cuando una pieza cede sale
//! de su grupo, vuelve a dibujarse suelta y el grupo se rehace sin ella.

use bevy::asset::RenderAssetUsages;
use bevy::math::{Affine3A, Vec3A};
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;
use city_stream::{Collapsing, LayerTagged, Pace, ParcelLayer, ParcelLayerRoot, StructActive, StructMesh};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::time::Instant;

/// Piezas por grupo: pocas mallas que dibujar, pero baratas de rehacer.
const NODES_PER_GROUP: usize = 32;
/// Fotogramas que se espera tras cargar la capa: las posiciones de mundo y
/// el estado de cada pieza tienen que estar ya puestos.
const SETTLE_FRAMES: u8 = 4;

/// Grupos de una capa exterior ya unida.
#[derive(Component, Default)]
pub struct Batches(Vec<Group>);

#[derive(Default)]
struct Group {
    nodes: Vec<Entity>,
    /// Malla unida de cada material.
    parts: HashMap<AssetId<StandardMaterial>, (Entity, Handle<Mesh>)>,
}

/// Pieza que ahora mismo se dibuja dentro de un grupo.
#[derive(Component, Clone, Copy)]
pub struct InBatch {
    root: Entity,
    group: usize,
}

#[derive(Default)]
struct Buf {
    pos: Vec<[f32; 3]>,
    normal: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    /// Solo si las traen todas las mallas de este material.
    tangent: Vec<[f32; 4]>,
    /// Vacío si ninguna malla trae color por vértice.
    color: Vec<[f32; 4]>,
    index: Vec<u32>,
    material: Option<Handle<StandardMaterial>>,
}

impl Buf {
    /// Añade una malla colocada en `tf`. `false` si trae algo que no se
    /// sabe unir (huesos, segunda textura…).
    fn add(&mut self, mesh: &Mesh, tf: &Affine3A) -> bool {
        let known = [Mesh::ATTRIBUTE_POSITION.id, Mesh::ATTRIBUTE_NORMAL.id, Mesh::ATTRIBUTE_UV_0.id, Mesh::ATTRIBUTE_TANGENT.id, Mesh::ATTRIBUTE_COLOR.id];
        if !mesh.asset_usage.contains(RenderAssetUsages::MAIN_WORLD)
            || mesh.primitive_topology() != PrimitiveTopology::TriangleList
            || mesh.attributes().any(|(a, _)| !known.contains(&a.id)) {
            return false;
        }
        let (Some(VertexAttributeValues::Float32x3(pos)), Some(VertexAttributeValues::Float32x3(normal))) =
            (mesh.attribute(Mesh::ATTRIBUTE_POSITION), mesh.attribute(Mesh::ATTRIBUTE_NORMAL))
        else {
            return false;
        };
        let base = self.pos.len() as u32;
        let turn = tf.matrix3.inverse().transpose();
        self.pos.extend(pos.iter().map(|p| tf.transform_point3(Vec3::from_array(*p)).to_array()));
        self.normal.extend(normal.iter().map(|n| Vec3::from(turn * Vec3A::from_array(*n)).normalize_or_zero().to_array()));
        match mesh.attribute(Mesh::ATTRIBUTE_UV_0) {
            Some(VertexAttributeValues::Float32x2(uv)) => self.uv.extend(uv),
            _ => self.uv.extend(std::iter::repeat_n([0.0; 2], pos.len())),
        }
        match mesh.attribute(Mesh::ATTRIBUTE_COLOR) {
            Some(VertexAttributeValues::Float32x4(color)) => {
                self.color.resize(base as usize, [1.0; 4]);
                self.color.extend(color);
            }
            _ if !self.color.is_empty() => self.color.resize(self.pos.len(), [1.0; 4]),
            _ => {}
        }
        let mirrored = tf.matrix3.determinant() < 0.0;
        // Con una sola malla sin tangentes se dejan todas: medio material
        // con relieve y medio sin él no se puede dibujar junto.
        match mesh.attribute(Mesh::ATTRIBUTE_TANGENT) {
            Some(VertexAttributeValues::Float32x4(tangent)) if self.tangent.len() == base as usize => {
                self.tangent.extend(tangent.iter().map(|t| {
                    let v = Vec3::from(tf.matrix3 * Vec3A::new(t[0], t[1], t[2])).normalize_or_zero();
                    [v.x, v.y, v.z, if mirrored { -t[3] } else { t[3] }]
                }));
            }
            _ => self.tangent.clear(),
        }
        let first = self.index.len();
        match mesh.indices() {
            Some(i) => self.index.extend(i.iter().map(|i| base + i as u32)),
            None => self.index.extend(base..base + pos.len() as u32),
        }
        // Una escala negativa da la vuelta a los triángulos.
        if mirrored {
            for t in self.index[first..].chunks_exact_mut(3) {
                t.swap(1, 2);
            }
        }
        true
    }

    fn into_mesh(self) -> Mesh {
        let tangents = !self.tangent.is_empty() && self.tangent.len() == self.pos.len();
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normal)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_indices(Indices::U32(self.index));
        let mesh = if self.color.is_empty() { mesh } else { mesh.with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.color) };
        if tangents { mesh.with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, self.tangent) } else { mesh }
    }
}

/// Malla unida de una fachada en pie.
#[derive(Component)]
pub struct Joined;

type Prims<'w, 's> = Query<'w, 's, (&'static Mesh3d, &'static MeshMaterial3d<StandardMaterial>, &'static GlobalTransform)>;

/// Mallas unidas de unas piezas, por material. `None` si alguna no se puede.
fn merge(nodes: &[Entity], root: &GlobalTransform, kids: &Query<&Children>, prims: &Prims, meshes: &Assets<Mesh>) -> Option<BTreeMap<AssetId<StandardMaterial>, Buf>> {
    let inv = root.affine().inverse();
    let mut out: BTreeMap<AssetId<StandardMaterial>, Buf> = BTreeMap::new();
    for node in nodes {
        for c in kids.get(*node).into_iter().flatten() {
            let Ok((mesh, mat, gt)) = prims.get(*c) else { continue };
            let buf = out.entry(mat.0.id()).or_default();
            buf.material.get_or_insert_with(|| mat.0.clone());
            if !buf.add(meshes.get(&mesh.0)?, &(inv * gt.affine())) {
                return None;
            }
        }
    }
    Some(out)
}

/// Manda una malla a la gráfica, si no lo estaba ya.
pub fn to_gpu(meshes: &mut Assets<Mesh>, mesh: &Mesh3d) {
    if meshes.get(&mesh.0).is_some_and(|m| !m.asset_usage.contains(RenderAssetUsages::RENDER_WORLD))
        && let Some(mut m) = meshes.get_mut(&mesh.0)
    {
        m.asset_usage |= RenderAssetUsages::RENDER_WORLD;
    }
}

/// Las piezas que se dibujan sueltas necesitan su malla en la gráfica.
fn draw_alone(node: Entity, kids: &Query<&Children>, prims: &Prims, meshes: &mut Assets<Mesh>) {
    for c in kids.get(node).into_iter().flatten() {
        if let Ok((mesh, ..)) = prims.get(*c) {
            to_gpu(meshes, mesh);
        }
    }
}

/// Enseña o esconde las mallas propias de una pieza.
fn show(node: Entity, visible: bool, kids: &Query<&Children>, shown: &mut Query<&mut Visibility, With<Mesh3d>>) {
    let want = if visible { Visibility::Inherited } else { Visibility::Hidden };
    for c in kids.get(node).into_iter().flatten() {
        if let Ok(mut v) = shown.get_mut(*c) {
            *v = want;
        }
    }
}

/// Une las capas exteriores recién cargadas.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn build_batches(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut waiting: Local<HashMap<Entity, u8>>,
    pace: Option<Res<Pace>>,
    roots: Query<(Entity, &ParcelLayerRoot, &GlobalTransform), (With<LayerTagged>, Without<Batches>)>,
    kids: Query<&Children>,
    nodes: Query<(&StructMesh, &StructActive, Has<Collapsing>), Without<InBatch>>,
    prims: Prims,
    mut shown: Query<&mut Visibility, With<Mesh3d>>,
) {
    let apart = std::env::var_os("OC_SIN_UNIR").is_some();
    waiting.retain(|e, _| roots.contains(*e));
    let (start, mut done) = (Instant::now(), false);
    let time = pace.map_or_else(Pace::default, |p| *p).join;
    for (root, layer, gt) in &roots {
        if !matches!(layer.layer, ParcelLayer::Lod0 | ParcelLayer::Lod1) {
            continue;
        }
        let n = waiting.entry(root).or_insert(0);
        *n = n.saturating_add(1);
        // Unos pocos por fotograma, para no notar la carga.
        if *n < SETTLE_FRAMES || (done && start.elapsed() > time) {
            continue;
        }
        done = true;
        let all: Vec<Entity> = kids.iter_descendants(root).filter(|e| nodes.contains(*e)).collect();
        let mut alone: BTreeSet<Entity> = all.iter().copied().collect();
        let mut list: Vec<(u32, Entity)> = kids
            .iter_descendants(root)
            .filter_map(|e| nodes.get(e).ok().filter(|(_, a, falling)| !apart && a.0 && !falling).map(|(s, ..)| (s.node.0, e)))
            .collect();
        list.sort_unstable();
        let mut batches = Batches::default();
        for chunk in list.chunks(NODES_PER_GROUP) {
            let ids: Vec<Entity> = chunk.iter().map(|x| x.1).collect();
            let Some(bufs) = merge(&ids, gt, &kids, &prims, &meshes) else { continue };
            let mut group = Group { nodes: ids, ..default() };
            for (id, mut buf) in bufs {
                let Some(mat) = buf.material.take() else { continue };
                let mesh = meshes.add(buf.into_mesh());
                let part = commands.spawn((Name::new("fachada unida"), Joined, Mesh3d(mesh.clone()), MeshMaterial3d(mat), ChildOf(root))).id();
                group.parts.insert(id, (part, mesh));
            }
            for e in &group.nodes {
                alone.remove(e);
                show(*e, false, &kids, &mut shown);
                commands.entity(*e).insert(InBatch { root, group: batches.0.len() });
            }
            batches.0.push(group);
        }
        for e in alone {
            draw_alone(e, &kids, &prims, &mut meshes);
        }
        commands.entity(root).insert(batches);
    }
}

/// Saca de su grupo las piezas que ceden y rehace los grupos tocados.
#[allow(clippy::type_complexity)]
pub fn split_batches(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut roots: Query<(&mut Batches, &GlobalTransform)>,
    gone: Query<(Entity, &InBatch, &StructActive, Has<Collapsing>), Or<(Changed<StructActive>, Added<Collapsing>)>>,
    kids: Query<&Children>,
    prims: Prims,
    mut shown: Query<&mut Visibility, With<Mesh3d>>,
) {
    let mut dirty: BTreeSet<(Entity, usize)> = BTreeSet::new();
    for (e, b, active, falling) in &gone {
        if active.0 && !falling {
            continue;
        }
        draw_alone(e, &kids, &prims, &mut meshes);
        show(e, true, &kids, &mut shown);
        commands.entity(e).remove::<InBatch>();
        if let Ok((mut batches, _)) = roots.get_mut(b.root) {
            batches.0[b.group].nodes.retain(|n| *n != e);
            dirty.insert((b.root, b.group));
        }
    }
    for (root, g) in dirty {
        let Ok((mut batches, gt)) = roots.get_mut(root) else { continue };
        let group = &mut batches.0[g];
        let mut bufs = merge(&group.nodes, gt, &kids, &prims, &meshes).unwrap_or_default();
        group.parts.retain(|id, (part, mesh)| match bufs.remove(id) {
            Some(buf) => {
                let _ = meshes.insert(mesh.id(), buf.into_mesh());
                true
            }
            None => {
                commands.entity(*part).despawn();
                false
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> (App, Entity, Vec<Entity>) {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default(), TransformPlugin))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .add_systems(Update, (crate::apply_struct_mesh_visibility, build_batches, split_batches).chain());
        let mesh = app.world_mut().resource_mut::<Assets<Mesh>>().add(Cuboid::new(1.0, 1.0, 1.0));
        let mat = app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial::default());
        let parcel = city_types::ParcelId(1);
        let root = app
            .world_mut()
            .spawn((ParcelLayerRoot { parcel, layer: ParcelLayer::Lod0 }, LayerTagged, Transform::from_xyz(5.0, 0.0, 0.0), Visibility::default()))
            .id();
        let nodes = (0..40u32)
            .map(|i| {
                let n = app
                    .world_mut()
                    .spawn((
                        StructMesh { parcel, node: city_types::StructuralNodeId(i), layer: city_stream::MeshLayer::ExteriorLod0 },
                        StructActive(true),
                        Transform::from_xyz(i as f32, 0.0, 0.0),
                        Visibility::default(),
                        ChildOf(root),
                    ))
                    .id();
                app.world_mut().spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), Transform::default(), Visibility::default(), ChildOf(n)));
                n
            })
            .collect();
        for _ in 0..8 {
            app.update();
        }
        (app, root, nodes)
    }

    fn vertices(app: &App, root: Entity) -> Vec<usize> {
        let meshes = app.world().resource::<Assets<Mesh>>();
        let b = app.world().get::<Batches>(root).unwrap();
        b.0.iter().map(|g| g.parts.values().map(|(_, m)| meshes.get(m).unwrap().count_vertices()).sum()).collect()
    }

    fn own(app: &App, node: Entity) -> Visibility {
        let mesh = app.world().get::<Children>(node).unwrap()[0];
        *app.world().get::<Visibility>(mesh).unwrap()
    }

    /// Las tangentes giran con la pieza, cambian de signo en espejo y se
    /// dejan todas si a una malla le faltan.
    #[test]
    fn tangents_follow_the_piece_or_are_dropped() {
        let plain = Mesh::from(Cuboid::new(1.0, 1.0, 1.0));
        let n = plain.count_vertices();
        let with = plain.clone().with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, vec![[1.0f32, 0.0, 0.0, 1.0]; n]);
        let turned = Affine3A::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let mirror = Affine3A::from_scale(Vec3::new(-1.0, 1.0, 1.0));

        let mut buf = Buf::default();
        assert!(buf.add(&with, &turned) && buf.add(&with, &mirror));
        let mesh = buf.into_mesh();
        let Some(VertexAttributeValues::Float32x4(t)) = mesh.attribute(Mesh::ATTRIBUTE_TANGENT) else { panic!("sin tangentes") };
        assert_eq!(t.len(), 2 * n);
        assert!(Vec4::from_array(t[0]).distance(Vec4::new(0.0, 0.0, -1.0, 1.0)) < 1e-5, "{:?}", t[0]);
        assert!(Vec4::from_array(t[n]).distance(Vec4::new(-1.0, 0.0, 0.0, -1.0)) < 1e-5, "{:?}", t[n]);

        for order in [[&with, &plain, &with], [&plain, &with, &with]] {
            let mut buf = Buf::default();
            assert!(order.iter().all(|m| buf.add(m, &Affine3A::IDENTITY)));
            let mesh = buf.into_mesh();
            assert!(mesh.attribute(Mesh::ATTRIBUTE_TANGENT).is_none());
            assert_eq!(mesh.count_vertices(), 3 * n);
        }
    }

    #[test]
    fn intact_pieces_are_merged_and_hidden() {
        let (app, root, nodes) = world();
        assert_eq!(vertices(&app, root), vec![32 * 24, 8 * 24]);
        assert!(nodes.iter().all(|n| own(&app, *n) == Visibility::Hidden));
    }

    #[test]
    fn a_falling_piece_leaves_its_group_and_shows_again() {
        let (mut app, root, nodes) = world();
        app.world_mut().entity_mut(nodes[3]).insert((
            StructActive(false),
            Collapsing {
                age: 0.0, delay: 1.0, blast: false, impact: None, seed: 1,
                base_pos: [0.0; 3], base_rot: [0.0, 0.0, 0.0, 1.0], pivot: [0.0; 3], pivot_world: [0.0; 3],
            },
        ));
        app.update();
        assert_eq!(vertices(&app, root), vec![31 * 24, 8 * 24]);
        assert_eq!(own(&app, nodes[3]), Visibility::Inherited);
        assert_eq!(own(&app, nodes[4]), Visibility::Hidden);
    }
}
