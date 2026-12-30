// Mira de francotirador: bisel ocular, pupila de salida con sombra de riñón, iris de
// 3 fases, pared del tubo, distorsión de lente con onda y desenfoque radial en espiral
// áurea, franja cromática, retícula negra dinámica y cruz roja central con resorte.
// Corre antes del revelado (`tonemapping`).
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

struct RifleScopeUniform {
    // a = (center.x, center.y, aspect_ratio, inner_radius)
    a: vec4<f32>,
    // b = (outer_radius, vignette_opacity, eyebox_x, eyebox_y)
    b: vec4<f32>,
    // c = (signed_defocus, iris, cross_scale, lite 0/1)
    c: vec4<f32>,
};

@group(0) @binding(0) var screen: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var<uniform> u: RifleScopeUniform;

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let clamped_uv = clamp(in.uv, vec2<f32>(0.0005), vec2<f32>(0.9995));
    let aspect = max(u.a.z, 0.1);
    let portrait_fit = min(1.0, aspect / 0.65);
    let center = u.a.xy;
    let inner_radius = u.a.w;
    let outer_radius = u.b.x;
    let vignette_opacity_in = u.b.y;
    let lite = u.c.w > 0.5;

    // --- Paralaje del eyebox y sombra de la mira ("riñón") ---
    let eye_offset = u.b.zw * portrait_fit;
    let eye_offset_len = length(eye_offset);
    let defocus_mult = abs(u.c.x);
    var scoped_state: f32 = 0.0;
    if (u.c.x >= 0.0) {
        scoped_state = 1.0;
    }

    // Offset corregido por aspecto: el movimiento diagonal es isótropo.
    let safe_offset = vec2<f32>(eye_offset.x / aspect, eye_offset.y);

    // 1. Bisel ocular (carcasa): fijo al centro con una leve flexión mecánica.
    let bezel_center = center + safe_offset * 0.10;
    let delta_bezel = vec2<f32>((clamped_uv.x - bezel_center.x) * aspect, clamped_uv.y - bezel_center.y);
    let dist_bezel = length(delta_bezel);

    // 2. Pupila de salida (apertura de mira): se desplaza al contrario que el ojo.
    let pupil_center = center - safe_offset * 0.90;
    let delta_pupil = vec2<f32>((clamped_uv.x - pupil_center.x) * aspect, clamped_uv.y - pupil_center.y);
    let dist_pupil = length(delta_pupil);

    // --- Iris (muelle físico con expansión dinámica de apertura) ---
    let iris_spring = max(0.0, u.c.y);
    let iris_clamped = clamp(u.c.y, 0.0, 1.0);
    let target_clear = max(inner_radius * portrait_fit, 0.05 * portrait_fit);
    let target_feather = max((outer_radius - inner_radius) * portrait_fit, 0.005 * portrait_fit);

    var clear_r: f32 = 0.0;
    var feather_r: f32 = 0.0;
    var blowout: f32 = 0.0;

    if (scoped_state > 0.5) {
        if (iris_spring > 1.0) {
            // Fase de compresión: queda algo más pequeña.
            let overshoot = iris_spring - 1.0;
            clear_r = target_clear - target_clear * 0.28 * overshoot;
            feather_r = target_feather - target_feather * 0.15 * overshoot;
        } else {
            // Fase de estallido: se expande más allá de target_clear durante el retroceso.
            blowout = clamp((1.0 - iris_spring) / 0.40, 0.0, 1.0);
            clear_r = target_clear + target_clear * 0.38 * blowout;
            feather_r = target_feather + target_feather * 0.25 * blowout;
        }
    } else {
        // Transición de salida/entrada: la apertura se abre más allá de la pantalla (1.30).
        let unscope_alpha = clamp(iris_spring, 0.0, 1.0);
        clear_r = mix(1.30, target_clear, unscope_alpha);
        feather_r = mix(0.35, target_feather, unscope_alpha);
    }

    clear_r = max(clear_r, 0.05 * portrait_fit);
    feather_r = max(feather_r, 0.005 * portrait_fit);

    // El bisel exterior tiene un canto metálico limpio.
    let bezel_r = clear_r * 1.03;
    let mask_bezel = 1.0 - smoothstep(bezel_r - 0.004, bezel_r + 0.006, dist_bezel);

    // La pupila de salida se escorza al desviarse el ojo del eje óptico.
    let pupil_r = clear_r * (1.0 - clamp(eye_offset_len * 0.65, 0.0, 1.0));
    let pupil_feather = max(0.010 * portrait_fit, feather_r * 0.22);
    let mask_pupil = 1.0 - smoothstep(pupil_r - pupil_feather, pupil_r + pupil_feather, dist_pupil);

    // Lo que se ve de la escena es la intersección de las dos máscaras.
    let scope_mask = mask_bezel * mask_pupil;

    // Sombra creciente del visor: dentro del bisel, tapada por la pupila desalineada.
    let shadow_crescent = mask_bezel * (1.0 - mask_pupil);

    // Biselado interior del tubo en 3D.
    var safe_eye_dir = vec2<f32>(0.0, 1.0);
    if (eye_offset_len > 0.0001) {
        safe_eye_dir = normalize(eye_offset);
    }
    var safe_bezel_dir = vec2<f32>(0.0);
    if (dist_bezel > 0.0001) {
        safe_bezel_dir = delta_bezel / dist_bezel;
    }
    let tube_dot = dot(safe_bezel_dir, safe_eye_dir);
    let tube_rim_highlight = pow(clamp(tube_dot, 0.0, 1.0), 2.0) * 0.25 * clamp(eye_offset_len * 8.0, 0.0, 1.0);
    let tube_wall_color = vec3<f32>(0.012, 0.012, 0.015) + vec3<f32>(0.065, 0.065, 0.075) * tube_rim_highlight;

    // --- Distorsión de la lente ---
    let edge = clamp(dist_pupil / max(pupil_r, 0.001), 0.0, 1.0);
    var radial_dir = vec2<f32>(0.0);
    if (dist_pupil > 0.0001) {
        radial_dir = normalize(vec2<f32>(delta_pupil.x / aspect, delta_pupil.y));
    }
    let screen_room = min(clamped_uv, vec2<f32>(1.0) - clamped_uv);
    let screen_edge_fade = smoothstep(0.0, 0.14, min(screen_room.x, screen_room.y));

    var glass_gate: f32 = 1.0;
    if (vignette_opacity_in <= 0.5) {
        glass_gate = smoothstep(0.55, 0.95, iris_clamped) * smoothstep(0.40, 0.70, iris_clamped);
    }
    let shockwave = blowout * 0.045 * pow(edge, 2.0) * screen_edge_fade;
    let lens_strength = (0.10 * pow(edge, 1.5) + shockwave) * glass_gate * screen_edge_fade;
    let wobble = blowout * 0.0040 * sin(edge * 18.0) * edge * edge * glass_gate * screen_edge_fade;
    let ripple = blowout * 0.0025 * sin(edge * 27.0 + 2.1) * edge * edge * glass_gate * screen_edge_fade;
    var lens_uv = clamped_uv
        + radial_dir * (lens_strength + wobble)
        + vec2<f32>(-radial_dir.y, radial_dir.x) * ripple;
    lens_uv = clamp(lens_uv, vec2<f32>(0.0005), vec2<f32>(0.9995));

    // Salida rápida fuera del bisel: no lanzar taps de color/desenfoque tras la carcasa negra.
    var out_col = vec3<f32>(0.0);
    let opacity = clamp(vignette_opacity_in, 0.0, 1.0);

    if (mask_bezel > 0.001) {
        var scope_scene_color = vec3<f32>(0.0);
        if (lite) {
            scope_scene_color = textureSampleLevel(screen, samp, lens_uv, 0.0).rgb;
        } else {
            // Aberración de canales durante el estallido y el borde de la sombra creciente.
            let crescent_fringe = smoothstep(0.05, 0.60, shadow_crescent) * 0.0040;
            let chroma_offset = radial_dir * (blowout * 0.0045 * edge) + safe_eye_dir * crescent_fringe;
            if (dot(chroma_offset, chroma_offset) > 1e-9) {
                let uv_r = clamp(lens_uv + chroma_offset, vec2<f32>(0.0005), vec2<f32>(0.9995));
                let uv_b = clamp(lens_uv - chroma_offset, vec2<f32>(0.0005), vec2<f32>(0.9995));
                scope_scene_color = vec3<f32>(
                    textureSampleLevel(screen, samp, uv_r, 0.0).r,
                    textureSampleLevel(screen, samp, lens_uv, 0.0).g,
                    textureSampleLevel(screen, samp, uv_b, 0.0).b
                );
            } else {
                scope_scene_color = textureSampleLevel(screen, samp, lens_uv, 0.0).rgb;
            }
        }

        // --- Enfoque ocular y aberración paraxial (pérdida de foco al moverse) ---
        let focus_blur = smoothstep(0.12, 1.0, edge);
        let parallax_defocus = smoothstep(0.010, 0.12, eye_offset_len);
        let blur_amount = (0.005 * focus_blur * focus_blur + 0.018 * parallax_defocus * defocus_mult)
            * glass_gate * mix(0.35, 1.0, screen_edge_fade);

        var blurred = scope_scene_color;
        if (blur_amount > 0.0002 && scope_mask > 0.001) {
            var taps: i32 = 8;
            if (lite) {
                taps = 4;
            }
            let inv_taps = 1.0 / f32(taps);
            blurred = scope_scene_color * 0.35;
            var weight_sum = 0.35;
            for (var si = 0; si < taps; si = si + 1) {
                let fraction = (f32(si) + 0.5) * inv_taps;
                let radius = sqrt(fraction);
                let angle = f32(si) * 2.39996323;
                let dir = vec2<f32>(cos(angle), sin(angle));
                let offset = dir * radius * vec2<f32>(blur_amount / aspect, blur_amount);
                let tap_uv = clamp(lens_uv + offset, vec2<f32>(0.0005), vec2<f32>(0.9995));
                blurred = blurred + textureSampleLevel(screen, samp, tap_uv, 0.0).rgb;
                weight_sum = weight_sum + 1.0;
            }
            blurred = blurred / weight_sum;
        }

        // --- Retícula (crecimiento dinámico de 0 px a largo máximo y grosor hacia fuera) ---
        var line_growth: f32 = 0.0;
        if (scoped_state > 0.5) {
            line_growth = smoothstep(0.20, 0.98, iris_spring);
        } else {
            line_growth = smoothstep(0.15, 0.95, iris_spring);
        }

        let reticle_center = center - safe_offset * 0.18;
        let reticle_uv = vec2<f32>((clamped_uv.x - reticle_center.x) * aspect, clamped_uv.y - reticle_center.y);

        let base_thickness = 0.0009 * portrait_fit;
        let dynamic_thickness = base_thickness * smoothstep(0.0, 1.0, line_growth);
        let gap = 0.013 * portrait_fit;

        let arm_max_len = clear_r * 1.05;
        let current_arm_len = gap + (arm_max_len - gap) * line_growth;

        let cross_v_thick = 1.0 - smoothstep(dynamic_thickness, dynamic_thickness * 1.9, abs(reticle_uv.x));
        let cross_v_len = 1.0 - smoothstep(current_arm_len - 0.002, current_arm_len + 0.002, abs(reticle_uv.y));
        let cross_v = cross_v_thick * cross_v_len;

        let cross_h_thick = 1.0 - smoothstep(dynamic_thickness, dynamic_thickness * 1.9, abs(reticle_uv.y));
        let cross_h_len = 1.0 - smoothstep(current_arm_len - 0.002, current_arm_len + 0.002, abs(reticle_uv.x));
        let cross_h = cross_h_thick * cross_h_len;

        let gap_mask = smoothstep(gap * 0.8, gap, length(reticle_uv));
        var cross_mask = max(cross_v, cross_h) * gap_mask;

        // Contratación interior de las 4 muescas diagonales (opuesta a la cruz roja).
        let cross_scale = max(u.c.z, 0.1);
        let tick_shift = -gap * (cross_scale - 1.0);
        let safe_min_start = max(0.0075 * portrait_fit, gap * 0.55);
        let tick_start = max(safe_min_start, gap + tick_shift);
        let tick_len = gap;
        let tick_end = tick_start + tick_len;

        var tick: f32 = 0.0;
        for (var k = 0; k < 4; k = k + 1) {
            let ang = 0.785398 + f32(k) * 1.570796;
            let dir = vec2<f32>(cos(ang), sin(ang));
            let along = dot(reticle_uv, dir);
            let perp = abs(dot(reticle_uv, vec2<f32>(-dir.y, dir.x)));
            let seg = (1.0 - smoothstep(dynamic_thickness, dynamic_thickness * 1.9, perp))
                * smoothstep(tick_start - 0.001, tick_start + 0.001, along)
                * (1.0 - smoothstep(tick_end - 0.001, tick_end + 0.001, along));
            tick = max(tick, seg);
        }
        tick = tick * smoothstep(0.15, 0.85, line_growth);
        cross_mask = max(cross_mask, tick * 0.9);
        cross_mask = cross_mask * scope_mask;
        cross_mask = cross_mask * smoothstep(0.40, 0.85, clamp(vignette_opacity_in, 0.0, 1.0));

        let reticle_color = vec3<f32>(0.006, 0.006, 0.006);
        blurred = mix(blurred, reticle_color, clamp(cross_mask * 0.96, 0.0, 1.0));

        // --- Cruz roja central (doble base, expansión por resorte al disparar) ---
        let red_arm_len = 0.0066 * portrait_fit * cross_scale * smoothstep(0.10, 0.90, line_growth);
        let red_arm_thick = 0.00136 * portrait_fit * cross_scale * smoothstep(0.10, 0.90, line_growth);
        let red_border_thick = 0.00090 * portrait_fit * cross_scale;
        let anti_alias = 0.00015;

        let dist_v = max(abs(reticle_uv.x) - red_arm_thick, abs(reticle_uv.y) - red_arm_len);
        let dist_h = max(abs(reticle_uv.x) - red_arm_len, abs(reticle_uv.y) - red_arm_thick);
        let dist_cross = min(dist_v, dist_h);

        let red_cross = 1.0 - smoothstep(0.0, anti_alias, dist_cross);
        let border_cross = 1.0 - smoothstep(red_border_thick, red_border_thick + anti_alias, dist_cross);
        let outline_mask = clamp(border_cross - red_cross, 0.0, 1.0);

        let cross_fade = scope_mask
            * smoothstep(0.40, 0.85, clamp(vignette_opacity_in, 0.0, 1.0))
            * smoothstep(0.20, 0.85, line_growth);
        blurred = mix(blurred, reticle_color, outline_mask * 0.90 * cross_fade);
        blurred = mix(blurred, vec3<f32>(0.95, 0.10, 0.05), red_cross * 0.98 * cross_fade);

        // --- Composición: bisel + pared del tubo + imagen nítida ---
        let outer_housing = vec3<f32>(0.0);
        let inner_aperture = mix(tube_wall_color, blurred, scope_mask);
        let scoped_col = mix(outer_housing, inner_aperture, mask_bezel);
        out_col = mix(scope_scene_color, scoped_col, opacity);
    } else if (opacity < 0.999) {
        // Fuera del bisel mientras aparece/desaparece: se funde hacia negro.
        out_col = textureSampleLevel(screen, samp, clamped_uv, 0.0).rgb * (1.0 - opacity);
    }

    return vec4<f32>(out_col, 1.0);
}
