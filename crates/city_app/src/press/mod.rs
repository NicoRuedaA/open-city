//! Quioscos: los puestos con `press = true` en `city.toml` tienen los periódicos de `prensa/`
//! (guía: `prensa/LEEME.md`), que se leen gratis y a pantalla completa.
//!
//! Las noticias no van en el juego: se descargan al abrir el periódico ([`feed`]) y se olvidan al
//! cerrar el juego. Mientras nadie se acerca a un quiosco y pulsa E, no hay ninguna conexión.
//!
//! Mientras se lee, el teclado y el ratón son del periódico ([`CameraMode::Reading`]). La calle
//! sigue a lo suyo, así que se deja de leer si alguien molesta: un golpe o la policía.

pub mod feed;
pub mod mask;
mod page;
pub mod stand;

use crate::hud::{not_paused, PlayerHealth};
use crate::menu::{Menu, MenuInputSet, GLOBAL_KEYS};
use crate::player::{CameraMode, Driving, Notice};
use crate::shop::Counter;
use crate::witness::Alert;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use city_physics::character::PlayerCharacter;
use city_proto::press::{read_papers, Paper};
use city_render::breakable::Fallen;
use feed::{read_photo, send_for_photo, send_for_stories, Courier, Parcel, Story};
use stand::Newsstand;
use std::collections::HashMap;

/// Desde dónde se alcanza el mostrador (m).
const NEAR_M: f32 = 2.6;
/// Lo que vale un periódico descargado antes de pedir otro (s).
const FRESH_S: f32 = 600.0;
/// Fotos que se guardan a la vez; al pasar de aquí se tiran las que no se ven.
const MOST_PHOTOS: usize = 24;

/// Imagen lista para dibujar, con lo que mide (px).
#[derive(Debug, Clone)]
struct Picture {
    image: Handle<Image>,
    size: Vec2,
}

impl Picture {
    fn new(images: &mut Assets<Image>, image: Image) -> Self {
        let size = image.size_f32();
        Self { image: images.add(image), size }
    }
}

/// Lo más grande que cabe algo de tamaño `size` en `room`, entero y sin deformarse.
fn fit(size: Vec2, room: Vec2) -> Vec2 {
    size * (room / size).min_element()
}

#[derive(Default)]
enum Delivery {
    /// Nadie lo ha pedido.
    #[default]
    Unasked,
    Coming(Parcel<Vec<Story>>),
    Here,
    /// No ha llegado.
    Lost,
}

/// El ejemplar de un periódico.
#[derive(Default)]
struct Issue {
    delivery: Delivery,
    stories: Vec<Story>,
    /// Noticia por la que se va.
    story: usize,
    /// Cuándo se pidió (s).
    asked_s: f32,
}

/// Un periódico del quiosco.
struct Newspaper {
    file: Paper,
    logo: Picture,
    /// Careta de quien vende.
    mask: Option<Handle<Image>>,
    issue: Issue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Phase {
    #[default]
    Off,
    /// Elegir periódico, si hay más de uno.
    Choose,
    Read,
}

#[derive(Resource, Default)]
pub struct Press {
    papers: Vec<Newspaper>,
    /// El que se lee, o el que se está eligiendo.
    chosen: usize,
    phase: Phase,
    /// Con cuánta vida se empezó a leer y dónde: si cambia, se acabó.
    hp: f32,
    at: Vec3,
}

impl Press {
    pub fn is_on(&self) -> bool {
        self.phase != Phase::Off
    }
    fn issue(&self) -> Option<&Issue> {
        self.papers.get(self.chosen).map(|p| &p.issue)
    }
    fn story(&self) -> Option<&Story> {
        self.issue().and_then(|i| i.stories.get(i.story))
    }
    /// Se ha descargado y se está leyendo.
    pub fn is_reading(&self) -> bool {
        self.phase == Phase::Read && self.story().is_some()
    }
}

enum Photo {
    Coming(Parcel<Image>),
    Here(Picture),
    Lost,
}

/// Fotos de las noticias, por su dirección.
#[derive(Resource, Default)]
struct Album(HashMap<String, Photo>);

impl Album {
    fn get(&self, url: Option<&str>) -> Option<&Picture> {
        match self.0.get(url?)? {
            Photo::Here(picture) => Some(picture),
            _ => None,
        }
    }
    fn is_coming(&self, url: Option<&str>) -> bool {
        url.and_then(|u| self.0.get(u)).is_some_and(|p| matches!(p, Photo::Coming(_)))
    }
}

/// Teclas del periódico en este fotograma. El resto del juego no las oye.
#[derive(Resource, Debug, Default, Clone, PartialEq)]
struct Pad {
    /// Izquierda o derecha, y arriba o abajo.
    turn: i32,
    step: i32,
    accept: bool,
    leave: bool,
}

/// Quien abre los enlaces. En las pruebas no se abre ningún navegador.
#[derive(Resource)]
struct Browser(fn(&str) -> bool);

impl Default for Browser {
    fn default() -> Self {
        Self(|url| webbrowser::open(url).is_ok())
    }
}

pub struct PressPlugin;

impl Plugin for PressPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Press>()
            .init_resource::<Album>()
            .init_resource::<Pad>()
            .init_resource::<Courier>()
            .init_resource::<Browser>()
            .init_resource::<Counter>()
            .add_systems(Startup, load_papers)
            .add_systems(PreUpdate, grab_keys.after(bevy::input::InputSystems).before(MenuInputSet))
            .add_systems(Update, (stand::dress, mask::wear, (offer, leaf, interrupted, receive, page::draw).chain().run_if(not_paused).after(crate::player::player_input)));
    }
}

fn papers_dir() -> std::path::PathBuf {
    crate::city::assets_dir().join("../prensa")
}

fn load_papers(mut press: ResMut<Press>, mut images: ResMut<Assets<Image>>) {
    let dir = papers_dir();
    let open = |name: &str| std::fs::read(dir.join(name)).map_err(|e| e.to_string()).and_then(|bytes| read_photo(&bytes)).map_err(|e| format!("{name}: {e}"));
    for (path, paper) in read_papers(&dir) {
        let with_pictures = paper.and_then(|file| {
            let (logo, mask) = (open(&file.logo)?, file.mask.as_deref().map(open).transpose()?);
            Ok(Newspaper { file, logo: Picture::new(&mut images, logo), mask: mask.map(|m| images.add(m)), issue: Issue::default() })
        });
        match with_pictures {
            Ok(paper) => press.papers.push(paper),
            Err(e) => warn!("el periódico {} no se puede leer: {e}", path.display()),
        }
    }
}

/// Mientras se lee, el teclado y el ratón son del periódico; quedan fuera el volumen y demás.
fn grab_keys(
    press: Res<Press>,
    menu: Option<Res<Menu>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mouse: Option<ResMut<ButtonInput<MouseButton>>>,
    motion: Option<ResMut<AccumulatedMouseMotion>>,
    mut pad: ResMut<Pad>,
) {
    if !press.is_on() || menu.is_some_and(|m| m.is_open()) {
        pad.set_if_neq(Pad::default());
        return;
    }
    let hit = |list: &[KeyCode]| list.iter().any(|k| keys.just_pressed(*k));
    let axis = |more: &[KeyCode], less: &[KeyCode]| i32::from(hit(more)) - i32::from(hit(less));
    pad.set_if_neq(Pad {
        turn: axis(&[KeyCode::ArrowRight, KeyCode::KeyD], &[KeyCode::ArrowLeft, KeyCode::KeyA]),
        step: axis(&[KeyCode::ArrowDown, KeyCode::KeyS], &[KeyCode::ArrowUp, KeyCode::KeyW]),
        accept: hit(&[KeyCode::KeyE, KeyCode::Enter, KeyCode::NumpadEnter]),
        leave: hit(&[KeyCode::Escape]),
    });
    let taken: Vec<KeyCode> = keys.get_pressed().chain(keys.get_just_pressed()).filter(|k| !GLOBAL_KEYS.contains(k)).copied().collect();
    taken.into_iter().for_each(|k| keys.reset(k));
    if let Some(mut mouse) = mouse {
        mouse.reset_all();
    }
    if let Some(mut motion) = motion {
        motion.delta = Vec2::ZERO;
    }
}

/// Pide el periódico abierto si no se tiene o ya es viejo.
fn ask(press: &mut Press, courier: &Courier, now_s: f32) {
    let Some(paper) = press.papers.get_mut(press.chosen) else { return };
    let good = match paper.issue.delivery {
        Delivery::Coming(_) => true,
        Delivery::Here => now_s - paper.issue.asked_s < FRESH_S,
        Delivery::Unasked | Delivery::Lost => false,
    };
    if !good {
        paper.issue = Issue { delivery: Delivery::Coming(send_for_stories(courier, &paper.file.feed)), asked_s: now_s, ..default() };
    }
}

/// Ante el mostrador, a pie y en paz, la E abre el periódico.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn offer(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    courier: Res<Courier>,
    mut press: ResMut<Press>,
    mut counter: ResMut<Counter>,
    mut mode: ResMut<CameraMode>,
    (driving, alert, mission, health): (Res<Driving>, Option<Res<Alert>>, Option<Res<crate::missions::Mission>>, Option<Res<PlayerHealth>>),
    stands: Query<&Transform, (With<Newsstand>, Without<Fallen>)>,
    player: Query<&Transform, With<PlayerCharacter>>,
    mut notice: MessageWriter<Notice>,
    mut said: Local<bool>,
) {
    let Ok(at) = player.single().map(|t| t.translation) else { return };
    let near = stands.iter().any(|t| stand::reaches(t, at, NEAR_M));
    let calm = !alert.is_some_and(|a| a.0.level > 0) && !mission.is_some_and(|m| m.0.is_some()) && driving.0.is_none();
    let can = near && calm && !press.is_on() && !press.papers.is_empty() && *mode == CameraMode::ThirdPerson && counter.shop.is_none() && !counter.offer && !counter.game && !counter.door;
    if counter.press != can {
        counter.press = can;
    }
    // Se dice al llegar, no cada vez que vuelve a poderse.
    if can && !*said {
        notice.write(Notice("E: leer el periódico".into()));
    }
    *said = near && (can || *said);
    if !can || !keys.just_pressed(KeyCode::KeyE) {
        return;
    }
    (press.at, press.hp) = (at, health.map_or(0.0, |h| h.hp + h.armor));
    press.phase = if press.papers.len() > 1 { Phase::Choose } else { Phase::Read };
    if press.phase == Phase::Read {
        ask(&mut press, &courier, time.elapsed_secs());
    }
    counter.press = false;
    *mode = CameraMode::Reading;
}

fn close(press: &mut Press, mode: &mut CameraMode) {
    press.phase = Phase::Off;
    if *mode == CameraMode::Reading {
        *mode = CameraMode::ThirdPerson;
    }
}

/// Pasa las noticias, abre la que se está leyendo en el navegador o cierra el periódico.
fn leaf(time: Res<Time>, mut press: ResMut<Press>, pad: Res<Pad>, courier: Res<Courier>, browser: Res<Browser>, mut mode: ResMut<CameraMode>, mut notice: MessageWriter<Notice>) {
    if !press.is_on() || *pad == Pad::default() {
        return;
    }
    let several = press.papers.len() > 1;
    match press.phase {
        Phase::Off => {}
        Phase::Choose if pad.leave => close(&mut press, &mut mode),
        Phase::Choose if pad.accept => {
            press.phase = Phase::Read;
            ask(&mut press, &courier, time.elapsed_secs());
        }
        Phase::Choose => press.chosen = (press.chosen as i32 + pad.step).rem_euclid(press.papers.len() as i32) as usize,
        Phase::Read if pad.leave && several => press.phase = Phase::Choose,
        Phase::Read if pad.leave => close(&mut press, &mut mode),
        Phase::Read => {
            let chosen = press.chosen;
            let issue = &mut press.papers[chosen].issue;
            if let (count @ 1.., turn) = (issue.stories.len() as i32, pad.turn + pad.step)
                && turn != 0
            {
                issue.story = (issue.story as i32 + turn).rem_euclid(count) as usize;
            }
            if !pad.accept {
                return;
            }
            if matches!(issue.delivery, Delivery::Lost) {
                ask(&mut press, &courier, time.elapsed_secs());
            } else if let Some(link) = press.story().and_then(|s| s.link.as_deref()) {
                let opened = (browser.0)(link);
                notice.write(Notice(if opened { "Abierto en el navegador" } else { "No se ha podido abrir el navegador" }.into()));
            }
        }
    }
}

/// Un golpe, la policía o una partida cargada quitan el periódico de las manos.
fn interrupted(
    mut press: ResMut<Press>,
    mut mode: ResMut<CameraMode>,
    (health, alert, driving): (Option<Res<PlayerHealth>>, Option<Res<Alert>>, Res<Driving>),
    player: Query<&Transform, With<PlayerCharacter>>,
    mut loads: MessageReader<crate::savegame::LoadGameRequest>,
    mut notice: MessageWriter<Notice>,
) {
    let loaded = loads.read().last().is_some();
    if !press.is_on() {
        return;
    }
    let moved = player.single().is_ok_and(|t| t.translation.distance(press.at) > 1.5);
    let why = if loaded || moved || driving.0.is_some() || *mode != CameraMode::Reading {
        ""
    } else if health.is_some_and(|h| h.hp + h.armor < press.hp - 0.5) {
        "Se te ha caído el periódico: te han dado"
    } else if alert.is_some_and(|a| a.0.level > 0) {
        "Sueltas el periódico: viene la policía"
    } else {
        return;
    };
    close(&mut press, &mut mode);
    if !why.is_empty() {
        notice.write(Notice(why.into()));
    }
}

/// Recoge lo que va llegando y pide las fotos de la noticia abierta y de la siguiente.
fn receive(mut press: ResMut<Press>, mut album: ResMut<Album>, courier: Res<Courier>, mut images: ResMut<Assets<Image>>) {
    for i in 0..press.papers.len() {
        // Sin tocar `press` si no hay nada que esperar.
        if !matches!(press.papers[i].issue.delivery, Delivery::Coming(_)) {
            continue;
        }
        let issue = &mut press.papers[i].issue;
        let Delivery::Coming(parcel) = &mut issue.delivery else { continue };
        match parcel.arrived() {
            None => {}
            Some(Ok(stories)) => (issue.stories, issue.delivery) = (stories, Delivery::Here),
            Some(Err(e)) => {
                issue.delivery = Delivery::Lost;
                warn!("el periódico no ha llegado: {e}");
            }
        }
    }
    if album.0.values().any(|p| matches!(p, Photo::Coming(_))) {
        for (url, photo) in &mut album.0 {
            let Photo::Coming(parcel) = photo else { continue };
            *photo = match parcel.arrived() {
                None => continue,
                Some(Ok(image)) => Photo::Here(Picture::new(&mut images, image)),
                Some(Err(e)) => {
                    warn!("la foto {url} no ha llegado: {e}");
                    Photo::Lost
                }
            };
        }
    }
    if press.phase != Phase::Read {
        return;
    }
    let Some(issue) = press.issue().filter(|i| !i.stories.is_empty()) else { return };
    let near = [issue.story, (issue.story + 1) % issue.stories.len()].map(|i| &issue.stories[i]);
    let wanted: Vec<&String> = near.into_iter().flat_map(|s| [&s.photo, &s.face]).flatten().collect();
    if wanted.iter().all(|url| album.0.contains_key(*url)) {
        return;
    }
    if album.0.len() > MOST_PHOTOS {
        album.0.retain(|url, _| wanted.contains(&url));
    }
    for url in wanted {
        album.0.entry(url.clone()).or_insert_with(|| Photo::Coming(send_for_photo(&courier, url)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    const FEED: &str = r#"{"version":"https://jsonfeed.org/version/1.1","items":[
        {"title":"Uno","external_url":"https://a.es/1"},{"title":"Dos"},{"title":"Tres"}]}"#;

    /// Un quiosco, quien lee delante y un repartidor de mentira que cuenta los viajes.
    fn street(papers: usize, works: bool) -> (App, Entity, Arc<AtomicUsize>) {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, PressPlugin))
            .init_resource::<CameraMode>()
            .init_resource::<Driving>()
            .init_resource::<PlayerHealth>()
            .init_resource::<Alert>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .add_message::<Notice>()
            .add_message::<crate::savegame::LoadGameRequest>();
        let trips = Arc::new(AtomicUsize::new(0));
        let count = trips.clone();
        app.insert_resource(Courier(Arc::new(move |_, _| {
            count.fetch_add(1, Ordering::SeqCst);
            if works { Ok(FEED.into()) } else { Err("sin conexión".into()) }
        })))
        .insert_resource(Browser(|url| url == "https://a.es/1"));
        app.world_mut().spawn((Newsstand, Transform::default().looking_to(Vec3::X, Vec3::Y)));
        let me = app.world_mut().spawn((PlayerCharacter, Transform::from_xyz(1.5, 1.0, 0.0))).id();
        app.update();
        let mut press = app.world_mut().resource_mut::<Press>();
        let Newspaper { file, logo, mask, .. } = press.papers.remove(0);
        press.papers = (0..papers).map(|_| Newspaper { file: file.clone(), logo: logo.clone(), mask: mask.clone(), issue: Issue::default() }).collect();
        app.update();
        (app, me, trips)
    }

    fn tap(app: &mut App, key: KeyCode) {
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(key);
        app.update();
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(key);
        keys.clear();
        app.update();
    }
    fn wait(app: &mut App, done: fn(&Press) -> bool) {
        for _ in 0..500 {
            app.update();
            if done(app.world().resource::<Press>()) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        panic!("no llega");
    }
    fn press(app: &App) -> &Press {
        app.world().resource::<Press>()
    }
    fn mode(app: &App) -> CameraMode {
        *app.world().resource::<CameraMode>()
    }

    #[test]
    fn pictures_are_shown_whole() {
        let room = Vec2::new(620.0, 410.0);
        for size in [Vec2::new(1100.0, 619.0), Vec2::new(400.0, 400.0), Vec2::new(500.0, 1100.0), Vec2::new(60.0, 20.0)] {
            let shown = fit(size, room);
            assert!(shown.x <= room.x + 0.01 && shown.y <= room.y + 0.01, "{size}: se sale");
            assert!((shown.x / shown.y - size.x / size.y).abs() < 0.01, "{size}: deformada");
        }
    }

    #[test]
    fn the_stand_wears_the_logos_of_its_papers() {
        let (mut app, ..) = street(1, true);
        let logo = press(&app).papers[0].logo.image.id();
        let mut looks = app.world_mut().query::<&MeshMaterial3d<StandardMaterial>>();
        let looks: Vec<_> = looks.iter(app.world()).map(|m| m.id()).collect();
        let materials = app.world().resource::<Assets<StandardMaterial>>();
        let logos = looks.iter().filter(|id| materials.get(**id).unwrap().base_color_texture.as_ref().is_some_and(|t| t.id() == logo));
        assert_eq!(logos.count(), 1, "van todos en una malla");
    }

    #[test]
    fn whoever_sells_wears_the_mask_and_gets_it_back() {
        let (mut app, ..) = street(1, true);
        let vendor = app.world_mut().spawn(mask::Masked::default()).id();
        let masks = |app: &mut App| app.world_mut().query::<(&Name, &ChildOf)>().iter(app.world()).filter(|(n, _)| n.as_str() == "careta").map(|(_, c)| c.parent()).collect::<Vec<_>>();
        app.update();
        assert!(masks(&mut app).is_empty(), "aún no tiene cabeza");
        for _ in 0..2 {
            // Cada cambio de nivel de detalle trae un modelo nuevo.
            app.world_mut().entity_mut(vendor).despawn_related::<Children>();
            let model = app.world_mut().spawn(ChildOf(vendor)).id();
            let head = app.world_mut().spawn((Name::new("Bip01 Head"), ChildOf(model))).id();
            (0..3).for_each(|_| app.update());
            assert_eq!(masks(&mut app), [head]);
        }
    }

    #[test]
    fn the_paper_is_opened_leafed_and_closed() {
        let (mut app, _, trips) = street(1, true);
        assert!(app.world().resource::<Counter>().takes_e());
        assert_eq!(trips.load(Ordering::SeqCst), 0, "sin abrirlo no se conecta a nada");
        tap(&mut app, KeyCode::KeyE);
        assert_eq!((press(&app).phase, mode(&app)), (Phase::Read, CameraMode::Reading));
        wait(&mut app, |p| p.is_reading());
        assert_eq!(press(&app).story().unwrap().title, "Uno");
        tap(&mut app, KeyCode::ArrowRight);
        assert_eq!(press(&app).story().unwrap().title, "Dos");
        tap(&mut app, KeyCode::ArrowLeft);
        tap(&mut app, KeyCode::ArrowLeft);
        assert_eq!(press(&app).story().unwrap().title, "Tres", "de la primera se pasa a la última");
        tap(&mut app, KeyCode::Escape);
        assert!(!press(&app).is_on());
        assert_eq!(mode(&app), CameraMode::ThirdPerson);
        // Al volver sigue por donde iba, sin descargarlo otra vez.
        tap(&mut app, KeyCode::KeyE);
        assert_eq!(press(&app).story().unwrap().title, "Tres");
        assert_eq!(trips.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn with_several_papers_one_is_chosen_first() {
        let (mut app, _, trips) = street(3, true);
        tap(&mut app, KeyCode::KeyE);
        assert_eq!(press(&app).phase, Phase::Choose);
        tap(&mut app, KeyCode::ArrowUp);
        assert_eq!((press(&app).chosen, trips.load(Ordering::SeqCst)), (2, 0));
        tap(&mut app, KeyCode::KeyE);
        wait(&mut app, |p| p.is_reading());
        tap(&mut app, KeyCode::Escape);
        assert_eq!(press(&app).phase, Phase::Choose, "del periódico se vuelve al mostrador");
        tap(&mut app, KeyCode::Escape);
        assert!(!press(&app).is_on());
    }

    #[test]
    fn without_a_connection_it_says_so_and_can_be_asked_again() {
        let (mut app, _, trips) = street(1, false);
        tap(&mut app, KeyCode::KeyE);
        wait(&mut app, |p| matches!(p.papers[0].issue.delivery, Delivery::Lost));
        assert!(press(&app).is_on() && !press(&app).is_reading());
        tap(&mut app, KeyCode::KeyE);
        wait(&mut app, |p| matches!(p.papers[0].issue.delivery, Delivery::Lost));
        assert_eq!(trips.load(Ordering::SeqCst), 2);
        tap(&mut app, KeyCode::Escape);
        assert!(!press(&app).is_on());
    }

    #[test]
    fn trouble_takes_the_paper_away() {
        let troubles: [fn(&mut World); 3] = [
            |w| w.resource_mut::<PlayerHealth>().hp -= 10.0,
            |w| w.resource_mut::<Alert>().0.level = 1,
            |w| w.query_filtered::<&mut Transform, With<PlayerCharacter>>().single_mut(w).unwrap().translation.x += 30.0,
        ];
        for (i, trouble) in troubles.into_iter().enumerate() {
            let (mut app, ..) = street(1, true);
            tap(&mut app, KeyCode::KeyE);
            trouble(app.world_mut());
            app.update();
            assert!(!press(&app).is_on(), "caso {i}");
            assert_eq!(mode(&app), CameraMode::ThirdPerson);
        }
    }

    #[test]
    fn it_is_only_offered_on_foot_at_the_counter_and_in_peace() {
        let offered = |change: fn(&mut World, Entity)| {
            let (mut app, me, _) = street(1, true);
            change(app.world_mut(), me);
            app.update();
            tap(&mut app, KeyCode::KeyE);
            press(&app).is_on()
        };
        assert!(offered(|_, _| {}));
        assert!(!offered(|w, me| w.get_mut::<Transform>(me).unwrap().translation.x = 6.0));
        assert!(!offered(|w, me| w.get_mut::<Transform>(me).unwrap().translation.x = -1.5), "por detrás del mostrador no");
        assert!(!offered(|w, _| w.resource_mut::<Alert>().0.level = 2));
        assert!(!offered(|w, me| w.resource_mut::<Driving>().0 = Some(me)));
    }
}
