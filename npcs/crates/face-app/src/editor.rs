//! The window: one face to edit, or a gallery to pick from.

use std::path::PathBuf;

use bevy::prelude::*;
use bevy::tasks::{IoTaskPool, Task, block_on, poll_once};
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass, EguiTextureHandle, egui};
use bevy_face::body_core::{Garment, GarmentKind};
use bevy_face::face_core::{MAX_AGE, MIN_AGE, Randomizer};
use bevy_face::{
    Camera as Viewpoint, Clothes, Expression, Extra, FacePlugin, Feature, Garments, Gaze, Kit,
    Lighting, Measure, Muscles, Portrait, Portraits, Pose, Presentation, Profile, Rgb, Stance,
    Team, Trait,
};

use closet::Closet;

use crate::batch::random_profile;
use crate::files::{file_name, parse_codes, save_png};

const PREVIEW: u32 = 768;
const THUMBNAIL: u32 = 256;
const GALLERY: usize = 24;

const PRESENTATIONS: [(Presentation, &str); 3] = [
    (Presentation::Masculine, "Masculine"),
    (Presentation::Feminine, "Feminine"),
    (Presentation::Neutral, "Neutral"),
];
pub fn run() {
    let window = Window {
        title: "Face generator".into(),
        ..default()
    };
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(window),
            ..default()
        }))
        .add_plugins((EguiPlugin::default(), FacePlugin))
        .insert_resource(ClearColor(Color::srgb(0.1, 0.1, 0.11)))
        .init_resource::<Editor>()
        .add_systems(
            Startup,
            |mut commands: Commands, mut portraits: ResMut<Portraits>, editor: Res<Editor>| {
                commands.spawn(Camera2d);
                portraits.stock(editor.closet.garments().iter().cloned());
            },
        )
        .add_systems(Update, (keep_preview, save_pictures))
        .add_systems(EguiPrimaryContextPass, show)
        .run();
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Editor,
    Gallery,
    Team,
}

/// A picture on its way to a file.
enum Saving {
    Drawing(Handle<Image>, PathBuf),
    Writing(Task<Result<PathBuf, String>>),
}

#[derive(Resource)]
struct Editor {
    page: Page,
    /// Garments made elsewhere, in the order that the portraits know them.
    closet: Closet,
    random: Randomizer,
    portrait: Portrait,
    preview: Option<Handle<Image>>,
    /// Contents of the code box.
    code: String,
    gallery: Vec<(Profile, Handle<Image>)>,
    /// The squad of the team page, and how to make another.
    squad: Vec<(Profile, Handle<Image>)>,
    team: Team,
    /// Colors chosen for the team instead of its own.
    team_kit: Option<Kit>,
    /// Show the whole players.
    team_bodies: bool,
    /// Contents of the box with codes for the gallery.
    codes: String,
    save_size: u32,
    folder: String,
    saving: Vec<Saving>,
    message: String,
}

impl Default for Editor {
    fn default() -> Self {
        let seed = std::time::UNIX_EPOCH
            .elapsed()
            .map_or(1, |time| time.as_millis() as u32);
        let mut random = Randomizer::new(seed);
        let profile = random_profile(&mut random);
        // One broken sheet is no reason not to open.
        let (closet, message) = match Closet::open() {
            Ok(closet) => (closet, String::new()),
            Err(error) => (Closet::default(), format!("No garments: {error}")),
        };
        Self {
            page: Page::Editor,
            closet,
            random,
            portrait: Portrait::new(profile).sized(PREVIEW, PREVIEW),
            preview: None,
            code: profile.to_string(),
            gallery: Vec::new(),
            squad: Vec::new(),
            team: Team::new(seed, Presentation::Masculine),
            team_kit: None,
            team_bodies: true,
            codes: String::new(),
            save_size: 1024,
            folder: "portraits".into(),
            saving: Vec::new(),
            message,
        }
    }
}

impl Editor {
    /// Show another face; the camera stays.
    fn open(&mut self, profile: Profile) {
        let usual = Portrait::new(profile).from_camera(self.portrait.camera);
        self.portrait.expression = usual.expression;
        self.portrait.gaze = usual.gaze;
        if let Some(stance) = &mut self.portrait.stance {
            stance.clothes = Clothes::usual(&profile);
        }
        self.edit(profile);
        self.page = Page::Editor;
    }

    /// Open the face of the code box.
    fn load_code(&mut self) {
        match self.code.trim().parse::<Profile>() {
            Ok(profile) => {
                self.open(profile);
                self.message.clear();
            }
            Err(error) => self.message = format!("This code does not work: {error}"),
        }
    }

    fn edit(&mut self, profile: Profile) {
        self.portrait.profile = profile;
        self.code = profile.to_string();
    }

    /// Write the codes of the squad to a file that [`Self::load_code`] and the
    /// gallery can read.
    fn save_team(&mut self) {
        let codes: String = (self.squad.iter())
            .map(|(profile, _)| format!("{profile}\n"))
            .collect();
        let folder = PathBuf::from(&self.folder);
        let path = folder.join(format!("team-{}.txt", self.team.seed));
        let written = std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(&path, codes));
        self.message = match written {
            Ok(()) => format!("Saved {}", path.display()),
            Err(error) => format!("Cannot save {}: {error}", path.display()),
        };
    }
}

/// Ask for pictures of other faces in the place of some.
fn fill(
    shown: &mut Vec<(Profile, Handle<Image>)>,
    wanted: Vec<Portrait>,
    portraits: &mut Portraits,
    images: &mut Assets<Image>,
    textures: &mut EguiContexts,
) {
    for (_, image) in shown.drain(..) {
        textures.remove_image(&image);
    }
    let pictures = (wanted.into_iter())
        .map(|portrait| (portrait.profile, portraits.request(images, portrait)));
    shown.extend(pictures);
}

/// Take the preview again whenever something changed.
fn keep_preview(
    mut editor: ResMut<Editor>,
    mut portraits: ResMut<Portraits>,
    mut images: ResMut<Assets<Image>>,
    mut shown: Local<Option<Portrait>>,
) {
    let portrait = editor.portrait;
    if *shown == Some(portrait) {
        return;
    }
    *shown = Some(portrait);
    match &editor.preview {
        Some(preview) => {
            portraits.update(preview, portrait);
        }
        None => editor.preview = Some(portraits.request_live(&mut images, portrait)),
    }
}

fn save_pictures(
    mut editor: ResMut<Editor>,
    portraits: Res<Portraits>,
    images: Res<Assets<Image>>,
) {
    if editor.saving.is_empty() {
        return;
    }
    let mut message = None;
    let mut waiting = Vec::new();
    for saving in std::mem::take(&mut editor.saving) {
        match saving {
            Saving::Drawing(image, path) if portraits.is_pending(&image) => {
                waiting.push(Saving::Drawing(image, path));
            }
            Saving::Drawing(image, path) => {
                let Some(image) = images.get(&image) else {
                    continue;
                };
                let (width, height) = (image.width(), image.height());
                let Some(pixels) = image.data.clone() else {
                    continue;
                };
                waiting.push(Saving::Writing(IoTaskPool::get().spawn(async move {
                    match save_png(&path, width, height, &pixels) {
                        Ok(()) => Ok(path),
                        Err(error) => Err(format!("Cannot save {}: {error}", path.display())),
                    }
                })));
            }
            Saving::Writing(mut task) => match block_on(poll_once(&mut task)) {
                None => waiting.push(Saving::Writing(task)),
                Some(Ok(path)) => message = Some(format!("Saved {}", path.display())),
                Some(Err(error)) => message = Some(error),
            },
        }
    }
    editor.saving = waiting;
    if let Some(message) = message {
        editor.message = message;
    }
}

fn show(
    mut contexts: EguiContexts,
    mut editor: ResMut<Editor>,
    mut portraits: ResMut<Portraits>,
    mut images: ResMut<Assets<Image>>,
) -> Result {
    let context = contexts.ctx_mut()?.clone();
    let editor = &mut *editor;
    let mut screen = egui::Ui::new(
        context.clone(),
        "screen".into(),
        egui::UiBuilder::new()
            .layer_id(egui::LayerId::background())
            .max_rect(context.viewport_rect()),
    );
    egui::Panel::top("pages").show(&mut screen, |ui| {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut editor.page, Page::Editor, "Editor");
            ui.selectable_value(&mut editor.page, Page::Gallery, "Gallery");
            ui.selectable_value(&mut editor.page, Page::Team, "Team");
            ui.separator();
            ui.label(&editor.message);
        });
    });
    match editor.page {
        Page::Editor => {
            egui::Panel::right("traits")
                .default_size(330.0)
                .show(&mut screen, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        controls(ui, editor, &mut portraits, &mut images);
                    });
                });
            egui::CentralPanel::default().show(&mut screen, |ui| {
                preview(ui, editor, &mut contexts);
            });
        }
        Page::Gallery => {
            egui::CentralPanel::default().show(&mut screen, |ui| {
                gallery(ui, editor, &mut portraits, &mut images, &mut contexts);
            });
        }
        Page::Team => {
            egui::CentralPanel::default().show(&mut screen, |ui| {
                team(ui, editor, &mut portraits, &mut images, &mut contexts);
            });
        }
    }
    Ok(())
}

fn preview(ui: &mut egui::Ui, editor: &mut Editor, textures: &mut EguiContexts) {
    let Some(image) = &editor.preview else { return };
    let texture = textures.add_image(EguiTextureHandle::Strong(image.clone()));
    let side = ui.available_size().min_elem();
    let picture = egui::Image::new((texture, egui::vec2(side, side))).sense(egui::Sense::drag());
    let response = ui.centered_and_justified(|ui| ui.add(picture)).inner;
    let camera = &mut editor.portrait.camera;
    let drag = response.drag_delta();
    camera.yaw -= f64::from(drag.x) * 0.008;
    camera.pitch -= f64::from(drag.y) * 0.006;
    if response.contains_pointer() {
        let scroll = ui.input(|input| input.smooth_scroll_delta.y);
        camera.distance *= f64::from(-scroll * 0.002).exp();
    }
    *camera = camera.clamped();
    // Not at every step of the way: the face would have to be made again.
    if response.drag_stopped() {
        meet_camera(&mut editor.portrait);
    }
}

/// Look into the camera from where it is now, unless something else was chosen.
fn meet_camera(portrait: &mut Portrait) {
    if matches!(portrait.gaze, Gaze::Toward(_)) {
        portrait.gaze = portrait.camera.met();
    }
    portrait.trunk = portrait.camera.trunk();
}

/// `faceProportion` to `Face proportion`.
fn title(key: &str) -> String {
    let mut title = String::new();
    for (index, letter) in key.chars().enumerate() {
        match letter {
            _ if index == 0 => title.extend(letter.to_uppercase()),
            _ if letter.is_uppercase() => {
                title.push(' ');
                title.extend(letter.to_lowercase());
            }
            _ => title.push(letter),
        }
    }
    title
}

/// `hair/short-01` to `short 01`.
fn value_name(asset: &str) -> String {
    asset
        .split_once('/')
        .map_or(asset, |(_, name)| name)
        .replace('-', " ")
}

/// Label, box with choices, and arrows to step through them.
fn choice(
    ui: &mut egui::Ui,
    label: &str,
    names: &[String],
    selected: usize,
    enabled: bool,
) -> Option<usize> {
    let mut wanted = selected;
    ui.label(label);
    ui.add_enabled_ui(enabled, |ui| {
        ui.horizontal(|ui| {
            if ui.small_button("<").clicked() {
                wanted = (selected + names.len() - 1) % names.len();
            }
            egui::ComboBox::from_id_salt(label)
                .width(150.0)
                .selected_text(&names[selected])
                .show_ui(ui, |ui| {
                    for (index, name) in names.iter().enumerate() {
                        ui.selectable_value(&mut wanted, index, name);
                    }
                });
            if ui.small_button(">").clicked() {
                wanted = (selected + 1) % names.len();
            }
        });
    });
    ui.end_row();
    (wanted != selected).then_some(wanted)
}

/// Portrait or whole player, and what only shows on the latter.
fn body_controls(
    ui: &mut egui::Ui,
    portrait: &mut Portrait,
    profile: &mut Profile,
    closet: &Closet,
) {
    let before = portrait.stance;
    ui.horizontal(|ui| {
        ui.selectable_value(&mut portrait.stance, None, "Portrait");
        let usual = Stance {
            clothes: Clothes::usual(profile),
            pose: Pose::default(),
            garments: Garments::default(),
        };
        let whole = portrait.stance.unwrap_or(usual);
        ui.selectable_value(&mut portrait.stance, Some(whole), "Whole body");
    });
    if before.is_some() != portrait.stance.is_some() {
        // A zoom for one is too near or too far for the other.
        portrait.camera.distance = Viewpoint::default().distance;
    }
    let Some(Stance {
        clothes,
        pose,
        garments,
    }) = &mut portrait.stance
    else {
        return;
    };
    egui::Grid::new("body").num_columns(2).show(ui, |ui| {
        let names = Clothes::ALL.map(|value| title(value.key()));
        if let Some(index) = choice(ui, "Clothes", &names, *clothes as usize, true) {
            *clothes = Clothes::ALL[index];
        }
        let names = Pose::ALL.map(|value| title(value.key()));
        if let Some(index) = choice(ui, "Pose", &names, *pose as usize, true) {
            *pose = Pose::ALL[index];
        }
        if *clothes == Clothes::Street {
            garment_controls(ui, garments, profile, closet);
        }
        let physique = profile.physique();
        for measure in Measure::ALL {
            ui.label(match measure {
                Measure::Height => "Height (cm)".into(),
                _ => title(measure.key()),
            });
            let mut value = physique.get(measure);
            if ui
                .add(egui::Slider::new(&mut value, measure.range()))
                .changed()
            {
                *profile = profile.with_physique(physique.with(measure, value));
            }
            ui.end_row();
        }
    });
    let chosen = profile.has_own_physique();
    if ui
        .add_enabled(chosen, egui::Button::new("Usual body"))
        .clicked()
    {
        *profile = profile.with_usual_physique();
    }
}

/// One choice for every place where a garment made elsewhere can go.
fn garment_controls(ui: &mut egui::Ui, worn: &mut Garments, profile: &Profile, closet: &Closet) {
    for kind in GarmentKind::ALL {
        let all = closet.garments().iter().enumerate();
        let fitting: Vec<(usize, &Garment)> = all
            .filter(|(_, garment)| garment.kind == kind && garment.suits(profile))
            .collect();
        if fitting.is_empty() {
            continue;
        }
        let names: Vec<String> = std::iter::once("None".to_owned())
            .chain(fitting.iter().map(|(_, garment)| garment.name.clone()))
            .collect();
        let current = fitting.iter().position(|(index, _)| worn.has(*index));
        let label = title(kind.key());
        let selected = current.map_or(0, |place| place + 1);
        if let Some(wanted) = choice(ui, &label, &names, selected, true) {
            for (index, garment) in closet.garments().iter().enumerate() {
                let place = wanted > 0 && garment.kind.excludes(kind);
                if garment.kind == kind || place {
                    *worn = worn.without(index);
                }
            }
            if let Some((index, _)) = wanted.checked_sub(1).map(|place| fitting[place]) {
                *worn = worn.with(index);
            }
        }
    }
}

/// Touches to a face by hand. All but the first two are measures.
const SHAPE: &[Extra] = &[
    Extra::Average,
    Extra::EyeSize,
    Extra::FaceWidth,
    Extra::FaceHeight,
    Extra::ForeheadHeight,
    Extra::JawWidth,
    Extra::ChinWidth,
    Extra::EyeWidth,
    Extra::EyeOpening,
    Extra::EyeDepth,
    Extra::CanthalTilt,
    Extra::BrowHeight,
    Extra::NoseLength,
    Extra::NoseWidth,
    Extra::NoseProjection,
    Extra::BridgeHeight,
    Extra::MouthWidth,
    Extra::LipThickness,
    Extra::MouthCornerLift,
    Extra::EarHeight,
    Extra::EarProjection,
];

/// The options that new players have besides the traits, in groups.
const OPTIONS: [(&str, &[Extra]); 7] = [
    ("Shape of the face", SHAPE),
    (
        "Hair and beard",
        &[
            Extra::Cut,
            Extra::Sideburns,
            Extra::Highlights,
            Extra::HighlightColor,
            Extra::Baldness,
            Extra::BeardCut,
            Extra::BeardTone,
        ],
    ),
    (
        "Marks",
        &[
            Extra::TattooRight,
            Extra::TattooLeft,
            Extra::TattooLeg,
            Extra::TattooNeck,
            Extra::TattooInk,
            Extra::ScarPlace,
            Extra::Vitiligo,
        ],
    ),
    (
        "Accessories",
        &[Extra::Earrings, Extra::Headband, Extra::Lenses],
    ),
    (
        "Kit",
        &[
            Extra::Number,
            Extra::Role,
            Extra::Design,
            Extra::Sleeves,
            Extra::Shorts,
            Extra::Socks,
            Extra::Crest,
            Extra::CrestParts,
            Extra::CrestSymbol,
        ],
    ),
    (
        "Street clothes",
        &[
            Extra::StreetTop,
            Extra::StreetColor,
            Extra::StreetPattern,
            Extra::StreetBottom,
            Extra::BottomColor,
            Extra::StreetShoes,
        ],
    ),
    ("Work", &[Extra::Trade]),
];

/// A slider for a touch to the face, and for measures whether it is chosen or
/// left to chance.
fn shape(ui: &mut egui::Ui, item: Extra, value: u8) -> Option<u8> {
    let mut wanted = value;
    ui.label(title(item.key()));
    if item.is_measure() {
        let mut deviations = item.measure(value).unwrap_or(0.0);
        let mut chosen = value != 0;
        ui.horizontal(|ui| {
            ui.checkbox(&mut chosen, "");
            let slider = egui::Slider::new(&mut deviations, -1.9..=1.9).step_by(0.1);
            ui.add_enabled(chosen, slider);
        });
        wanted = if chosen {
            Extra::of_measure(deviations)
        } else {
            0
        };
    } else {
        ui.add(egui::Slider::new(&mut wanted, 0..=item.count() - 1).suffix(" %"));
    }
    ui.end_row();
    (wanted != value).then_some(wanted)
}

fn options(ui: &mut egui::Ui, profile: &mut Profile) {
    for (group, items) in OPTIONS {
        ui.collapsing(group, |ui| {
            egui::Grid::new(group).num_columns(2).show(ui, |ui| {
                for &item in items {
                    if SHAPE.contains(&item) {
                        if let Some(value) = shape(ui, item, profile.extra(item)) {
                            *profile = profile.with_extra(item, value);
                        }
                        continue;
                    }
                    let names: Vec<_> = (0..item.count())
                        .map(|value| value_name(&item.label(value)))
                        .collect();
                    let selected = usize::from(profile.extra(item));
                    let active = profile.is_extra_active(item);
                    if let Some(value) = choice(ui, &title(item.key()), &names, selected, active) {
                        *profile = match item {
                            Extra::Trade => profile.working_as(value as u8),
                            _ => profile.with_extra(item, value as u8),
                        };
                    }
                }
            });
        });
    }
}

/// How far each muscle goes: an expression of one's own, that starts with the
/// one that was chosen.
fn muscles(ui: &mut egui::Ui, expression: &mut Expression) {
    let mut shown = expression.muscles();
    egui::Grid::new("muscles").num_columns(2).show(ui, |ui| {
        for &name in Muscles::names() {
            ui.label(value_name(&name.replace('_', "-")));
            let mut amount = shown.get(name);
            let slider = egui::Slider::new(&mut amount, 0.0..=1.0).fixed_decimals(2);
            if ui.add(slider).changed()
                && let Some(changed) = shown.with(name, amount)
            {
                shown = changed;
                *expression = Expression::Own(changed);
            }
            ui.end_row();
        }
    });
}

fn color_button(ui: &mut egui::Ui, color: &mut Rgb) {
    let mut channels = color.channels();
    if ui.color_edit_button_srgb(&mut channels).changed() {
        let [r, g, b] = channels.map(u32::from);
        *color = Rgb(r << 16 | g << 8 | b);
    }
}

fn controls(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    portraits: &mut Portraits,
    images: &mut Assets<Image>,
) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if ui.button("Random player").clicked() {
            let profile = random_profile(&mut editor.random);
            editor.open(profile);
        }
        if ui.button("Random citizen").clicked() {
            let profile = Profile::someone(editor.random.next_u32());
            editor.open(profile);
        }
    });
    ui.separator();
    ui.label("Code");
    ui.add(egui::TextEdit::singleline(&mut editor.code).desired_width(f32::INFINITY));
    ui.horizontal(|ui| {
        if ui.button("Load").clicked() {
            editor.load_code();
        }
        if ui.button("Copy").clicked() {
            ui.ctx().copy_text(editor.portrait.profile.to_string());
        }
    });
    ui.separator();

    let mut profile = editor.portrait.profile;
    let Editor {
        portrait, closet, ..
    } = editor;
    body_controls(ui, portrait, &mut profile, closet);
    ui.separator();
    egui::Grid::new("traits").num_columns(2).show(ui, |ui| {
        let names = PRESENTATIONS.map(|(_, name)| name.to_owned());
        let current = PRESENTATIONS
            .iter()
            .position(|(value, _)| *value == profile.presentation());
        if let Some(index) = choice(ui, "Presentation", &names, current.unwrap_or(0), true) {
            profile = profile.with_presentation(PRESENTATIONS[index].0);
        }
        ui.label("Age");
        let mut age = profile.age();
        if ui
            .add(egui::Slider::new(&mut age, profile.ages()))
            .changed()
        {
            profile = profile.with_age(age);
        }
        ui.end_row();
        for &feature in Feature::ALL {
            let names: Vec<_> = profile
                .choices(feature)
                .iter()
                .map(|asset| value_name(asset))
                .collect();
            let selected = profile.get(feature) as usize;
            let active = profile.is_active(feature);
            if let Some(value) = choice(ui, &title(feature.key()), &names, selected, active) {
                profile = profile.with(feature, value as u32);
            }
        }
        let Kit {
            mut primary,
            mut secondary,
        } = profile.kit();
        for (label, color) in [("Jersey", &mut primary), ("Collar", &mut secondary)] {
            ui.label(label);
            color_button(ui, color);
            ui.end_row();
        }
        // Classic faces keep their code: nothing is set that did not change.
        let kit = Kit { primary, secondary };
        if kit != profile.kit() {
            profile = profile.with_kit(kit);
        }
        let mut names = Expression::ALL.map(|value| title(value.key())).to_vec();
        let shown = editor.portrait.expression;
        let current = Expression::ALL.iter().position(|value| *value == shown);
        let selected = current.unwrap_or_else(|| {
            names.push("Own".to_owned());
            names.len() - 1
        });
        if let Some(index) = choice(ui, "Expression", &names, selected, true)
            && let Some(&expression) = Expression::ALL.get(index)
        {
            editor.portrait.expression = expression;
        }
        let names: Vec<_> = std::iter::once("Camera".to_owned())
            .chain(Gaze::ALL.map(|value| title(value.key())))
            .collect();
        let shown = editor.portrait.gaze;
        let current = Gaze::ALL.iter().position(|value| *value == shown);
        let selected = current.map_or(0, |index| index + 1);
        if let Some(index) = choice(ui, "Gaze", &names, selected, true) {
            editor.portrait.gaze = match index.checked_sub(1) {
                Some(index) => Gaze::ALL[index],
                None => editor.portrait.camera.met(),
            };
        }
    });
    if profile.variation().is_some() {
        ui.collapsing("Muscles of the face", |ui| {
            muscles(ui, &mut editor.portrait.expression);
        });
    }
    ui.separator();
    options(ui, &mut profile);
    ui.separator();
    if let Some(variation) = profile.variation().copied() {
        egui::Grid::new("levels").num_columns(2).show(ui, |ui| {
            for &item in Trait::ALL {
                ui.label(title(item.key()));
                let mut level = variation.get(item);
                if ui
                    .add(egui::Slider::new(&mut level, 0..=Trait::MAX))
                    .changed()
                {
                    profile = profile.with_trait(item, level);
                }
                ui.end_row();
            }
        });
    } else {
        ui.label("This code is from before the finer traits.");
        if ui.button("Add finer traits").clicked() {
            profile = profile.enriched();
        }
    }
    if profile != editor.portrait.profile {
        editor.edit(profile);
    }

    ui.separator();
    egui::Grid::new("camera").num_columns(2).show(ui, |ui| {
        let names = Lighting::ALL.map(|lighting| title(lighting.key()));
        let current = Lighting::ALL
            .iter()
            .position(|&lighting| lighting == editor.portrait.lighting);
        if let Some(index) = choice(ui, "Place", &names, current.unwrap_or(0), true) {
            editor.portrait.lighting = Lighting::ALL[index];
        }
        ui.label("Lens");
        let lens = &mut editor.portrait.camera.lens;
        ui.add(egui::Slider::new(lens, 0.5..=2.0).fixed_decimals(2));
        ui.end_row();
    });
    ui.label("Drag the picture to turn the player, scroll to zoom.");
    ui.horizontal(|ui| {
        if ui.button("Front").clicked() {
            editor.portrait.camera = Viewpoint::FRONT;
            meet_camera(&mut editor.portrait);
        }
        if ui.button("Three-quarter").clicked() {
            editor.portrait.camera = match editor.portrait.stance {
                None => Viewpoint::usual(&editor.portrait.profile),
                Some(_) => Viewpoint::default(),
            };
            meet_camera(&mut editor.portrait);
        }
    });
    ui.separator();
    ui.horizontal(|ui| {
        ui.label("Folder");
        ui.text_edit_singleline(&mut editor.folder);
    });
    ui.horizontal(|ui| {
        for size in [256, 512, 1024, 2048] {
            ui.selectable_value(&mut editor.save_size, size, size.to_string());
        }
        if ui.button("Save PNG").clicked() {
            let size = editor.save_size;
            let image = portraits.request(images, editor.portrait.sized(size, size));
            let path = PathBuf::from(&editor.folder).join(file_name(&editor.portrait.profile));
            editor.saving.push(Saving::Drawing(image, path));
            editor.message = "Saving...".into();
        }
    });
}

fn gallery(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    portraits: &mut Portraits,
    images: &mut Assets<Image>,
    textures: &mut EguiContexts,
) {
    let mut profiles = None;
    ui.horizontal(|ui| {
        if ui.button("New random players").clicked() || editor.gallery.is_empty() {
            profiles = Some(
                (0..GALLERY)
                    .map(|_| random_profile(&mut editor.random))
                    .collect(),
            );
        }
        if ui.button("New people of a town").clicked() {
            profiles = Some(
                (0..GALLERY)
                    .map(|_| Profile::someone(editor.random.next_u32()))
                    .collect(),
            );
        }
        ui.label("Click a face to edit it.");
    });
    ui.collapsing("Load codes", |ui| {
        ui.label("One code per line:");
        ui.add(egui::TextEdit::multiline(&mut editor.codes).desired_width(f32::INFINITY));
        if ui.button("Show these faces").clicked() {
            let (loaded, errors) = parse_codes(&editor.codes);
            editor.message = errors.join("; ");
            if !loaded.is_empty() {
                profiles = Some(loaded);
            }
        }
    });
    if let Some(profiles) = profiles {
        let wanted = (profiles.into_iter())
            .map(|profile| Portrait::new(profile).sized(THUMBNAIL, THUMBNAIL))
            .collect();
        fill(&mut editor.gallery, wanted, portraits, images, textures);
    }
    if let Some(profile) = pictures(ui, &editor.gallery, [180.0, 180.0], textures) {
        editor.open(profile);
    }
}

/// Pictures of players side by side; returns the one that was clicked.
fn pictures(
    ui: &mut egui::Ui,
    shown: &[(Profile, Handle<Image>)],
    size: [f32; 2],
    textures: &mut EguiContexts,
) -> Option<Profile> {
    let mut opened = None;
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (profile, image) in shown {
                    let texture = textures.add_image(EguiTextureHandle::Strong(image.clone()));
                    let picture = egui::Image::new((texture, size.into()));
                    if ui.add(picture.sense(egui::Sense::click())).clicked() {
                        opened = Some(*profile);
                    }
                }
            });
        });
    opened
}

/// A squad with one kit, to look at, edit and save.
fn team(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    portraits: &mut Portraits,
    images: &mut Assets<Image>,
    textures: &mut EguiContexts,
) {
    let mut again = editor.squad.is_empty();
    ui.horizontal(|ui| {
        if ui.button("New team").clicked() {
            editor.team.seed = editor.random.next_u32();
            again = true;
        }
        let shown = editor.team.presentation;
        for (value, name) in &PRESENTATIONS[..2] {
            ui.selectable_value(&mut editor.team.presentation, *value, *name);
        }
        again |= shown != editor.team.presentation;
        ui.separator();
        let mut bodies = editor.team_bodies;
        ui.checkbox(&mut bodies, "Whole body");
        again |= bodies != editor.team_bodies;
        editor.team_bodies = bodies;
        ui.separator();
        let usual = (editor.squad.first()).map(|(profile, _)| profile.kit());
        let mut own = editor.team_kit.is_some();
        if ui.checkbox(&mut own, "Choose colors").changed() {
            editor.team_kit = usual.filter(|_| own);
            again = true;
        }
        if let Some(kit) = &mut editor.team_kit {
            let before = *kit;
            color_button(ui, &mut kit.primary);
            color_button(ui, &mut kit.secondary);
            again |= before != *kit;
        }
    });
    ui.horizontal(|ui| {
        let before = (editor.team.players, editor.team.ages);
        let team = &mut editor.team;
        ui.label("Players");
        ui.add(egui::DragValue::new(&mut team.players).range(1..=40));
        ui.label("Ages");
        ui.add(egui::DragValue::new(&mut team.ages.0).range(MIN_AGE..=team.ages.1));
        ui.add(egui::DragValue::new(&mut team.ages.1).range(team.ages.0..=MAX_AGE));
        again |= before != (team.players, team.ages);
        ui.separator();
        ui.label("Folder");
        ui.add(egui::TextEdit::singleline(&mut editor.folder).desired_width(160.0));
        if ui.button("Save codes").clicked() {
            editor.save_team();
        }
        ui.label("Click a player to edit it.");
    });
    if again {
        editor.team.kit = editor.team_kit;
        let bodies = editor.team_bodies;
        let wanted = (editor.team.profiles().into_iter())
            .map(|profile| {
                let portrait = Portrait::new(profile).sized(THUMBNAIL, THUMBNAIL);
                match bodies {
                    true => portrait
                        .standing(Clothes::Kit, Pose::Standing)
                        .sized(THUMBNAIL / 2, THUMBNAIL),
                    false => portrait,
                }
            })
            .collect();
        fill(&mut editor.squad, wanted, portraits, images, textures);
    }
    let size = match editor.team_bodies {
        true => [130.0, 260.0],
        false => [180.0, 180.0],
    };
    if let Some(profile) = pictures(ui, &editor.squad, size, textures) {
        editor.portrait.stance = editor.team_bodies.then(Stance::default);
        editor.open(profile);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_good_codes_and_explains_bad_ones() {
        let mut editor = Editor::default();
        let profile = Profile::new(7, 30, Presentation::Neutral);
        editor.code = format!(" {profile} ");
        editor.load_code();
        assert_eq!(editor.portrait.profile, profile);
        editor.code = "nonsense".into();
        editor.load_code();
        assert_eq!(editor.portrait.profile, profile);
        assert!(!editor.message.is_empty());
    }

    #[test]
    fn every_option_has_a_control() {
        for item in Extra::ALL {
            let shown = OPTIONS.iter().filter(|(_, items)| items.contains(item));
            assert_eq!(shown.count(), 1, "{}", item.key());
        }
    }

    #[test]
    fn names_are_readable() {
        assert_eq!(title("faceProportion"), "Face proportion");
        assert_eq!(value_name("hair/short-01"), "short 01");
    }
}
