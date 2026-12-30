//! Pruebas de la lógica de la mira: regla de open-city (solo se ve apuntando)
//! y apertura CS:GO por px de referencia.

use crate::*;

const W: f32 = 1920.0;
const H: f32 = 1080.0;
const FOV: f32 = 90.0;

fn armed_aiming() -> ReticleState {
    ReticleState { armed: true, aiming: true, ..Default::default() }
}

fn resolve_with(state: &ReticleState, settings: &ReticleSettings) -> ReticleFrame {
    resolve(state, &ReticleStyle::csgo(), settings, W, H, FOV)
}

fn near(actual: f32, expected: f32) -> bool {
    (actual - expected).abs() < 0.01
}

#[test]
fn visibility_only_while_aiming_with_a_weapon_and_not_suppressed() {
    let settings = ReticleSettings::default();
    let frame = resolve_with(&armed_aiming(), &settings);
    assert!(frame.visible, "se ve apuntando con arma");
    assert_eq!(frame.base_alpha, 1.0);
    assert!(frame.shown());

    let hip = ReticleState { armed: true, aiming: false, ..Default::default() };
    let frame = resolve_with(&hip, &settings);
    assert!(!frame.visible, "en cadera no se ve (regla de open-city)");
    assert_eq!(frame.base_alpha, 0.0);
    assert!(!frame.shown());

    let menu = ReticleState { suppressed: true, ..armed_aiming() };
    assert!(!resolve_with(&menu, &settings).visible, "menú/pausa tapa la mira");

    let scoped = ReticleState { scoped: true, ..armed_aiming() };
    assert!(!resolve_with(&scoped, &settings).visible, "un visor dibuja su propia imagen");

    let unarmed = ReticleState { armed: false, ..armed_aiming() };
    assert!(!resolve_with(&unarmed, &settings).visible, "sin arma no hay mira");
}

#[test]
fn shapes_and_unarmed_fallback() {
    let settings = ReticleSettings::default();
    let style = ReticleStyle::csgo();
    assert_eq!(resolve_with(&armed_aiming(), &settings).shape, style.shape);
    assert_eq!(style.shape, ReticleShape::Cross);

    let unarmed = ReticleState { armed: false, aiming: false, ..Default::default() };
    let frame = resolve_with(&unarmed, &settings);
    assert_eq!(frame.shape, ReticleShape::Dot, "sin arma dibuja un punto");
    assert!(near(frame.dot_radius, UNARMED_DOT_RADIUS));

    let dot_only = ReticleSettings { behaviour: ReticleBehaviour::DotOnly, ..Default::default() };
    let frame = resolve_with(&armed_aiming(), &dot_only);
    assert_eq!(frame.shape, ReticleShape::Dot);
    assert_eq!(frame.gap, style.gap, "solo punto nunca abre");
}

#[test]
fn resolution_scale_and_degrees_to_reference_pixels() {
    near(resolution_scale(2160.0), 2.0);
    assert!(near(resolution_scale(2160.0), 2.0), "a 2160 líneas mide el doble");
    assert_eq!(resolution_scale(100.0), RESOLUTION_SCALE_MIN);
    assert_eq!(resolution_scale(5000.0), RESOLUTION_SCALE_MAX);
    assert_eq!(resolution_scale(0.0), 1.0);

    assert!(
        near(degrees_to_reference_pixels(1.0, W, H, FOV), 16.755),
        "1° con 90° de vista y 1080 líneas"
    );
    assert!(
        near(degrees_to_reference_pixels(1.0, W, H, 60.0), 29.021),
        "1° con 60° de vista y 1080 líneas"
    );
    assert!(
        near(degrees_to_reference_pixels(1.0, 3840.0, 2160.0, FOV), 16.755),
        "1° mide lo mismo en 4K (px de referencia)"
    );
    assert_eq!(degrees_to_reference_pixels(0.0, W, H, FOV), 0.0);
    assert_eq!(degrees_to_reference_pixels(1.0, W, H, 180.0), 0.0);
}

#[test]
fn dynamic_gap_opens_with_fire_and_movement_and_caps() {
    let style = ReticleStyle::csgo();
    let settings = ReticleSettings::default();

    let firing = ReticleState { fire_bloom_px: 10.053, ..armed_aiming() };
    assert!(near(resolve_with(&firing, &settings).gap, style.gap + 10.053));

    let moving = ReticleState { movement_speed_ms: MOVE_SPEED_FOR_MAX_MS, ..armed_aiming() };
    assert!(
        near(resolve_with(&moving, &settings).gap, style.gap + MOVE_SPREAD_PX),
        "dinámica abre al correr"
    );

    let jumping = ReticleState { airborne: true, ..armed_aiming() };
    assert!(near(resolve_with(&jumping, &settings).gap, style.gap + AIR_SPREAD_PX));

    let heavy = ReticleState { fire_bloom_px: 500.0, movement_speed_ms: 9.0, ..armed_aiming() };
    let frame = resolve_with(&heavy, &settings);
    assert!(near(frame.gap, style.gap + MAX_SPREAD_GAP), "la apertura tiene tope");
    assert!(frame.arm_length >= frame.gap + MIN_ARM_MARGIN, "los brazos siguen visibles");
    assert!(frame.extent * 2.0 >= frame.arm_length * 2.0, "el quad contiene los brazos");

    let hybrid = ReticleSettings { behaviour: ReticleBehaviour::Hybrid, ..Default::default() };
    let frame = resolve_with(&firing, &hybrid);
    assert!(near(frame.gap, style.gap + 10.053), "híbrida abre al disparar");
    let frame = resolve_with(&moving, &hybrid);
    assert!(near(frame.gap, style.gap), "híbrida ignora el movimiento");

    for behaviour in [ReticleBehaviour::ClassicStatic, ReticleBehaviour::DotOnly] {
        let chosen = ReticleSettings { behaviour, ..Default::default() };
        let frame = resolve_with(&heavy, &chosen);
        assert!(near(frame.gap, style.gap), "{behaviour:?} nunca abre");
    }

    let unarmed = ReticleState { armed: false, fire_bloom_px: 20.0, ..Default::default() };
    assert!(near(resolve_with(&unarmed, &settings).gap, style.gap));
}

#[test]
fn spread_gain_caps_degrees_conversion() {
    assert!(near(spread_from_degrees(0.1, W, H, FOV), 10.053));
    assert!(near(spread_from_degrees(5.0, W, H, FOV), MAX_SPREAD_GAP));
}

#[test]
fn colours_targets_and_outline() {
    let style = ReticleStyle::csgo();
    let settings = ReticleSettings::default();
    let frame = resolve_with(&armed_aiming(), &settings);
    assert_eq!(frame.fill, style.fill_color, "color por defecto");
    assert!(frame.outline_width > 0.0, "borde oscuro por defecto");

    let enemy = ReticleState { enemy_in_range: true, ..armed_aiming() };
    assert_eq!(resolve_with(&enemy, &settings).fill, style.enemy_color);
    let locked = ReticleState { locked: true, ..enemy };
    assert_eq!(resolve_with(&locked, &settings).fill, style.locked_color, "fijado gana a enemigo");
    assert_eq!(resolve_with(&locked, &settings).target, ReticleTarget::Locked);
    let crate_target = ReticleState { interactable: true, ..armed_aiming() };
    assert_eq!(resolve_with(&crate_target, &settings).fill, style.interactable_color);

    let no_outline = ReticleSettings { outline: false, ..Default::default() };
    let frame = resolve_with(&armed_aiming(), &no_outline);
    assert_eq!(frame.outline_width, 0.0);
    assert_eq!(frame.outline[3], 0.0);

    let chosen = ReticleSettings { fill_color: Some(PRESETS[5].rgba), ..Default::default() };
    assert_eq!(resolve_with(&armed_aiming(), &chosen).fill, PRESETS[5].rgba);
    assert_eq!(
        resolve_with(&enemy, &chosen).fill,
        style.enemy_color,
        "el color de objetivo gana al elegido"
    );
}

#[test]
fn hit_marker_passes_through_even_on_hip_and_colours_by_kind() {
    let style = ReticleStyle::csgo();
    let settings = ReticleSettings::default();
    let mut state = ReticleState { hit_marker: 0.8, hit_kind: HitKind::Normal, ..armed_aiming() };
    let frame = resolve_with(&state, &settings);
    assert!(near(frame.hit_marker, 0.8));
    assert_eq!(frame.hit_color, style.hit_color);

    state.hit_kind = HitKind::Headshot;
    assert_eq!(resolve_with(&state, &settings).hit_color, style.headshot_color);
    state.hit_kind = HitKind::Heavy;
    assert_eq!(resolve_with(&state, &settings).hit_color, style.heavy_color);

    // En cadera la cruz no se ve, pero el hitmarker sí (base_alpha = 0).
    state.aiming = false;
    let frame = resolve_with(&state, &settings);
    assert!(!frame.visible);
    assert_eq!(frame.base_alpha, 0.0);
    assert!(near(frame.hit_marker, 0.8));
    assert!(frame.shown(), "el nodo se enseña para dibujar el hitmarker");
}

#[test]
fn palette_names_keys_and_positions() {
    assert_eq!(ReticleColors::from_name("white"), PRESETS[1].rgba);
    assert_eq!(ReticleColors::from_name("not a colour"), PRESETS[0].rgba);
    assert_eq!(ReticleColors::from_index(99), PRESETS[ReticleColors::COUNT - 1].rgba);
    assert_eq!(ReticleColors::index_from_key("sun_yellow"), Some(3));
    assert_eq!(ReticleColors::index_from_key("SUN-YELLOW"), Some(3));
    assert_eq!(ReticleColors::index_from_key("Light Blue"), Some(0));
    assert_eq!(ReticleColors::index_from_key("nope"), None);
    assert_eq!(ReticleColors::next_index(7), 0);
    assert_eq!(ReticleColors::next_index(0), 1);
    assert_eq!(ReticleColors::previous_index(0), 7);
    assert_eq!(ReticleColors::previous_index(3), 2);
    assert_eq!(ReticleColors::next_index(ReticleColors::previous_index(5)), 5);
    for (i, preset) in PRESETS.iter().enumerate() {
        assert!(!preset.name.is_empty());
        assert!(!ReticleColors::label(i).is_empty());
        assert_eq!(ReticleColors::name(i), preset.name);
        assert_eq!(ReticleColors::key(i), preset.key);
        assert_eq!(ReticleColors::index_from_key(preset.name), Some(i));
    }
    assert_eq!(ReticleColors::DEFAULT_NAME, "LIGHT BLUE");
}

#[test]
fn behaviour_labels_keys_and_cycle() {
    let all = [
        ReticleBehaviour::Dynamic,
        ReticleBehaviour::ClassicStatic,
        ReticleBehaviour::Hybrid,
        ReticleBehaviour::DotOnly,
    ];
    let mut b = ReticleBehaviour::Dynamic;
    for expected in all {
        assert_eq!(b, expected);
        assert_eq!(ReticleBehaviour::from_key(b.key()), Some(b));
        assert_eq!(ReticleBehaviour::from_key(&b.key().to_uppercase()), Some(b));
        assert!(!b.label().is_empty());
        b = b.next();
    }
    assert_eq!(b, ReticleBehaviour::Dynamic);
    for behaviour in all {
        assert_eq!(behaviour.next().previous(), behaviour);
        assert_eq!(behaviour.previous().next(), behaviour);
    }
}

#[test]
fn spread_driver_opens_during_rifle_spray_and_snaps_back_after_release() {
    let dt = 1.0 / 120.0;
    let mut s = CrosshairSpread::default();
    assert_eq!(s.bloom_px, 0.0);
    s.step(dt);
    assert_eq!(s.bloom_px, 0.0);

    // Ráfaga de rifle (0.14 s entre disparos) durante 1.4 s.
    let mut t = 0.0;
    let mut next_shot = 0.0;
    let mut peak: f32 = 0.0;
    while t < 1.4 {
        s.step(dt);
        t += dt;
        if t >= next_shot {
            s.on_shot(0.14);
            next_shot = t + 0.14;
        }
        peak = peak.max(s.bloom_px);
    }
    assert!(peak > 8.0, "la ráfaga abre la mira de verdad (pico {peak:.2})");
    assert!(peak <= MAX_SPREAD_GAP + 1e-4);
    assert!(s.bloom_px > 5.0, "mientras se dispara sigue abierta ({:.2})", s.bloom_px);

    // Al soltar el gatillo vuelve a la base en menos de medio segundo.
    let open = s.bloom_px;
    for _ in 0..60 {
        s.step(dt);
    }
    assert!(s.bloom_px < 0.5, "recupera tras soltar ({open:.2} -> {:.2})", s.bloom_px);
    for _ in 0..90 {
        s.step(dt);
    }
    assert_eq!(s.bloom_px, 0.0, "vuelve exactamente a cero");

    // Un disparo aislado de pistola también abre y se cierra.
    let mut pistol = CrosshairSpread::default();
    pistol.on_shot(0.32);
    let first = pistol.bloom_px;
    assert!(near(first, CrosshairSpread::kick_for_interval(0.32)));
    assert!(first > 2.5);
    for _ in 0..30 {
        pistol.step(dt);
    }
    assert!(pistol.bloom_px > 0.5, "el pulso de pistola se ve un instante");
    for _ in 0..30 {
        pistol.step(dt);
    }
    assert!(pistol.bloom_px < 0.1, "pistola recuperada a los 0,5 s");
    for _ in 0..60 {
        pistol.step(dt);
    }
    assert_eq!(pistol.bloom_px, 0.0);

    // El lanzamisiles da un golpe más grande; el tope nunca se pasa.
    assert!(CrosshairSpread::kick_for_interval(0.8) > CrosshairSpread::kick_for_interval(0.14));
    let mut capped = CrosshairSpread::default();
    for _ in 0..30 {
        capped.on_shot(0.05);
    }
    assert!(near(capped.bloom_px, MAX_SPREAD_GAP));

    // La apertura del driver llega al fotograma resuelto.
    let mut live = CrosshairSpread::default();
    live.on_shot(0.14);
    let state = ReticleState { fire_bloom_px: live.bloom_px, ..armed_aiming() };
    let frame = resolve_with(&state, &ReticleSettings::default());
    assert!(frame.gap > ReticleStyle::csgo().gap + 2.5);
}

#[test]
fn movement_gap_scales_with_speed_and_airborne() {
    assert_eq!(movement_gap_px(0.0, false), 0.0);
    assert_eq!(movement_gap_px(-3.0, false), 0.0);
    assert!(near(movement_gap_px(MOVE_SPEED_FOR_MAX_MS, false), MOVE_SPREAD_PX));
    assert!(near(movement_gap_px(99.0, false), MOVE_SPREAD_PX));
    assert!(near(movement_gap_px(0.0, true), AIR_SPREAD_PX));
    assert!(movement_gap_px(1.5, false) < movement_gap_px(5.0, false));
}

#[test]
fn hit_marker_envelope_fades_and_clears() {
    let mut hit = HitMarker::default();
    assert_eq!(hit.strength(), 0.0);
    assert_eq!(hit.active_kind(), HitKind::Normal);

    hit.trigger(HitKind::Normal);
    assert_eq!(hit.strength(), 1.0);
    hit.step(0.05);
    assert!((hit.strength() - 0.75).abs() < 0.01);
    hit.step(0.05);
    assert!((hit.strength() - 0.5).abs() < 0.01);
    hit.step(0.2);
    assert_eq!(hit.strength(), 0.0);
    assert_eq!(hit.active_kind(), HitKind::Normal);

    hit.trigger(HitKind::Headshot);
    assert_eq!(hit.active_kind(), HitKind::Headshot);
    assert!((hit.timer_s() - 0.24).abs() < 1e-5);
    hit.clear();
    assert_eq!(hit.strength(), 0.0);

    hit.trigger(HitKind::Heavy);
    assert_eq!(hit.active_kind(), HitKind::Heavy);
    hit.step(0.26);
    assert_eq!(hit.strength(), 0.0);
}

#[test]
fn tick_sound_is_synthesized_short_and_deterministic() {
    for kind in [HitKind::Normal, HitKind::Headshot, HitKind::Heavy] {
        let a = tick_samples(kind);
        let b = tick_samples(kind);
        assert_eq!(a, b, "misma semilla, mismo sonido");
        let expected = (TICK_SAMPLE_RATE * kind.tick_duration_s()) as usize;
        assert_eq!(a.len(), expected);
        assert!(a.len() > 2000, "el tick suena lo justo");
        assert!(a.iter().all(|s| s.is_finite()));
        let peak = a.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
        assert!(peak > 0.2 && peak <= 1.0);
        // El ataque empieza en silencio (sin clic al arrancar el buffer).
        assert!(a[0].abs() < 0.01);
        assert!(a[a.len() - 1].abs() < 0.02, "acaba en silencio");
    }
    const { assert!(HIT_SOUND_RATE_LIMIT_S <= 0.03); }
}
