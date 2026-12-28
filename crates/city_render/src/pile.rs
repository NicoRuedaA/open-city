//! Une los escombros que ya no se mueven en una malla por zona.
//!
//! Tras un derrumbe quedan miles de trozos quietos y la sombra los recorre
//! uno a uno. Aquí se juntan con la misma forma y color, así que la pila se
//! ve igual. Si uno vuelve a moverse (otro misil, una pieza que le cae
//! encima), sale de la malla y se dibuja suelto otra vez. Los cristales van en
//! su propia malla, que es transparente.

use crate::destruction::{FxAssets, MeshBuf};
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use city_stream::{Debris, Shard, ShardKind};
use std::collections::{BTreeSet, HashMap};

/// Lado de la zona (m).
const CELL_M: f32 = 5.0;
/// Segundos quieto antes de unirse.
const STILL_S: f32 = 1.5;
/// Zonas que se rehacen por fotograma, como mucho, por trozos nuevos.
const CELLS_PER_FRAME: usize = 3;

type Key = (i32, i32);

#[derive(Default)]
struct Cell {
    members: Vec<Entity>,
    /// La de los escombros y la de los cristales.
    mesh: [Option<(Entity, Handle<Mesh>)>; 2],
}

/// Qué trozo está en qué zona.
#[derive(Resource, Default)]
pub struct Piles {
    cells: HashMap<Key, Cell>,
    joined: HashMap<Entity, Key>,
    still: HashMap<Entity, f32>,
    grow: BTreeSet<Key>,
}

pub fn join_still_debris(
    time: Res<Time>,
    mut commands: Commands,
    mut piles: ResMut<Piles>,
    fx: Res<FxAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    moved: Query<Entity, (With<Debris>, Changed<Transform>)>,
    mut debris: Query<(&Transform, &Debris, Option<&Shard>, &mut Visibility)>,
    all: Query<Entity, With<Debris>>,
    mut removed: RemovedComponents<Debris>,
) {
    let piles = &mut *piles;
    let mut now: BTreeSet<Key> = BTreeSet::new();
    // Los que se han movido o ya no existen salen de su zona en el acto.
    for e in moved.iter().chain(removed.read()) {
        piles.still.remove(&e);
        if let Some(key) = piles.joined.remove(&e) {
            if let Some(c) = piles.cells.get_mut(&key) {
                c.members.retain(|m| *m != e);
            }
            if let Ok((.., mut vis)) = debris.get_mut(e) {
                *vis = Visibility::Inherited;
            }
            now.insert(key);
        }
    }
    let dt = time.delta_secs();
    for e in &all {
        if piles.joined.contains_key(&e) {
            continue;
        }
        let s = piles.still.entry(e).or_insert(0.0);
        *s += dt;
        if *s < STILL_S {
            continue;
        }
        let Ok((t, ..)) = debris.get(e) else { continue };
        let key = ((t.translation.x / CELL_M).floor() as i32, (t.translation.z / CELL_M).floor() as i32);
        piles.still.remove(&e);
        piles.joined.insert(e, key);
        piles.cells.entry(key).or_default().members.push(e);
        piles.grow.insert(key);
    }
    for _ in 0..CELLS_PER_FRAME {
        let Some(k) = piles.grow.pop_first() else { break };
        now.insert(k);
    }
    for key in now {
        piles.grow.remove(&key);
        let Some(cell) = piles.cells.get_mut(&key) else { continue };
        let origin = crate::destruction::on_ground((key.0 as f32 + 0.5) * CELL_M, (key.1 as f32 + 0.5) * CELL_M);
        let mut bufs = [MeshBuf::default(), MeshBuf::default()];
        for e in &cell.members {
            let Ok((t, d, shard, mut vis)) = debris.get_mut(*e) else { continue };
            let local = t.with_translation(t.translation - origin);
            match shard {
                Some(s) => bufs[usize::from(s.kind == ShardKind::Glass)].add_shard(s, &local, d.seed),
                None => bufs[0].add_chunk((d.seed % 24) as u8, d.color, &local.with_scale(Vec3::from_array(d.size))),
            }
            *vis = Visibility::Hidden;
        }
        for (k, buf) in bufs.into_iter().enumerate() {
            let glass = k == 1;
            if buf.is_empty() {
                if let Some((e, _)) = cell.mesh[k].take() {
                    commands.entity(e).despawn();
                }
                continue;
            }
            let aabb = buf.bounds();
            let mesh = buf.into_mesh(RenderAssetUsages::RENDER_WORLD);
            if let Some((e, h)) = &cell.mesh[k] {
                let _ = meshes.insert(h.id(), mesh);
                commands.entity(*e).insert(aabb);
                continue;
            }
            let h = meshes.add(mesh);
            let mut joined = commands.spawn((
                Name::new(if glass { "cristales unidos" } else { "escombros unidos" }),
                Mesh3d(h.clone()),
                aabb,
                Transform::from_translation(origin),
            ));
            if glass {
                joined.insert((MeshMaterial3d(fx.glass_material.clone()), bevy::light::NotShadowCaster));
            } else {
                joined.insert(MeshMaterial3d(fx.chunk_material.clone()));
            }
            cell.mesh[k] = Some((joined.id(), h));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn still_debris_is_joined_and_a_push_frees_it() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_resource::<FxAssets>()
            .init_resource::<Piles>()
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(200)))
            .add_systems(Update, join_still_debris);
        let piece = |x: f32| {
            (
                Debris { size: [0.4; 3], parcel: city_types::ParcelId(1), node: city_types::StructuralNodeId(1), color: [0.5; 3], seed: 3 },
                Transform::from_xyz(x, 0.2, 1.0),
                Visibility::default(),
            )
        };
        let a = app.world_mut().spawn(piece(1.0)).id();
        let b = app.world_mut().spawn(piece(2.0)).id();
        for _ in 0..14 {
            app.update();
        }
        let vis = |app: &App, e| *app.world().get::<Visibility>(e).unwrap();
        assert_eq!((vis(&app, a), vis(&app, b)), (Visibility::Hidden, Visibility::Hidden));
        app.world_mut().get_mut::<Transform>(a).unwrap().translation.y = 0.5;
        app.update();
        assert_eq!((vis(&app, a), vis(&app, b)), (Visibility::Inherited, Visibility::Hidden));
        app.world_mut().despawn(b);
        app.update();
        let left = app.world_mut().query::<(&Name, &Mesh3d)>().iter(app.world()).count();
        assert_eq!(left, 0, "la malla unida se retira al quedarse vacía");
        // Un cristal y un cascote en la misma zona: cada uno a su malla.
        let pane = Shard { outline: vec![[-0.2, -0.2], [0.2, -0.2], [0.0, 0.2]], thick: 0.014, front: [0.5; 3], back: [0.5; 3], side: [0.5; 3], kind: ShardKind::Glass };
        let c = app.world_mut().spawn((piece(1.5), pane)).id();
        for _ in 0..14 {
            app.update();
        }
        let mut names: Vec<String> = app.world_mut().query::<(&Name, &Mesh3d)>().iter(app.world()).map(|(n, _)| n.to_string()).collect();
        names.sort();
        assert_eq!(names, ["cristales unidos", "escombros unidos"]);
        app.world_mut().despawn(c);
        app.update();
        let left: Vec<String> = app.world_mut().query::<(&Name, &Mesh3d)>().iter(app.world()).map(|(n, _)| n.to_string()).collect();
        assert_eq!(left, ["escombros unidos"], "al irse el cristal solo se retira su malla");
    }
}
