//! La interfaz: a la izquierda los coches, a la derecha lo que se puede cambiar y abajo lo que hace.

use crate::blender::{source, Workshop};
use crate::camera::{MainCamera, Mode, Rig};
use crate::car::{first_tint, Current, Notice, Order};
use crate::cars::{paint, Drives, MAX_FREQUENCY, OWN_PAINT, PAINTS};
use crate::controls::{style_name, Clock};
use crate::effects::Loudness;
use crate::meter::{Kind, Meter, Sample, Sheet, Trial, KEPT, RATE};
use crate::models::{Garage, PIECES};
use crate::track::SPOTS;
use crate::tuning::{class, put, Tuning, FIELDS};
use crate::vehicle::{handling::HandlingStyle, RoadGrip, Vehicle};
use crate::view::View;
use bevy::camera::{visibility::RenderLayers, CameraOutputMode};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::render::render_resource::BlendState;
use bevy::window::WindowCloseRequested;
use bevy_egui::egui::{self, pos2, vec2, Align2, Color32, FontId, RichText, Stroke, Ui};
use bevy_egui::{EguiContexts, EguiGlobalSettings, EguiPrimaryContextPass, EguiTextureHandle, PrimaryEguiContext};
use std::collections::{HashMap, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Driving,
    Sheet,
    Model,
    Trials,
    View,
}

impl Tab {
    pub const ALL: [(Self, &'static str, &'static str); 5] = [(Self::Driving, "conduccion", "Conducción"), (Self::Sheet, "ficha", "Ficha"), (Self::Model, "modelo", "Modelo"), (Self::Trials, "ensayos", "Ensayos"), (Self::View, "ver", "Ver")];
}

/// Lo que la interfaz deja libre, y si se está escribiendo en ella.
#[derive(Resource)]
pub struct Screen {
    /// Hueco para la imagen, en puntos.
    pub view: Rect,
    /// El ratón está sobre la imagen.
    pub free: bool,
    pub typing: bool,
    pub hidden: bool,
    pub tab: Tab,
    /// Se ha pedido cerrar con cambios sin guardar.
    leaving: bool,
}

impl Default for Screen {
    fn default() -> Self {
        Self { view: Rect::new(0.0, 0.0, 1e5, 1e5), free: false, typing: false, hidden: false, tab: Tab::Driving, leaving: false }
    }
}

const INK: Color32 = Color32::from_rgb(232, 232, 228);
const DIM: Color32 = Color32::from_rgb(158, 158, 152);
const FAINT: Color32 = Color32::from_rgb(62, 62, 60);
const SURFACE: Color32 = Color32::from_rgb(26, 26, 25);
const BLUE: Color32 = Color32::from_rgb(0x39, 0x87, 0xe5);
const ORANGE: Color32 = Color32::from_rgb(0xd9, 0x59, 0x26);
/// Lo que está cambiado.
const EDITED: Color32 = Color32::from_rgb(250, 200, 90);
const BAD: Color32 = Color32::from_rgb(240, 110, 100);

pub struct PanelPlugin;

impl Plugin for PanelPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Screen>().add_plugins(bevy_egui::EguiPlugin::default()).add_systems(PreStartup, setup).add_systems(EguiPrimaryContextPass, draw);
    }
}

fn setup(mut commands: Commands, mut settings: ResMut<EguiGlobalSettings>) {
    settings.auto_create_primary_context = false;
    // Cámara aparte, encima de la del coche: esta ocupa siempre toda la ventana.
    commands.spawn((
        PrimaryEguiContext,
        Camera2d,
        RenderLayers::none(),
        Camera { order: 1, output_mode: CameraOutputMode::Write { blend_state: Some(BlendState::ALPHA_BLENDING), clear_color: ClearColorConfig::None }, clear_color: ClearColorConfig::Custom(Color::NONE), ..default() },
    ));
}

/// Lo que recuerda la interfaz entre fotogramas.
#[derive(Default)]
struct Memory {
    ready: bool,
    search: String,
    drives: Option<Drives>,
    only_changed: bool,
    /// Ajustes copiados de otro coche, y de cuál.
    clip: Option<(String, Tuning)>,
    tags: (usize, String),
    toast: Option<(String, f32)>,
    thumbs: HashMap<String, Option<(Handle<Image>, egui::TextureId)>>,
    /// El coche al que se ha llevado la lista.
    listed: Option<usize>,
}

#[derive(SystemParam)]
struct World<'w, 's> {
    garage: ResMut<'w, Garage>,
    current: ResMut<'w, Current>,
    screen: ResMut<'w, Screen>,
    view: ResMut<'w, View>,
    rig: ResMut<'w, Rig>,
    clock: ResMut<'w, Clock>,
    style: ResMut<'w, HandlingStyle>,
    road: ResMut<'w, RoadGrip>,
    trial: ResMut<'w, Trial>,
    shop: ResMut<'w, Workshop>,
    loudness: ResMut<'w, Loudness>,
    meter: Res<'w, Meter>,
    time: Res<'w, Time<Real>>,
    assets: Res<'w, AssetServer>,
    orders: MessageWriter<'w, Order>,
    closing: MessageReader<'w, 's, WindowCloseRequested>,
    exit: MessageWriter<'w, AppExit>,
    cars: Query<'w, 's, &'static Vehicle>,
    camera: Query<'w, 's, (&'static Camera, &'static GlobalTransform), With<MainCamera>>,
}

fn draw(mut contexts: EguiContexts, mut w: World, mut notices: MessageReader<Notice>, mut mem: Local<Memory>) -> Result {
    let ctx = contexts.ctx_mut()?.clone();
    if !mem.ready {
        mem.ready = true;
        dress(&ctx);
    }
    for n in notices.read() {
        info!("{}", n.0);
        mem.toast = Some((n.0.clone(), 3.5));
    }
    let whole = ctx.viewport_rect();
    let mut root = Ui::new(ctx.clone(), "todo".into(), egui::UiBuilder::new().layer_id(egui::LayerId::background()).max_rect(whole));
    let mut hole = whole;
    // Copias para no marcar como cambiado lo que solo se enseña.
    let mut view = w.view.clone();
    if !w.screen.hidden && !w.garage.cars.is_empty() {
        egui::Panel::left("coches").default_size(286.0).size_range(220.0..=460.0).show(&mut root, |ui| list(ui, &mut contexts, &mut w, &mut mem));
        egui::Panel::right("cambios").default_size(400.0).size_range(400.0..=600.0).show(&mut root, |ui| edit(ui, &mut w, &mut mem, &mut view));
        egui::Panel::bottom("medidas").exact_size(112.0).resizable(false).show(&mut root, |ui| strip(ui, &w));
        hole = root.available_rect_before_wrap();
    }
    if *w.view != view {
        *w.view = view;
    }

    let painter = ctx.layer_painter(egui::LayerId::background()).with_clip_rect(hole);
    if w.view.signs {
        signs(&painter, &w);
    }
    overlay(&painter, hole, &w, &mut mem);

    if w.closing.read().count() > 0 {
        w.screen.leaving = true;
    }
    if w.screen.leaving {
        leave(&ctx, &mut w, &mut mem);
    }

    let over = !w.screen.leaving && ctx.pointer_latest_pos().is_some_and(|p| hole.contains(p));
    let rect = Rect::new(hole.min.x, hole.min.y, hole.max.x, hole.max.y);
    let (free, typing) = (over && ctx.dragged_id().is_none(), ctx.egui_wants_keyboard_input());
    let s = &mut *w.screen;
    (s.view, s.free, s.typing) = (rect, free, typing || s.leaving);
    Ok(())
}

fn dress(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        s.visuals = egui::Visuals::dark();
        s.visuals.panel_fill = SURFACE;
        s.visuals.override_text_color = Some(INK);
        s.visuals.selection.bg_fill = Color32::from_rgb(38, 84, 140);
        s.spacing.item_spacing = vec2(7.0, 5.0);
        s.spacing.slider_width = 150.0;
        s.interaction.tooltip_delay = 0.25;
    });
}

// --- Coches ---

fn list(ui: &mut Ui, contexts: &mut EguiContexts, w: &mut World, mem: &mut Memory) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.heading("Coches");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("▶").on_hover_text("Siguiente (Av Pág)").clicked() {
                w.orders.write(Order::Step(1));
            }
            if ui.button("◀").on_hover_text("Anterior (Re Pág)").clicked() {
                w.orders.write(Order::Step(-1));
            }
        });
    });
    ui.add(egui::TextEdit::singleline(&mut mem.search).hint_text("Buscar por nombre, clase o etiqueta").desired_width(f32::INFINITY));
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt("clase").selected_text(mem.drives.map_or("Todas las clases", Drives::label)).width(130.0).show_ui(ui, |ui| {
            ui.selectable_value(&mut mem.drives, None, "Todas las clases");
            for d in Drives::ALL {
                ui.selectable_value(&mut mem.drives, Some(d), d.label());
            }
        });
        ui.checkbox(&mut mem.only_changed, "Ajustados").on_hover_text("Solo los que tienen ajustes de conducción o cambios sin guardar");
    });
    let shown: Vec<usize> = (0..w.garage.cars.len())
        .filter(|i| {
            let c = &w.garage.cars[*i];
            mem.drives.is_none_or(|d| d == c.file.drives) && (!mem.only_changed || c.changed() || !c.tuning.0.is_empty()) && c.matches(&mem.search)
        })
        .collect();
    let waiting = w.garage.cars.iter().filter(|c| c.changed()).count();
    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("{} de {}", shown.len(), w.garage.cars.len())).color(DIM).small());
        if waiting > 0 {
            ui.label(RichText::new(format!("{waiting} sin guardar")).color(EDITED).small());
        }
        if !w.garage.notes.is_empty() {
            ui.label(RichText::new(format!("{} avisos", w.garage.notes.len())).color(BAD).small()).on_hover_text(w.garage.notes.join("\n"));
        }
    });
    ui.separator();
    const ROW: f32 = 46.0;
    let mut area = egui::ScrollArea::vertical().auto_shrink(false);
    // Al cambiar de coche con el teclado, la lista lo sigue.
    if mem.listed != Some(w.current.index) {
        mem.listed = Some(w.current.index);
        if let Some(k) = shown.iter().position(|i| *i == w.current.index) {
            area = area.vertical_scroll_offset((k as f32 * (ROW + ui.spacing().item_spacing.y) - ui.available_height() / 2.0).max(0.0));
        }
    }
    area.show_rows(ui, ROW, shown.len(), |ui, rows| {
        for i in rows.map(|k| shown[k]) {
            let car = &w.garage.cars[i];
            let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), egui::Sense::click());
            let fill = if i == w.current.index { ui.visuals().selection.bg_fill } else if response.hovered() { Color32::from_rgb(44, 44, 43) } else { Color32::TRANSPARENT };
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, 4.0, fill);
            let picture = egui::Rect::from_min_size(rect.min + vec2(3.0, 3.0), vec2(71.0, 40.0));
            let thumb = mem.thumbs.entry(car.id.clone()).or_insert_with(|| {
                let file = format!("{}.png", car.id);
                crate::root().join(crate::PHOTOS).join(&file).is_file().then(|| {
                    let image: Handle<Image> = w.assets.load(format!("{}://{file}", crate::PHOTOS));
                    let id = contexts.add_image(EguiTextureHandle::Strong(image.clone()));
                    (image, id)
                })
            });
            match thumb {
                Some((image, id)) if w.assets.is_loaded(&*image) => painter.image(*id, picture, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE),
                _ => painter.rect_filled(picture, 3.0, FAINT),
            };
            let x = picture.right() + 8.0;
            let mut title = egui::text::LayoutJob::simple_singleline(car.file.name.clone(), FontId::proportional(13.5), INK);
            title.wrap = egui::text::TextWrapping::truncate_at_width(rect.right() - x - 18.0);
            painter.galley(pos2(x, rect.top() + 6.0), painter.layout_job(title), INK);
            let mut line = car.file.drives.label().to_string();
            if car.file.is_police() {
                line += " · policía";
            }
            if !car.tuning.0.is_empty() {
                let n = car.tuning.0.len();
                line += &format!(" · {n} ajuste{}", if n == 1 { "" } else { "s" });
            }
            painter.text(pos2(x, rect.top() + 32.0), Align2::LEFT_CENTER, line, FontId::proportional(11.5), if i == w.current.index { INK } else { DIM });
            if car.changed() {
                painter.circle_filled(pos2(rect.right() - 9.0, rect.center().y), 4.0, EDITED);
            }
            if response.on_hover_text(format!("{}\nlistos/{}", car.file.name, car.id)).clicked() && i != w.current.index {
                w.orders.write(Order::Pick(i));
                mem.listed = Some(i);
            }
        }
    });
}

// --- Cambios ---

/// Al cerrar: si queda algo sin guardar, se pregunta.
fn leave(ctx: &egui::Context, w: &mut World, mem: &mut Memory) {
    let left: Vec<usize> = (0..w.garage.cars.len()).filter(|&i| w.garage.cars[i].changed()).collect();
    if left.is_empty() {
        w.exit.write(AppExit::Success);
        return;
    }
    let answer = egui::Modal::new("salir".into()).show(ctx, |ui| {
        ui.set_width(380.0);
        ui.heading("Hay cambios sin guardar");
        ui.add_space(4.0);
        for &i in left.iter().take(8) {
            ui.label(&w.garage.cars[i].file.name);
        }
        if left.len() > 8 {
            ui.label(format!("y {} más", left.len() - 8));
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if ui.button("Guardar y salir").clicked() {
                let bad = left.iter().filter_map(|&i| w.garage.save(i).err().map(|e| format!("{}: {e}", w.garage.cars[i].id))).next();
                match bad {
                    None => drop(w.exit.write(AppExit::Success)),
                    Some(e) => {
                        mem.toast = Some((format!("No se ha guardado {e}"), 6.0));
                        w.screen.leaving = false;
                    }
                }
            }
            if ui.button("Salir sin guardar").clicked() {
                w.exit.write(AppExit::Success);
            }
            if ui.button("Volver").clicked() {
                w.screen.leaving = false;
            }
        });
    });
    if answer.should_close() {
        w.screen.leaving = false;
    }
}

fn edit(ui: &mut Ui, w: &mut World, mem: &mut Memory, view: &mut View) {
    let i = w.current.index;
    ui.add_space(6.0);
    let changed = w.garage.cars[i].changed();
    ui.horizontal(|ui| {
        ui.add(egui::Label::new(RichText::new(&w.garage.cars[i].file.name).heading()).truncate());
        if changed {
            ui.label(RichText::new("sin guardar").color(EDITED).small());
        }
    });
    ui.horizontal(|ui| {
        let ok = w.garage.cars[i].file.problems().is_empty();
        if ui.add_enabled(changed && ok, egui::Button::new("Guardar")).on_hover_text("Ctrl+S. Escribe la ficha y los ajustes en la carpeta del coche.").clicked() {
            w.orders.write(Order::Save);
        }
        if ui.add_enabled(changed, egui::Button::new("Deshacer cambios")).on_hover_text("Vuelve a lo último guardado").clicked() {
            let car = &mut w.garage.cars[i];
            (car.file, car.tuning) = (car.saved_file.clone(), car.saved_tuning.clone());
            mem.tags.0 = usize::MAX;
        }
    });
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        for (tab, _, label) in Tab::ALL {
            if ui.selectable_label(w.screen.tab == tab, label).clicked() {
                w.screen.tab = tab;
            }
        }
    });
    ui.separator();
    egui::ScrollArea::vertical().id_salt(w.screen.tab as usize).auto_shrink(false).show(ui, |ui| match w.screen.tab {
        Tab::Driving => driving(ui, w, mem),
        Tab::Sheet => sheet(ui, w, mem),
        Tab::Model => model(ui, w, view),
        Tab::Trials => trials(ui, w),
        Tab::View => viewing(ui, w, view),
    });
}

/// Nombre a la izquierda, siempre del mismo ancho para que los mandos queden en columna.
fn name(ui: &mut Ui, width: f32, text: impl Into<egui::WidgetText>) -> egui::Response {
    ui.allocate_ui_with_layout(vec2(width, 18.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_width(width);
        ui.add(egui::Label::new(text).truncate())
    })
    .inner
}

/// Renglón con nombre, mando y, si está cambiado, un botón para volver.
fn row(ui: &mut Ui, label: &str, edited: bool, help: &str, back: &str, add: impl FnOnce(&mut Ui) -> bool) -> (bool, bool) {
    ui.horizontal(|ui| {
        let text = RichText::new(label).color(if edited { EDITED } else { INK });
        name(ui, 132.0, text).on_hover_text(help);
        let changed = add(ui);
        let reset = edited && ui.small_button("↺").on_hover_text(back).clicked();
        (changed, reset)
    })
    .inner
}

fn driving(ui: &mut Ui, w: &mut World, mem: &mut Memory) {
    let i = w.current.index;
    ui.horizontal(|ui| {
        ui.label("Conducción");
        for s in [HandlingStyle::City, HandlingStyle::Classic] {
            if ui.selectable_label(*w.style == s, style_name(s)).on_hover_text("Tecla G. Las dos del juego; no es cosa de cada coche.").clicked() {
                *w.style = s;
            }
        }
    });
    let mut wet = 1.0 - w.road.0;
    ui.horizontal(|ui| {
        name(ui, 132.0, "Suelo mojado").on_hover_text("Agarre que se pierde. Tampoco es del coche: no se guarda.");
        if ui.add(egui::Slider::new(&mut wet, 0.0..=0.7).fixed_decimals(2)).changed() {
            w.road.0 = 1.0 - wet;
        }
    });
    ui.separator();

    let car = &mut w.garage.cars[i];
    let (stock, spec) = (car.stock(), car.spec());
    // En enteros: el mando redondea solo, y eso no es un cambio de quien lo mira.
    let shown = (spec.max_speed_ms * 3.6).round();
    let mut kmh = shown;
    let of_class = class(car.file.drives).max_speed_ms * 3.6;
    let (changed, reset) = row(ui, "Velocidad punta", car.file.top_kmh.is_some(), "Va en la ficha.", &format!("La de su clase: {of_class:.0} km/h"), |ui| ui.add(egui::Slider::new(&mut kmh, 5.0..=350.0).fixed_decimals(0).suffix(" km/h")).changed());
    if changed && kmh.round() != shown {
        car.file.top_kmh = Some(kmh.round() as u32);
    }
    if reset {
        car.file.top_kmh = None;
    }
    let mut group = "";
    for f in &FIELDS {
        if f.group != group {
            group = f.group;
            ui.add_space(4.0);
            ui.label(RichText::new(group).strong().color(DIM));
        }
        let mut value = (f.get)(&spec);
        let usual = (f.get)(&stock);
        let edited = car.tuning.0.contains_key(f.key);
        let (min, max) = f.range();
        let help = format!("{}\nDe su clase: {usual:.*}{}", f.help, f.decimals, f.unit);
        let (changed, reset) = row(ui, f.label, edited, &help, &format!("Volver a {usual:.*}{}", f.decimals, f.unit), |ui| {
            ui.add(egui::Slider::new(&mut value, min..=max).logarithmic(f.log).fixed_decimals(f.decimals).suffix(f.unit)).changed()
        });
        if changed {
            put(&mut car.tuning, f, &stock, value);
        }
        if reset {
            car.tuning.0.remove(f.key);
        }
    }
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        if ui.add_enabled(!car.tuning.0.is_empty(), egui::Button::new("Como en el juego")).on_hover_text("Quita todos los ajustes").clicked() {
            car.tuning.0.clear();
        }
        if ui.add_enabled(!car.tuning.0.is_empty(), egui::Button::new("Copiar ajustes")).clicked() {
            mem.clip = Some((car.file.name.clone(), car.tuning.clone()));
        }
        if let Some((from, t)) = &mem.clip
            && ui.button("Pegar ajustes").on_hover_text(format!("Los de {from}")).clicked()
        {
            car.tuning = t.clone();
        }
        if ui.button("Ejes como en el dibujo").on_hover_text("Pone las ruedas de la física donde están las del modelo. En el juego salen de una proporción del largo.").clicked() {
            let far = |f: fn(&Vec3) -> f32| car.model.wheels.iter().map(f).fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(x), b.max(x)));
            let (z, x) = (far(|w| w.z), far(|w| w.x));
            for (key, v) in [("batalla", z.1 - z.0), ("via", x.1 - x.0)] {
                if let Some(f) = crate::tuning::field(key).filter(|f| v >= f.range().0) {
                    put(&mut car.tuning, f, &stock, v);
                }
            }
        }
    });
    ui.add_space(4.0);
    ui.label(RichText::new("En amarillo, lo que se aparta de su clase. Se guarda en conduccion.toml. En el juego sale así la próxima vez que lo abras. Las patrullas no lo usan: corren según las estrellas.").color(DIM).small());
}

fn numbers(ui: &mut Ui, label: &str, help: &str, values: &mut [f32], speed: f64) {
    ui.horizontal(|ui| {
        name(ui, 104.0, label).on_hover_text(help);
        for v in values {
            ui.add(egui::DragValue::new(v).speed(speed).fixed_decimals(3).range(-6.0..=6.0));
        }
    });
}

fn sheet(ui: &mut Ui, w: &mut World, mem: &mut Memory) {
    let i = w.current.index;
    if mem.tags.0 != i {
        mem.tags = (i, w.garage.cars[i].file.tags.join(", "));
    }
    let car = &mut w.garage.cars[i];
    for p in car.file.problems() {
        ui.label(RichText::new(format!("⚠ {p}")).color(BAD));
    }
    egui::Grid::new("ficha").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
        ui.label("Nombre");
        ui.add(egui::TextEdit::singleline(&mut car.file.name).desired_width(236.0));
        ui.end_row();
        ui.label("Conduce como").on_hover_text("La clase: de ella salen su peso, su motor y su agarre");
        egui::ComboBox::from_id_salt("conduce").selected_text(car.file.drives.label()).show_ui(ui, |ui| {
            for d in Drives::ALL {
                ui.selectable_value(&mut car.file.drives, d, d.label());
            }
        });
        ui.end_row();
        ui.label("Etiquetas").on_hover_text("Separadas por comas. Dicen quién lo usa en el juego: policia, taxi, ambulancia…");
        if ui.add(egui::TextEdit::singleline(&mut mem.tags.1).desired_width(236.0)).changed() {
            car.file.tags = mem.tags.1.split(',').map(|t| t.trim().to_lowercase()).filter(|t| !t.is_empty()).collect();
        }
        ui.end_row();
        ui.label("Frecuencia").on_hover_text("Cuánto sale en el tráfico, de 0 (nunca) a 10, comparado con los de su clase");
        ui.add(egui::Slider::new(&mut car.file.frequency, 0..=MAX_FREQUENCY));
        ui.end_row();
        for (label, text) in [("Autor", &mut car.file.author), ("Licencia", &mut car.file.license), ("Procedencia", &mut car.file.provenance)] {
            ui.label(label);
            ui.add(egui::TextEdit::singleline(text).desired_width(236.0));
            ui.end_row();
        }
    });

    ui.separator();
    ui.label(RichText::new("Colores").strong().color(DIM)).on_hover_text("Con los que sale en la calle. Haz clic en uno para verlo puesto.");
    let mut remove = None;
    ui.horizontal_wrapped(|ui| {
        for (k, name) in car.file.paints.iter().enumerate() {
            let rgb = paint(name).unwrap_or([1.0, 0.0, 1.0]);
            let on = rgb == w.current.tint;
            let button = egui::Button::new(RichText::new(name).color(if rgb.iter().sum::<f32>() > 1.4 { Color32::BLACK } else { Color32::WHITE })).fill(color32(rgb)).stroke(if on { Stroke::new(2.0, EDITED) } else { Stroke::NONE });
            let r = ui.add(button).on_hover_text("Clic, verlo. Clic derecho, quitarlo de la ficha.");
            if r.clicked() {
                w.current.tint = rgb;
            }
            if r.secondary_clicked() {
                remove = Some(k);
            }
        }
        if car.file.paints.is_empty() {
            ui.label(RichText::new("Cualquiera de la calle").color(DIM));
        }
    });
    if let Some(k) = remove {
        car.file.paints.remove(k);
    }
    ui.horizontal(|ui| {
        ui.label("A la vista");
        let c = color32(w.current.tint);
        let mut rgb = [c.r(), c.g(), c.b()];
        if ui.color_edit_button_srgb(&mut rgb).changed() {
            w.current.tint = rgb.map(|v| v as f32 / 255.0);
        }
        let named = PAINTS.iter().find(|p| p.1 == w.current.tint).map(|p| p.0.to_string());
        let name = if w.current.tint == [1.0; 3] { OWN_PAINT.to_string() } else { named.unwrap_or_else(|| hex(w.current.tint)) };
        if ui.add_enabled(!car.file.paints.contains(&name), egui::Button::new("Añadir a la ficha")).clicked() {
            car.file.paints.push(name);
        }
        if ui.button("El de la ficha").clicked() {
            w.current.tint = first_tint(&car.file.paints);
        }
    });
    ui.horizontal_wrapped(|ui| {
        for (name, rgb) in PAINTS {
            if ui.add(egui::Button::new("   ").fill(color32(rgb))).on_hover_text(name).clicked() {
                w.current.tint = rgb;
            }
        }
        if ui.small_button(OWN_PAINT).on_hover_text("La chapa como viene en el modelo, sin teñir").clicked() {
            w.current.tint = [1.0; 3];
        }
    });

    ui.separator();
    if let Some(s) = &mut car.file.seat {
        ui.label(RichText::new("Puesto de conducción").strong().color(DIM)).on_hover_text("En metros desde el centro del coche, a 75 cm del suelo: a la derecha, arriba y hacia atrás. Se ve encendiendo «Puesto de conducción» en la pestaña Ver.");
        numbers(ui, "Cadera", "A la derecha, arriba y hacia atrás", &mut s.hip, 0.005);
        numbers(ui, "Volante", "Centro del aro", &mut s.wheel, 0.005);
        numbers(ui, "Subida del aro", "Hacia dónde sube el volante", &mut s.rim_up, 0.005);
        numbers(ui, "Pedales", "Alto y fondo de los tobillos", &mut s.pedals, 0.005);
        ui.horizontal(|ui| {
            for (label, help, v) in [("Espalda", "Lo que se echa hacia atrás (radianes)", &mut s.recline), ("Techo", "Alto del forro", &mut s.roof), ("Aro", "Radio del volante", &mut s.rim)] {
                ui.label(label).on_hover_text(help);
                ui.add(egui::DragValue::new(v).speed(0.005).fixed_decimals(3).range(-1.0..=4.0));
            }
        });
    } else if let Some(r) = &mut car.file.rider {
        ui.label(RichText::new("Quien va encima").strong().color(DIM));
        numbers(ui, "Cadera", "A la derecha, arriba y hacia atrás", &mut r.hip, 0.005);
        let [left, right] = &mut r.feet;
        numbers(ui, "Pie izquierdo", "Dónde pisa", left, 0.005);
        numbers(ui, "Pie derecho", "Dónde pisa", right, 0.005);
        if let Some([left, right]) = &mut r.hands {
            numbers(ui, "Mano izquierda", "Puño del manillar", left, 0.005);
            numbers(ui, "Mano derecha", "Puño del manillar", right, 0.005);
        }
        ui.checkbox(&mut r.sits, "Va sentado");
    } else {
        ui.label(RichText::new("No tiene puesto de conducción: en el juego no se ve a nadie al volante.").color(DIM));
    }
}

fn model(ui: &mut Ui, w: &mut World, view: &mut View) {
    let i = w.current.index;
    let car = &w.garage.cars[i];
    let (m, spec) = (&car.model, car.spec());
    let out = m.outside();
    let level = |ui: &mut Ui, view: &mut View| {
        ui.horizontal(|ui| {
            ui.label("Detalle").on_hover_text("En el juego cambia con la distancia: cerca hasta 18 m y medio hasta 55 m");
            for (k, label) in [(None, "Según distancia"), (Some(0), "Cerca"), (Some(1), "Medio"), (Some(2), "Lejos")] {
                ui.selectable_value(&mut view.detail, k, label);
            }
        });
    };
    level(ui, view);
    ui.horizontal_wrapped(|ui| {
        ui.label("Piezas").on_hover_text("Haz clic para esconder o enseñar cada una");
        for (k, piece) in PIECES.iter().enumerate() {
            let mut on = !view.hidden[k];
            if ui.toggle_value(&mut on, *piece).changed() {
                view.hidden[k] = !on;
            }
        }
    });
    ui.separator();
    let drawn = m.drawn();
    egui::Grid::new("modelo").num_columns(2).spacing([14.0, 4.0]).show(ui, |ui| {
        let mut line = |label: &str, value: String| {
            ui.label(RichText::new(label).color(DIM));
            ui.label(value);
            ui.end_row();
        };
        line("Chapa", format!("{:.2} m de largo, {:.2} de ancho, {:.2} de alto", out.z, out.x, out.y));
        if !car.convoy.links.is_empty() {
            let (lo, hi) = car.frame();
            line("Con lo que lleva", format!("{:.2} m de largo, en {} partes", hi.z - lo.z, car.parts.len() + 1));
        }
        line("Caja de choque", format!("{:.2} × {:.2} × {:.2} m", spec.size_m.z, spec.size_m.x, spec.size_m.y));
        line("Ruedas", format!("{}, de {:.0} cm de radio", m.wheels.len(), m.radius * 100.0));
        line("Triángulos de cerca", thousands(drawn[0]));
        line("A media distancia", thousands(drawn[1]));
        line("De lejos", thousands(drawn[2]));
        for (name, bytes) in &m.files {
            line(name, if *bytes > 1_000_000 { format!("{:.1} MB", *bytes as f64 / 1e6) } else { format!("{:.0} kB", (*bytes as f64 / 1e3).max(1.0)) });
        }
    });
    ui.separator();
    ui.label(RichText::new("Cambiar el modelo").strong().color(DIM));
    let id = car.id.clone();
    let have = source(&id).is_some();
    let mut fail = None;
    ui.horizontal_wrapped(|ui| {
        if ui.add_enabled(have, egui::Button::new("Abrir en Blender")).on_hover_text("El modelo aligerado. Guarda ahí mismo y luego pulsa «Rehacer».").clicked() {
            fail = w.shop.edit(&id).err();
        }
        let busy = w.shop.busy().map(|(id, s)| (id.to_string(), s));
        if ui.add_enabled(have && busy.is_none(), egui::Button::new("Rehacer desde Blender")).on_hover_text("Convierte el .blend y recarga el coche. Lo que había queda en la carpeta «copias».").clicked() {
            fail = w.shop.convert(&id).err();
        }
        if ui.button("Volver a cargar").on_hover_text("Lee otra vez los archivos del coche").clicked() {
            w.orders.write(Order::Reload);
        }
        if ui.button("Abrir carpeta").clicked() {
            fail = w.shop.open_folder(w.garage.dir.join(&id)).err();
        }
        if let Some((id, s)) = busy {
            ui.spinner();
            ui.label(format!("Rehaciendo {id}: {s:.0} s"));
        }
    });
    if let Some(e) = fail {
        w.shop.last = Some((id.clone(), Err(e)));
    }
    if !have {
        ui.label(RichText::new("De este coche solo tenemos los archivos del juego, no el .blend.").color(DIM));
    }
    match &w.shop.last {
        Some((id, Ok(said))) => drop(ui.label(RichText::new(format!("{id} rehecho. {said}")).color(DIM).small())),
        Some((id, Err(why))) => drop(ui.label(RichText::new(format!("⚠ {id}: {why}")).color(BAD).small())),
        None => {}
    }
}

fn trials(ui: &mut Ui, w: &mut World) {
    ui.label(RichText::new("El coche se conduce solo, siempre igual, para comparar un ajuste con otro. Escape lo para.").color(DIM));
    ui.horizontal_wrapped(|ui| {
        for (kind, _, label) in Kind::ALL {
            if ui.add_enabled(!w.trial.running(), egui::Button::new(label)).clicked() {
                w.trial.start([kind]);
            }
        }
        if ui.add_enabled(!w.trial.running(), egui::Button::new("Todo")).clicked() {
            w.trial.start(Kind::ALL.map(|k| k.0));
        }
        if w.trial.running() {
            if ui.button("Parar").clicked() {
                w.trial.stop();
            }
            ui.spinner();
        }
    });
    ui.separator();
    let id = &w.garage.cars[w.current.index].id;
    let empty = Default::default();
    let (now, before) = w.trial.results.get(id).unwrap_or(&empty);
    if *now == Sheet::default() {
        ui.label(RichText::new("Todavía no hay medidas de este coche.").color(DIM));
    } else {
        let sec = |v: Option<f32>| v.map_or("no llega".into(), |v| format!("{v:.2} s"));
        egui::Grid::new("ensayos").num_columns(3).striped(true).spacing([10.0, 6.0]).show(ui, |ui| {
            ui.label("");
            ui.label(RichText::new("Ahora").strong());
            ui.label(RichText::new(if *before == Sheet::default() { "" } else { "Antes" }).color(DIM));
            ui.end_row();
            let mut line = |label: &str, read: &dyn Fn(&Sheet) -> Option<String>| {
                let Some(value) = read(now) else { return };
                ui.label(RichText::new(label).color(DIM));
                ui.label(value);
                ui.label(RichText::new(read(before).unwrap_or_default()).color(DIM));
                ui.end_row();
            };
            for (k, label) in ["0 a 50 km/h", "0 a 100 km/h", "0 a 200 km/h"].into_iter().enumerate() {
                line(label, &|s| s.top_kmh.map(|_| sec(s.to[k])));
            }
            line("400 metros", &|s| s.quarter.map(|(t, v)| format!("{t:.2} s ({v:.0} km/h)")));
            line("Máxima en la recta", &|s| s.top_kmh.map(|v| format!("{v:.0} km/h")));
            line(&format!("Frenada desde {:.0} km/h", now.brake.map_or(100.0, |b| b.1)), &|s| s.brake.map(|(d, _)| format!("{d:.1} m")));
            line(&format!("Agarre a {:.0} km/h (radio)", now.corner.map_or(60.0, |c| c.2)), &|s| s.corner.map(|(g, r, _)| format!("{g:.2} g ({r:.0} m)")));
        });
    }
    ui.separator();
    ui.label(RichText::new("Conduciendo a mano").strong().color(DIM));
    ui.label(format!("Máxima: {:.0} km/h", w.meter.top_kmh));
    ui.label(format!("Último 0 a 100: {}", w.meter.to_100.map_or("—".into(), |t| format!("{t:.2} s"))));
}

fn viewing(ui: &mut Ui, w: &mut World, view: &mut View) {
    ui.label(RichText::new("Cámara").strong().color(DIM)).on_hover_text("Tecla V. Arrastra para girar y usa la rueda para acercar.");
    ui.horizontal_wrapped(|ui| {
        for (mode, _, label) in Mode::ALL {
            let r = ui.selectable_label(w.rig.mode == mode, label);
            let r = if mode == Mode::Free { r.on_hover_text("Con el botón derecho pulsado, WASD y Q/E la mueven; Mayús, más rápido") } else { r };
            if r.clicked() {
                w.rig.switch(mode);
            }
        }
    });
    ui.add_space(6.0);
    ui.label(RichText::new("Ir a").strong().color(DIM));
    ui.horizontal_wrapped(|ui| {
        for s in SPOTS {
            if ui.button(s.label).clicked() {
                w.orders.write(Order::Go(s.at, s.heading));
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        if ui.button("Enderezar").on_hover_text("Tecla R: lo pone sobre sus ruedas donde está").clicked() {
            w.orders.write(Order::Upright);
        }
        if ui.button("Quitar golpes").clicked() {
            w.orders.write(Order::Repair);
        }
        if ui.button("Recolocar conos y cajas").clicked() {
            w.orders.write(Order::Tidy);
        }
    });
    ui.add_space(6.0);
    ui.label(RichText::new("Encima del coche").strong().color(DIM));
    for (_, label, help, on) in view.switches() {
        ui.checkbox(on, label).on_hover_text(help);
    }
    ui.add_space(6.0);
    ui.label(RichText::new("Sonido").strong().color(DIM));
    ui.horizontal(|ui| {
        let mut now = *w.loudness;
        let mut percent = now.level * 100.0;
        if ui.add(egui::Slider::new(&mut percent, 0.0..=100.0).fixed_decimals(0).suffix(" %")).on_hover_text("Teclas + y −").changed() {
            now = Loudness { level: percent / 100.0, muted: false };
        }
        ui.checkbox(&mut now.muted, "Silencio").on_hover_text("Tecla M");
        w.loudness.set_if_neq(now);
    });
    ui.add_space(6.0);
    ui.label(RichText::new("Tiempo").strong().color(DIM));
    ui.horizontal_wrapped(|ui| {
        for (rate, label) in [(1.0, "Normal"), (0.5, "1/2"), (0.25, "1/4"), (0.1, "1/10")] {
            if ui.selectable_label(w.clock.rate == rate, label).clicked() {
                w.clock.rate = rate;
            }
        }
        let paused = w.clock.paused;
        if ui.selectable_label(paused, "Pausa").on_hover_text("Tecla P").clicked() {
            w.clock.paused = !paused;
        }
        if ui.add_enabled(paused, egui::Button::new("Un paso")).on_hover_text("Tecla punto: avanza un paso de física (1/64 s)").clicked() {
            w.clock.step = true;
        }
    });
    ui.add_space(6.0);
    egui::CollapsingHeader::new("Teclas").default_open(false).show(ui, |ui| {
        egui::Grid::new("teclas").num_columns(2).spacing([14.0, 3.0]).show(ui, |ui| {
            for (key, what) in [
                ("W S / ↑ ↓", "Gas; freno y marcha atrás"),
                ("A D / ← →", "Girar"),
                ("Espacio", "Freno de mano"),
                ("Mayús", "Nitro"),
                ("C", "Cámara lenta"),
                ("G", "Conducción de ciudad o clásica"),
                ("V", "Cambiar de cámara"),
                ("R", "Enderezar el coche"),
                ("Inicio", "Volver al centro, sin golpes"),
                ("Re Pág / Av Pág", "Coche anterior / siguiente"),
                ("P y punto", "Pausa y avanzar un paso"),
                ("M, + y −", "Silencio y volumen"),
                ("Ctrl+S", "Guardar el coche"),
                ("F1", "Esconder los paneles"),
            ] {
                ui.label(RichText::new(key).strong());
                ui.label(what);
                ui.end_row();
            }
        });
        ui.label(RichText::new("Con mando: gatillos, gas y freno; palanca izquierda, girar; A, freno de mano; X, nitro; Y, enderezar.").color(DIM).small());
    });
}

// --- Medidas ---

fn strip(ui: &mut Ui, w: &World) {
    let Some(v) = w.current.entity.and_then(|e| w.cars.get(e).ok()) else { return };
    let spec = w.garage.cars[w.current.index].spec();
    let rect = ui.available_rect_before_wrap().shrink2(vec2(4.0, 2.0));
    let p = ui.painter().clone();
    let small = FontId::proportional(11.5);
    // La velocidad, grande; debajo, vueltas y nitro.
    let x = rect.left();
    p.text(pos2(x + 78.0, rect.top() + 26.0), Align2::RIGHT_CENTER, format!("{:.0}", w.meter.now.kmh), FontId::proportional(42.0), INK);
    p.text(pos2(x + 84.0, rect.top() + 34.0), Align2::LEFT_CENTER, "km/h", small.clone(), DIM);
    let gear = match v.gear {
        g if g < 0 => "R".to_string(),
        g => format!("{g}ª"),
    };
    p.text(pos2(x + 84.0, rect.top() + 16.0), Align2::LEFT_CENTER, gear, FontId::proportional(17.0), INK);
    for (k, (label, value, color)) in [("Vueltas", v.rpm.min(1.05) / 1.05, BLUE), ("Nitro", v.nitro, ORANGE)].into_iter().enumerate() {
        let y = rect.top() + 60.0 + 20.0 * k as f32;
        p.text(pos2(x, y), Align2::LEFT_CENTER, label, small.clone(), DIM);
        let bar = egui::Rect::from_min_size(pos2(x + 50.0, y - 4.0), vec2(82.0, 8.0));
        p.rect_filled(bar, 3.0, FAINT);
        p.rect_filled(egui::Rect::from_min_size(bar.min, vec2(bar.width() * value.clamp(0.0, 1.0), 8.0)), 3.0, color);
    }
    let left = x + 156.0;
    let text = 118.0;
    let wide = ((rect.right() - left - text - 36.0) / 2.0).max(60.0);
    let most = w.meter.samples.iter().map(|s| s.kmh).fold(0.0, f32::max);
    let top = ((most / 50.0).ceil() * 50.0).max(50.0);
    let area = |x: f32| egui::Rect::from_min_size(pos2(x, rect.top() + 16.0), vec2(wide, rect.height() - 20.0));
    chart(ui, area(left), "Velocidad (km/h), últimos 15 s", &w.meter.samples, (0.0, top), 0, &[("", BLUE, |s| s.kmh)]);
    let most = w.meter.samples.iter().map(|s| s.long.abs().max(s.side.abs())).fold(0.0, f32::max);
    let top = most.ceil().clamp(1.0, 6.0);
    chart(ui, area(left + wide + 36.0), "Aceleración (g)", &w.meter.samples, (-top, top), 2, &[("a lo largo", BLUE, |s| s.long), ("de lado", ORANGE, |s| s.side)]);
    // Estado, en palabras.
    let x = rect.right() - text + 12.0;
    let slip = v.slip_ms.atan2(v.speed_ms.abs().max(0.1)).to_degrees();
    let lines = [
        format!("Volante {:.0}°", v.steer_angle.to_degrees()),
        if v.drift > 0.05 { format!("Derrape {:.0} %, {slip:.0}°", v.drift * 100.0) } else { "Sin derrape".into() },
        if v.skidding { "Patina".into() } else { "Agarra".into() },
        format!("{} ruedas en el suelo", v.grounded.iter().filter(|g| **g).count()),
        format!("Punta {:.0} km/h", spec.max_speed_ms * 3.6),
    ];
    for (k, l) in lines.iter().enumerate() {
        p.text(pos2(x, rect.top() + 12.0 + 18.0 * k as f32), Align2::LEFT_CENTER, l, small.clone(), INK);
    }
}

type Series<'a> = (&'a str, Color32, fn(&Sample) -> f32);

/// Línea en el tiempo. Al pasar el ratón dice el valor de ese momento.
fn chart(ui: &mut Ui, rect: egui::Rect, title: &str, samples: &VecDeque<Sample>, (lo, hi): (f32, f32), decimals: usize, series: &[Series]) {
    let small = FontId::proportional(11.0);
    let p = ui.painter().clone();
    let mut x = p.text(rect.left_top() - vec2(0.0, 9.0), Align2::LEFT_CENTER, title, small.clone(), DIM).right() + 12.0;
    if series.len() > 1 {
        for (label, color, _) in series {
            p.line_segment([pos2(x, rect.top() - 9.0), pos2(x + 12.0, rect.top() - 9.0)], Stroke::new(2.0, *color));
            x = p.text(pos2(x + 16.0, rect.top() - 9.0), Align2::LEFT_CENTER, *label, small.clone(), INK).right() + 10.0;
        }
    }
    let plot = egui::Rect::from_min_max(rect.min, rect.max - vec2(30.0, 2.0));
    let y = |v: f32| egui::remap_clamp(v, lo..=hi, plot.bottom()..=plot.top());
    for v in [lo, (lo + hi) / 2.0, hi] {
        p.line_segment([pos2(plot.left(), y(v)), pos2(plot.right(), y(v))], Stroke::new(1.0, FAINT));
        p.text(pos2(plot.right() + 5.0, y(v)), Align2::LEFT_CENTER, format!("{v:.0}"), small.clone(), DIM);
    }
    let step = plot.width() / (KEPT - 1) as f32;
    let first = plot.right() - step * (samples.len().max(1) - 1) as f32;
    for (_, color, read) in series {
        p.add(egui::Shape::line(samples.iter().enumerate().map(|(k, s)| pos2(first + step * k as f32, y(read(s)))).collect(), Stroke::new(2.0, *color)));
    }
    let hover = ui.interact(plot, ui.id().with(title), egui::Sense::hover());
    if let Some(at) = hover.hover_pos().filter(|_| !samples.is_empty()) {
        let k = (((at.x - first) / step).round().max(0.0) as usize).min(samples.len() - 1);
        let x = first + step * k as f32;
        p.line_segment([pos2(x, plot.top()), pos2(x, plot.bottom())], Stroke::new(1.0, DIM));
        let ago = (samples.len() - 1 - k) as f32 / RATE;
        let mut tip = format!("Hace {ago:.1} s");
        for (label, color, read) in series {
            let v = read(&samples[k]);
            p.circle(pos2(x, y(v)), 4.0, *color, Stroke::new(2.0, SURFACE));
            tip += &format!("\n{v:.decimals$}{}", if label.is_empty() { String::new() } else { format!(" {label}") });
        }
        hover.on_hover_text_at_pointer(tip);
    }
}

// --- Sobre la imagen ---

fn signs(p: &egui::Painter, w: &World) {
    let Ok((camera, at)) = w.camera.single() else { return };
    let write = |world: Vec3, text: &str, near: f32, far: f32| {
        let distance = at.translation().distance(world);
        if !(near..far).contains(&distance) {
            return;
        }
        let Ok(q) = camera.world_to_viewport(at, world) else { return };
        let q = pos2(q.x, q.y);
        let fade = (1.0 - (distance - far * 0.7) / (far * 0.3)).clamp(0.0, 1.0);
        let galley = p.layout_no_wrap(text.into(), FontId::proportional(13.0), Color32::from_white_alpha((235.0 * fade) as u8));
        let rect = egui::Rect::from_center_size(q, galley.size()).expand2(vec2(6.0, 2.0));
        p.rect_filled(rect, 4.0, Color32::from_black_alpha((120.0 * fade) as u8));
        p.galley(rect.min + vec2(6.0, 2.0), galley, INK);
    };
    for s in SPOTS.iter().filter(|s| s.key != "centro") {
        write(s.sign + Vec3::Y * 0.6, s.label, 12.0, 260.0);
    }
    for i in 1..=9 {
        let z = crate::track::STRAIGHT_START.z - 3.0 - 100.0 * i as f32;
        write(Vec3::new(8.0, 0.4, z), &format!("{} m", 100 * i), 6.0, 160.0);
    }
}

fn overlay(p: &egui::Painter, hole: egui::Rect, w: &World, mem: &mut Memory) {
    let say = |at: egui::Pos2, anchor: Align2, text: &str, size: f32, color: Color32| {
        let galley = p.layout_no_wrap(text.into(), FontId::proportional(size), color);
        let rect = anchor.anchor_size(at, galley.size() + vec2(20.0, 10.0));
        p.rect_filled(rect, 6.0, Color32::from_rgba_unmultiplied(20, 20, 20, 205));
        p.galley(rect.min + vec2(10.0, 5.0), galley, color);
    };
    let top = pos2(hole.center().x, hole.top() + 14.0);
    if w.garage.cars.is_empty() {
        say(hole.center(), Align2::CENTER_CENTER, &format!("No hay ningún coche en {}", w.garage.dir.display()), 18.0, INK);
    } else if w.current.failed {
        say(top, Align2::CENTER_TOP, "No se ha podido cargar este coche", 15.0, BAD);
    } else if !w.current.ready {
        say(top, Align2::CENTER_TOP, "Cargando…", 15.0, INK);
    } else if let Some((text, left)) = &mut mem.toast {
        *left -= w.time.delta_secs();
        say(top, Align2::CENTER_TOP, text, 15.0, INK);
        if *left <= 0.0 {
            mem.toast = None;
        }
    } else if let Some(kind) = w.trial.doing() {
        let label = Kind::ALL.iter().find(|k| k.0 == kind).map_or("", |k| k.2);
        say(top, Align2::CENTER_TOP, &format!("Ensayo: {label}. Escape lo para"), 15.0, INK);
    }
    let mut state = Vec::new();
    if w.clock.paused {
        state.push("En pausa (P)".to_string());
    }
    if w.clock.rate != 1.0 {
        state.push(format!("Tiempo a {}", w.clock.rate));
    }
    if w.road.0 < 1.0 {
        state.push("Suelo mojado".into());
    }
    if !state.is_empty() {
        say(hole.left_top() + vec2(12.0, 12.0), Align2::LEFT_TOP, &state.join(" · "), 13.0, EDITED);
    }
    if w.screen.hidden {
        say(hole.left_bottom() + vec2(12.0, -12.0), Align2::LEFT_BOTTOM, &format!("{:.0} km/h", w.meter.now.kmh), 24.0, INK);
    }
}

fn color32([r, g, b]: [f32; 3]) -> Color32 {
    Color32::from_rgb((r * 255.0).round() as u8, (g * 255.0).round() as u8, (b * 255.0).round() as u8)
}

fn hex(c: [f32; 3]) -> String {
    let c = color32(c);
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

/// 70224 -> «70 224», con un espacio fino.
fn thousands(n: usize) -> String {
    let s = n.to_string();
    s.char_indices().flat_map(|(i, c)| ((i > 0 && (s.len() - i) % 3 == 0).then_some('\u{202f}')).into_iter().chain([c])).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_colours_are_written_well() {
        assert_eq!([thousands(7), thousands(123), thousands(70224), thousands(1234567)], ["7", "123", "70\u{202f}224", "1\u{202f}234\u{202f}567"]);
        assert_eq!(hex([1.0, 0.0, 0.2]), "#ff0033");
        assert_eq!(paint(&hex([0.2, 0.4, 0.6])).map(hex).unwrap(), "#336699");
    }
}
