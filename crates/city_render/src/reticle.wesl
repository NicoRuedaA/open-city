// Mira CS:GO nativa sobre bevy_ui: cruz de cuatro brazos (o punto, anillo, estrella,
// chevrones, corchetes) dibujada con campos de distancia, con borde oscuro crecido hacia
// fuera y hitmarker de cuatro trazos diagonales, sin CEF ni texturas.
import bevy_ui_render::ui_vertex_output::UiVertexOutput;

struct ReticleMaterial {
    geometry: vec4<f32>,
    geometry2: vec4<f32>,
    metrics: vec4<f32>,
    fill: vec4<f32>,
    outline_color: vec4<f32>,
    hit_a: vec4<f32>,
    hit_b: vec4<f32>,
    hit_color: vec4<f32>,
};

@group(1) @binding(0) var<uniform> m: ReticleMaterial;

struct Layer {
    rgb: vec3<f32>,
    a: f32,
};

// Pinta `src` (alfa recto) sobre `dst` y devuelve el resultado también con alfa recto.
fn over(dst: Layer, src_rgb: vec3<f32>, src_a: f32) -> Layer {
    let sa = clamp(src_a, 0.0, 1.0);
    let out_a = sa + dst.a * (1.0 - sa);
    var out_rgb = dst.rgb;
    if (out_a > 0.0001) {
        out_rgb = (src_rgb * sa + dst.rgb * dst.a * (1.0 - sa)) / out_a;
    }
    return Layer(out_rgb, out_a);
}

fn sd_segment(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-6), 0.0, 1.0);
    return length(pa - ba * h);
}

// Cuatro brazos desde `gap_px` hasta `reach`, con medio grosor `half_thickness`.
fn sd_cross(p: vec2<f32>, gap_px: f32, reach: f32, half_thickness: f32) -> f32 {
    let q = abs(p);
    let side = sd_segment(q, vec2<f32>(gap_px, 0.0), vec2<f32>(reach, 0.0));
    let up = sd_segment(q, vec2<f32>(0.0, gap_px), vec2<f32>(0.0, reach));
    return min(side, up) - half_thickness;
}

// Polígono de estrella: las esquinas alternan radio exterior y radio interior.
fn sd_star(p: vec2<f32>, r: f32, inner: f32, points: i32) -> f32 {
    let first = vec2<f32>(0.0, r);
    var d = dot(p - first, p - first);
    var s = 1.0;
    var prev = first;
    let count = clamp(points, 3, 8);
    for (var i: i32 = 1; i <= 16; i = i + 1) {
        var v = first;
        if (i < 2 * count) {
            let ang = f32(i) * 3.14159265 / f32(count) + 1.5707963;
            let rad = select(r * inner, r, i % 2 == 0);
            v = vec2<f32>(cos(ang), sin(ang)) * rad;
        } else if (i == 2 * count) {
            v = first;
        } else {
            break;
        }
        let e = prev - v;
        let w = p - v;
        let b = w - e * clamp(dot(w, e) / max(dot(e, e), 1e-6), 0.0, 1.0);
        d = min(d, dot(b, b));
        let c0 = p.y >= v.y;
        let c1 = p.y < prev.y;
        let c2 = e.x * w.y > e.y * w.x;
        if ((c0 && c1 && c2) || (!c0 && !c1 && !c2)) {
            s = -s;
        }
        prev = v;
    }
    return s * sqrt(d);
}

// Una V: dos líneas desde el vértice a sus dos extremos.
fn sd_v(p: vec2<f32>, apex: vec2<f32>, left: vec2<f32>, right: vec2<f32>, half_thickness: f32) -> f32 {
    return min(sd_segment(p, apex, left), sd_segment(p, apex, right)) - half_thickness;
}

// Cuatro V apuntando hacia fuera.
fn sd_chevrons(p: vec2<f32>, reach: f32, half_thickness: f32) -> f32 {
    let inner = reach * 0.45;
    let half_width = reach * 0.45;
    var d = sd_v(p, vec2<f32>(0.0, -reach), vec2<f32>(-half_width, -inner), vec2<f32>(half_width, -inner), half_thickness);
    d = min(d, sd_v(p, vec2<f32>(0.0, reach), vec2<f32>(-half_width, inner), vec2<f32>(half_width, inner), half_thickness));
    d = min(d, sd_v(p, vec2<f32>(-reach, 0.0), vec2<f32>(-inner, -half_width), vec2<f32>(-inner, half_width), half_thickness));
    d = min(d, sd_v(p, vec2<f32>(reach, 0.0), vec2<f32>(inner, -half_width), vec2<f32>(inner, half_width), half_thickness));
    return d;
}

// Cuatro corchetes en las esquinas de un cuadrado.
fn sd_brackets(p: vec2<f32>, reach: f32, arm: f32, half_thickness: f32) -> f32 {
    let q = abs(p);
    let d = sd_segment(q, vec2<f32>(reach - arm, reach), vec2<f32>(reach, reach));
    return min(d, sd_segment(q, vec2<f32>(reach, reach - arm), vec2<f32>(reach, reach))) - half_thickness;
}

// Hitmarker CS: cuatro trazos diagonales simétricos (uno por cuadrante con abs(p)).
fn sd_hit_ticks(p: vec2<f32>, inner: f32, len: f32, half_thickness: f32) -> f32 {
    let q = abs(p);
    let a = inner;
    let b = inner + len;
    return sd_segment(q, vec2<f32>(a, a), vec2<f32>(b, b)) - half_thickness;
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let extent = m.metrics.y;
    let p = (in.uv - vec2<f32>(0.5, 0.5)) * (2.0 * extent);
    // Un píxel de pantalla en px de referencia: suaviza cada borde sin fwidth().
    let aa = max(m.metrics.w, 0.0001);

    let shape = i32(round(m.geometry.x));
    let gap_px = m.geometry.y;
    let reach_px = max(m.geometry.z, gap_px + 0.001);
    let half_t = m.geometry.w * 0.5;
    let dot_r = m.geometry2.x;
    let radius_px = m.geometry2.y;
    let star_points = i32(round(m.geometry2.z));
    let star_inner = m.geometry2.w;

    var d = length(p) - dot_r;
    if (shape == 0) {
        d = min(sd_cross(p, gap_px, reach_px, half_t), length(p) - dot_r);
    } else if (shape == 1) {
        d = length(p) - dot_r;
    } else if (shape == 2) {
        d = abs(length(p) - radius_px) - half_t;
    } else if (shape == 3) {
        d = sd_star(p, radius_px, star_inner, star_points);
    } else if (shape == 4) {
        d = sd_chevrons(p, radius_px, half_t);
    } else if (shape == 5) {
        d = sd_brackets(p, radius_px, radius_px * 0.4, half_t);
    } else {
        d = sd_cross(p, gap_px, reach_px, half_t);
    }

    let base = clamp(m.metrics.z, 0.0, 1.0);
    var layer = Layer(vec3<f32>(0.0), 0.0);
    if (base > 0.0) {
        let fill_cov = 1.0 - smoothstep(-aa, aa, d);
        let fill_a = fill_cov * m.fill.a * base;
        // El borde oscuro es la misma forma crecida hacia fuera, solo donde no tapa el relleno.
        let outline_w = m.metrics.x;
        if (outline_w > 0.0) {
            let od = d - outline_w;
            let outline_cov = (1.0 - smoothstep(-aa, aa, od)) * (1.0 - fill_cov);
            layer = over(layer, m.outline_color.rgb, outline_cov * m.outline_color.a * base);
        }
        layer = over(layer, m.fill.rgb, fill_a);
    }

    // Hitmarker: se dibuja aunque la cruz no (disparo desde cadera, base = 0).
    let hit = clamp(m.hit_a.x, 0.0, 1.0);
    if (hit > 0.0) {
        let progress = clamp(1.0 - hit, 0.0, 1.0);
        let ease = 1.0 - pow(1.0 - progress, 2.0);
        let kick = ease * m.hit_b.x;
        let fade = smoothstep(0.0, 0.03, progress) * smoothstep(0.0, 0.40, hit);
        let d_hit = sd_hit_ticks(p, m.hit_a.y + kick, m.hit_a.z, m.hit_a.w * 0.5);
        let hit_cov = 1.0 - smoothstep(-aa, aa, d_hit);
        let outline_w = m.metrics.x;
        if (outline_w > 0.0) {
            let od = d_hit - outline_w * 0.75;
            let ocov = (1.0 - smoothstep(-aa, aa, od)) * (1.0 - hit_cov);
            layer = over(layer, m.outline_color.rgb, ocov * m.outline_color.a * fade);
        }
        layer = over(layer, m.hit_color.rgb, hit_cov * m.hit_color.a * fade);
    }

    return vec4<f32>(
        clamp(layer.rgb, vec3<f32>(0.0), vec3<f32>(1.0)),
        clamp(layer.a, 0.0, 1.0),
    );
}
