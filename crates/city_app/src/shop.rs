//! En qué se gasta el dinero.
//!
//! - **Taller** (T en el minimapa): se entra conduciendo y se para dentro del aro. Arregla el coche,
//!   cambia las ruedas pinchadas y monta mejoras de motor, ruedas, blindaje y nitro ([`Parts`]).
//!   Las mejoras son del coche, no tuyas: si lo pierdes, se van con él.
//! - **Armería** (A): se entra a pie. Rifle, lanzamisiles, munición, chaleco y botiquín.
//!
//! Flechas para elegir y E para comprar. Con la policía viéndote no te atienden.

use crate::blast::Wreck;
use crate::dents::{unbend, OwnMesh};
use crate::driving::VehicleDamage;
use crate::hud::{PlayerHealth, Wallet};
use crate::marker::{spawn_marker, Blip, Marker};
use crate::player::{Driving, Notice};
use crate::police::Chase;
use crate::roadblock::{flat_tyres, Punctured};
use crate::weapon::{Ammo, WeaponKind, MAX_RESERVE};
use crate::witness::Alert;
use bevy::prelude::*;
use city_physics::character::PlayerCharacter;
use city_physics::vehicle::{Vehicle, VehicleSpec};

const GARAGE_TINT: Color = Color::srgb(0.30, 0.62, 1.0);
const GUNS_TINT: Color = Color::srgb(1.0, 0.36, 0.28);
/// En el taller se atiende con el coche casi parado (m/s).
const STOPPED_MS: f32 = 1.5;
/// Niveles de cada mejora.
pub const MAX_PART: u8 = 3;

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shop {
    Garage,
    Guns,
}

/// Quién se queda con la tecla E: la tienda en la que estás, el encargo que te ofrecen, un minijuego
/// o un quiosco.
#[derive(Resource, Debug, Default)]
pub struct Counter {
    pub shop: Option<Shop>,
    pub offer: bool,
    /// Un minijuego al que se puede entrar desde aquí (`crate::minigames`).
    pub game: bool,
    /// Una puerta de la ciudad (`crate::doors`).
    pub door: bool,
    /// Un quiosco con periódicos (`crate::press`).
    pub press: bool,
    row: usize,
}

impl Counter {
    pub fn takes_e(&self) -> bool {
        self.shop.is_some() || self.offer || self.game || self.door || self.press
    }
}

/// Mejoras montadas en un coche, de 0 a [`MAX_PART`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Parts {
    pub engine: u8,
    pub tyres: u8,
    pub armour: u8,
    pub nitro: u8,
}

/// Coche con mejoras; `stock` es como salió de fábrica.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Tuned {
    pub stock: VehicleSpec,
    pub parts: Parts,
}

impl Parts {
    pub fn fit(self, stock: VehicleSpec) -> VehicleSpec {
        let up = |level: u8, each: f32| 1.0 + each * level as f32;
        VehicleSpec {
            drive_ms2: stock.drive_ms2 * up(self.engine, 0.10),
            max_speed_ms: stock.max_speed_ms * up(self.engine, 0.05),
            grip: stock.grip * up(self.tyres, 0.06),
            nitro: (stock.nitro.0, stock.nitro.1 * up(self.nitro, 0.35)),
            ..stock
        }
    }
    /// Parte de cada golpe que no llega al coche.
    pub fn armour_share(self) -> f32 {
        0.18 * self.armour as f32
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Item {
    Repair,
    Tyres,
    Engine,
    Grip,
    Armour,
    Nitro,
    Gun(WeaponKind),
    Rounds(WeaponKind),
    Vest,
    FirstAid,
}

/// Renglón de la lista: sin precio, no se puede comprar y `note` dice por qué.
#[derive(Debug, Clone, PartialEq)]
struct Line {
    item: Item,
    name: &'static str,
    price: Option<u32>,
    note: String,
}

fn line(item: Item, name: &'static str, price: Option<u32>, note: impl Into<String>) -> Line {
    Line { item, name, price, note: note.into() }
}

/// Precio del arreglo: 45 $ por cada décima de salud perdida.
fn repair_price(health: f32) -> Option<u32> {
    let lost = 1.0 - health;
    (lost > 0.005).then(|| ((lost * 45.0).ceil() as u32 * 10).max(30))
}

fn garage_list(health: f32, flat: bool, parts: Parts, stock: &VehicleSpec) -> Vec<Line> {
    let part = |item, name, level: u8, prices: [u32; 3], gain: &str| {
        let note = if level >= MAX_PART { "al máximo".into() } else { format!("nivel {level} de {MAX_PART}, {gain}") };
        line(item, name, prices.get(level as usize).copied(), note)
    };
    let mut list = vec![
        line(Item::Repair, "Arreglar el coche", repair_price(health), if repair_price(health).is_some() { format!("estado {:.0} %", health * 100.0) } else { "está como nuevo".into() }),
        line(Item::Tyres, "Cambiar las ruedas", flat.then_some(80), if flat { "pinchadas" } else { "están bien" }),
        part(Item::Engine, "Motor", parts.engine, [400, 900, 1800], "más empuje y punta"),
        part(Item::Grip, "Ruedas deportivas", parts.tyres, [300, 700, 1400], "más agarre"),
        part(Item::Armour, "Blindaje", parts.armour, [350, 800, 1600], "menos daño"),
    ];
    if stock.nitro.1 > 0.0 {
        list.push(part(Item::Nitro, "Nitro", parts.nitro, [250, 600, 1200], "dura más"));
    }
    list
}

fn guns_list(ammo: &Ammo, health: &PlayerHealth) -> Vec<Line> {
    let gun = |kind: WeaponKind, price: u32, note: &'static str| {
        let have = ammo.owned[kind.index()];
        line(Item::Gun(kind), kind.short_label(), (!have).then_some(price), if have { "ya lo tienes" } else { note })
    };
    let rounds = |kind: WeaponKind, name: &'static str, price: u32| {
        let i = kind.index();
        let (have, full) = (ammo.owned[i], ammo.reserve[i] >= MAX_RESERVE);
        let note = if !have { "te falta el arma".into() } else if full { "no te cabe más".into() } else { format!("te quedan {}", ammo.mag[i] + ammo.reserve[i]) };
        line(Item::Rounds(kind), name, (have && !full).then_some(price), note)
    };
    vec![
        gun(WeaponKind::Rifle, 500, "con 90 balas"),
        gun(WeaponKind::Sniper, 900, "con 15 balas"),
        gun(WeaponKind::Launcher, 1200, "con 4 misiles"),
        rounds(WeaponKind::Pistol, "24 balas de pistola", 30),
        rounds(WeaponKind::Rifle, "60 balas de rifle", 70),
        rounds(WeaponKind::Sniper, "10 balas de francotirador", 150),
        rounds(WeaponKind::Launcher, "2 misiles", 220),
        line(Item::Vest, "Chaleco", (health.armor < 99.5).then_some(150), format!("tienes {:.0}", health.armor)),
        line(Item::FirstAid, "Botiquín", (health.hp < 99.5).then_some(50), format!("vida {:.0}", health.hp)),
    ]
}

/// Lo que se ve en el panel.
fn panel(title: &str, list: &[Line], row: usize, money: u32) -> String {
    let mut out = format!("{title}  -  tienes ${money}\n");
    for (i, l) in list.iter().enumerate() {
        let price = l.price.map_or("-".into(), |p| format!("${p}"));
        out += &format!("\n{} {:<20} {:>6}  {}", if i == row { ">" } else { " " }, l.name, price, l.note);
    }
    out + "\n\nFlechas: elegir - E: comprar"
}

#[derive(Component)]
struct ShopPanel;

pub struct ShopPlugin;

impl Plugin for ShopPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Counter>().add_systems(Startup, open_shops).add_systems(Update, (serve, crate::marker::pulse).run_if(crate::hud::not_paused));
    }
}

fn open_shops(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let shops = &crate::city::current().file.shops;
    for (shop, at, radius, letter, tint) in [(Shop::Garage, shops.garage, 4.2, 'T', GARAGE_TINT), (Shop::Guns, shops.guns, 1.6, 'A', GUNS_TINT)] {
        let Some(at) = at.map(|p| crate::city::spot(p, 0.02)) else { continue };
        let e = spawn_marker(&mut commands, &mut meshes, &mut materials, at, radius, Blip { letter, tint, guide: false });
        commands.entity(e).insert(shop);
    }
    if std::env::var_os("OC_HIDE_HUD").is_some() {
        return;
    }
    commands
        .spawn((Node { position_type: PositionType::Absolute, right: Val::Px(34.0), top: Val::Px(300.0), padding: UiRect::axes(Val::Px(16.0), Val::Px(12.0)), border_radius: BorderRadius::all(Val::Px(8.0)), ..default() }, BackgroundColor(Color::srgba(0.04, 0.06, 0.09, 0.86)), ZIndex(20), Visibility::Hidden, ShopPanel))
        .with_child((Text::new(""), TextFont { font_size: bevy::text::FontSize::Px(17.0), ..default() }, TextColor(Color::srgb(0.96, 0.96, 0.93))));
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn serve(
    keys: Res<ButtonInput<KeyCode>>,
    mut commands: Commands,
    mut counter: ResMut<Counter>,
    (mut wallet, mut ammo, mut health): (ResMut<Wallet>, ResMut<Ammo>, ResMut<PlayerHealth>),
    (driving, alert, chase): (Res<Driving>, Option<Res<Alert>>, Option<Res<Chase>>),
    shops: Query<(&Shop, &Marker, &Transform)>,
    player: Query<&Transform, With<PlayerCharacter>>,
    mut cars: Query<(&Transform, &Vehicle, &mut VehicleSpec, &mut VehicleDamage, Option<&Punctured>, Option<&Tuned>), Without<Wreck>>,
    (children, own): (Query<&Children>, Query<&OwnMesh>),
    mut ui: Query<(&mut Visibility, &Children), With<ShopPanel>>,
    mut texts: Query<&mut Text>,
    bank: Option<Res<crate::sound::SoundBank>>,
    mut notice: MessageWriter<Notice>,
) {
    let mut car = driving.0.and_then(|e| Some((e, cars.get_mut(e).ok()?)));
    let at = car.as_ref().map(|(_, c)| c.0.translation).or_else(|| player.single().ok().map(|t| t.translation));
    let here = at.and_then(|p| shops.iter().find(|(_, m, t)| m.holds(t, p)).map(|(s, ..)| *s));
    let watched = alert.is_some_and(|a| a.0.level > 0) && chase.is_some_and(|c| c.seen);
    // Lista de lo que hay, o por qué no se atiende.
    let (list, message) = match (here, &car) {
        (None, _) => (Vec::new(), None),
        (Some(_), _) if watched => (Vec::new(), Some("Cerrado: tienes a la policía encima")),
        (Some(Shop::Garage), Some((_, (_, v, spec, dmg, flat, tuned)))) if v.speed_ms.abs() < STOPPED_MS => {
            let (stock, parts) = tuned.map_or((flat.map_or(**spec, |f| f.whole()), Parts::default()), |t| (t.stock, t.parts));
            (garage_list(dmg.health, flat.is_some(), parts, &stock), None)
        }
        (Some(Shop::Garage), Some(_)) => (Vec::new(), Some("Taller: para el coche dentro del aro")),
        (Some(Shop::Garage), None) => (Vec::new(), Some("Taller: ven con un coche")),
        (Some(Shop::Guns), None) => (guns_list(&ammo, &health), None),
        (Some(Shop::Guns), Some(_)) => (Vec::new(), Some("Armería: baja del coche")),
    };
    let open = here.filter(|_| !list.is_empty());
    if counter.shop != open {
        (counter.shop, counter.row) = (open, 0);
    }
    if open.is_some() {
        let n = list.len();
        if keys.just_pressed(KeyCode::ArrowDown) {
            counter.row = (counter.row + 1) % n;
        }
        if keys.just_pressed(KeyCode::ArrowUp) {
            counter.row = (counter.row + n - 1) % n;
        }
        counter.row = counter.row.min(n - 1);
        if keys.just_pressed(KeyCode::KeyE) {
            let l = &list[counter.row];
            match l.price {
                None => {
                    notice.write(Notice(format!("{}: {}", l.name, l.note)));
                }
                Some(p) if p > wallet.0 => {
                    notice.write(Notice(format!("Te faltan ${} para {}", p - wallet.0, l.name.to_lowercase())));
                }
                Some(p) => {
                    wallet.0 -= p;
                    notice.write(Notice(format!("{}: -${p}", l.name)));
                    if let Some(bank) = &bank {
                        bank.play_coins(&mut commands);
                    }
                    match l.item {
                        Item::Gun(kind) => ammo.give(kind, match kind {
                            WeaponKind::Rifle => 90,
                            WeaponKind::Sniper => 15,
                            WeaponKind::Launcher => 4,
                            WeaponKind::Pistol => 4,
                        }),
                        Item::Rounds(kind) => ammo.give(kind, match kind {
                            WeaponKind::Pistol => 24,
                            WeaponKind::Rifle => 60,
                            WeaponKind::Sniper => 10,
                            WeaponKind::Launcher => 2,
                        }),
                        Item::Vest => health.armor = 100.0,
                        Item::FirstAid => health.hp = 100.0,
                        item => {
                            if let Some((e, (_, _, spec, dmg, flat, tuned))) = &mut car {
                                work_on(&mut commands, *e, item, spec, dmg, flat.copied(), tuned.copied());
                                if item == Item::Repair {
                                    unbend(&mut commands, *e, &children, &own);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let Ok((mut vis, kids)) = ui.single_mut() else { return };
    let want = match (open, message) {
        (Some(s), _) => panel(if s == Shop::Garage { "TALLER" } else { "ARMERÍA" }, &list, counter.row, wallet.0),
        (None, Some(m)) => m.into(),
        _ => String::new(),
    };
    vis.set_if_neq(if want.is_empty() { Visibility::Hidden } else { Visibility::Inherited });
    if let Some(mut t) = kids.first().and_then(|k| texts.get_mut(*k).ok())
        && t.0 != want
    {
        t.0 = want;
    }
}

/// Trabajo del taller en el coche `e`.
fn work_on(commands: &mut Commands, e: Entity, item: Item, spec: &mut VehicleSpec, dmg: &mut VehicleDamage, flat: Option<Punctured>, tuned: Option<Tuned>) {
    let whole = flat.map_or(*spec, |f| f.whole());
    let mut t = tuned.unwrap_or(Tuned { stock: whole, parts: Parts::default() });
    match item {
        Item::Repair => return dmg.repair(),
        Item::Tyres => {
            commands.entity(e).remove::<Punctured>();
            *spec = whole;
            return;
        }
        Item::Engine => t.parts.engine += 1,
        Item::Grip => t.parts.tyres += 1,
        Item::Armour => t.parts.armour += 1,
        Item::Nitro => t.parts.nitro += 1,
        _ => return,
    }
    fit(commands, e, t, spec, dmg, flat.is_some());
}

/// Monta las mejoras de `t` en el coche `e`, con las ruedas como estén.
pub fn fit(commands: &mut Commands, e: Entity, t: Tuned, spec: &mut VehicleSpec, dmg: &mut VehicleDamage, flat: bool) {
    let whole = t.parts.fit(t.stock);
    *spec = if flat { flat_tyres(whole) } else { whole };
    dmg.armour = t.parts.armour_share();
    commands.entity(e).insert(t);
    if flat {
        commands.entity(e).insert(Punctured::new(whole));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn garage() -> Vec3 {
        crate::city::spot(crate::city::current().file.shops.garage.expect("taller"), 0.02)
    }

    fn guns() -> Vec3 {
        crate::city::spot(crate::city::current().file.shops.guns.expect("armería"), 0.02)
    }

    fn app(money: u32) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default(), bevy::mesh::MeshPlugin))
            .init_asset::<StandardMaterial>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Driving>()
            .init_resource::<PlayerHealth>()
            .insert_resource(Ammo::starting())
            .insert_resource(Wallet(money))
            .add_message::<Notice>()
            .add_plugins(ShopPlugin);
        app
    }

    fn press(app: &mut App, key: KeyCode) {
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(key);
        app.update();
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(key);
        keys.clear();
    }

    #[test]
    fn the_garage_repairs_and_upgrades_for_money() {
        let mut app = app(1000);
        let mut dmg = VehicleDamage::default();
        dmg.hurt(0.5);
        let sport = VehicleSpec::SPORT;
        let car = app.world_mut().spawn((sport, Vehicle::default(), dmg, Transform::from_translation(garage().with_y(0.85)))).id();
        app.insert_resource(Driving(Some(car)));
        app.update();
        assert_eq!(app.world().resource::<Counter>().shop, Some(Shop::Garage));
        press(&mut app, KeyCode::KeyE);
        assert_eq!(app.world().get::<VehicleDamage>(car).unwrap().health, 1.0);
        let left = 1000 - repair_price(0.5).unwrap();
        assert_eq!(app.world().resource::<Wallet>().0, left);
        // Motor: dos renglones más abajo.
        press(&mut app, KeyCode::ArrowDown);
        press(&mut app, KeyCode::ArrowDown);
        press(&mut app, KeyCode::KeyE);
        let spec = *app.world().get::<VehicleSpec>(car).unwrap();
        assert!(spec.max_speed_ms > sport.max_speed_ms && spec.drive_ms2 > sport.drive_ms2);
        assert_eq!(app.world().resource::<Wallet>().0, left - 400);
        // El segundo nivel ya no se puede pagar: no cambia nada.
        press(&mut app, KeyCode::KeyE);
        assert_eq!(*app.world().get::<VehicleSpec>(car).unwrap(), spec);
        assert_eq!(app.world().resource::<Wallet>().0, left - 400);
    }

    #[test]
    fn new_tyres_undo_the_puncture_and_keep_the_upgrades() {
        let mut app = app(1000);
        let stock = VehicleSpec::SEDAN;
        let parts = Parts { engine: 2, ..default() };
        let whole = parts.fit(stock);
        let car = app.world_mut().spawn((flat_tyres(whole), Punctured::new(whole), Tuned { stock, parts }, Vehicle::default(), VehicleDamage::default(), Transform::from_translation(garage().with_y(0.85)))).id();
        app.insert_resource(Driving(Some(car)));
        app.update();
        press(&mut app, KeyCode::ArrowDown);
        press(&mut app, KeyCode::KeyE);
        assert!(app.world().get::<Punctured>(car).is_none());
        assert_eq!(*app.world().get::<VehicleSpec>(car).unwrap(), whole);
        assert_eq!(app.world().resource::<Wallet>().0, 920);
    }

    #[test]
    fn the_gun_shop_sells_on_foot_only() {
        let mut app = app(560);
        app.world_mut().spawn((PlayerCharacter, Transform::from_translation(guns().with_y(1.0))));
        app.update();
        assert_eq!(app.world().resource::<Counter>().shop, Some(Shop::Guns));
        press(&mut app, KeyCode::KeyE);
        let ammo = *app.world().resource::<Ammo>();
        assert!(ammo.owned[WeaponKind::Rifle.index()]);
        assert_eq!(ammo.mag[1] + ammo.reserve[1], 90);
        assert_eq!(app.world().resource::<Wallet>().0, 60);
        press(&mut app, KeyCode::KeyE);
        assert_eq!(app.world().resource::<Wallet>().0, 60, "lo que ya tienes no se cobra");
    }

    #[test]
    fn prices_follow_the_damage() {
        assert_eq!(repair_price(1.0), None);
        assert!(repair_price(0.9) < repair_price(0.2));
        assert!(Parts { armour: 3, ..default() }.armour_share() < 0.6);
    }

    #[test]
    fn the_gun_shop_sells_the_sniper_and_its_rounds() {
        let mut app = app(1_100);
        app.world_mut().spawn((PlayerCharacter, Transform::from_translation(guns().with_y(1.0))));
        app.update();
        assert_eq!(app.world().resource::<Counter>().shop, Some(Shop::Guns));
        // Orden de la armería: rifle, francotirador, lanzamisiles...
        press(&mut app, KeyCode::ArrowDown);
        press(&mut app, KeyCode::KeyE);
        let ammo = *app.world().resource::<Ammo>();
        assert!(ammo.owned[WeaponKind::Sniper.index()]);
        assert_eq!(
            ammo.mag[WeaponKind::Sniper.index()] + ammo.reserve[WeaponKind::Sniper.index()],
            15
        );
        assert_eq!(app.world().resource::<Wallet>().0, 200);
        // Munición de francotirador: fila 5 (4 flechas abajo desde la 1).
        for _ in 0..4 {
            press(&mut app, KeyCode::ArrowDown);
        }
        press(&mut app, KeyCode::KeyE);
        let ammo = *app.world().resource::<Ammo>();
        assert_eq!(
            ammo.mag[WeaponKind::Sniper.index()] + ammo.reserve[WeaponKind::Sniper.index()],
            25
        );
        assert_eq!(app.world().resource::<Wallet>().0, 50);
        // Sin dinero para más: no se cobra.
        press(&mut app, KeyCode::KeyE);
        assert_eq!(app.world().resource::<Wallet>().0, 50);
    }
}
