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
var tx_tWave: texture_2d<f32>;
var<private> uTime: f32;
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
var<private> vW: vec4<f32>;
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
    var h: f32;
    var roughnessFactor: f32;
    var metalnessFactor: f32;
    var local: f32;
    var faceDirection: f32;
    var normal: vec3<f32>;
    var nonPerturbedNormal: vec3<f32>;
    var q: vec2<f32>;
    var a: vec3<f32>;
    var b: vec3<f32>;
    var c: vec3<f32>;
    var d: f32;
    var f: f32;
    var t: vec2<f32>;
    var v_6: vec3<f32>;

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
    {
        let _e80 = vW;
        h = max(_e80.w, 0f);
        let _e85 = diffuseColor;
        let _e91 = diffuseColor;
        let _e95 = h;
        let _e98 = mix(vec3<f32>(0.06f, 0.052f, 0.034f), _e91.xyz, vec3(smoothstep(0.1f, 1.3f, _e95)));
        diffuseColor.x = _e98.x;
        diffuseColor.y = _e98.y;
        diffuseColor.z = _e98.z;
        let _e106 = diffuseColor;
        let _e111 = h;
        diffuseColor.w = (_e106.w * mix(0.3f, 1f, (1f - exp((-(_e111) * 2.6f)))));
    }
    let _e121 = global.U_DE[1];
    roughnessFactor = _e121.w;
    let _e126 = global.U_DE[2];
    metalnessFactor = _e126.x;
    let _e129 = FrontFaP;
    if _e129 {
        local = 1f;
    } else {
        local = -1f;
    }
    let _e134 = local;
    faceDirection = _e134;
    let _e136 = vNormal;
    let _e138 = faceDirection;
    normal = (normalize(_e136) * _e138);
    let _e141 = normal;
    nonPerturbedNormal = _e141;
    {
        let _e143 = vW;
        q = _e143.xz;
        let _e146 = q;
        let _e149 = uTime;
        let _e155 = textureSample(tx_tWave, SR, ((_e146 * 0.021f) + (_e149 * vec2<f32>(0.006f, 0.011f))));
        a = (_e155.xyz - vec3(0.5f));
        let _e161 = q;
        let _e164 = uTime;
        let _e170 = textureSample(tx_tWave, SR, ((_e161 * 0.083f) - (_e164 * vec2<f32>(0.013f, 0.007f))));
        b = (_e170.xyz - vec3(0.5f));
        let _e176 = q;
        let _e179 = uTime;
        let _e186 = textureSample(tx_tWave, SR, ((_e176 * 0.31f) + (_e179 * vec2<f32>(-0.02f, 0.03f))));
        c = (_e186.xyz - vec3(0.5f));
        let _e192 = vViewPosition;
        d = length(_e192);
        let _e197 = d;
        f = (1f / (1f + (_e197 * 0.012f)));
        let _e203 = a;
        let _e207 = b;
        let _e211 = f;
        let _e214 = c;
        let _e218 = f;
        let _e220 = f;
        t = ((((_e203.xy * 0.3f) + ((_e207.xy * 0.24f) * _e211)) + (((_e214.xy * 0.16f) * _e218) * _e220)) * 0.62f);
        let _e226 = cameraPosition;
        let _e227 = vW;
        v_6 = normalize((_e226 - _e227.xyz));
        let _e232 = t;
        let _e235 = v_6;
        let _e242 = t;
        t = (_e232 * min(1f, (((0.42f * max(_e235.y, 0f)) + 0.004f) / max(length(_e242), 0.0001f))));
        let _e249 = viewMatrix;
        let _e250 = t;
        let _e253 = t;
        let _e256 = normalize(vec3<f32>(_e250.x, 1f, _e253.y));
        normal = normalize((_e249 * vec4<f32>(_e256.x, _e256.y, _e256.z, 0f)).xyz);
    }
    material.specularColor = vec3(0.04f);
    let _e271 = diffuseColor;
    let _e273 = metalnessFactor;
    material.specularColorBlended = mix(vec3(0.04f), _e271.xyz, vec3(_e273));
    let _e277 = diffuseColor;
    material.diffuseColor = _e277.xyz;
    let _e280 = roughnessFactor;
    material.roughness = _e280;
    directLight.color = vec3(1f);
    let _e285 = reflectedLight;
    let _e297 = global.U_DE[5];
    let _e305 = global.U_DE[4];
    reflectedLight.indirectSpecular = (_e285.indirectSpecular * mix(mix(vec3<f32>(0.5f, 0.66f, 0.92f), vec3<f32>(0.86f, 0.9f, 0.96f), vec3(_e297.x)), vec3(1f), vec3(_e305.x)));
    let _e310 = diffuseColor;
    oBase = _e310;
    let _e311 = totalEmissiveRadiance;
    oEmi = _e311;
    let _e312 = roughnessFactor;
    let _e313 = metalnessFactor;
    let _e314 = material;
    oRM = vec4<f32>(_e312, _e313, _e314.specularColor.x, 1f);
    let _e319 = normal;
    let _e325 = viewMatrix;
    oNor = normalize((vec4<f32>(_e319.x, _e319.y, _e319.z, 0f) * _e325).xyz);
    let _e329 = directLight;
    oSun = _e329.color;
    let _e331 = reflectedLight;
    oDif = _e331.indirectDiffuse;
    let _e333 = reflectedLight;
    oSpe = _e333.indirectSpecular;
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
  @location(2) vW: vec4<f32>,
}

struct Pintado { p: pbr_types::PbrInput, a: f32 }
fn pinta(i: Sal, ff: bool) -> Pintado {
  let mudanza = global.U_DE[3].xyz;
  var vp = view.view_from_world; vp[3] = view.view_from_world * vec4<f32>(mudanza, 1.0);
  viewMatrix = vp;
  cameraPosition = (view.world_position - mudanza);
  uTime = globals.time;
  FragCoP = i.pos;
  FrontFaP = ff;
  vViewPosition = -(view.view_from_world * i.wp).xyz;
  vNormal = normalize((view.view_from_world * vec4<f32>(i.wn, 0.0)).xyz);
  vW = i.vW;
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
