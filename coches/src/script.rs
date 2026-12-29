//! Guiones: conducir el programa sin manos, para comprobarlo y hacer fotos. No abre ventana.
//!
//! `CE_GUION="coche seat_ibiza; foto /tmp/a.png; manda 3 1 0; foto /tmp/b.png; ensayo recta; salir"`
//!
//! Órdenes: `coche <carpeta>`, `espera <s>`, `foto <archivo>`, `manda <s> <gas> <giro> [mano] [nitro]`,
//! `ir <sitio>`, `camara <modo>`, `mira <giro> <altura> <zoom>` (grados), `desde <x> <y> <z>`,
//! `oye` (escribe lo que suena; con `CE_SONIDO=1` además se oye), `ver <cosa>`, `detalle <n|auto>`, `pestana <cual>`, `paneles`, `pon <ajuste> <valor>`, `estilo clasica`,
//! `ficha <nombre|conduce_como|punta_kmh|color> <valor>`, `ensayo <recta|curva>`, `resultados <archivo>`, `guarda`, `rehaz`, `miniaturas [carpeta…]`.
//! Como con las manos: `tecla <KeyW+ShiftLeft> <s>`, `escribe <texto>`, `clic <x> <y>`, `arrastra <x> <y> <x> <y>`, `cierra`.

use crate::blender::Workshop;
use crate::camera::{Mode, Rig};
use crate::cars::Drives;
use crate::car::{Current, Order, TestCar};
use crate::controls::Autopilot;
use crate::effects::Heard;
use crate::meter::{Kind, Trial};
use crate::models::Garage;
use crate::panel::{Screen, Tab};
use crate::track::spot;
use crate::tuning::{field, put};
use crate::vehicle::{handling::HandlingStyle, Vehicle, VehicleIntent, VehicleSpec};
use crate::view::View;
use bevy::ecs::system::SystemParam;
use bevy::input::keyboard::{Key, KeyboardInput, NativeKey};
use bevy::input::mouse::MouseButtonInput;
use bevy::input::ButtonState;
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot, ScreenshotCaptured};
use bevy::render::render_resource::PipelineCache;
use bevy::window::{CursorMoved, PrimaryWindow, WindowCloseRequested, WindowEvent};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

const VARIABLE: &str = "CE_GUION";

/// Sombreadores que la gráfica todavía está preparando: hasta que acaba, no dibuja lo que los usa.
static BUSY: AtomicUsize = AtomicUsize::new(usize::MAX);

pub fn active() -> bool {
    std::env::var_os(VARIABLE).is_some()
}

pub struct ScriptPlugin;

impl Plugin for ScriptPlugin {
    fn build(&self, app: &mut App) {
        if let Ok(text) = std::env::var(VARIABLE) {
            if let Some(render) = app.get_sub_app_mut(bevy::render::RenderApp) {
                render.add_systems(bevy::render::Render, |cache: Res<PipelineCache>| BUSY.store(cache.waiting_pipelines().count(), Ordering::Relaxed));
            }
            let steps = text.split(';').map(|s| s.split_whitespace().map(String::from).collect::<Vec<_>>()).filter(|s| !s.is_empty()).collect();
            app.insert_resource(Script { steps, ..default() }).add_systems(PreUpdate, run.before(crate::controls::Hands));
        }
    }
}

#[derive(Resource, Default)]
struct Script {
    steps: VecDeque<Vec<String>>,
    /// Lo que falta para seguir (s) y fotogramas.
    wait: f32,
    frames: u32,
    /// Fotogramas seguidos con la gráfica al día.
    calm: u32,
    /// Un ensayo, una conversión o un coche que se espera.
    until: Option<Until>,
    bad: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Until {
    Loaded,
    Trial,
    Convert,
}

#[derive(SystemParam)]
struct Hands<'w, 's> {
    garage: ResMut<'w, Garage>,
    current: Res<'w, Current>,
    rig: ResMut<'w, Rig>,
    view: ResMut<'w, View>,
    screen: ResMut<'w, Screen>,
    trial: ResMut<'w, Trial>,
    shop: ResMut<'w, Workshop>,
    auto: ResMut<'w, Autopilot>,
    style: ResMut<'w, HandlingStyle>,
    heard: Res<'w, Heard>,
    smoke: Query<'w, 's, (), With<car_effects::smoke::Puff>>,
    orders: MessageWriter<'w, Order>,
    exit: MessageWriter<'w, AppExit>,
    touch: Touch<'w, 's>,
    cars: Query<'w, 's, (&'static Transform, &'static Vehicle, &'static VehicleSpec), With<TestCar>>,
}

/// El teclado y el ratón, por el mismo camino que los de verdad.
#[derive(SystemParam)]
struct Touch<'w, 's> {
    window: Query<'w, 's, Entity, With<PrimaryWindow>>,
    keys: MessageWriter<'w, KeyboardInput>,
    buttons: MessageWriter<'w, MouseButtonInput>,
    cursor: MessageWriter<'w, CursorMoved>,
    close: MessageWriter<'w, WindowCloseRequested>,
    /// La ventana lo manda todo dos veces; los paneles leen el ratón de aquí.
    all: MessageWriter<'w, WindowEvent>,
}

impl Touch<'_, '_> {
    fn key(&mut self, name: &str, down: bool) -> Option<()> {
        const KEYS: [(&str, KeyCode); 17] = [
            ("KeyW", KeyCode::KeyW), ("KeyA", KeyCode::KeyA), ("KeyS", KeyCode::KeyS), ("KeyD", KeyCode::KeyD), ("KeyC", KeyCode::KeyC), ("KeyV", KeyCode::KeyV),
            ("KeyG", KeyCode::KeyG), ("KeyP", KeyCode::KeyP), ("KeyR", KeyCode::KeyR), ("KeyM", KeyCode::KeyM), ("Space", KeyCode::Space), ("ShiftLeft", KeyCode::ShiftLeft),
            ("ControlLeft", KeyCode::ControlLeft), ("Home", KeyCode::Home), ("PageDown", KeyCode::PageDown), ("F1", KeyCode::F1), ("Escape", KeyCode::Escape),
        ];
        let window = self.window.single().ok()?;
        for part in name.split('+') {
            let key_code = KEYS.iter().find(|k| k.0 == part)?.1;
            let logical_key = match key_code {
                KeyCode::ControlLeft => Key::Control,
                KeyCode::Escape => Key::Escape,
                _ => Key::Unidentified(NativeKey::Unidentified),
            };
            self.keys.write(KeyboardInput { key_code, logical_key, state: if down { ButtonState::Pressed } else { ButtonState::Released }, text: None, repeat: false, window });
        }
        Some(())
    }

    fn write(&mut self, text: &str) -> Option<()> {
        let window = self.window.single().ok()?;
        for c in text.chars() {
            for state in [ButtonState::Pressed, ButtonState::Released] {
                let s: String = c.into();
                self.keys.write(KeyboardInput { key_code: KeyCode::F35, logical_key: Key::Character(s.as_str().into()), state, text: Some(s.as_str().into()), repeat: false, window });
            }
        }
        Some(())
    }

    fn point(&mut self, x: f32, y: f32) -> Option<()> {
        let window = self.window.single().ok()?;
        let moved = CursorMoved { window, position: Vec2::new(x, y), delta: None };
        self.cursor.write(moved.clone());
        self.all.write(moved.into());
        Some(())
    }

    fn button(&mut self, down: bool) -> Option<()> {
        let window = self.window.single().ok()?;
        let click = MouseButtonInput { button: MouseButton::Left, state: if down { ButtonState::Pressed } else { ButtonState::Released }, window };
        self.buttons.write(click);
        self.all.write(click.into());
        Some(())
    }
}

fn run(time: Res<Time<Real>>, mut commands: Commands, mut s: ResMut<Script>, mut h: Hands) {
    let dt = time.delta_secs().min(0.1);
    s.wait -= dt;
    s.frames = s.frames.saturating_sub(1);
    let waiting = match s.until {
        Some(Until::Loaded) => !h.current.ready && !h.current.failed,
        Some(Until::Trial) => h.trial.running(),
        Some(Until::Convert) => h.shop.busy().is_some(),
        None => false,
    };
    s.calm = if BUSY.load(Ordering::Relaxed) == 0 { s.calm + 1 } else { 0 };
    let photo = s.steps.front().is_some_and(|p| matches!(p[0].as_str(), "foto" | "miniatura"));
    if waiting || s.wait > 0.0 || s.frames > 0 || (photo && s.calm < 4) {
        return;
    }
    s.until = None;
    if !h.trial.running() {
        h.auto.0 = None;
    }
    let Some(step) = s.steps.pop_front() else {
        println!("guion: fin");
        h.exit.write(if s.bad { AppExit::error() } else { AppExit::Success });
        return;
    };
    let arg = |i: usize| step.get(i).map(String::as_str).unwrap_or("");
    let num = |i: usize| arg(i).parse::<f32>().unwrap_or(0.0);
    let ok = match arg(0) {
        "coche" => h.garage.find(arg(1)).map(|i| {
            h.orders.write(Order::Pick(i));
            (s.frames, s.until) = (4, Some(Until::Loaded));
        }),
        "espera" => Some(s.wait = num(1)),
        "manda" => {
            let on = |k: &str| step.iter().skip(4).any(|a| a == k);
            h.auto.0 = Some(VehicleIntent { throttle: num(2), steer: num(3), handbrake: on("mano"), nitro: on("nitro"), slow: on("lenta"), brake: on("freno") });
            Some(s.wait = num(1))
        }
        "foto" => {
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(PathBuf::from(arg(1))));
            Some(s.frames = 4)
        }
        "ir" => spot(arg(1)).map(|p| {
            h.orders.write(Order::Go(p.at, p.heading));
            s.wait = 0.8;
        }),
        "camara" => Mode::ALL.iter().find(|m| m.1 == arg(1)).map(|m| {
            h.rig.switch(m.0);
            s.frames = 3;
        }),
        "mira" => {
            h.rig.aim(num(1).to_radians(), num(2).to_radians(), num(3).max(0.05));
            Some(s.frames = 3)
        }
        "desde" => {
            h.rig.stand(Vec3::new(num(1), num(2), num(3)));
            Some(s.frames = 3)
        }
        "ver" => h.view.switches().into_iter().find(|v| v.0 == arg(1)).map(|v| *v.3 = !*v.3),
        "detalle" => Some(h.view.detail = arg(1).parse().ok()),
        "pestana" => Tab::ALL.iter().find(|t| t.1 == arg(1)).map(|t| h.screen.tab = t.0),
        "paneles" => Some(h.screen.hidden = !h.screen.hidden),
        "estilo" => Some(*h.style = if arg(1) == "clasica" { HandlingStyle::Classic } else { HandlingStyle::City }),
        "pon" => field(arg(1)).map(|f| {
            let i = h.current.index;
            let car = &mut h.garage.cars[i];
            let stock = car.stock();
            put(&mut car.tuning, f, &stock, num(2));
        }),
        "ficha" => {
            let i = h.current.index;
            let (file, value) = (&mut h.garage.cars[i].file, step[2..].join(" "));
            match arg(1) {
                "nombre" => Some(file.name = value),
                "conduce_como" => Drives::ALL.iter().find(|d| d.key() == value).map(|d| file.drives = *d),
                "punta_kmh" => value.parse().ok().map(|v| file.top_kmh = Some(v)),
                "color" => Some(file.paints.insert(0, value)),
                _ => None,
            }
        }
        "guarda" => {
            h.orders.write(Order::Save);
            Some(s.frames = 3)
        }
        "rehaz" => {
            let id = h.garage.cars[h.current.index].id.clone();
            s.until = Some(Until::Convert);
            h.shop.convert(&id).ok()
        }
        "ensayo" => Kind::ALL.iter().find(|k| k.1 == arg(1)).map(|k| {
            h.trial.start([k.0]);
            s.until = Some(Until::Trial);
        }),
        "resultados" => {
            let all: std::collections::BTreeMap<_, _> = h.trial.results.iter().map(|(k, v)| (k, &v.0)).collect();
            serde_json::to_string_pretty(&all).ok().and_then(|t| std::fs::write(arg(1), t).ok())
        }
        "estado" => {
            for (t, v, spec) in &h.cars {
                println!("estado: {} en {:.2} a {:.1} km/h, ruedas {:?}, altura prevista {:.3}, derecho {:.3}", h.garage.cars[h.current.index].id, t.translation, v.speed_ms * 3.6, v.grounded, spec.rest_y_m, (t.rotation * Vec3::Y).y);
            }
            Some(())
        }
        "oye" => {
            let [engine, tyres] = h.heard.tones;
            println!("oye: motor {:.3} a {:.2}, ruedas {:.3} a {:.2}, {} golpes, {} bocanadas", engine.volume, engine.speed, tyres.volume, tyres.speed, h.heard.hits, h.smoke.iter().count());
            Some(())
        }
        // Los que figuran con cambios sin guardar. Con `repasa` delante, tras abrir cada coche con el panel puesto.
        "cambios" => {
            let ids: Vec<&str> = h.garage.cars.iter().filter(|c| c.changed()).map(|c| c.id.as_str()).collect();
            println!("cambios sin guardar: {} {ids:?}", ids.len());
            Some(())
        }
        "repasa" => {
            for c in h.garage.cars.iter().rev() {
                s.steps.push_front(vec!["espera".into(), "0.05".into()]);
                s.steps.push_front(vec!["coche".into(), c.id.clone()]);
            }
            Some(())
        }
        // Una foto pequeña de cada coche para la lista; de paso se comprueba que todos cargan.
        "miniaturas" => {
            let ids: Vec<String> = if step.len() > 1 { step[1..].to_vec() } else { h.garage.cars.iter().map(|c| c.id.clone()).collect() };
            h.screen.hidden = true;
            (h.view.signs, h.view.trail) = (false, false);
            for id in ids.iter().rev() {
                s.steps.push_front(vec!["miniatura".into(), id.clone()]);
                // Lo que es más alto que largo, de más lejos: la foto es apaisada.
                let far = h.garage.cars.iter().find(|c| c.id == *id).map_or(0.86, |c| {
                    let (lo, hi) = c.frame();
                    let (tall, long) = (hi.y - lo.y, (hi - lo).length().max(0.1));
                    // La foto se queda con tres cuartos de la altura de la pantalla: una torre ha de caber en ellos.
                    (0.62 + 0.55 * tall / long).clamp(0.86, 1.2).max(tall * 1.95 / (long * 1.2 + 0.35).max(tall * 1.45))
                });
                s.steps.push_front(vec!["mira".into(), "-142".into(), "-9".into(), far.to_string()]);
                s.steps.push_front(vec!["coche".into(), id.clone()]);
            }
            Some(())
        }
        "miniatura" => {
            let car = &h.garage.cars[h.current.index];
            let good = h.current.ready && !h.current.failed && car.id == arg(1) && h.cars.iter().all(|(t, v, _)| (t.rotation * Vec3::Y).y > 0.99 && v.speed_ms.abs() < 0.5);
            println!("miniatura: {} {}", car.id, if good { "bien" } else { "MAL" });
            let path = crate::root().join(crate::PHOTOS).join(format!("{}.png", car.id));
            commands.spawn(Screenshot::primary_window()).observe(move |shot: On<ScreenshotCaptured>| {
                let Ok(full) = shot.image.clone().try_into_dynamic() else { return };
                let (w, h) = (full.width(), full.height());
                // Del centro, y cuatro veces más pequeña.
                let (cw, ch) = (w * 3 / 4, h * 3 / 4);
                let small = full.crop_imm((w - cw) / 2, (h - ch) / 2, cw, ch).thumbnail_exact(213, 120).to_rgb8();
                let _ = std::fs::create_dir_all(path.parent().unwrap_or(&path));
                if let Err(e) = small.save(&path) {
                    error!("{}: {e}", path.display());
                }
            });
            s.frames = 3;
            good.then_some(())
        }
        "tecla" => {
            s.steps.push_front(vec!["suelta".into(), arg(1).into()]);
            s.wait = num(2);
            s.frames = 2;
            h.touch.key(arg(1), true)
        }
        "suelta" => {
            s.frames = 2;
            h.touch.key(arg(1), false)
        }
        "escribe" => {
            s.frames = 3;
            h.touch.write(&step[1..].join(" "))
        }
        "clic" | "arrastra" => {
            let (from, to) = (step[1..].to_vec(), step[step.len().saturating_sub(2)..].to_vec());
            for (what, at) in [("raton", None), ("mueve", Some(&to)), ("raton", Some(&vec!["abajo".to_string()])), ("mueve", Some(&from))] {
                s.steps.push_front(std::iter::once(what.to_string()).chain(at.into_iter().flatten().cloned()).collect());
            }
            (step.len() >= 3).then_some(())
        }
        "mueve" => {
            s.frames = 3;
            h.touch.point(num(1), num(2))
        }
        "raton" => {
            s.frames = 3;
            h.touch.button(arg(1) == "abajo")
        }
        "cierra" => {
            s.frames = 4;
            h.touch.window.single().ok().map(|window| {
                h.touch.close.write(WindowCloseRequested { window });
            })
        }
        "salir" => {
            s.steps.clear();
            Some(())
        }
        _ => None,
    };
    if ok.is_none() {
        println!("guion: no se ha podido «{}»", step.join(" "));
        s.bad = true;
    }
}
