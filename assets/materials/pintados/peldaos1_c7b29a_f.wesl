import bevy_pbr::render::{pbr_functions, pbr_types, mesh_types, mesh_view_bindings::view};
@if(PREPASS_PIPELINE && DEFERRED_PREPASS) import bevy_pbr::deferred::functions::deferred_gbuffer_from_pbr_input;
@if(PREPASS_PIPELINE && MOTION_VECTOR_PREPASS) import bevy_pbr::render::pbr_prepass_functions::calculate_motion_vector;
@if(PREPASS_PIPELINE) import bevy_render::globals::Globals;
@if(!PREPASS_PIPELINE) import bevy_pbr::render::mesh_view_bindings::globals;
@if(PREPASS_PIPELINE) @group(0) @binding(1) var<uniform> globals: Globals;
struct Un {
    U_DE: array<vec4<f32>, 64>,
}

struct Ma {
    specularColor: vec3<f32>,
    specularColorBlended: vec3<f32>,
    diffuseColor: vec3<f32>,
    roughness: f32,
}

struct Rl {
    directDiffuse: vec3<f32>,
    directSpecular: vec3<f32>,
    indirectDiffuse: vec3<f32>,
    indirectSpecular: vec3<f32>,
}

struct Dl {
    color: vec3<f32>,
    direction: vec3<f32>,
}

struct FragmentOutput {
    @location(0) salP: vec4<f32>,
}

@group(3) @binding(0) 
var<uniform> global: Un;
@group(3) @binding(1) 
var SR: sampler;
@group(3) @binding(2) 
var SC: sampler;
@group(3) @binding(3) 
var SN: sampler;
@group(3) @binding(4) 
var tx_tNoise: texture_2d<f32>;
var<private> material: Ma;
var<private> reflectedLight: Rl;
var<private> directLight: Dl;
var<private> modelMatrix: mat4x4<f32>;
var<private> viewMatrix: mat4x4<f32>;
var<private> cameraPosition: vec3<f32>;
var<private> vViewPosition: vec3<f32>;
var<private> vNormal: vec3<f32>;
var<private> FragCoP: vec4<f32>;
var<private> FragColP: vec4<f32>;
var<private> FrontFaP: bool;
var<private> vP: vec3<f32>;
var<private> vU: vec3<f32>;
var<private> oBase: vec4<f32>;
var<private> oEmi: vec3<f32>;
var<private> oNor: vec3<f32>;
var<private> oSun: vec3<f32>;
var<private> oDif: vec3<f32>;
var<private> oSpe: vec3<f32>;
var<private> oRM: vec4<f32>;
var<private> salP: vec4<f32>;

fn pow2_(x: f32) -> f32 {
    var x_1: f32;

    x_1 = x;
    let _e8 = x_1;
    let _e9 = x_1;
    return (_e8 * _e9);
}

fn dYn(v: f32) -> f32 {
    var v_1: f32;

    v_1 = v;
    let _e8 = v_1;
    let _e9 = dpdy(_e8);
    return -(_e9);
}

fn dYn_1(v_2: vec2<f32>) -> vec2<f32> {
    var v_3: vec2<f32>;

    v_3 = v_2;
    let _e8 = v_3;
    let _e9 = dpdy(_e8);
    return -(_e9);
}

fn dYn_2(v_4: vec3<f32>) -> vec3<f32> {
    var v_5: vec3<f32>;

    v_5 = v_4;
    let _e8 = v_5;
    let _e9 = dpdy(_e8);
    return -(_e9);
}

fn inverseTransformDirection(dir: vec3<f32>, m: mat4x4<f32>) -> vec3<f32> {
    var dir_1: vec3<f32>;
    var m_1: mat4x4<f32>;

    dir_1 = dir;
    m_1 = m;
    let _e10 = dir_1;
    let _e16 = m_1;
    return normalize((vec4<f32>(_e10.x, _e10.y, _e10.z, 0f) * _e16).xyz);
}

fn frag_main() {
    var diffuseColor: vec4<f32>;
    var totalEmissiveRadiance: vec3<f32>;
    var k: f32;
    var cer: f32;
    var local: vec2<f32>;
    var q: vec2<f32>;
    var a: f32;
    var b: f32;
    var c: f32;
    var g: vec3<f32>;
    var lo: f32;
    var id: f32;
    var ju: f32;
    var az: f32;
    var t: vec2<f32>;
    var f: vec2<f32>;
    var t_1: vec2<f32>;
    var f_1: vec2<f32>;
    var su: f32;
    var mu: f32;
    var roughnessFactor: f32;
    var metalnessFactor: f32;
    var local_1: f32;
    var faceDirection: f32;
    var normal: vec3<f32>;
    var nonPerturbedNormal: vec3<f32>;

    reflectedLight.indirectDiffuse = vec3(1f);
    reflectedLight.indirectSpecular = vec3(1f);
    let _e34 = global.U_DE[0];
    let _e38 = global.U_DE[61];
    let _e42 = global.U_DE[61];
    let _e46 = global.U_DE[2];
    let _e50 = mix(_e34.xyz, _e38.xyz, vec3((_e42.w * _e46.w)));
    let _e53 = global.U_DE[0];
    diffuseColor = vec4<f32>(_e50.x, _e50.y, _e50.z, _e53.w);
    let _e62 = global.U_DE[1];
    let _e66 = global.U_DE[62];
    let _e70 = global.U_DE[61];
    let _e74 = global.U_DE[2];
    totalEmissiveRadiance = mix(_e62.xyz, _e66.xyz, vec3((_e70.w * _e74.w)));
    let _e80 = vU;
    k = floor((_e80.z + 0.5f));
    let _e89 = vViewPosition;
    cer = (1f - smoothstep(12f, 45f, length(_e89)));
    {
        let _e94 = k;
        if (_e94 < 0.5f) {
            let _e97 = vP;
            let _e99 = vP;
            let _e102 = vP;
            local = vec2<f32>((_e97.x + _e99.z), _e102.y);
        } else {
            let _e105 = vP;
            local = _e105.xz;
        }
        let _e108 = local;
        q = _e108;
        let _e110 = q;
        let _e113 = textureSample(tx_tNoise, SR, (_e110 * 0.17f));
        a = _e113.x;
        let _e116 = q;
        let _e119 = textureSample(tx_tNoise, SR, (_e116 * 1.1f));
        b = _e119.y;
        let _e122 = q;
        let _e125 = textureSample(tx_tNoise, SR, (_e122 * 6f));
        c = _e125.w;
        let _e136 = a;
        g = mix(vec3<f32>(0.265f, 0.25f, 0.225f), vec3<f32>(0.335f, 0.318f, 0.285f), vec3(_e136));
        let _e140 = g;
        let _e143 = b;
        g = (_e140 * (0.8f + (0.26f * _e143)));
        let _e147 = g;
        let _e149 = c;
        let _e154 = cer;
        g = (_e147 * (1f + (((_e149 - 0.5f) * 0.3f) * _e154)));
        let _e158 = vU;
        lo = (_e158.x / 1.18f);
        let _e163 = lo;
        id = floor(_e163);
        let _e166 = lo;
        let _e169 = lo;
        ju = (min(fract(_e166), (1f - fract(_e169))) * 1.18f);
        let _e176 = id;
        let _e179 = vP;
        az = fract((sin(((_e176 * 12.9f) + (floor((_e179.y * 6.25f)) * 4.1f))) * 437.5f));
        let _e192 = k;
        let _e195 = k;
        if ((_e192 > 0.5f) && (_e195 < 2.5f)) {
            let _e199 = g;
            let _e202 = az;
            g = (_e199 * (0.88f + (0.24f * _e202)));
        }
        let _e206 = k;
        if (_e206 > 2.5f) {
            {
                let _e209 = vU;
                let _e214 = vU;
                let _e218 = floor((_e214.y / 0.4f));
                let _e226 = vU;
                t = vec2<f32>(((_e209.x / 0.6f) + (0.5f * (_e218 - (floor((_e218 / 2f)) * 2f)))), (_e226.y / 0.4f));
                let _e232 = t;
                let _e235 = t;
                f = (min(fract(_e232), (vec2(1f) - fract(_e235))) * vec2<f32>(0.6f, 0.4f));
                let _e245 = f;
                let _e247 = f;
                ju = min(_e245.x, _e247.y);
                let _e250 = g;
                let _e253 = t;
                g = (_e250 * (0.9f + (0.2f * fract((sin(dot(floor(_e253), vec2<f32>(12.9f, 78.2f))) * 437.5f)))));
            }
        }
        let _e266 = k;
        if (_e266 < 0.5f) {
            {
                let _e269 = vP;
                let _e271 = vP;
                let _e277 = vP;
                let _e281 = floor((_e277.y / 0.32f));
                let _e289 = vP;
                t_1 = vec2<f32>((((_e269.x + _e271.z) / 0.8f) + (0.5f * (_e281 - (floor((_e281 / 2f)) * 2f)))), (_e289.y / 0.32f));
                let _e295 = t_1;
                let _e298 = t_1;
                f_1 = (min(fract(_e295), (vec2(1f) - fract(_e298))) * vec2<f32>(0.8f, 0.32f));
                let _e308 = f_1;
                let _e310 = f_1;
                ju = min(_e308.x, _e310.y);
                let _e313 = g;
                let _e316 = t_1;
                g = (_e313 * (0.72f + (0.2f * fract((sin(dot(floor(_e316), vec2<f32>(12.9f, 78.2f))) * 437.5f)))));
            }
        }
        let _e329 = g;
        let _e332 = g;
        let _e335 = ju;
        let _e337 = cer;
        g = mix((_e329 * 0.42f), _e332, vec3(smoothstep(0.002f, 0.009f, (_e335 + ((1f - _e337) * 0.006f)))));
        let _e345 = k;
        let _e348 = k;
        if ((_e345 > 1.5f) && (_e348 < 2.5f)) {
            {
                let _e352 = g;
                let _e357 = vU;
                g = (_e352 * mix(1.16f, 1f, smoothstep(0.02f, 0.06f, _e357.y)));
                let _e364 = vU;
                let _e367 = b;
                su = smoothstep(0.2f, 0.33f, (_e364.y + (0.1f * (_e367 - 0.5f))));
                let _e374 = g;
                let _e379 = su;
                g = mix(_e374, vec3<f32>(0.095f, 0.085f, 0.065f), vec3((_e379 * 0.55f)));
            }
        }
        let _e384 = k;
        let _e387 = k;
        if ((_e384 > 0.5f) && (_e387 < 1.5f)) {
            {
                let _e391 = g;
                g = (_e391 * 0.8f);
                let _e394 = g;
                let _e397 = g;
                let _e400 = vU;
                g = mix((_e394 * 0.62f), _e397, vec3(smoothstep(0f, 0.045f, _e400.y)));
                let _e405 = g;
                let _e410 = vU;
                g = (_e405 * mix(0.72f, 1f, smoothstep(0f, 0.018f, abs((_e410.y - 0.125f)))));
            }
        }
        let _e420 = a;
        let _e423 = b;
        mu = smoothstep(0.66f, 0.82f, ((_e420 * 0.5f) + (_e423 * 0.5f)));
        let _e429 = g;
        let _e434 = mu;
        g = mix(_e429, vec3<f32>(0.075f, 0.085f, 0.035f), vec3((_e434 * 0.35f)));
        let _e439 = diffuseColor;
        let _e441 = g;
        let _e446 = global.U_DE[4];
        let _e449 = (_e441 * mix(1f, 0.62f, _e446.x));
        diffuseColor.x = _e449.x;
        diffuseColor.y = _e449.y;
        diffuseColor.z = _e449.z;
    }
    let _e460 = global.U_DE[4];
    let _e463 = k;
    roughnessFactor = mix(0.86f, 0.3f, (_e460.x * step(1.5f, _e463)));
    let _e470 = global.U_DE[2];
    metalnessFactor = _e470.x;
    let _e473 = FrontFaP;
    if _e473 {
        local_1 = 1f;
    } else {
        local_1 = -1f;
    }
    let _e478 = local_1;
    faceDirection = _e478;
    let _e480 = vNormal;
    let _e482 = faceDirection;
    normal = (normalize(_e480) * _e482);
    let _e485 = normal;
    nonPerturbedNormal = _e485;
    material.specularColor = vec3(0.04f);
    let _e493 = diffuseColor;
    let _e495 = metalnessFactor;
    material.specularColorBlended = mix(vec3(0.04f), _e493.xyz, vec3(_e495));
    let _e499 = diffuseColor;
    material.diffuseColor = _e499.xyz;
    let _e502 = roughnessFactor;
    material.roughness = _e502;
    directLight.color = vec3(1f);
    let _e506 = diffuseColor;
    oBase = _e506;
    let _e507 = totalEmissiveRadiance;
    oEmi = _e507;
    let _e508 = roughnessFactor;
    let _e509 = metalnessFactor;
    let _e510 = material;
    oRM = vec4<f32>(_e508, _e509, _e510.specularColor.x, 1f);
    let _e515 = normal;
    let _e521 = viewMatrix;
    oNor = normalize((vec4<f32>(_e515.x, _e515.y, _e515.z, 0f) * _e521).xyz);
    let _e525 = directLight;
    oSun = _e525.color;
    let _e527 = reflectedLight;
    oDif = _e527.indirectDiffuse;
    let _e529 = reflectedLight;
    oSpe = _e529.indirectSpecular;
    return;
}

fn main_1() {
    frag_main();
    let _e27 = oBase;
    salP = _e27;
    return;
}


struct Sal {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec4<f32>,
  @location(1) wn: vec3<f32>,
  @location(2) vP: vec3<f32>,
  @location(3) vU: vec3<f32>,
}

struct Pintado { p: pbr_types::PbrInput, a: f32 }
fn pinta(i: Sal, ff: bool) -> Pintado {
  let mudanza = global.U_DE[3].xyz;
  var vp = view.view_from_world; vp[3] = view.view_from_world * vec4<f32>(mudanza, 1.0);
  viewMatrix = vp;
  cameraPosition = (view.world_position - mudanza);
  FragCoP = i.pos;
  FrontFaP = ff;
  vViewPosition = -(view.view_from_world * i.wp).xyz;
  vNormal = normalize((view.view_from_world * vec4<f32>(i.wn, 0.0)).xyz);
  vP = i.vP;
  vU = i.vU;
  frag_main();

  var p = pbr_types::pbr_input_new();
  p.material.base_color = vec4<f32>(clamp(oBase.rgb, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
  p.material.emissive = vec4<f32>(max(oEmi, vec3<f32>(0.0)) * global.U_DE[3].w * view.exposure, 0.0);
  p.material.perceptual_roughness = clamp(oRM.x, 0.045, 1.0); p.material.metallic = clamp(oRM.y, 0.0, 1.0);
  var deja = clamp(oSpe.x, 0.0, 1.0);
  let f0 = mix(0.0202 * deja, max(oRM.z, 0.0), smoothstep(0.85, 1.0, deja));
  p.material.reflectance = vec3<f32>(clamp(sqrt(f0 / 0.16), 0.0, 1.0));
  p.material.flags |= pbr_types::STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT;
  p.flags = mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT;
  p.frag_coord = i.pos; p.world_position = i.wp;
  p.world_normal = normalize(i.wn) * select(-1.0, 1.0, ff);
  p.N = normalize(oNor); p.V = pbr_functions::calculate_view(i.wp, false);
  p.diffuse_occlusion = clamp(oDif, vec3<f32>(0.0), vec3<f32>(1.0)); p.specular_occlusion = clamp(oSpe.x, 0.0, 1.0);
  return Pintado(p, oBase.a);
}
@if(PREPASS_PIPELINE && PREPASS_FRAGMENT)
struct SalF {
  @if(NORMAL_PREPASS)
  @location(0) normal: vec4<f32>,
  @if(MOTION_VECTOR_PREPASS)
  @location(1) mov: vec2<f32>,
  @if(DEFERRED_PREPASS)
  @location(2) deferred: vec4<u32>,
  @if(DEFERRED_PREPASS)
  @location(3) luz: u32,
}
@if(PREPASS_PIPELINE && PREPASS_FRAGMENT)
@fragment
fn fragment(i: Sal, @builtin(front_facing) ff: bool) -> SalF {
  let q = pinta(i, ff);
  var o: SalF;
  @if(NORMAL_PREPASS)
  o.normal = vec4<f32>(q.p.world_normal * 0.5 + vec3<f32>(0.5), 1.0);
  @if(MOTION_VECTOR_PREPASS)
  o.mov = calculate_motion_vector(i.wp, i.wp);
  @if(DEFERRED_PREPASS)
  o.deferred = deferred_gbuffer_from_pbr_input(q.p);
  @if(DEFERRED_PREPASS)
  o.luz = q.p.material.deferred_lighting_pass_id;
  return o;
}
@if(PREPASS_PIPELINE && !PREPASS_FRAGMENT)
@fragment
fn fragment(i: Sal, @builtin(front_facing) ff: bool) { let q = pinta(i, ff); }
@if(!PREPASS_PIPELINE)
@fragment
fn fragment(i: Sal, @builtin(front_facing) ff: bool) -> @location(0) vec4<f32> {
  let q = pinta(i, ff);
  var c = pbr_functions::apply_pbr_lighting(q.p);
  c = pbr_functions::main_pass_post_lighting_processing(q.p, vec4<f32>(c.rgb, q.a));
  return vec4<f32>(c.rgb, q.a);
}
