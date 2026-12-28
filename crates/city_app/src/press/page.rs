//! El periódico abierto: una noticia por página, con su cabecera, su titular y su foto.
//!
//! Las medidas son para 1080 de alto, como las de los menús (`hud::scale_ui`). La página se monta
//! entera al pasar de noticia y cuando llega una foto.

use super::feed::Story;
use super::{fit, Album, Delivery, Newspaper, Phase, Press};
use bevy::prelude::*;
use bevy::text::{FontSize, FontWeight, LineHeight, TextLayout};

const SHEET: Vec2 = Vec2::new(1240.0, 1000.0);
/// Hueco de la foto. Las que no son tan anchas van con marco a los lados.
const PHOTO: Vec2 = Vec2::new(620.0, 410.0);
/// Huecos del logotipo: en la cabecera y al elegir periódico.
const HEAD_LOGO: Vec2 = Vec2::new(680.0, 140.0);
const LIST_LOGO: Vec2 = Vec2::new(440.0, 92.0);
const PAPER: Color = Color::srgb(0.855, 0.835, 0.773);
const MOUNT: Color = Color::srgb(0.77, 0.745, 0.67);
const INK: Color = Color::srgb(0.09, 0.082, 0.071);
/// Por encima de los avisos y los paneles del juego, que van a 20.
const ON_TOP: i32 = 25;

#[derive(Component)]
pub(super) struct Sheet;

/// Las dos letras del periódico: la de los titulares y la de los textos.
#[derive(Clone)]
pub(super) struct Fonts {
    head: Handle<Font>,
    body: Handle<Font>,
}

type Words = (Text, TextFont, TextColor, LineHeight);

impl Fonts {
    fn head(&self, text: &str, size: f32, color: Color) -> Words {
        (Text::new(text), TextFont { font: self.head.clone().into(), font_size: FontSize::Px(size), weight: FontWeight(900), ..default() }, TextColor(color), LineHeight::RelativeToFont(0.98))
    }
    fn label(&self, text: &str, size: f32, color: Color) -> Words {
        (Text::new(text), TextFont { font: self.head.clone().into(), font_size: FontSize::Px(size), weight: FontWeight(700), ..default() }, TextColor(color), LineHeight::RelativeToFont(1.1))
    }
    fn body(&self, text: &str, size: f32) -> Words {
        (Text::new(text), TextFont { font: self.body.clone().into(), font_size: FontSize::Px(size), weight: FontWeight(500), ..default() }, TextColor(INK), LineHeight::RelativeToFont(1.4))
    }
}

/// Lo que se está enseñando: si cambia, se monta otra página.
#[derive(Default, PartialEq, Clone)]
pub(super) struct Shown {
    phase: Phase,
    paper: usize,
    story: usize,
    news: usize,
    lost: bool,
    photo: Option<AssetId<Image>>,
    face: Option<AssetId<Image>>,
    coming: bool,
}

pub(super) fn draw(mut commands: Commands, press: Res<Press>, album: Res<Album>, assets: Option<Res<AssetServer>>, old: Query<Entity, With<Sheet>>, mut shown: Local<Shown>, mut fonts: Local<Option<Fonts>>) {
    let Some(assets) = assets else { return };
    let fonts = fonts.get_or_insert_with(|| Fonts { head: assets.load("fonts/SofiaSansExtraCondensed.ttf"), body: assets.load("fonts/Besley.ttf") });
    let story = press.story();
    let picture = story.and_then(|s| s.picture());
    let want = if press.is_on() {
        Shown {
            phase: press.phase,
            paper: press.chosen,
            story: press.issue().map_or(0, |i| i.story),
            news: press.issue().map_or(0, |i| i.stories.len()),
            lost: press.issue().is_some_and(|i| matches!(i.delivery, Delivery::Lost)),
            photo: album.get(picture).map(|p| p.image.id()),
            face: album.get(story.and_then(|s| s.face.as_deref())).map(|p| p.image.id()),
            coming: album.is_coming(picture),
        }
    } else {
        Shown::default()
    };
    if *shown == want {
        return;
    }
    *shown = want;
    old.iter().for_each(|e| commands.entity(e).despawn());
    let Some(paper) = press.papers.get(press.chosen).filter(|_| press.is_on() && std::env::var_os("OC_HIDE_HUD").is_none()) else { return };
    let full = Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() };
    let page = Node { width: Val::Px(SHEET.x), height: Val::Px(SHEET.y), flex_direction: FlexDirection::Column, row_gap: Val::Px(16.0), padding: UiRect::axes(Val::Px(42.0), Val::Px(30.0)), overflow: Overflow::clip(), ..default() };
    commands.spawn((Name::new("periódico"), Sheet, full, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.72)), ZIndex(ON_TOP))).with_children(|root| {
        root.spawn((page, BackgroundColor(PAPER))).with_children(|p| match press.phase {
            Phase::Off => {}
            Phase::Choose => counter(p, fonts, &press),
            Phase::Read => {
                masthead(p, fonts, paper);
                match story {
                    Some(story) => article(p, fonts, story, &album, paper),
                    None => waiting(p, fonts, press.issue().is_some_and(|i| matches!(i.delivery, Delivery::Lost))),
                }
                let back = if press.papers.len() > 1 { "Esc: elegir otro" } else { "Esc: dejarlo" };
                let keys = match story {
                    Some(s) if s.link.is_some() => format!("Izquierda y derecha: pasar de noticia  -  E: abrirla en el navegador  -  {back}"),
                    Some(_) => format!("Izquierda y derecha: pasar de noticia  -  {back}"),
                    None if press.issue().is_some_and(|i| matches!(i.delivery, Delivery::Lost)) => format!("E: volver a pedirlo  -  {back}"),
                    None => back.into(),
                };
                footer(p, fonts, &keys);
            }
        });
    });
}

fn color_of(paper: &Newspaper) -> Color {
    Color::srgb_from_array(paper.file.color)
}

/// Raya de lado a lado.
fn rule(p: &mut ChildSpawnerCommands, thick: f32) {
    p.spawn((Node { width: Val::Percent(100.0), height: Val::Px(thick), flex_shrink: 0.0, ..default() }, BackgroundColor(INK)));
}

fn footer(p: &mut ChildSpawnerCommands, fonts: &Fonts, keys: &str) {
    rule(p, 2.0);
    p.spawn(Node { justify_content: JustifyContent::Center, flex_shrink: 0.0, ..default() }).with_child(fonts.label(keys, 25.0, INK));
}

/// El logotipo entero en un hueco de tamaño `room`; lo que sobra es del color del periódico.
fn logo(p: &mut ChildSpawnerCommands, paper: &Newspaper, room: Vec2) {
    let shown = fit(paper.logo.size, room);
    let place = Node { width: Val::Px(room.x), height: Val::Px(room.y), flex_shrink: 0.0, align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() };
    p.spawn((place, BackgroundColor(color_of(paper)))).with_child((ImageNode::new(paper.logo.image.clone()), Node { width: Val::Px(shown.x), height: Val::Px(shown.y), ..default() }));
}

/// El logotipo entre dos orejas: de qué va el periódico y por qué noticia se va.
fn masthead(p: &mut ChildSpawnerCommands, fonts: &Fonts, paper: &Newspaper) {
    let ear = |align| Node { width: Val::Px(216.0), height: Val::Percent(100.0), flex_shrink: 0.0, flex_direction: FlexDirection::Column, justify_content: JustifyContent::Center, align_items: align, border: UiRect::vertical(Val::Px(4.0)), ..default() };
    p.spawn(Node { height: Val::Px(140.0), flex_shrink: 0.0, column_gap: Val::Px(22.0), ..default() }).with_children(|row| {
        row.spawn((ear(AlignItems::Start), BorderColor::all(INK))).with_child(fonts.label(&paper.file.about, 27.0, INK));
        logo(row, paper, HEAD_LOGO);
        row.spawn((ear(AlignItems::End), BorderColor::all(INK))).with_children(|e| {
            if !paper.issue.stories.is_empty() {
                e.spawn(fonts.label("Noticia", 27.0, INK));
                e.spawn(fonts.head(&format!("{} de {}", paper.issue.story + 1, paper.issue.stories.len()), 46.0, INK));
            }
        });
    });
    rule(p, 2.0);
}

/// Letra del titular: cuanto más largo, más pequeña, para que con la foto quepa en la página.
fn title_px(title: &str) -> f32 {
    match title.chars().count() {
        0..=20 => 124.0,
        21..=40 => 108.0,
        41..=56 => 86.0,
        57..=84 => 70.0,
        _ => 58.0,
    }
}

fn text_px(text: &str) -> f32 {
    match text.chars().count() {
        0..=320 => 27.0,
        321..=480 => 23.0,
        _ => 18.0,
    }
}


/// El titular va a todo lo ancho; debajo, la foto y el texto. Las columnas miden siempre lo mismo,
/// así que nada se mueve al llegar la foto.
fn article(p: &mut ChildSpawnerCommands, fonts: &Fonts, story: &Story, album: &Album, paper: &Newspaper) {
    p.spawn(Node { height: Val::Px(50.0), flex_shrink: 0.0, align_items: AlignItems::Center, column_gap: Val::Px(12.0), ..default() }).with_children(|row| {
        if let Some((first, rest)) = story.tags.split_first() {
            row.spawn((Node { padding: UiRect::axes(Val::Px(11.0), Val::Px(4.0)), flex_shrink: 0.0, ..default() }, BackgroundColor(INK))).with_child(fonts.head(first, 27.0, PAPER));
            row.spawn(fonts.head(&rest.join("  -  "), 29.0, color_of(paper)));
        }
        row.spawn(Node { flex_grow: 1.0, ..default() });
        if let Some(face) = album.get(story.face.as_deref()).filter(|_| story.photo.is_some()) {
            row.spawn((Node { width: Val::Px(50.0), height: Val::Px(50.0), flex_shrink: 0.0, padding: UiRect::all(Val::Px(2.0)), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(INK)))
                .with_child((ImageNode::new(face.image.clone()), Node { width: Val::Px(46.0), height: Val::Px(46.0), border_radius: BorderRadius::MAX, ..default() }));
        }
        row.spawn((fonts.head(&story.by, 34.0, INK), TextLayout::no_wrap()));
    });
    if !story.title.is_empty() {
        p.spawn(fonts.head(&story.title.to_uppercase(), title_px(&story.title), INK));
    }
    p.spawn(Node { flex_grow: 1.0, min_height: Val::Px(0.0), column_gap: Val::Px(34.0), ..default() }).with_children(|body| {
        let picture = album.get(story.picture());
        // Sin foto que esperar, el texto ocupa la página entera.
        if picture.is_some() || album.is_coming(story.picture()) {
            let tall = picture.map_or(PHOTO.x * 9.0 / 16.0, |photo| fit(photo.size, PHOTO).y);
            let frame = Node { width: Val::Px(PHOTO.x + 6.0), height: Val::Px(tall + 6.0), flex_shrink: 0.0, border: UiRect::all(Val::Px(3.0)), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() };
            body.spawn((frame, BorderColor::all(INK), BackgroundColor(MOUNT))).with_children(|f| match picture {
                Some(photo) => {
                    let shown = fit(photo.size, PHOTO);
                    f.spawn((ImageNode::new(photo.image.clone()), Node { width: Val::Px(shown.x), height: Val::Px(shown.y), ..default() }));
                }
                None => {
                    f.spawn(fonts.label("Revelando la foto...", 30.0, INK));
                }
            });
        }
        body.spawn(Node { flex_grow: 1.0, flex_basis: Val::Px(0.0), ..default() }).with_child(fonts.body(&story.text, text_px(&story.text)));
    });
}

/// Mientras viene, o si no ha llegado.
fn waiting(p: &mut ChildSpawnerCommands, fonts: &Fonts, lost: bool) {
    let (title, text) = if lost { ("HOY NO HA LLEGADO", "El repartidor no aparece. Mira si tienes conexión a internet.") } else { ("YA VIENE", "El repartidor está de camino con el de hoy.") };
    p.spawn(Node { flex_grow: 1.0, flex_direction: FlexDirection::Column, align_items: AlignItems::Center, justify_content: JustifyContent::Center, row_gap: Val::Px(14.0), ..default() }).with_children(|c| {
        c.spawn(fonts.head(title, 130.0, INK));
        c.spawn(fonts.body(text, 29.0));
    });
}

/// El mostrador, con todos los periódicos.
fn counter(p: &mut ChildSpawnerCommands, fonts: &Fonts, press: &Press) {
    /// Los que caben a la vez.
    const SEEN: usize = 6;
    p.spawn(Node { justify_content: JustifyContent::Center, flex_shrink: 0.0, ..default() }).with_child(fonts.head("¿CUÁL TE LLEVAS?", 90.0, INK));
    rule(p, 2.0);
    p.spawn(Node { flex_grow: 1.0, flex_direction: FlexDirection::Column, row_gap: Val::Px(12.0), ..default() }).with_children(|list| {
        let first = press.chosen.saturating_sub(SEEN - 1);
        for (i, paper) in press.papers.iter().enumerate().skip(first).take(SEEN) {
            let on = i == press.chosen;
            let row = Node { height: Val::Px(110.0), align_items: AlignItems::Center, column_gap: Val::Px(24.0), padding: UiRect::all(Val::Px(8.0)), border: UiRect::all(Val::Px(5.0)), ..default() };
            list.spawn((row, BorderColor::all(if on { INK } else { Color::NONE }))).with_children(|r| {
                logo(r, paper, LIST_LOGO);
                r.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|c| {
                    c.spawn(fonts.head(&paper.file.name, 42.0, INK));
                    c.spawn(fonts.label(&paper.file.about, 28.0, INK));
                });
            });
        }
    });
    footer(p, fonts, "Arriba y abajo: elegir  -  E: leerlo  -  Esc: dejarlo");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn longer_texts_get_smaller_letters() {
        let sizes = |f: fn(&str) -> f32| [10, 30, 50, 80, 110, 400, 700].map(|n| f(&"a".repeat(n)));
        assert!([title_px, text_px].into_iter().all(|f| sizes(f).is_sorted_by(|a, b| a >= b)));
    }
}
