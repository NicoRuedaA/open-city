//! `OC_PRUEBA=barco`: lleva al personaje a cada muelle de los `[[boat]]`, coge el barco con la tecla E,
//! anda un poco al llegar y vuelve. Comprueba que cae en el sitio, de pie, y que no se hunde ni se cae al
//! mar. Deja `logs/barco.txt` y una foto por muelle, `logs/barco-*.png`.

use crate::doors::Doors;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::ButtonState;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use city_physics::character::{PlayerCharacter, FLOAT_HEIGHT_M};

pub fn activa() -> bool {
    static A: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *A.get_or_init(|| std::env::var("OC_PRUEBA").is_ok_and(|v| v == "barco"))
}

#[derive(Resource, Default)]
pub struct Trip {
    boat: usize,
    step: usize,
    /// Inicio del paso (s).
    since: f32,
    /// Lo más bajo y lo más alto que han estado los pies en el paso, y el fotograma más largo (ms).
    feet: Option<[f32; 2]>,
    longest: f32,
    from: Vec3,
    held: Option<KeyCode>,
    text: String,
    bad: u32,
}

impl Trip {
    fn note(&mut self, ok: bool, line: &str) {
        self.bad += u32::from(!ok);
        let line = format!("{} {line}", if ok { "OK   " } else { "FALLO" });
        info!("BARCO {line}");
        self.text += &line;
        self.text.push('\n');
        let _ = std::fs::create_dir_all("logs");
        let _ = std::fs::write("logs/barco.txt", &self.text);
    }
}

pub fn probar(
    mut commands: Commands,
    real: Res<Time<Real>>,
    doors: Res<Doors>,
    mut t: ResMut<Trip>,
    mut keys: MessageWriter<KeyboardInput>,
    window: Query<Entity, With<PrimaryWindow>>,
    mut player: Query<&mut Transform, With<PlayerCharacter>>,
    mut exit: MessageWriter<AppExit>,
) {
    let (Ok(window), Ok(mut me)) = (window.single(), player.single_mut()) else { return };
    let now = real.elapsed_secs();
    if now < 8.0 {
        t.since = now;
        return;
    }
    let mut key = |k: KeyCode, state| {
        keys.write(KeyboardInput { key_code: k, logical_key: Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified), state, text: None, repeat: false, window });
    };
    let boats: Vec<_> = doors.0.iter().filter(|d| d.boat).map(|d| d.door.clone()).collect();
    let Some(boat) = boats.get(t.boat) else {
        if boats.is_empty() {
            t.note(false, "no hay barcos");
        }
        let bad = t.bad;
        t.note(bad == 0, &format!("{} barcos, {bad} fallos", boats.len()));
        exit.write(if bad == 0 { AppExit::Success } else { AppExit::error() });
        t.since = f32::INFINITY;
        return;
    };
    let feet = me.translation - Vec3::Y * FLOAT_HEIGHT_M;
    let took = now - t.since;
    let [lo, hi] = t.feet.unwrap_or([feet.y; 2]);
    t.feet = Some([lo.min(feet.y), hi.max(feet.y)]);
    t.longest = t.longest.max(real.delta_secs() * 1000.0);
    // La E se suelta enseguida; la W dura lo que se anda.
    if t.held == Some(KeyCode::KeyE) && took > 0.12 {
        t.held = None;
        key(KeyCode::KeyE, ButtonState::Released);
    }
    // 0: al muelle · 1: ya cargado, E · 2: ha llegado; a andar · 3: vuelve a su sitio, E · 4: de vuelta.
    if took < [0.0, 12.0, 6.0, 1.5, 6.0][t.step] {
        return;
    }
    let dry = |p: Vec3| p.y > -0.1;
    let [lo, hi] = t.feet.take().unwrap_or_default();
    let (name, longest) = (boat.name.clone(), t.longest);
    match t.step {
        0 => me.translation = Vec3::from(boat.outside.at) + Vec3::Y * (FLOAT_HEIGHT_M + 0.02),
        1 | 3 => {
            if t.step == 1 {
                photo(&mut commands, &format!("{name}-salida"));
                let off = feet.distance(boat.outside.at.into());
                t.note(off < 1.0, &format!("{name}: de pie en el muelle de salida, a {off:.2} m de su sitio"));
            } else {
                key(KeyCode::KeyW, ButtonState::Released);
                let walked = feet.distance(t.from);
                t.note(walked > 1.0 && dry(feet), &format!("{name}: anda {walked:.1} m por la isla y sigue en seco (pies a {:.2} m)", feet.y));
                me.translation = Vec3::from(boat.inside.at) + Vec3::Y * (FLOAT_HEIGHT_M + 0.02);
            }
            key(KeyCode::KeyE, ButtonState::Pressed);
            t.held = Some(KeyCode::KeyE);
        }
        2 | 4 => {
            let (to, end) = if t.step == 2 { (boat.inside.at, "llegada") } else { (boat.outside.at, "vuelta") };
            let off = Vec2::new(feet.x - to[0], feet.z - to[2]).length();
            // Al salir, los pies aún están en el otro muelle: se mira dónde acaba y lo más bajo que estuvo.
            t.note(off < 1.0 && (feet.y - to[1]).abs() < 0.3 && lo > -0.3, &format!("{name}, {end}: a {off:.2} m de su sitio, pies a {:.2} m (entre {lo:.2} y {hi:.2}); fotograma más largo, {longest:.0} ms", feet.y));
            photo(&mut commands, &format!("{name}-{end}"));
            if t.step == 2 {
                t.from = feet;
                key(KeyCode::KeyW, ButtonState::Pressed);
            } else {
                t.boat += 1;
            }
        }
        _ => {}
    }
    (t.step, t.since, t.longest) = ((t.step + 1) % 5, now, 0.0);
}

fn photo(commands: &mut Commands, name: &str) {
    use bevy::render::view::screenshot::{save_to_disk, Screenshot};
    commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("logs/barco-{name}.png")));
}
