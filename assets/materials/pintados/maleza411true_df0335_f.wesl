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
var tx_tH: texture_2d<f32>;
@group(3) @binding(5) 
var tx_tN: texture_2d<f32>;
var<private> uOjo: vec3<f32>;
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
var<private> vU: vec2<f32>;
var<private> vL: vec3<f32>;
var<private> vG: f32;
var<private> vF: f32;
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
    let _e9 = x_1;
    let _e10 = x_1;
    return (_e9 * _e10);
}

fn dYn(v: f32) -> f32 {
    var v_1: f32;

    v_1 = v;
    let _e9 = v_1;
    let _e10 = dpdy(_e9);
    return -(_e10);
}

fn dYn_1(v_2: vec2<f32>) -> vec2<f32> {
    var v_3: vec2<f32>;

    v_3 = v_2;
    let _e9 = v_3;
    let _e10 = dpdy(_e9);
    return -(_e10);
}

fn dYn_2(v_4: vec3<f32>) -> vec3<f32> {
    var v_5: vec3<f32>;

    v_5 = v_4;
    let _e9 = v_5;
    let _e10 = dpdy(_e9);
    return -(_e10);
}

fn inverseTransformDirection(dir: vec3<f32>, m: mat4x4<f32>) -> vec3<f32> {
    var dir_1: vec3<f32>;
    var m_1: mat4x4<f32>;

    dir_1 = dir;
    m_1 = m;
    let _e11 = dir_1;
    let _e17 = m_1;
    return normalize((vec4<f32>(_e11.x, _e11.y, _e11.z, 0f) * _e17).xyz);
}

fn trama(p: vec2<f32>) -> f32 {
    var p_1: vec2<f32>;

    p_1 = p;
    let _e34 = p_1;
    return fract((52.982918f * fract(dot(_e34, vec2<f32>(0.06711056f, 0.00583715f)))));
}

fn cubre() -> f32 {
    var q: vec2<f32>;
    var a: vec2<f32>;
    var b: vec2<f32>;
    var l: f32;
    var c: f32;

    let _e31 = vU;
    q = (_e31 * vec2<f32>(2048f, 1024f));
    let _e37 = q;
    let _e38 = dpdx(_e37);
    a = _e38;
    let _e40 = q;
    let _e41 = dYn_1(_e40);
    b = _e41;
    let _e45 = a;
    let _e46 = a;
    let _e48 = b;
    let _e49 = b;
    l = max(0f, (0.5f * log2((max(dot(_e45, _e46), dot(_e48, _e49)) + 0.00000001f))));
    let _e58 = vU;
    let _e59 = textureSample(tx_tN, SC, _e58);
    c = _e59.w;
    let _e62 = c;
    let _e65 = c;
    let _e66 = fwidth(_e65);
    let _e76 = c;
    let _e82 = l;
    return mix(clamp((((_e62 - 0.45f) / max(_e66, 0.02f)) + 0.5f), 0f, 1f), min(1f, (_e76 * 1.25f)), smoothstep(0.6f, 2.4f, _e82));
}

fn frag_main() {
    var diffuseColor: vec4<f32>;
    var totalEmissiveRadiance: vec3<f32>;
    var a_1: f32;
    var to: f32;
    var local: vec3<f32>;
    var tn: vec3<f32>;
    var ht: vec3<f32>;
    var roughnessFactor: f32;
    var metalnessFactor: f32;
    var normal: vec3<f32>;
    var nonPerturbedNormal: vec3<f32>;
    var t: vec3<f32>;

    reflectedLight.indirectDiffuse = vec3(1f);
    reflectedLight.indirectSpecular = vec3(1f);
    let _e39 = global.U_DE[0];
    let _e43 = global.U_DE[61];
    let _e47 = global.U_DE[61];
    let _e51 = global.U_DE[2];
    let _e55 = mix(_e39.xyz, _e43.xyz, vec3((_e47.w * _e51.w)));
    let _e58 = global.U_DE[0];
    diffuseColor = vec4<f32>(_e55.x, _e55.y, _e55.z, _e58.w);
    let _e67 = global.U_DE[1];
    let _e71 = global.U_DE[62];
    let _e75 = global.U_DE[61];
    let _e79 = global.U_DE[2];
    totalEmissiveRadiance = mix(_e67.xyz, _e71.xyz, vec3((_e75.w * _e79.w)));
    let _e85 = cubre();
    let _e88 = vF;
    a_1 = (_e85 * smoothstep(0.1f, 0.34f, _e88));
    let _e92 = a_1;
    let _e95 = FragCoP;
    let _e97 = trama(_e95.xy);
    a_1 = (floor(((_e92 * 4f) + _e97)) * 0.25f);
    let _e102 = a_1;
    if (_e102 < 0.03f) {
        discard;
    }
    let _e105 = vL;
    to = _e105.x;
    let _e108 = to;
    if (_e108 < 1f) {
        let _e119 = to;
        local = mix(vec3<f32>(0.62f, 0.62f, 0.6f), vec3<f32>(1.05f, 1f, 0.92f), vec3(_e119));
    } else {
        let _e130 = to;
        local = mix(vec3<f32>(0.8f, 0.86f, 0.62f), vec3<f32>(1.1f, 0.95f, 0.62f), vec3((_e130 - 1f)));
    }
    let _e136 = local;
    tn = _e136;
    let _e138 = vU;
    let _e139 = textureSample(tx_tH, SC, _e138);
    ht = _e139.xyz;
    let _e142 = vU;
    let _e146 = to;
    if ((_e142.y > 0.5f) && (_e146 < 1f)) {
        let _e150 = ht;
        let _e151 = ht;
        ht = mix(_e150, (dot(_e151, vec3(0.33f)) * vec3<f32>(1.16f, 1.02f, 0.76f)), vec3(0.62f));
    }
    let _e163 = diffuseColor;
    let _e165 = ht;
    let _e166 = tn;
    let _e173 = vL;
    let _e185 = global.U_DE[5];
    let _e189 = (((_e165 * _e166) * mix(1f, (0.4f + (0.6f * smoothstep(0f, 0.55f, _e173.y))), 1f)) * (1f - (0.35f * _e185.x)));
    diffuseColor.x = _e189.x;
    diffuseColor.y = _e189.y;
    diffuseColor.z = _e189.z;
    let _e197 = a_1;
    diffuseColor.w = _e197;
    let _e202 = global.U_DE[5];
    roughnessFactor = mix(0.92f, 0.5f, _e202.x);
    let _e208 = global.U_DE[2];
    metalnessFactor = _e208.x;
    let _e211 = vNormal;
    normal = normalize(_e211);
    let _e214 = normal;
    nonPerturbedNormal = _e214;
    {
        let _e216 = vU;
        let _e217 = textureSample(tx_tN, SC, _e216);
        t = ((_e217.xyz * 2f) - vec3(1f));
        let _e225 = normal;
        let _e226 = t;
        let _e227 = _e226.xy;
        normal = normalize((_e225 + (vec3<f32>(_e227.x, _e227.y, 0f) * 0.45f)));
    }
    material.specularColor = vec3(0.04f);
    let _e242 = diffuseColor;
    let _e244 = metalnessFactor;
    material.specularColorBlended = mix(vec3(0.04f), _e242.xyz, vec3(_e244));
    let _e248 = diffuseColor;
    material.diffuseColor = _e248.xyz;
    let _e251 = roughnessFactor;
    material.roughness = _e251;
    directLight.color = vec3(1f);
    let _e255 = diffuseColor;
    oBase = _e255;
    let _e256 = totalEmissiveRadiance;
    oEmi = _e256;
    let _e257 = roughnessFactor;
    let _e258 = metalnessFactor;
    let _e259 = material;
    oRM = vec4<f32>(_e257, _e258, _e259.specularColor.x, 1f);
    let _e264 = normal;
    let _e270 = viewMatrix;
    oNor = normalize((vec4<f32>(_e264.x, _e264.y, _e264.z, 0f) * _e270).xyz);
    let _e274 = directLight;
    oSun = _e274.color;
    let _e276 = reflectedLight;
    oDif = _e276.indirectDiffuse;
    let _e278 = reflectedLight;
    oSpe = _e278.indirectSpecular;
    return;
}

fn main_1() {
    frag_main();
    let _e32 = oBase;
    salP = _e32;
    return;
}


struct Sal {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec4<f32>,
  @if(MOTION_VECTOR_PREPASS)
  @location(14) wa: vec4<f32>,
  @location(1) wn: vec3<f32>,
  @location(2) vU: vec2<f32>,
  @location(3) vL: vec3<f32>,
  @location(4) vG: f32,
  @location(5) vF: f32,
}

struct Pintado { p: pbr_types::PbrInput, a: f32 }
fn pinta(i: Sal, ff: bool) -> Pintado {
  let mudanza = global.U_DE[3].xyz;
  var vp = view.view_from_world; vp[3] = view.view_from_world * vec4<f32>(mudanza, 1.0);
  viewMatrix = vp;
  cameraPosition = (view.world_position - mudanza);
  uOjo = (view.world_position - mudanza);
  uTime = globals.time;
  FragCoP = i.pos;
  @if(MOTION_VECTOR_PREPASS) { FragCoP = vec4<f32>(i.pos.xy + 5.588238 * f32(globals.frame_count % 64u), i.pos.zw); }
  FrontFaP = ff;
  vViewPosition = -(view.view_from_world * i.wp).xyz;
  vNormal = normalize((view.view_from_world * vec4<f32>(i.wn, 0.0)).xyz);
  vU = i.vU;
  vL = i.vL;
  vG = i.vG;
  vF = i.vF;
  frag_main();
  if (oBase.a < mix(0.5, fract(52.9829189 * fract(dot(FragCoP.xy, vec2<f32>(0.06711056, 0.00583715)))), 0.8)) { discard; }
  oRM.z *= 0.15;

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
  o.mov = calculate_motion_vector(i.wp, i.wa);
  @if(DEFERRED_PREPASS)
  o.deferred = deferred_gbuffer_from_pbr_input(q.p);
  @if(DEFERRED_PREPASS)
  o.luz = q.p.material.deferred_lighting_pass_id;
  return o;
}
@if(PREPASS_PIPELINE && !PREPASS_FRAGMENT)
@fragment
fn fragment(i: Sal) { FragCoP = i.pos; let fuera = textureSample(tx_tN, SC, i.vU).w < 0.42; if (fuera) { discard; } }
@if(!PREPASS_PIPELINE)
@fragment
fn fragment(i: Sal, @builtin(front_facing) ff: bool) -> @location(0) vec4<f32> {
  let q = pinta(i, ff);
  var c = pbr_functions::apply_pbr_lighting(q.p);
  c = pbr_functions::main_pass_post_lighting_processing(q.p, vec4<f32>(c.rgb, q.a));
  return vec4<f32>(c.rgb, q.a);
}
