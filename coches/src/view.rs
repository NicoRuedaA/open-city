//! Lo que se ve además del coche: cajas, fuerzas, rastro… Todo se enciende y se apaga en la pestaña «Ver».

use crate::car::{Current, TestCar};
use crate::cars::{Rider, Seat};
use crate::convoy::Boxes;
use crate::models::{Garage, ORIGIN_M};
use crate::vehicle::{Vehicle, VehicleSpec};
use avian3d::prelude::*;
use bevy::pbr::wireframe::{WireframeConfig, WireframePlugin};
use bevy::prelude::*;
use std::collections::VecDeque;

#[derive(Resource, Debug, Clone, PartialEq)]
pub struct View {
    pub collider: bool,
    pub wheels: bool,
    pub forces: bool,
    pub mass: bool,
    pub seat: bool,
    pub trail: bool,
    pub wire: bool,
    pub signs: bool,
    pub lamps: bool,
    pub dents: bool,
    pub smoke: bool,
    pub flames: bool,
    /// Un nivel de detalle fijo; sin él, el que toque por distancia.
    pub detail: Option<u8>,
    /// Piezas escondidas, en el orden de `PIECES`.
    pub hidden: [bool; 7],
}

impl Default for View {
    fn default() -> Self {
        Self { collider: false, wheels: false, forces: false, mass: false, seat: false, trail: true, wire: false, signs: true, lamps: false, dents: true, smoke: true, flames: true, detail: None, hidden: [false; 7] }
    }
}

impl View {
    /// Las que se encienden y apagan, con su clave para los guiones.
    pub fn switches(&mut self) -> [(&'static str, &'static str, &'static str, &mut bool); 12] {
        [
            ("caja", "Caja de choque", "Con lo que choca. No llega al suelo para poder subir bordillos.", &mut self.collider),
            ("ruedas", "Ruedas y suspensión", "Dónde nace cada rueda, hasta dónde llega y dónde toca. Verde, agarra; rojo, patina.", &mut self.wheels),
            ("fuerzas", "Fuerzas", "Amarillo, el peso en cada rueda; azul, lo que empuja, frena o gira; blanco, hacia dónde va.", &mut self.forces),
            ("masa", "Centro de masas", "Donde se concentra el peso.", &mut self.mass),
            ("conductor", "Puesto de conducción", "Cadera, espalda, volante y pedales de la ficha.", &mut self.seat),
            ("rastro", "Rastro de ruedas", "Por dónde ha pasado; en rojo, patinando.", &mut self.trail),
            ("malla", "Malla de triángulos", "Los triángulos del modelo.", &mut self.wire),
            ("rotulos", "Rótulos del escenario", "Nombre de cada zona.", &mut self.signs),
            ("luces", "Faros encendidos", "Como de noche en el juego.", &mut self.lamps),
            ("golpes", "Abolladuras", "La chapa se hunde al chocar.", &mut self.dents),
            ("humo", "Humo de las ruedas", "Al derrapar o quemar goma, como en el juego.", &mut self.smoke),
            ("nitro", "Llamas del nitro", "Los chorros del escape y las estelas rojas, como en el juego.", &mut self.flames),
        ]
    }
}

/// Líneas que se ven a través de todo.
#[derive(Default, Reflect, GizmoConfigGroup)]
pub struct Over;

/// Líneas pegadas al suelo.
#[derive(Default, Reflect, GizmoConfigGroup)]
pub struct Low;

pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<View>()
            .add_plugins(WireframePlugin::default())
            .init_gizmo_group::<Over>()
            .init_gizmo_group::<Low>()
            .add_systems(Startup, |mut store: ResMut<GizmoConfigStore>| {
                let over = store.config_mut::<Over>().0;
                (over.depth_bias, over.line.width) = (-1.0, 2.0);
                let low = store.config_mut::<Low>().0;
                (low.depth_bias, low.line.width) = (-0.0005, 5.0);
            })
            .add_systems(PostUpdate, (outline, trail, wire).after(TransformSystems::Propagate));
    }
}

fn wire(view: Res<View>, mut config: ResMut<WireframeConfig>, mut commands: Commands, pieces: Query<(Entity, Has<bevy::pbr::wireframe::Wireframe>), With<crate::models::Piece>>) {
    if config.global {
        config.global = false;
    }
    if config.default_color != Color::BLACK {
        config.default_color = Color::BLACK;
    }
    for (e, has) in &pieces {
        if view.wire && !has {
            commands.entity(e).insert(bevy::pbr::wireframe::Wireframe);
        } else if !view.wire && has {
            commands.entity(e).remove::<bevy::pbr::wireframe::Wireframe>();
        }
    }
}

const GREEN: Color = Color::srgb(0.2, 0.95, 0.35);
const RED: Color = Color::srgb(1.0, 0.2, 0.15);
const YELLOW: Color = Color::srgb(1.0, 0.82, 0.1);
const BLUE: Color = Color::srgb(0.25, 0.65, 1.0);
const PINK: Color = Color::srgb(1.0, 0.4, 0.85);

fn outline(view: Res<View>, garage: Res<Garage>, current: Res<Current>, mut lines: Gizmos<Over>, cars: Query<(&GlobalTransform, &Vehicle, &VehicleSpec, &LinearVelocity, &CenterOfMass, Option<&Boxes>), With<TestCar>>) {
    let Some((gt, v, spec, vel, center, boxes)) = current.entity.and_then(|e| cars.get(e).ok()) else { return };
    let car = gt.compute_transform();
    let up = car.rotation * Vec3::Y;
    if view.collider {
        match boxes {
            Some(b) => b.0.iter().for_each(|(at, turn, size)| lines.cube(car * Transform::from_translation(*at).with_rotation(*turn).with_scale(*size), GREEN)),
            None => lines.cube(car.with_scale(spec.size_m), GREEN),
        }
    }
    if view.mass {
        let at = car.transform_point(center.0);
        lines.sphere(at, 0.09, PINK);
        lines.axes(car.with_translation(at), 0.45);
    }
    for (i, (w, anchor)) in v.wheels.iter().zip(spec.anchors).enumerate() {
        let top = car.transform_point(anchor);
        let color = if !v.grounded[i] { Color::srgb(0.6, 0.6, 0.65) } else { Color::from(GREEN.to_linear() * (1.0 - w.used.min(1.0)) + RED.to_linear() * w.used.min(1.0)) };
        if view.wheels {
            let length = if w.length_m == 0.0 { spec.travel_m } else { w.length_m };
            let hub = top - up * length;
            let turn = if i < 2 { Quat::from_rotation_y(v.steer_angle) } else { Quat::IDENTITY };
            lines.line(top, hub, YELLOW);
            lines.cross(Isometry3d::from_translation(top), 0.08, YELLOW);
            // El tope de la suspensión suelta.
            lines.cross(Isometry3d::from_translation(top - up * spec.travel_m), 0.05, Color::srgb(0.6, 0.6, 0.65));
            lines.circle(Isometry3d::new(hub, car.rotation * turn * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)), spec.wheel_radius_m, color).resolution(28);
        }
        if view.forces && v.grounded[i] {
            // En veces el peso que le toca a una rueda: una flecha de 0,6 m es su peso en reposo.
            let k = 0.6 / (spec.mass_kg * 9.81 / 4.0);
            let at = w.contact + up * 0.02;
            lines.arrow(at, at + up * w.load_n * k, YELLOW).with_tip_length(0.08);
            if w.force.length() * k > 0.03 {
                lines.arrow(at, at + w.force * k, BLUE).with_tip_length(0.08);
            }
        }
    }
    if view.forces && vel.length() > 0.5 {
        let at = car.translation + up * (spec.size_m.y / 2.0 + 0.2);
        lines.arrow(at, at + vel.0 * 0.15, Color::WHITE).with_tip_length(0.15);
        lines.arrow(at, at + car.rotation * Vec3::NEG_Z * vel.length().max(1.0) * 0.15, Color::srgba(1.0, 1.0, 1.0, 0.35)).with_tip_length(0.1);
    }
    if view.seat
        && let Some(entry) = garage.cars.get(current.index)
    {
        // Los puntos de la ficha van desde el origen del modelo.
        let model = car * Transform::from_xyz(0.0, ORIGIN_M - entry.stock().rest_y_m, 0.0);
        if let Some(s) = &entry.file.seat {
            seat(&mut lines, &model, s);
        }
        if let Some(r) = &entry.file.rider {
            rider(&mut lines, &model, r);
        }
    }
}

/// Muñeco de líneas al volante.
fn seat(lines: &mut Gizmos<Over>, car: &Transform, s: &Seat) {
    let at = |p: Vec3| car.transform_point(p);
    let hip = Vec3::from(s.hip);
    let back = Vec3::new(0.0, s.recline.cos(), s.recline.sin());
    let (shoulders, head) = (hip + back * 0.46, hip + back * 0.46 + Vec3::Y * 0.21);
    lines.sphere(at(hip), 0.07, PINK);
    lines.line(at(hip), at(shoulders), PINK);
    lines.sphere(at(head), 0.11, if head.y + 0.11 > s.roof { RED } else { PINK });
    // Volante: el aro sube hacia `rim_up`.
    let wheel = Vec3::from(s.wheel);
    let rise = Vec3::from(s.rim_up).normalize_or(Vec3::Y);
    let axis = Vec3::X.cross(rise).normalize_or(Vec3::Z);
    let flat = Quat::from_mat3(&Mat3::from_cols(Vec3::X, rise, axis));
    lines.circle(Isometry3d::new(at(wheel), car.rotation * flat), s.rim, YELLOW).resolution(28);
    for x in [-1.0, 1.0] {
        let hand = wheel + Vec3::X * x * s.rim;
        let elbow = (shoulders + Vec3::X * x * 0.2).lerp(hand, 0.5) - Vec3::Y * 0.08;
        lines.linestrip([at(shoulders), at(shoulders + Vec3::X * x * 0.2), at(elbow), at(hand)], PINK);
        let foot = Vec3::new(s.hip[0] + x * 0.09, s.pedals[0], s.pedals[1]);
        let knee = (hip + Vec3::X * x * 0.1).lerp(foot, 0.5) + Vec3::Y * 0.16;
        lines.linestrip([at(hip + Vec3::X * x * 0.1), at(knee), at(foot)], PINK);
        lines.cross(Isometry3d::from_translation(at(foot)), 0.06, YELLOW);
    }
    // Forro del techo.
    let roof = Vec3::new(s.hip[0], s.roof, s.hip[2]);
    lines.line(at(roof - Vec3::X * 0.25), at(roof + Vec3::X * 0.25), BLUE);
    lines.line(at(roof - Vec3::Z * 0.25), at(roof + Vec3::Z * 0.25), BLUE);
}

fn rider(lines: &mut Gizmos<Over>, car: &Transform, r: &Rider) {
    let at = |p: Vec3| car.transform_point(p);
    let hip = Vec3::from(r.hip);
    let neck = hip + Vec3::Y * 0.5;
    lines.sphere(at(hip), 0.07, PINK);
    lines.line(at(hip), at(neck), PINK);
    lines.sphere(at(neck + Vec3::Y * 0.2), 0.11, PINK);
    for f in r.feet {
        lines.line(at(hip), at(f.into()), PINK);
        lines.cross(Isometry3d::from_translation(at(f.into())), 0.08, YELLOW);
    }
    for h in r.hands.into_iter().flatten() {
        lines.line(at(neck), at(h.into()), PINK);
        lines.cross(Isometry3d::from_translation(at(h.into())), 0.06, YELLOW);
    }
}

/// Marcas de las cuatro ruedas: un punto cada poco, y cuánto patinaba.
#[derive(Default)]
struct Track {
    marks: [VecDeque<Option<(Vec3, f32)>>; 4],
    owner: Option<Entity>,
}

const TRAIL_STEP_M: f32 = 0.35;
const TRAIL_POINTS: usize = 900;

fn trail(view: Res<View>, current: Res<Current>, cars: Query<&Vehicle, With<TestCar>>, mut lines: Gizmos<Low>, mut track: Local<Track>) {
    let Some((e, v)) = current.entity.and_then(|e| Some((e, cars.get(e).ok()?))) else { return };
    if !view.trail || track.owner != Some(e) {
        *track = Track { owner: Some(e), ..default() };
    }
    if !view.trail {
        return;
    }
    for (i, marks) in track.marks.iter_mut().enumerate() {
        let last = marks.iter().rev().find_map(|m| *m);
        if v.grounded[i] {
            let now = v.wheels[i].contact + Vec3::Y * 0.02;
            let far = last.map_or(f32::MAX, |(p, _)| p.distance(now));
            if far > TRAIL_STEP_M {
                // Un salto de sitio corta la raya.
                if far > 5.0 && !marks.is_empty() {
                    marks.push_back(None);
                }
                marks.push_back(Some((now, ((v.wheels[i].used - 0.85) / 0.25).clamp(0.0, 1.0))));
            }
        } else if marks.back().is_some_and(Option::is_some) {
            marks.push_back(None);
        }
        while marks.len() > TRAIL_POINTS {
            marks.pop_front();
        }
        for (a, b) in marks.iter().zip(marks.iter().skip(1)) {
            if let (Some((a, _)), Some((b, k))) = (a, b) {
                lines.line(*a, *b, Color::srgb(0.07 + 0.75 * k, 0.07, 0.08));
            }
        }
    }
}
