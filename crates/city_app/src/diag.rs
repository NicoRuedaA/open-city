//! Panel y escena de depuración de rendimiento (fase 1 de destrucción).
//!
//! Teclas (juego normal):
//! - **F4** muestra/oculta el panel: fps, ms, pasos de física por fotograma,
//!   cuerpos, colisionadores, entidades, partículas, luces con sombra, NPC y policías.
//! - **F6** apaga/enciende policía e IA (peatones, multitud, testigos y tráfico).
//! - **F7** apaga/enciende la física de los escombros (se quedan congelados).
//! - **F8** apaga/enciende las sombras.
//! - **F10** apaga/enciende las partículas (humo, fuego, polvo, ondas y chispas).
//!
//! Escena de prueba repetible: `OC_PRUEBA=1`. Derriba dos edificios del frente
//! sur de la plaza con misiles de verdad, mantiene 5 estrellas, espera 60 s
//! (`OC_PRUEBA_ESPERA=<s>`) y apaga cada sistema unos segundos para ver cuánto
//! cuesta. Deja `logs/prueba-<epoch>.csv` (una fila por segundo) y `.txt`.
//! `OC_PRUEBA=retardo` (1 min): misiles sueltos a distintas alturas; anota en
//! `logs/retardo-<epoch>.txt` cuánto tarda en verse roto el paño impactado.
//! En la escena el jugador no recibe daño ni puede ser detenido: si no, la
//! alerta volvería a 0 y la medición no sería repetible.

pub use gameplay::game::{EscenaPrueba};
use crate::bench::FrameStats;
use crate::hud::PlayerHealth;
use crate::pedestrian::Pedestrian;
use crate::player::{CameraMode, MainCamera, Notice};
use crate::police::{Police, PoliceCar};
use crate::rocketbox::RocketboxPed;
use crate::weapon::{spawn_test_missile, Spark};
use crate::witness::Alert;
use avian3d::dynamics::solver::islands::BodyIslandNode;
use avian3d::prelude::*;
use bevy::camera::primitives::Aabb;
use bevy::ecs::entity::Entities;
use bevy::prelude::*;
use city_render::destruction::{Puff, Shockwave};
use city_stream::{Debris, LoadedParcels, MeshLayer, RubbleMound, StructMesh};
use city_types::{NodeState, ParcelId, StructuralNodeId};

/// Sistemas apagados a mano (o por la escena de prueba). `true` = apagado.
#[derive(Resource, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Apagado {
    pub ia: bool,
    pub fisica_escombros: bool,
    pub sombras: bool,
    pub particulas: bool,
}

/// Condición de ejecución de policía, peatones, multitud, testigos y tráfico.
pub fn ia_encendida(a: Option<Res<Apagado>>) -> bool {
    a.is_none_or(|a| !a.ia)
}

/// El panel de depuración (F4) está abierto.
#[derive(Resource, Default, Debug, Clone, Copy)]
pub struct PanelAbierto(pub bool);

pub fn prueba_activa() -> bool {
    std::env::var("OC_PRUEBA").is_ok_and(|v| v == "1") || prueba_retardo() || prueba_explosion() || prueba_derrumbe() || prueba_monumento() || prueba_paseo() || crate::prueba_personas::activa() || crate::prueba_reglas::activa() || crate::prueba_flotan::activa() || crate::prueba_camara::activa() || crate::prueba_bajas::activa() || crate::prueba_gestos::activa() || crate::prueba_guardado::activa() || crate::prueba_menus::activa() || crate::prueba_muertes::activa() || crate::prueba_impactos::activa() || crate::prueba_mapa::activa() || crate::prueba_protagonista::activa() || crate::prueba_calle::activa() || crate::prueba_aura::activa() || crate::prueba_turista::activa() || crate::prueba_prensa::activa() || crate::prueba_coches::activa() || crate::prueba_cuestas::activa() || crate::prueba_interiores::activa() || crate::prueba_barco::activa() || crate::prueba_municipio::activa() || crate::prueba_casas::activa() || crate::prueba_distritos::activa() || crate::prueba_feel::activa() || crate::prueba_crosshair::activa() || crate::prueba_scope::activa()
}

/// Prueba corta del retardo entre la luz de la explosión y la rotura.
pub fn prueba_retardo() -> bool {
    std::env::var("OC_PRUEBA").is_ok_and(|v| v == "retardo")
}

/// Prueba corta de la fase 3: una explosión junto a cada clase de objeto.
pub fn prueba_explosion() -> bool {
    std::env::var("OC_PRUEBA").is_ok_and(|v| v == "explosion")
}

/// Prueba corta de la fase 4: quita media planta baja y hace fotos seguidas.
pub fn prueba_derrumbe() -> bool {
    std::env::var("OC_PRUEBA").is_ok_and(|v| v == "derrumbe" || v == "impacto")
}

/// Prueba corta del monumento: misiles a la base hasta que cae.
pub fn prueba_monumento() -> bool {
    std::env::var("OC_PRUEBA").is_ok_and(|v| v == "monumento")
}

/// Prueba corta de paso: el jugador recorre andando la zona nueva.
pub fn prueba_paseo() -> bool {
    std::env::var("OC_PRUEBA").is_ok_and(|v| v == "paseo")
}

/// Arranque del jugador en la escena: al norte de los edificios, sin taparlos.
pub const INICIO_PRUEBA: Vec3 = Vec3::new(380.0, 0.15, 200.0);

/// Lo medido en el último fotograma.
#[derive(Resource, Default, Debug, Clone, Copy)]
struct Medida {
    pasos: u32,
    fisica_ms: f64,
    // Acumuladores del fotograma en curso.
    pasos_acc: u32,
    fisica_acc: f64,
    inicio: Option<std::time::Instant>,
}

#[derive(Default, Debug, Clone, Copy)]
struct Censo {
    activos: usize,
    dormidos: usize,
    colliders: usize,
    entidades: u32,
    escombros: usize,
    monticulos: usize,
    particulas: usize,
    luces_sombra: usize,
    npc: usize,
    policias: usize,
    patrullas: usize,
}

#[derive(bevy::ecs::system::SystemParam)]
struct Contadores<'w, 's> {
    entidades: &'w Entities,
    cuerpos: Query<'w, 's, (&'static RigidBody, Has<Sleeping>), Without<RigidBodyDisabled>>,
    colliders: Query<'w, 's, (), (With<Collider>, Without<ColliderDisabled>)>,
    escombros: Query<'w, 's, (), With<Debris>>,
    monticulos: Query<'w, 's, (), With<RubbleMound>>,
    particulas: Query<'w, 's, (), Or<(With<Puff>, With<Spark>, With<Shockwave>)>>,
    sol: Query<'w, 's, &'static DirectionalLight>,
    puntuales: Query<'w, 's, &'static PointLight>,
    focos: Query<'w, 's, &'static SpotLight>,
    npc: Query<'w, 's, (), (Or<(With<Pedestrian>, With<RocketboxPed>)>, Without<Police>)>,
    policias: Query<'w, 's, (), With<Police>>,
    patrullas: Query<'w, 's, (), With<PoliceCar>>,
    reposo: Query<
        'w, 's,
        (&'static LinearVelocity, &'static AngularVelocity, &'static SleepTimer, &'static BodyIslandNode, &'static Transform, Has<Sleeping>),
        (With<Debris>, Without<MainCamera>),
    >,
}

impl Contadores<'_, '_> {
    /// Por qué no se duermen los escombros: velocidades de los despiertos y
    /// tamaño de los grupos en contacto (Avian duerme grupos enteros).
    fn reposo(&self) -> String {
        let (mut lin, mut ang, mut listos, mut bajo_suelo, mut n) = ([0; 5], [0; 5], 0, 0, 0);
        let mut islas = std::collections::HashMap::<_, (u32, u32)>::new();
        let clase = |v: f32| [0.05, 0.15, 0.4, 1.0].iter().position(|l| v < *l).unwrap_or(4);
        for (l, a, t, isla, tf, duerme) in &self.reposo {
            if duerme {
                continue;
            }
            n += 1;
            lin[clase(l.length())] += 1;
            ang[clase(a.length())] += 1;
            listos += (t.0 >= 1.0) as u32;
            bajo_suelo += (tf.translation.y < crate::city::ground(tf.translation)) as u32;
            let i = islas.entry(isla.island_id().0).or_default();
            i.0 += 1;
            i.1 += (t.0 < 1.0) as u32;
        }
        let mut v: Vec<_> = islas.into_values().collect();
        v.sort_unstable_by(|a, b| b.cmp(a));
        format!(
            "escombros despiertos {n}: velocidad <0.05|<0.15|<0.4|<1|mas = {lin:?}, giro = {ang:?}, quietos >1 s: {listos}, bajo el suelo: {bajo_suelo}\n\
             grupos: {}, mayores (trozos, inquietos): {:?}\n",
            v.len(), &v[..v.len().min(8)]
        )
    }

    fn censo(&self) -> Censo {
        let (mut activos, mut dormidos) = (0, 0);
        for (rb, duerme) in &self.cuerpos {
            if *rb == RigidBody::Dynamic {
                if duerme { dormidos += 1 } else { activos += 1 }
            }
        }
        Censo {
            activos,
            dormidos,
            colliders: self.colliders.iter().count(),
            entidades: self.entidades.count_spawned(),
            escombros: self.escombros.iter().count(),
            monticulos: self.monticulos.iter().count(),
            particulas: self.particulas.iter().count(),
            luces_sombra: self.sol.iter().filter(|l| l.shadow_maps_enabled).count()
                + self.puntuales.iter().filter(|l| l.shadow_maps_enabled).count()
                + self.focos.iter().filter(|l| l.shadow_maps_enabled).count(),
            npc: self.npc.iter().count(),
            policias: self.policias.iter().count(),
            patrullas: self.patrullas.iter().count(),
        }
    }
}

pub struct DiagPlugin;

impl Plugin for DiagPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Apagado>().init_resource::<PanelAbierto>()
            .init_resource::<Medida>()
            .add_message::<Notice>()
            .add_systems(Startup, crear_panel)
            .add_systems(FixedLast, contar_paso)
            // Duración de cada paso de Avian, de su primera fase a la última.
            .add_systems(
                PhysicsSchedule,
                (
                    inicio_fisica.in_set(PhysicsStepSystems::First),
                    fin_fisica.in_set(PhysicsStepSystems::Last),
                ),
            )
            .add_systems(Update, (teclas, aplicar_escombros, aplicar_sombras).chain())
            .add_systems(
                PostUpdate,
                quitar_particulas.before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
            )
            .add_systems(Last, (cerrar_fotograma, pintar_panel).chain());
        if prueba_activa() {
            app.init_resource::<gameplay::game::Scripted>();
        }
        if std::env::var_os("OC_GENTE").is_some() {
            app.add_systems(Update, gente_cerca);
        }
        if std::env::var_os("OC_MISILES").is_some() {
            app.add_systems(Update, misiles_programados.before(crate::weapon::ExplosionSet));
        }
        if std::env::var_os("OC_FPS").is_some() {
            app.add_systems(Last, fps_por_segundo);
        }
        if crate::prueba_personas::activa() {
            app.insert_resource(EscenaPrueba)
                .init_resource::<crate::prueba_personas::Personas>()
                .add_systems(Update, crate::prueba_personas::probar.before(teclas).before(crate::weapon::ExplosionSet));
        } else if crate::prueba_camara::activa() {
            use crate::{player, prueba_camara as pc};
            app.insert_resource(EscenaPrueba)
                .init_resource::<pc::Camara>()
                .add_systems(Update, (pc::girar.before(player::third_person_camera), pc::medir.after(player::third_person_camera)));
        } else if crate::prueba_bajas::activa() {
            app.insert_resource(EscenaPrueba)
                .init_resource::<crate::prueba_bajas::Bajas>()
                .add_systems(Update, crate::prueba_bajas::probar.before(teclas).before(crate::weapon::ExplosionSet));
        } else if crate::prueba_gestos::activa() {
            app.insert_resource(EscenaPrueba)
                .init_resource::<crate::prueba_gestos::Gestos>()
                .add_systems(Update, crate::prueba_gestos::probar.before(teclas).before(crate::weapon::ExplosionSet));
        } else if crate::prueba_guardado::activa() {
            app.insert_resource(EscenaPrueba)
                .init_resource::<crate::prueba_guardado::Guardado>()
                .add_systems(Update, crate::prueba_guardado::probar.before(teclas).before(crate::weapon::ExplosionSet));
        } else if crate::prueba_menus::activa() {
            // En `First`: lo que se pulsa llega al juego como lo que manda la ventana.
            app.init_resource::<crate::prueba_menus::Menus>().add_systems(First, crate::prueba_menus::probar);
        } else if crate::prueba_distritos::activa() {
            app.insert_resource(EscenaPrueba)
                .init_resource::<crate::prueba_distritos::Distritos>()
                .add_systems(Update, crate::prueba_distritos::probar.before(teclas));
        } else if crate::prueba_mapa::activa() {
            app.insert_resource(EscenaPrueba)
                .init_resource::<crate::prueba_mapa::Mapa>()
                .add_systems(Update, crate::prueba_mapa::probar.before(teclas));
        } else if crate::prueba_aura::activa() {
            // En `First`: lo que se pulsa llega al juego como lo que manda la ventana.
            app.insert_resource(EscenaPrueba)
                .init_resource::<crate::prueba_aura::Prueba>()
                .add_systems(First, crate::prueba_aura::probar);
        } else if crate::prueba_prensa::activa() {
            app.init_resource::<crate::prueba_prensa::Prueba>().add_systems(First, crate::prueba_prensa::probar);
        } else if crate::prueba_turista::activa() {
            // En `First`: lo que se pulsa llega al juego como lo que manda la ventana.
            app.init_resource::<crate::prueba_turista::Prueba>().add_systems(First, crate::prueba_turista::probar);
        } else if crate::prueba_feel::activa() {
            app.init_resource::<crate::prueba_feel::Prueba>().add_systems(First, crate::prueba_feel::probar);
        } else if crate::prueba_crosshair::activa() {
            app.init_resource::<crate::prueba_crosshair::Prueba>().add_systems(First, crate::prueba_crosshair::probar);
        } else if crate::prueba_scope::activa() {
            app.init_resource::<crate::prueba_scope::Prueba>().add_systems(First, crate::prueba_scope::probar);
        } else if crate::prueba_calle::activa() {
            app.insert_resource(EscenaPrueba)
                .init_resource::<crate::prueba_calle::Calle>()
                .add_systems(Update, crate::prueba_calle::probar.before(teclas).before(crate::boarding::enter_exit_vehicle).before(crate::weapon::ExplosionSet));
        } else if crate::prueba_impactos::activa() {
            app.insert_resource(EscenaPrueba)
                .init_resource::<crate::prueba_impactos::Impactos>()
                .add_systems(Update, crate::prueba_impactos::probar.before(teclas).before(crate::weapon::ExplosionSet));
        } else if crate::prueba_muertes::activa() {
            app.insert_resource(EscenaPrueba)
                .init_resource::<crate::prueba_muertes::Muertes>()
                .add_systems(Update, crate::prueba_muertes::probar.before(teclas).before(crate::weapon::ExplosionSet));
        } else if crate::prueba_coches::activa() {
            use crate::{boarding::enter_exit_vehicle, player, prueba_coches as pc};
            app.insert_resource(EscenaPrueba)
                .init_resource::<pc::Revista>()
                .add_systems(Update, (pc::probar.before(teclas).before(enter_exit_vehicle).before(player::player_input), pc::retratar.after(player::third_person_camera)));
        } else if crate::prueba_interiores::activa() {
            app.insert_resource(EscenaPrueba)
                .init_resource::<crate::prueba_interiores::Interiores>()
                .add_systems(Update, crate::prueba_interiores::probar.before(crate::player::player_input));
        } else if crate::prueba_casas::activa() {
            app.insert_resource(EscenaPrueba)
                .init_resource::<crate::prueba_casas::Casas>()
                .add_systems(Update, crate::prueba_casas::probar.before(crate::player::player_input).before(crate::weapon::ExplosionSet));
        } else if crate::prueba_barco::activa() {
            // En `First`: lo que se pulsa llega al juego como lo que manda la ventana.
            app.insert_resource(EscenaPrueba).init_resource::<crate::prueba_barco::Trip>().add_systems(First, crate::prueba_barco::probar);
        } else if crate::prueba_municipio::activa() {
            app.insert_resource(EscenaPrueba)
                .init_resource::<crate::prueba_municipio::Municipio>()
                .add_systems(Update, crate::prueba_municipio::probar.before(crate::player::player_input));
            #[cfg(feature = "perfil")]
            app.add_systems(Last, crate::prueba_municipio::apuntar);
        } else if crate::prueba_cuestas::activa() {
            app.insert_resource(EscenaPrueba)
                .init_resource::<crate::prueba_cuestas::Cuestas>()
                .add_systems(Update, crate::prueba_cuestas::probar.before(teclas).before(crate::boarding::enter_exit_vehicle).before(crate::player::player_input));
        } else if crate::prueba_protagonista::activa() {
            use crate::{player, prueba_protagonista as pp};
            app.insert_resource(EscenaPrueba)
                .init_resource::<pp::Protagonista>()
                .add_systems(Update, (pp::posar.after(player::player_input).before(player::third_person_camera), pp::retratar.after(player::third_person_camera), pp::anotar.after(pp::posar)));
        } else if crate::prueba_flotan::activa() {
            app.insert_resource(EscenaPrueba)
                .init_resource::<crate::prueba_flotan::Flotan>()
                .add_systems(Update, crate::prueba_flotan::probar.before(teclas).before(crate::weapon::ExplosionSet));
        } else if crate::prueba_reglas::activa() {
            use crate::{boarding::enter_exit_vehicle, player::player_input, prueba_reglas as pr};
            app.insert_resource(EscenaPrueba)
                .init_resource::<pr::Reglas>()
                .add_systems(Update, (pr::probar.before(teclas).before(enter_exit_vehicle).before(crate::weapon::ExplosionSet), pr::andar.after(player_input)));
        } else if prueba_retardo() {
            app.insert_resource(EscenaPrueba)
                .init_resource::<Retardo>()
                .add_systems(Update, lanzar_retardo.before(teclas))
                .add_systems(Last, medir_retardo);
        } else if prueba_explosion() {
            app.insert_resource(EscenaPrueba).init_resource::<Reaccion>().add_systems(Last, contar_explosiones).add_systems(Update, probar_reaccion.before(teclas).before(crate::weapon::ExplosionSet));
        } else if prueba_paseo() {
            app.insert_resource(EscenaPrueba).add_systems(Update, probar_paseo.after(crate::player::player_input).before(teclas));
        } else if prueba_monumento() {
            app.insert_resource(EscenaPrueba).add_systems(Update, probar_monumento.before(teclas));
        } else if prueba_derrumbe() {
            app.insert_resource(EscenaPrueba).add_systems(Update, probar_derrumbe.before(teclas));
        } else if prueba_activa() {
            app.add_systems(Update, censo_sombras).init_resource::<Reparto>().add_systems(FixedLast, repartir);
            app.insert_resource(EscenaPrueba).add_systems(Update, escena.before(teclas));
        }
    }
}

fn contar_paso(mut m: ResMut<Medida>) {
    m.pasos_acc += 1;
}

fn inicio_fisica(mut m: ResMut<Medida>) {
    m.inicio = Some(std::time::Instant::now());
}

/// Reparto del paso de física según Avian (ms acumulados).
#[derive(Resource, Default)]
struct Reparto {
    pasos: u32,
    ms: [f64; 9],
    contactos: u64,
}

fn repartir(
    mut r: ResMut<Reparto>,
    c: Res<avian3d::collision::CollisionDiagnostics>,
    s: Res<avian3d::dynamics::solver::SolverDiagnostics>,
    t: Res<avian3d::collider_tree::ColliderTreeDiagnostics>,
) {
    let ms = |d: std::time::Duration| d.as_secs_f64() * 1000.0;
    r.pasos += 1;
    r.contactos += s.contact_constraint_count as u64;
    let v = [
        ms(c.broad_phase),
        ms(c.narrow_phase),
        ms(t.optimize) + ms(t.update),
        ms(s.prepare_constraints) + ms(s.store_impulses),
        ms(s.integrate_velocities) + ms(s.integrate_positions) + ms(s.update_velocity_increments),
        ms(s.warm_start),
        ms(s.solve_constraints) + ms(s.relax_velocities),
        ms(s.finalize) + ms(s.apply_restitution),
        ms(s.swept_ccd),
    ];
    for (a, b) in r.ms.iter_mut().zip(v) {
        *a += b;
    }
}

impl Reparto {
    fn informe(&mut self) -> String {
        let n = self.pasos.max(1) as f64;
        let nombres = ["amplia", "estrecha", "arbol", "preparar", "integrar", "arranque", "resolver", "cierre", "ccd"];
        let v: Vec<String> = nombres.iter().zip(self.ms).map(|(k, x)| format!("{k} {:.2}", x / n)).collect();
        let t = format!("por paso (ms): {} | contactos {:.0}\n", v.join(", "), self.contactos as f64 / n);
        *self = Self::default();
        t
    }
}

fn fin_fisica(mut m: ResMut<Medida>) {
    if let Some(t) = m.inicio.take() {
        m.fisica_acc += t.elapsed().as_secs_f64() * 1000.0;
    }
}

/// `OC_MISILES="t;x,y,z;tx,ty,tz|…"` (o `t;a:Nombre;dx,dy,dz` para disparar a
/// un vehículo desde ese desplazamiento): misiles de verdad en instantes fijos,
/// para capturas (`OC_SCREENSHOT`). El jugador es invulnerable.
#[allow(clippy::type_complexity)]
fn misiles_programados(
    time: Res<Time>,
    mut commands: Commands,
    mut lista: Local<Option<Vec<(f32, Option<String>, Vec3, Vec3)>>>,
    objetos: Query<(&Name, &GlobalTransform), With<Collider>>,
    mut vida: ResMut<PlayerHealth>,
) {
    let lista = lista.get_or_insert_with(|| {
        let v = |s: &str| {
            let n: Vec<f32> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            Vec3::new(n[0], n[1], n[2])
        };
        std::env::var("OC_MISILES").unwrap_or_default().split('|').filter_map(|m| {
            let p: Vec<&str> = m.split(';').collect();
            let nombre = p.get(1)?.strip_prefix("a:").map(str::to_string);
            let de = if nombre.is_some() { Vec3::ZERO } else { v(p.get(1)?) };
            Some((p.first()?.trim().parse().ok()?, nombre, de, v(p.get(2)?)))
        }).collect()
    });
    vida.hp = 100.0;
    lista.retain(|(t, nombre, de, a)| {
        let ya = time.elapsed_secs() >= *t;
        if let Some(n) = nombre.as_ref().filter(|_| ya) {
            if let Some((_, o)) = objetos.iter().find(|(x, _)| x.as_str() == n) {
                spawn_test_missile(&mut commands, o.translation() + *a, (-*a).normalize_or(Vec3::Z));
            }
        } else if ya {
            spawn_test_missile(&mut commands, *de, (*a - *de).normalize_or(Vec3::Z));
        }
        !ya
    });
}

/// `OC_GENTE="x,z"`: cuenta cada segundo la gente a pie cerca de un punto.
fn gente_cerca(
    time: Res<Time>,
    mut ultimo: Local<u32>,
    mut punto: Local<Option<Vec2>>,
    gente: Query<&Transform, (With<crate::rocketbox::RocketboxPed>, Without<crate::driving::KnockedDown>)>,
) {
    let p = *punto.get_or_insert_with(|| {
        let n: Vec<f32> = std::env::var("OC_GENTE").unwrap_or_default().split(',').filter_map(|x| x.trim().parse().ok()).collect();
        Vec2::new(n[0], n[1])
    });
    let s = time.elapsed_secs() as u32;
    if s != *ultimo {
        *ultimo = s;
        let n = |r: f32| gente.iter().filter(|t| t.translation.xz().distance(p) < r).count();
        info!("gente {s} : a 15 m {}, a 30 m {}, a 45 m {}", n(15.0), n(30.0), n(45.0));
    }
}

/// `OC_FPS=1`: escribe cada segundo los fotogramas y el más lento.
fn fps_por_segundo(time: Res<Time<Real>>, mut s: Local<(u32, u32, f32)>) {
    let now = time.elapsed_secs() as u32;
    if now != s.0 {
        info!("fps {} : {} (peor {:.1} ms)", s.0, s.1, s.2);
        *s = (now, 0, 0.0);
    }
    s.1 += 1;
    s.2 = s.2.max(time.delta_secs() * 1000.0);
}

fn cerrar_fotograma(mut m: ResMut<Medida>) {
    m.pasos = std::mem::take(&mut m.pasos_acc);
    m.fisica_ms = std::mem::take(&mut m.fisica_acc);
}

fn teclas(keys: Res<ButtonInput<KeyCode>>, mut a: ResMut<Apagado>, mut aviso: MessageWriter<Notice>) {
    let mut n = *a;
    for (tecla, campo, nombre) in [
        (KeyCode::F6, &mut n.ia, "Policía e IA"),
        (KeyCode::F7, &mut n.fisica_escombros, "Física de escombros"),
        (KeyCode::F8, &mut n.sombras, "Sombras"),
        (KeyCode::F10, &mut n.particulas, "Partículas"),
    ] {
        if keys.just_pressed(tecla) {
            *campo = !*campo;
            aviso.write(Notice(format!("{nombre}: {}", if *campo { "NO" } else { "SÍ" })));
        }
    }
    a.set_if_neq(n);
}

/// Congela o descongela los escombros (también los que nacen mientras tanto).
fn aplicar_escombros(
    mut commands: Commands,
    a: Res<Apagado>,
    libres: Query<Entity, (With<Debris>, Without<RigidBodyDisabled>)>,
    congelados: Query<Entity, (With<Debris>, With<RigidBodyDisabled>)>,
) {
    if a.fisica_escombros {
        for e in &libres {
            commands.entity(e).insert((RigidBodyDisabled, ColliderDisabled));
        }
    } else if a.is_changed() {
        for e in &congelados {
            commands.entity(e).remove::<(RigidBodyDisabled, ColliderDisabled)>();
        }
    }
}

fn aplicar_sombras(a: Res<Apagado>, mut sol: Query<&mut DirectionalLight>, mut antes: Local<Option<bool>>) {
    if antes.replace(a.sombras).unwrap_or(false) == a.sombras {
        return;
    }
    for mut l in &mut sol {
        l.shadow_maps_enabled = !a.sombras;
    }
}

fn quitar_particulas(
    mut commands: Commands,
    a: Res<Apagado>,
    q: Query<Entity, Or<(With<Puff>, With<Spark>, With<Shockwave>)>>,
) {
    if a.particulas {
        for e in &q {
            commands.entity(e).despawn();
        }
    }
}

#[derive(Component)]
struct Panel;

fn crear_panel(mut commands: Commands) {
    commands.spawn((
        Panel,
        Text::new(""),
        TextFont { font_size: bevy::text::FontSize::Px(15.0), ..default() },
        TextColor(Color::srgb(0.95, 0.96, 0.94)),
        BackgroundColor(Color::srgba(0.04, 0.06, 0.09, 0.82)),
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(34.0),
            top: Val::Px(270.0),
            padding: UiRect::all(Val::Px(10.0)),
            ..default()
        },
        ZIndex(40),
        Visibility::Hidden,
    ));
}

fn pintar_panel(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time<Real>>,
    m: Res<Medida>,
    a: Res<Apagado>,
    c: Contadores,
    mut panel: Query<(&mut Text, &mut Visibility), With<Panel>>,
    mut visible: ResMut<PanelAbierto>,
    mut acc: Local<(f64, u32, u32, u32, f64)>, // s, fotogramas, pasos, pasos máx., física ms
) {
    let Ok((mut texto, mut vis)) = panel.single_mut() else { return };
    if keys.just_pressed(KeyCode::F4) {
        visible.0 = !visible.0;
        *vis = if visible.0 { Visibility::Inherited } else { Visibility::Hidden };
    }
    acc.0 += time.delta_secs_f64();
    acc.1 += 1;
    acc.2 += m.pasos;
    acc.3 = acc.3.max(m.pasos);
    acc.4 += m.fisica_ms;
    if acc.0 < 0.5 {
        return;
    }
    let (s, f, pasos, pasos_max, fis) = std::mem::take(&mut *acc);
    if !visible.0 {
        return; // oculto no cuesta: el censo solo se hace si se ve
    }
    let k = c.censo();
    let f = f as f64;
    let si = |apagado: bool| if apagado { "NO" } else { "SÍ" };
    **texto = format!(
        "{:.0} fps | {:.1} ms\nPasos fijos: {:.2} por fotograma (max {pasos_max})\nFisica: {:.2} ms por fotograma\n\
         Cuerpos: {} activos, {} dormidos\nColliders: {}\nEntidades: {}\nEscombros: {} | monticulos: {}\n\
         Particulas: {}\nLuces con sombra: {}\nNPC: {} | policias: {} | patrullas: {}\n\
         F6 IA {} | F7 fis. escombros {}\nF8 sombras {} | F10 particulas {}",
        f / s, s * 1000.0 / f, pasos as f64 / f, fis / f,
        k.activos, k.dormidos, k.colliders, k.entidades, k.escombros, k.monticulos,
        k.particulas, k.luces_sombra, k.npc, k.policias, k.patrullas,
        si(a.ia), si(a.fisica_escombros), si(a.sombras), si(a.particulas),
    );
}

// ------------------------------------------------------------ escena de prueba

/// Parcelas que se derriban: módulos (5,14) y (9,14) del distrito 1.
const OBJETIVOS: [&str; 2] = ["d1_0_m05_14", "d1_0_m09_14"];
const CALENTAMIENTO_S: f64 = 10.0;
const REFERENCIA_S: f64 = 5.0;
const ENTRE_MISILES_S: f64 = 0.25;
const MAX_MISILES: u32 = 70;
const TRAMO_S: f64 = 4.0;

/// Fases: 0 carga, 1 referencia intacta, 2 derribo, 3 espera, 4.. apagados.
#[derive(Default)]
struct Guion {
    fase: usize,
    t0: f64,
    muestras: Vec<f64>,
    pasos: (u32, u32),
    fisica_ms: f64,
    misiles: u32,
    ultimo_misil: f64,
    csv: String,
    txt: String,
    ultimo_s: f64,
    seg: Vec<f64>,
    seg_pasos: u32,
    seg_fis: f64,
    alerta_id: u64,
    foto: bool,
}

const APAGADOS: [(&str, Apagado); 6] = [
    ("todo encendido", Apagado { ia: false, fisica_escombros: false, sombras: false, particulas: false }),
    ("sin policía/IA", Apagado { ia: true, fisica_escombros: false, sombras: false, particulas: false }),
    ("sin sombras", Apagado { ia: false, fisica_escombros: false, sombras: true, particulas: false }),
    ("sin partículas", Apagado { ia: false, fisica_escombros: false, sombras: false, particulas: true }),
    ("todo encendido otra vez", Apagado { ia: false, fisica_escombros: false, sombras: false, particulas: false }),
    // La última: al volver a encenderla todos los trozos se despiertan.
    ("sin física de escombros", Apagado { ia: false, fisica_escombros: true, sombras: false, particulas: false }),
];

fn cerrar_fase(g: &mut Guion, nombre: &str, k: Censo) {
    if let Some(s) = FrameStats::from_ms(&g.muestras) {
        let bloque = format!(
            "== {nombre} ==\n{} fotogramas | {:.1} fps | media {:.2} ms | p99 {:.2} | peor {:.2} | >33 ms: {}\n\
             pasos fijos {:.2} por fotograma (max {}) | fisica {:.2} ms por fotograma\n{k:?}\n",
            s.frames, 1000.0 / s.mean_ms, s.mean_ms, s.p99_ms, s.max_ms, s.over_max,
            g.pasos.0 as f64 / s.frames as f64, g.pasos.1, g.fisica_ms / s.frames as f64,
        );
        info!("{bloque}");
        g.txt += &bloque;
        #[cfg(feature = "perfil")]
        {
            g.txt += &crate::perfil::informe(s.frames, 45);
        }
        g.txt += "\n";
    }
    g.muestras.clear();
    g.pasos = (0, 0);
    g.fisica_ms = 0.0;
    #[cfg(feature = "perfil")]
    crate::perfil::reiniciar();
}

#[allow(clippy::too_many_arguments)]
fn escena(
    mut commands: Commands,
    time: Res<Time<Real>>,
    (m, mut reparto): (Res<Medida>, ResMut<Reparto>),
    c: Contadores,
    mut g: Local<Guion>,
    mut a: ResMut<Apagado>,
    mut alert: ResMut<Alert>,
    mut vida: ResMut<PlayerHealth>,
    mut modo: ResMut<CameraMode>,
    mut cam: Query<(&mut MainCamera, &mut Transform)>,
    parcels: Res<LoadedParcels>,
    catalog: Res<city_stream::ParcelCatalog>,
    nodos: Query<(&StructMesh, &Children)>,
    prims: Query<(&Aabb, &GlobalTransform)>,
    mut salir: MessageWriter<AppExit>,
) {
    let g = &mut *g;
    let ahora = time.elapsed_secs_f64();
    let ms = time.delta_secs_f64() * 1000.0;
    *vida = PlayerHealth::default();
    if let Ok((mut mc, mut t)) = cam.single_mut() {
        *modo = CameraMode::Fly;
        // Al final, vista cercana de los restos para la foto.
        *t = if g.fase == 4 + APAGADOS.len() {
            Transform::from_xyz(367.0, 12.0, 227.0).looking_at(Vec3::new(355.0, 0.0, 238.5), Vec3::Y)
        } else {
            Transform::from_xyz(384.0, 14.0, 196.0).looking_at(Vec3::new(384.0, 6.0, 245.0), Vec3::Y)
        };
        let (yaw, pitch, _) = t.rotation.to_euler(EulerRot::YXZ);
        (mc.yaw, mc.pitch) = (yaw, pitch);
    }
    if g.fase > 0 {
        g.muestras.push(ms);
        #[cfg(feature = "perfil")]
        if let Some(t) = crate::perfil::fotograma(ms, 60.0) {
            info!("{t}");
        }
        g.pasos.0 += m.pasos;
        g.pasos.1 = g.pasos.1.max(m.pasos);
        g.fisica_ms += m.fisica_ms;
        g.seg.push(ms);
        g.seg_pasos += m.pasos;
        g.seg_fis += m.fisica_ms;
        if ahora - g.ultimo_s >= 1.0 {
            g.ultimo_s = ahora;
            let k = c.censo();
            let n = g.seg.len() as f64;
            let peor = g.seg.iter().copied().fold(0.0, f64::max);
            if g.csv.is_empty() {
                g.csv = "t_s,fase,fps,peor_ms,pasos_por_fotograma,fisica_ms,activos,dormidos,colliders,entidades,escombros,monticulos,particulas,luces_sombra,npc,policias,patrullas,alerta\n".into();
            }
            g.csv += &format!(
                "{ahora:.1},{},{:.1},{peor:.1},{:.2},{:.2},{},{},{},{},{},{},{},{},{},{},{},{}\n",
                g.fase, n * 1000.0 / g.seg.iter().sum::<f64>(), g.seg_pasos as f64 / n, g.seg_fis / n,
                k.activos, k.dormidos, k.colliders, k.entidades, k.escombros, k.monticulos, k.particulas,
                k.luces_sombra, k.npc, k.policias, k.patrullas, alert.0.level,
            );
            g.seg.clear();
            g.seg_pasos = 0;
            g.seg_fis = 0.0;
        }
    }
    // Cinco estrellas desde el derribo: se renuevan si bajan.
    if g.fase >= 2 {
        while alert.0.level < 5 {
            g.alerta_id += 1;
            if !alert.0.report(3_000_000 + g.alerta_id, INICIO_PRUEBA.to_array()) {
                break;
            }
        }
    }
    let objetivos: Vec<ParcelId> = catalog
        .0
        .iter()
        .filter(|(_, e)| OBJETIVOS.contains(&e.folder.as_str()))
        .map(|(id, _)| *id)
        .collect();
    let mut siguiente = |g: &mut Guion, nombre: &str| {
        g.txt += &c.reposo();
        g.txt += &reparto.informe();
        cerrar_fase(g, nombre, c.censo());
        g.fase += 1;
        g.t0 = ahora;
    };
    match g.fase {
        0 => {
            if ahora >= CALENTAMIENTO_S && objetivos.iter().all(|p| parcels.0.contains_key(p)) {
                info!("escena de prueba: objetivos {objetivos:?}");
                g.ultimo_s = ahora;
                siguiente(g, "carga");
            }
        }
        1 => {
            if ahora - g.t0 >= REFERENCIA_S {
                siguiente(g, "plaza intacta");
            }
        }
        2 => {
            // Un misil cada 0,25 s contra el tramo de planta baja en pie más
            // cercano a la cámara; los objetivos se alternan.
            if ahora - g.ultimo_misil < ENTRE_MISILES_S {
                return;
            }
            g.ultimo_misil = ahora;
            let mut mejor: Option<(f32, Vec3, Vec3)> = None;
            for turno in 0..objetivos.len() {
                let id = objetivos[(g.misiles as usize + turno) % objetivos.len()];
                let Some(p) = parcels.0.get(&id) else { continue };
                for (sm, hijos) in &nodos {
                    if sm.parcel != id || sm.layer != MeshLayer::ExteriorLod0 || sm.node == StructuralNodeId(1) {
                        continue;
                    }
                    if p.graph.node(sm.node).is_none_or(|n| n.state == NodeState::Collapsed || n.is_ground_anchor) {
                        continue;
                    }
                    let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
                    for (aabb, gt) in hijos.iter().filter_map(|h| prims.get(h).ok()) {
                        let (cen, h) = (gt.transform_point(aabb.center.into()), Vec3::from(aabb.half_extents));
                        lo = lo.min(cen - h);
                        hi = hi.max(cen + h);
                    }
                    if !lo.is_finite() || lo.y > 1.0 {
                        continue;
                    }
                    let cen = ((lo + hi) * 0.5).with_y(1.5);
                    let d = cen.distance(Vec3::new(384.0, 1.5, 196.0));
                    if mejor.is_none_or(|b| d < b.0) {
                        mejor = Some((d, cen, Vec3::new(384.0, 1.5, 196.0)));
                    }
                }
                if mejor.is_some() {
                    break;
                }
            }
            match mejor {
                Some((_, blanco, desde)) if g.misiles < MAX_MISILES => {
                    g.misiles += 1;
                    let dir = (blanco - desde).normalize();
                    spawn_test_missile(&mut commands, blanco - dir * 5.0, dir);
                }
                _ => {
                    for id in &objetivos {
                        if let Some(p) = parcels.0.get(id) {
                            let caidos = p.graph.nodes().iter().filter(|n| n.state == NodeState::Collapsed).count();
                            let linea = format!("{id:?}: {caidos} de {} nodos caidos\n", p.graph.nodes().len());
                            info!("{linea}");
                            g.txt += &linea;
                        }
                    }
                    g.txt += &format!("misiles: {}\n", g.misiles);
                    siguiente(g, "derribo");
                }
            }
        }
        3 => {
            let espera = std::env::var("OC_PRUEBA_ESPERA").ok().and_then(|v| v.parse().ok()).unwrap_or(60.0);
            if ahora - g.t0 >= espera {
                siguiente(g, "espera con 5 estrellas");
            }
        }
        f => {
            let i = f - 4;
            if i > APAGADOS.len() {
                return;
            }
            if i == APAGADOS.len() {
                if ahora - g.t0 < 2.0 {
                    return;
                }
                if !g.foto {
                    g.foto = true;
                    use bevy::render::view::screenshot::{save_to_disk, Screenshot};
                    let _ = std::fs::create_dir_all("logs");
                    commands.spawn(Screenshot::primary_window()).observe(save_to_disk("logs/prueba-restos.png"));
                }
                if ahora - g.t0 < 5.0 {
                    return;
                }
                let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
                let _ = std::fs::create_dir_all("logs");
                let base = format!("logs/prueba-{ts}");
                let _ = std::fs::write(format!("{base}.csv"), &g.csv);
                let _ = std::fs::write(format!("{base}.txt"), &g.txt);
                info!("escena de prueba terminada: {base}.csv y {base}.txt");
                salir.write(AppExit::Success);
                g.fase = usize::MAX / 2;
                return;
            }
            a.set_if_neq(APAGADOS[i].1);
            // Primer segundo de cada tramo: transición, no se cuenta.
            if ahora - g.t0 < 1.0 {
                g.muestras.clear();
                g.pasos = (0, 0);
                g.fisica_ms = 0.0;
                #[cfg(feature = "perfil")]
                crate::perfil::reiniciar();
            } else if ahora - g.t0 >= TRAMO_S {
                siguiente(g, APAGADOS[i].0);
            }
        }
    }
}

// --------------------------------------------- prueba de retardo luz → rotura

/// Impacto pendiente: dónde, y fotograma y tiempo de juego de la luz.
#[derive(Clone, Copy)]
struct Impacto {
    pos: Vec3,
    fotograma: u32,
    t: f32,
    /// Paños que rompió directamente esta explosión.
    rotos: usize,
}

#[derive(Resource, Default)]
struct Retardo {
    fotograma: u32,
    disparos: u32,
    ultimo: f32,
    impacto: Option<Impacto>,
    /// Trozos que ya existían en el fotograma anterior: no cuentan.
    viejos: std::collections::HashSet<Entity>,
    antes_del_impacto: std::collections::HashSet<Entity>,
    /// (altura, paños rotos, (fotogramas, ms de juego), peor fotograma en ms).
    medidas: Vec<(f32, usize, Option<(u32, f32)>, f64)>,
    peor_ms: f64,
}

const DISPAROS: u32 = 16;
/// Desde dónde llegan los misiles.
const PLAZA: Vec3 = Vec3::new(384.0, 0.0, 196.0);
/// Alturas a las que se apunta, por turno.
const ALTURAS: [f32; 5] = [1.5, 5.0, 8.0, 11.0, 14.0];

#[allow(clippy::too_many_arguments)]
fn lanzar_retardo(
    mut commands: Commands,
    time: Res<Time>,
    real: Res<Time<Real>>,
    mut r: ResMut<Retardo>,
    mut vida: ResMut<PlayerHealth>,
    mut modo: ResMut<CameraMode>,
    mut cam: Query<(&mut MainCamera, &mut Transform)>,
    parcels: Res<LoadedParcels>,
    catalog: Res<city_stream::ParcelCatalog>,
    nodos: Query<(&StructMesh, &Children)>,
    prims: Query<(&Aabb, &GlobalTransform)>,
    mut salir: MessageWriter<AppExit>,
) {
    *vida = PlayerHealth::default();
    if let Ok((mut mc, mut t)) = cam.single_mut() {
        *modo = CameraMode::Fly;
        *t = Transform::from_xyz(384.0, 14.0, 196.0).looking_at(Vec3::new(384.0, 6.0, 245.0), Vec3::Y);
        let (yaw, pitch, _) = t.rotation.to_euler(EulerRot::YXZ);
        (mc.yaw, mc.pitch) = (yaw, pitch);
    }
    let ahora = time.elapsed_secs();
    let ids: Vec<ParcelId> = catalog.0.iter().filter(|(_, e)| OBJETIVOS.contains(&e.folder.as_str())).map(|(id, _)| *id).collect();
    if real.elapsed_secs_f64() < CALENTAMIENTO_S || !ids.iter().all(|p| parcels.0.contains_key(p)) {
        r.ultimo = ahora;
        return;
    }
    // 1,5 s de juego entre misiles: cabe el retardo más largo.
    if ahora - r.ultimo < 1.5 {
        return;
    }
    r.ultimo = ahora;
    if let Some(i) = r.impacto.take() {
        let peor = r.peor_ms;
        r.medidas.push((i.pos.y, i.rotos, None, peor));
    }
    if r.disparos >= DISPAROS {
        let mut txt = String::from("altura_m panos_rotos fotogramas ms_de_juego peor_fotograma_ms\n");
        for (y, rotos, m, peor) in &r.medidas {
            txt += &match m {
                Some((f, ms)) => format!("{y:.1} {rotos} {f} {ms:.0} {peor:.0}\n"),
                None => format!("{y:.1} {rotos} sin trozos cerca en 1,5 s ({peor:.0})\n"),
            };
        }
        let _ = std::fs::create_dir_all("logs");
        let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let _ = std::fs::write(format!("logs/retardo-{ts}.txt"), &txt);
        info!("{txt}");
        salir.write(AppExit::Success);
        return;
    }
    // Paño en pie más cercano a la plaza, a la altura que toca.
    let altura = ALTURAS[r.disparos as usize % ALTURAS.len()];
    let id = ids[r.disparos as usize % ids.len()];
    let Some(p) = parcels.0.get(&id) else { return };
    let mut mejor: Option<(f32, Vec3)> = None;
    for (sm, hijos) in &nodos {
        if sm.parcel != id || sm.layer != MeshLayer::ExteriorLod0 || p.graph.node(sm.node).is_none_or(|n| n.state != NodeState::Intact || n.is_ground_anchor) {
            continue;
        }
        let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for (aabb, gt) in hijos.iter().filter_map(|h| prims.get(h).ok()) {
            let (cen, h) = (gt.transform_point(aabb.center.into()), Vec3::from(aabb.half_extents));
            lo = lo.min(cen - h);
            hi = hi.max(cen + h);
        }
        if !lo.is_finite() {
            continue;
        }
        let c = (lo + hi) * 0.5;
        let coste = (c.y - altura).abs() * 4.0 + c.with_y(0.0).distance(PLAZA);
        if mejor.is_none_or(|m| coste < m.0) {
            mejor = Some((coste, c));
        }
    }
    r.disparos += 1;
    r.peor_ms = 0.0;
    if let Some((_, c)) = mejor {
        let dir = (c.with_y(0.0) - PLAZA).normalize();
        spawn_test_missile(&mut commands, c - dir * 12.0, dir);
    }
}

fn medir_retardo(
    time: Res<Time>,
    real: Res<Time<Real>>,
    mut r: ResMut<Retardo>,
    mut explosiones: MessageReader<crate::weapon::Explosion>,
    mut deltas: MessageReader<crate::witness::DeltaEvent>,
    trozos: Query<(Entity, &Transform, &GlobalTransform, Option<&Children>, Has<Mesh3d>), With<Debris>>,
) {
    r.fotograma += 1;
    let (f, t) = (r.fotograma, time.elapsed_secs());
    r.peor_ms = r.peor_ms.max(real.delta_secs_f64() * 1000.0);
    let rotos = deltas.read().filter(|d| matches!(d.0, city_types::WorldDelta::WallBreached { .. })).count();
    for e in explosiones.read() {
        r.impacto = Some(Impacto { pos: e.pos, fotograma: f, t, rotos });
        r.antes_del_impacto = r.viejos.clone();
    }
    r.viejos = trozos.iter().map(|(e, ..)| e).collect();
    let Some(i) = r.impacto else { return };
    // Roto a la vista: hay trozos junto al impacto, con malla y colocados.
    // Los de muro llevan la malla en sí mismos; persianas y cristales, en un hijo.
    let visible = trozos.iter().any(|(e, tf, gt, hijos, malla)| {
        !r.antes_del_impacto.contains(&e)
            && (malla || hijos.is_some_and(|h| !h.is_empty()))
            && gt.translation().distance(tf.translation) < 0.5
            && tf.translation.distance(i.pos) < 2.5
    });
    if visible {
        let peor = r.peor_ms;
        r.medidas.push((i.pos.y, i.rotos, Some((f - i.fotograma, (t - i.t) * 1000.0)), peor));
        r.impacto = None;
    }
}

/// Un caso: objeto elegido, dónde estaba y cuándo explotó.
struct Caso {
    nombre: String,
    objetivo: Entity,
    antes: Transform,
    vida: Option<f32>,
    ojo: Vec3,
    punto: Vec3,
    fase: u8,
    t: f32,
    /// Ya se ha hecho la foto en pleno vuelo.
    volando: bool,
}

#[derive(Resource, Default)]
struct Reaccion {
    turno: usize,
    caso: Option<Caso>,
    texto: String,
    explosiones: usize,
}

const CLASES: [&str; 17] = [
    "Tree", "Lamp", "Bench", "Bin", "Planter", "Hedge", "Statue", "Furniture", "Chair", "Parasol", "Facade", "escombro", "coche", "bus", "patrulla", "multitud", "peaton",
];

fn contar_explosiones(mut r: ResMut<Reaccion>, mut e: MessageReader<crate::weapon::Explosion>) {
    r.explosiones += e.read().count();
}

/// Por turno: coloca la cámara, hace una foto, explota a 1,2 m del objeto,
/// espera 3 s de juego, hace otra foto y anota qué le ha pasado.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn probar_reaccion(
    mut commands: Commands,
    time: Res<Time>,
    real: Res<Time<Real>>,
    mut r: ResMut<Reaccion>,
    mut vida_jugador: ResMut<PlayerHealth>,
    mut modo: ResMut<CameraMode>,
    mut cam: Query<(&mut MainCamera, &mut Transform)>,
    cosas: Query<
        (
            Entity,
            &Transform,
            Option<&Name>,
            Option<&city_render::breakable::Breakable>,
            Has<Debris>,
            Has<crate::traffic::AiCar>,
            Has<PoliceCar>,
            Has<RocketboxPed>,
            Option<&crate::pedestrian::Pedestrian>,
        ),
        Without<MainCamera>,
    >,
    estado: Query<(
        &Transform,
        Option<&city_render::breakable::Vida>,
        Option<&crate::driving::VehicleDamage>,
        Has<crate::driving::KnockedDown>,
        Has<crate::blast::Burning>,
        Has<crate::blast::Wreck>,
        Has<city_render::breakable::Fallen>,
    ), Without<MainCamera>>,
    mut explosiones: MessageWriter<crate::weapon::Explosion>,
    mut salir: MessageWriter<AppExit>,
) {
    use bevy::render::view::screenshot::{save_to_disk, Screenshot};
    *vida_jugador = PlayerHealth::default();
    if real.elapsed_secs_f64() < CALENTAMIENTO_S {
        return;
    }
    let ahora = time.elapsed_secs();
    let foto = |commands: &mut Commands, n: String| {
        let _ = std::fs::create_dir_all("logs");
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("logs/{n}.png")));
    };
    // `OC_PRUEBA_CLASES=Tree,Statue`: solo esos casos, en ese orden.
    let elegidas = std::env::var("OC_PRUEBA_CLASES").unwrap_or_else(|_| CLASES.join(","));
    let clases: Vec<&str> = elegidas.split(',').collect();
    if r.caso.is_none() {
        if r.turno >= clases.len() {
            let _ = std::fs::write("logs/explosion.txt", &r.texto);
            info!("\n{}", r.texto);
            salir.write(AppExit::Success);
            return;
        }
        let clase = clases[r.turno];
        r.turno += 1;
        // Las estatuas del monumento se atacan por el sur, su lado despejado.
        let centro = Vec3::new(388.0, 0.0, if clase == "Statue" { 235.0 } else { 205.0 });
        // Con `OC_PRUEBA_CALLES`, lo de la mediana de la avenida.
        let centro = if std::env::var_os("OC_PRUEBA_CALLES").is_some() { Vec3::new(379.0, 0.0, 180.0) } else { centro };
        if clase == "bala" {
            // Ráfaga contra la fachada sur de la parcela piloto.
            for i in 0..12 {
                let o = Vec3::new(345.0 + (i % 4) as f32 * 0.5, 3.6 + (i / 4) as f32 * 0.4, 262.0);
                crate::weapon::spawn_test_bullet(&mut commands, o, Vec3::NEG_Z);
            }
            r.caso = Some(Caso {
                nombre: "bala".into(),
                objetivo: Entity::PLACEHOLDER,
                antes: Transform::from_xyz(345.8, 3.0, 253.0),
                vida: None,
                ojo: Vec3::new(347.0, 4.2, 257.5),
                punto: Vec3::ZERO,
                fase: 3,
                volando: false,
                t: ahora,
            });
            return;
        }
        let elegido = cosas
            .iter()
            .filter(|(_, _, n, b, d, ai, pol, crowd, ped)| match clase {
                "escombro" => *d,
                "coche" => *ai && !*pol && !n.is_some_and(|n| n.as_str().contains("bus")),
                "bus" => n.is_some_and(|n| n.as_str() == "bus"),
                "patrulla" => *pol,
                "multitud" => *crowd,
                "peaton" => ped.is_some_and(|p| p.placed),
                k => b.is_some_and(|b| format!("{:?}", b.kind) == k),
            })
            .min_by(|a, b| a.1.translation.distance(centro).total_cmp(&b.1.translation.distance(centro)));
        let Some((e, t, _, b, ..)) = elegido else {
            r.texto += &format!("{clase}: ninguno en la escena\n");
            return;
        };
        // Desde el lado de la plaza, para que la explosión quede a la vista.
        let lado = (centro - t.translation).with_y(0.0).normalize_or(Vec3::Z);
        let busca = t.translation + lado * 30.0 + Vec3::Y;
        let cerca = b.map_or(t.translation, |b| b.closest_point(t, busca));
        let alto = b.map_or(1.5, |b| b.height_m);
        r.caso = Some(Caso {
            nombre: format!("{}-{clase}", r.turno),
            objetivo: e,
            antes: *t,
            vida: estado.get(e).ok().and_then(|x| x.1).map(|v| v.hp),
            // El árbol se mira desde arriba: a pie lo tapan los vecinos.
            ojo: if clase == "Tree" {
                cerca + lado * 14.0 + Vec3::Y * 17.0
            } else if clase == "bus" {
                // De frente, que es donde lleva el rótulo.
                t.translation + *t.forward() * 10.0 + Vec3::NEG_Y * 0.4
            } else {
                cerca + lado * (alto * 1.1 + 7.0) + Vec3::Y * (alto * 0.4 + 2.5) + lado.cross(Vec3::Y) * 4.0
            },
            punto: cerca + lado * 1.2,
            fase: 0,
            volando: false,
            t: ahora,
        });
    }
    let c = r.caso.as_mut().expect("recién puesto");
    if let Ok((mut mc, mut t)) = cam.single_mut() {
        *modo = CameraMode::Fly;
        *t = Transform::from_translation(c.ojo).looking_at(c.antes.translation + Vec3::Y, Vec3::Y);
        // A una persona se la sigue de cerca: interesa cómo cae.
        if c.fase == 2
            && ["multitud", "peaton"].iter().any(|k| c.nombre.ends_with(k))
            && let Ok((p, ..)) = estado.get(c.objetivo)
        {
            let lado = (c.ojo - c.antes.translation).with_y(0.0).normalize_or(Vec3::Z);
            *t = Transform::from_translation(p.translation + lado * 2.6 + Vec3::Y * 1.7).looking_at(p.translation, Vec3::Y);
        }
        let (yaw, pitch, _) = t.rotation.to_euler(EulerRot::YXZ);
        (mc.yaw, mc.pitch) = (yaw, pitch);
    }
    match c.fase {
        0 if ahora - c.t > 0.3 => {
            foto(&mut commands, format!("{}-antes", c.nombre));
            c.fase = 1;
            c.t = ahora;
        }
        1 if ahora - c.t > 0.15 => {
            // Lo que se mueve solo se vuelve a localizar justo antes.
            if let Ok((t, vida, ..)) = estado.get(c.objetivo) {
                c.punto += (t.translation - c.antes.translation).with_y(0.0);
                c.antes = *t;
                c.vida = vida.map(|v| v.hp);
            }
            let pos = c.punto.with_y(c.punto.y.max(0.3));
            explosiones.write(crate::weapon::Explosion {
                pos,
                dir: Vec3::ZERO,
                radius_m: 5.5,
                damage: 1100.0,
                force: 6000.0,
            });
            c.fase = 2;
            c.t = ahora;
        }
        3 if ahora - c.t > 1.0 => {
            foto(&mut commands, "bala-despues".into());
            let agujeros = cosas.iter().filter(|c| c.2.is_some_and(|n| n.as_str() == "agujero de bala")).map(|c| c.1.translation).collect::<Vec<_>>();
            let linea = format!("bala: explosiones tras 12 balas, {}; agujeros {} en {:?}\n", r.explosiones, agujeros.len(), agujeros.first());
            r.texto += &linea;
            r.caso = None;
        }
        2 if ahora - c.t > 0.45 && !c.volando => {
            c.volando = true;
            foto(&mut commands, format!("{}-durante", c.nombre));
        }
        2 if ahora - c.t > 3.0 => {
            foto(&mut commands, format!("{}-despues", c.nombre));
            let linea = match estado.get(c.objetivo) {
                Err(_) => format!("{}: roto en trozos (vida {:?})", c.nombre, c.vida),
                Ok((t, vida, coche, tendido, arde, calcinado, b)) => format!(
                    "{}: se mueve {:.2} m, gira {:.0} grados, vida {:?} -> {:?}, coche {:?}, tendido {tendido}, arde {arde}, calcinado {calcinado}, caido {}",
                    c.nombre,
                    t.translation.distance(c.antes.translation),
                    t.rotation.angle_between(c.antes.rotation).to_degrees(),
                    c.vida,
                    vida.map(|v| v.hp),
                    coche.map(|d| d.health),
                    b,
                ),
            };
            r.texto += &linea;
            r.texto += "\n";
            r.caso = None;
        }
        _ => {}
    }
}

// --------------------------------------------- prueba de derrumbe con fotos

/// Segundos de juego, tras el corte, de cada foto.
const FOTOS_DERRUMBE: [f32; 9] = [0.05, 0.3, 0.6, 1.0, 1.5, 2.2, 3.2, 5.0, 12.0];

/// `OC_PRUEBA=derrumbe`: desde la plaza, sin interfaz de por medio, rompe la
/// mitad este de la planta baja del primer objetivo; con `OC_PRUEBA_FACHADA=1`,
/// la mitad oeste del segundo, donde está la fachada de detalle.
#[allow(clippy::too_many_arguments)]
fn probar_derrumbe(
    mut commands: Commands,
    time: Res<Time>,
    real: Res<Time<Real>>,
    mut vida: ResMut<PlayerHealth>,
    mut modo: ResMut<CameraMode>,
    mut cam: Query<(&mut MainCamera, &mut Transform)>,
    mut parcels: ResMut<LoadedParcels>,
    catalog: Res<city_stream::ParcelCatalog>,
    mut st: Local<(Option<f32>, usize)>,
    mut salir: MessageWriter<AppExit>,
) {
    use bevy::render::view::screenshot::{save_to_disk, Screenshot};
    *vida = PlayerHealth::default();
    let fachada = std::env::var_os("OC_PRUEBA_FACHADA").is_some();
    let Some(id) = catalog.0.iter().find(|(_, e)| e.folder == OBJETIVOS[usize::from(fachada)]).map(|(id, _)| *id) else { return };
    let Some(p) = parcels.0.get_mut(&id) else { return };
    let root = crate::parcel::parcel_transform(&p.placement);
    // `OC_PRUEBA=impacto`: un misil a un segundo piso, visto de cerca.
    let impacto = std::env::var("OC_PRUEBA").is_ok_and(|v| v == "impacto").then(|| {
        let (at, yaw) = p
            .graph
            .nodes()
            .iter()
            .flat_map(|n| p.graph.boxes(n.id))
            .filter(|b| b[4] > 2.0 && b[3] > 2.0 && b[5] < 0.5 && b[1] > 4.0 && b[1] < 7.5)
            .map(|b| (root.transform_point(Vec3::new(b[0], b[1], b[2])), b[6]))
            .min_by(|a, b| (a.0.z + (a.0.x - root.translation.x).abs() * 0.3).total_cmp(&(b.0.z + (b.0.x - root.translation.x).abs() * 0.3)))
            .unwrap();
        let mut n = root.rotation * Quat::from_rotation_y(yaw) * Vec3::Z;
        if n.z > 0.0 {
            n = -n;
        }
        (at, n)
    });
    if let Ok((mut mc, mut t)) = cam.single_mut() {
        *modo = CameraMode::Fly;
        let c = root.translation;
        *t = Transform::from_xyz(c.x + 12.0, 11.0, c.z - 29.0).looking_at(Vec3::new(c.x + 4.0, 8.0, c.z), Vec3::Y);
        if fachada {
            *t = Transform::from_xyz(c.x - 14.0, 9.0, c.z - 27.0).looking_at(Vec3::new(c.x - 4.0, 9.5, c.z), Vec3::Y);
        }
        if let Some((at, n)) = impacto {
            *t = Transform::from_translation(at + n * 9.0 + n.cross(Vec3::Y) * 7.5 + Vec3::Y * 2.2).looking_at(at, Vec3::Y);
        }
        let (yaw, pitch, _) = t.rotation.to_euler(EulerRot::YXZ);
        (mc.yaw, mc.pitch) = (yaw, pitch);
    }
    if real.elapsed_secs_f64() < CALENTAMIENTO_S {
        return;
    }
    let _ = std::fs::create_dir_all("logs");
    let ahora = time.elapsed_secs();
    let Some(t0) = st.0 else {
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk("logs/derrumbe-00-antes.png"));
        st.0 = Some(ahora);
        if let Some((at, n)) = impacto {
            // `OC_PRUEBA_LADO=<m>`: desplaza el impacto para ver paños dañados.
            let lado = std::env::var("OC_PRUEBA_LADO").ok().and_then(|v| v.parse().ok()).unwrap_or(0.8);
            spawn_test_missile(&mut commands, at + n * 4.0 + n.cross(Vec3::Y) * lado + Vec3::Y * 0.9, -n);
            return;
        }
        let corte: Vec<StructuralNodeId> = p
            .graph
            .nodes()
            .iter()
            .filter(|n| !n.is_ground_anchor)
            .filter(|n| {
                p.graph.boxes(n.id).iter().any(|b| {
                    b[1] - b[4] / 2.0 < 0.3 && b[4] > 0.5 && (root.transform_point(Vec3::new(b[0], b[1], b[2])).x > root.translation.x) != fachada
                })
            })
            .map(|n| n.id)
            .collect();
        for node_id in corte {
            let _ = p.apply(&city_types::WorldDelta::WallBreached { parcel_id: id, node_id, impulse: [0.0; 3] }, 0.5);
        }
        return;
    };
    if let Some(dt) = FOTOS_DERRUMBE.get(st.1) {
        if ahora - t0 >= *dt {
            st.1 += 1;
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("logs/derrumbe-{:02}-{dt:.2}s.png", st.1)));
        }
    } else if ahora - t0 > FOTOS_DERRUMBE[FOTOS_DERRUMBE.len() - 1] + 1.5 {
        let caidos = p.graph.nodes().iter().filter(|n| n.state == NodeState::Collapsed).count();
        let _ = std::fs::write("logs/derrumbe.txt", format!("{caidos} de {} piezas caidas\n", p.graph.nodes().len()));
        salir.write(AppExit::Success);
    }
}

/// `OC_PRUEBA=monumento`: un misil cada medio segundo a la base del pedestal,
/// fotos cada dos segundos y recuento de lo que queda en pie.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn probar_monumento(
    mut commands: Commands,
    time: Res<Time>,
    real: Res<Time<Real>>,
    mut vida: ResMut<PlayerHealth>,
    mut modo: ResMut<CameraMode>,
    mut cam: Query<(&mut MainCamera, &mut Transform)>,
    piezas: Query<(&city_render::breakable::Breakable, &GlobalTransform, Has<city_render::breakable::Fallen>)>,
    mut st: Local<(Option<f32>, usize, usize, String)>,
    mut salir: MessageWriter<AppExit>,
) {
    use bevy::render::view::screenshot::{save_to_disk, Screenshot};
    use city_render::breakable::PropKind;
    const MISILES: usize = 10;
    *vida = PlayerHealth::default();
    let centro = Vec3::new(388.0, 0.0, 212.0);
    if let Ok((mut mc, mut t)) = cam.single_mut() {
        *modo = CameraMode::Fly;
        *t = Transform::from_xyz(374.0, 6.5, 228.0).looking_at(centro + Vec3::Y * 5.0, Vec3::Y);
        let (yaw, pitch, _) = t.rotation.to_euler(EulerRot::YXZ);
        (mc.yaw, mc.pitch) = (yaw, pitch);
    }
    if real.elapsed_secs_f64() < CALENTAMIENTO_S {
        return;
    }
    let ahora = time.elapsed_secs();
    let t0 = *st.0.get_or_insert(ahora);
    let dt = ahora - t0;
    if dt >= st.2 as f32 * 2.0 {
        let _ = std::fs::create_dir_all("logs");
        let (mut en_pie, mut caidas, mut estatuas) = (0, 0, String::new());
        for (b, gt, caida) in &piezas {
            let p = gt.translation();
            if p.xz().distance(centro.xz()) > 40.0 {
                continue;
            }
            match b.kind {
                PropKind::Stone if p.xz().distance(centro.xz()) < 6.0 && !caida => en_pie += 1,
                PropKind::Stone if caida => caidas += 1,
                PropKind::Statue => estatuas += &format!(" y={:.1}{}", p.y, if caida { " caida" } else { "" }),
                _ => {}
            }
        }
        st.3 += &format!("{dt:5.1} s: {en_pie} piedras en pie, {caidas} caidas enteras; estatuas:{estatuas}\n");
        let _ = std::fs::write("logs/monumento.txt", &st.3);
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("logs/monumento-{:02}.png", st.2)));
        st.2 += 1;
    }
    if st.1 < MISILES && dt > 1.0 + st.1 as f32 * 0.5 {
        // Reparte los disparos por el frente y los lados, a la primera hilada.
        let a = 0.3 + st.1 as f32 * 0.62;
        let lejos = centro + Vec3::new(a.cos() * 9.0, 1.3, a.sin() * 9.0);
        spawn_test_missile(&mut commands, lejos, (centro + Vec3::Y * 1.2 - lejos).normalize());
        st.1 += 1;
    }
    if dt > 13.0 {
        salir.write(AppExit::Success);
    }
}

/// Puntos (x, z) del paseo: rodea el jardín del monumento, se asoma a la
/// barandilla por el frente abierto, pasa pegado a la tienda y la fachada y
/// vuelve al norte por detrás del banco.
const PASEO: [(f32, f32); 17] = [
    (372.0, 197.0), (364.0, 203.0), (361.0, 214.0), (359.5, 223.5), (376.5, 226.8), (377.0, 234.0), (388.0, 224.6), (388.0, 235.0), (404.0, 235.5),
    (409.5, 236.8), (414.0, 236.6), (410.0, 229.0), (410.0, 221.0), (415.0, 214.0), (412.0, 203.0), (401.0, 193.2), (388.0, 193.2),
];

/// Paseo por las calles (`OC_PRUEBA_CALLES=1`): cruza la avenida por dos
/// pasos y por un hueco de la mediana, y sigue la calle junto al parque.
const PASEO_CALLES: [(f32, f32); 18] = [
    (352.0, 191.5), (352.0, 164.0), (366.0, 166.0), (378.5, 169.0), (378.5, 191.4), (391.0, 193.6), (404.0, 194.6), (406.0, 170.5),
    (412.0, 161.0), (424.6, 160.0), (425.2, 140.0), (425.0, 110.0), (424.8, 75.0), (424.8, 45.0), (424.8, 80.0), (425.2, 115.0),
    (425.2, 130.0), (436.0, 130.0),
];

/// `OC_PRUEBA=paseo`: corre de punto en punto. Si tarda demasiado lo anota,
/// se coloca en el punto y sigue.
#[allow(clippy::type_complexity)]
fn probar_paseo(
    mut commands: Commands,
    time: Res<Time>,
    real: Res<Time<Real>>,
    mut vida: ResMut<PlayerHealth>,
    mut jugador: Query<(&mut city_physics::character::MoveIntent, &mut Transform), With<city_physics::character::PlayerCharacter>>,
    mut st: Local<(usize, f32, String)>,
    mut salir: MessageWriter<AppExit>,
) {
    use bevy::render::view::screenshot::{save_to_disk, Screenshot};
    const LIMITE_S: f32 = 13.0;
    *vida = PlayerHealth::default();
    let Ok((mut intent, mut t)) = jugador.single_mut() else { return };
    if real.elapsed_secs_f64() < CALENTAMIENTO_S {
        return;
    }
    let ahora = time.elapsed_secs();
    let calles = std::env::var_os("OC_PRUEBA_CALLES").is_some();
    let puntos: &[(f32, f32)] = if calles { &PASEO_CALLES } else { &PASEO };
    let Some(&(x, z)) = puntos.get(st.0) else {
        let _ = std::fs::write("logs/paseo.txt", &st.2);
        salir.write(AppExit::Success);
        return;
    };
    if st.1 == 0.0 {
        st.1 = ahora;
    }
    let falta = Vec2::new(x, z) - t.translation.xz();
    *intent = city_physics::character::MoveIntent { direction: Vec3::new(falta.x, 0.0, falta.y).normalize_or_zero(), run: true, jump: false, crouch: false };
    let tarda = ahora - st.1 > LIMITE_S;
    if falta.length() < 0.8 || tarda {
        let _ = std::fs::create_dir_all("logs");
        let p = t.translation;
        let linea = format!("{:2} ({x:.1}, {z:.1}): {} en {:.1} s; esta en ({:.1}, {:.1}, {:.1})\n", st.0, if tarda { "NO LLEGA" } else { "llega" }, ahora - st.1, p.x, p.y, p.z);
        st.2 += &linea;
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("logs/paseo-{:02}.png", st.0)));
        if tarda {
            t.translation = Vec3::new(x, 1.0, z);
        }
        st.0 += 1;
        st.1 = ahora;
    }
}

/// Triángulos y mallas que proyectan sombra a menos de 150 m, por objeto raíz.
/// Una sola vez, a los 9 s: deja `logs/sombras.txt`.
#[allow(clippy::type_complexity)]
fn censo_sombras(
    real: Res<Time<Real>>,
    mut hecho: Local<bool>,
    meshes: Res<Assets<Mesh>>,
    cam: Query<&GlobalTransform, With<MainCamera>>,
    q: Query<(Entity, &Mesh3d, &GlobalTransform, &InheritedVisibility), Without<bevy::light::NotShadowCaster>>,
    padres: Query<&ChildOf>,
    nombres: Query<&Name>,
) {
    if *hecho || real.elapsed_secs_f64() < 9.0 {
        return;
    }
    *hecho = true;
    let Ok(cam) = cam.single() else { return };
    let mut por: std::collections::HashMap<String, (usize, usize)> = std::collections::HashMap::new();
    for (e, m, gt, vis) in &q {
        if !vis.get() || gt.translation().distance(cam.translation()) > 150.0 {
            continue;
        }
        let Some(mesh) = meshes.get(&m.0) else { continue };
        // Las que solo están en la gráfica cuentan como malla, sin triángulos.
        let tris = if mesh.asset_usage.contains(bevy::asset::RenderAssetUsages::MAIN_WORLD) {
            mesh.indices().map_or(mesh.count_vertices(), |i| i.len()) / 3
        } else {
            0
        };
        let cadena: Vec<String> = std::iter::once(e).chain(padres.iter_ancestors(e)).filter_map(|a| nombres.get(a).ok()).map(|n| n.to_string()).collect();
        let clave = cadena.iter().rev().take(2).cloned().collect::<Vec<_>>().join(" / ");
        let v = por.entry(clave).or_default();
        v.0 += 1;
        v.1 += tris;
    }
    let mut v: Vec<_> = por.into_iter().collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1.1));
    let total: (usize, usize) = v.iter().fold((0, 0), |a, x| (a.0 + x.1.0, a.1 + x.1.1));
    let mut txt = format!("total: {} mallas, {} triangulos\n", total.0, total.1);
    for (n, (m, t)) in v.iter().take(45) {
        txt += &format!("{t:>9} tri {m:>6} mallas  {n}\n");
    }
    let _ = std::fs::create_dir_all("logs");
    let _ = std::fs::write("logs/sombras.txt", txt);
}
