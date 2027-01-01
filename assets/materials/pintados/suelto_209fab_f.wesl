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

const MED: array<vec3<f32>, 23> = array<vec3<f32>, 23>(vec3<f32>(0.247f, 0.231f, 0.218f), vec3<f32>(0.222f, 0.182f, 0.138f), vec3<f32>(0.162f, 0.12f, 0.047f), vec3<f32>(0.333f, 0.245f, 0.11f), vec3<f32>(0.309f, 0.243f, 0.184f), vec3<f32>(0.211f, 0.139f, 0.084f), vec3<f32>(0.196f, 0.098f, 0.048f), vec3<f32>(0.455f, 0.209f, 0.114f), vec3<f32>(0.266f, 0.17f, 0.109f), vec3<f32>(0.286f, 0.141f, 0.088f), vec3<f32>(0.279f, 0.252f, 0.203f), vec3<f32>(0.416f, 0.374f, 0.359f), vec3<f32>(0.473f, 0.371f, 0.264f), vec3<f32>(0.336f, 0.091f, 0.026f), vec3<f32>(0.108f, 0.082f, 0.06f), vec3<f32>(0.194f, 0.138f, 0.068f), vec3<f32>(0.531f, 0.272f, 0.173f), vec3<f32>(0.137f, 0.11f, 0.089f), vec3<f32>(0.368f, 0.216f, 0.099f), vec3<f32>(0.099f, 0.097f, 0.081f), vec3<f32>(0.282f, 0.238f, 0.202f), vec3<f32>(0.418f, 0.393f, 0.368f), vec3<f32>(0.224f, 0.238f, 0.249f));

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
@group(3) @binding(18) 
var tx_tCol: texture_2d_array<f32>;
@group(3) @binding(19) 
var tx_tNrm: texture_2d_array<f32>;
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
var<private> vO: vec2<f32>;
var<private> vW: vec3<f32>;
var<private> oBase: vec4<f32>;
var<private> oEmi: vec3<f32>;
var<private> oNor: vec3<f32>;
var<private> oSun: vec3<f32>;
var<private> oDif: vec3<f32>;
var<private> oSpe: vec3<f32>;
var<private> oRM: vec4<f32>;
var<private> gRo: f32 = 1f;
var<private> gNo: vec2<f32>;
var<private> salP: vec4<f32>;

fn pow2_(x: f32) -> f32 {
    var x_1: f32;

    x_1 = x;
    let _e10 = x_1;
    let _e11 = x_1;
    return (_e10 * _e11);
}

fn dYn(v: f32) -> f32 {
    var v_1: f32;

    v_1 = v;
    let _e10 = v_1;
    let _e11 = dpdy(_e10);
    return -(_e11);
}

fn dYn_1(v_2: vec2<f32>) -> vec2<f32> {
    var v_3: vec2<f32>;

    v_3 = v_2;
    let _e10 = v_3;
    let _e11 = dpdy(_e10);
    return -(_e11);
}

fn dYn_2(v_4: vec3<f32>) -> vec3<f32> {
    var v_5: vec3<f32>;

    v_5 = v_4;
    let _e10 = v_5;
    let _e11 = dpdy(_e10);
    return -(_e11);
}

fn inverseTransformDirection(dir: vec3<f32>, m: mat4x4<f32>) -> vec3<f32> {
    var dir_1: vec3<f32>;
    var m_1: mat4x4<f32>;

    dir_1 = dir;
    m_1 = m;
    let _e12 = dir_1;
    let _e18 = m_1;
    return normalize((vec4<f32>(_e12.x, _e12.y, _e12.z, 0f) * _e18).xyz);
}

fn rel(l: i32, p: vec2<f32>) -> vec3<f32> {
    var l_1: i32;
    var p_1: vec2<f32>;
    var local: array<vec3<f32>, 23> = MED;

    l_1 = l;
    p_1 = p;
    let _e35 = p_1;
    let _e36 = l_1;
    let _e40 = vec3<f32>(_e35.x, _e35.y, f32(_e36));
    let _e44 = textureSample(tx_tCol, SR, _e40.xy, i32(floor(_e40.z + 0.5)));
    let _e46 = l_1;
    let _e50 = local[_e46];
    return (_e44.xyz / _e50);
}

fn nrm(l_2: i32, p_2: vec2<f32>) -> vec3<f32> {
    var l_3: i32;
    var p_3: vec2<f32>;
    var v_6: vec3<f32>;

    l_3 = l_2;
    p_3 = p_2;
    let _e35 = p_3;
    let _e36 = l_3;
    let _e40 = vec3<f32>(_e35.x, _e35.y, f32(_e36));
    let _e44 = textureSample(tx_tNrm, SR, _e40.xy, i32(floor(_e40.z + 0.5)));
    v_6 = _e44.xyz;
    let _e47 = v_6;
    let _e53 = ((_e47.xy * 2f) - vec2(1f));
    let _e54 = v_6;
    return vec3<f32>(_e53.x, _e53.y, _e54.z);
}

fn frag_main() {
    var diffuseColor: vec4<f32>;
    var totalEmissiveRadiance: vec3<f32>;
    var p_4: vec2<f32>;
    var a: vec3<f32>;
    var b: vec3<f32>;
    var r: f32;
    var moj: f32;
    var hie: f32;
    var t: vec3<f32>;
    var g: vec3<f32>;
    var c: vec3<f32>;
    var n: vec3<f32>;
    var roughnessFactor: f32;
    var metalnessFactor: f32;
    var local_1: f32;
    var faceDirection: f32;
    var normal: vec3<f32>;
    var nonPerturbedNormal: vec3<f32>;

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
    let _e85 = vW;
    p_4 = _e85.xz;
    let _e88 = p_4;
    let _e91 = textureSample(tx_tNoise, SR, (_e88 * 0.11f));
    a = _e91.xyz;
    let _e94 = p_4;
    let _e97 = textureSample(tx_tNoise, SR, (_e94 * 0.6f));
    b = _e97.xyz;
    let _e100 = vO;
    let _e102 = a;
    let _e109 = b;
    r = ((_e100.x + ((_e102.y - 0.5f) * 0.25f)) + ((_e109.x - 0.5f) * 0.1f));
    let _e120 = r;
    moj = (1f - smoothstep(0.1f, 0.55f, _e120));
    let _e126 = r;
    let _e127 = a;
    hie = smoothstep(0.38f, 0.72f, (_e126 + ((_e127.z - 0.5f) * 0.9f)));
    let _e137 = p_4;
    let _e141 = rel(6i, (_e137 / vec2(1.7f)));
    t = _e141;
    let _e144 = p_4;
    let _e148 = rel(3i, (_e144 / vec2(2f)));
    g = _e148;
    let _e158 = moj;
    let _e161 = t;
    let _e166 = t;
    c = (mix(vec3<f32>(0.15f, 0.122f, 0.084f), vec3<f32>(0.05f, 0.042f, 0.031f), vec3(_e158)) * mix(vec3(dot(_e161, vec3(0.33f))), _e166, vec3(0.6f)));
    let _e172 = c;
    let _e177 = g;
    let _e179 = hie;
    c = mix(_e172, (vec3<f32>(0.105f, 0.103f, 0.048f) * _e177), vec3((_e179 * 0.8f)));
    let _e184 = diffuseColor;
    let _e186 = c;
    let _e191 = global.U_DE[4];
    let _e195 = (_e186 * (1f - (0.4f * _e191.x)));
    diffuseColor.x = _e195.x;
    diffuseColor.y = _e195.y;
    diffuseColor.z = _e195.z;
    let _e203 = p_4;
    let _e207 = nrm(6i, (_e203 / vec2(1.7f)));
    let _e209 = p_4;
    let _e213 = nrm(3i, (_e209 / vec2(2f)));
    let _e214 = hie;
    n = mix(_e207, _e213, vec3((_e214 * 0.8f)));
    let _e220 = n;
    gNo = _e220.xy;
    let _e222 = n;
    let _e225 = moj;
    let _e230 = global.U_DE[4];
    gRo = mix(_e222.z, 0.32f, max((_e225 * 0.85f), (_e230.x * 0.5f)));
    let _e239 = vO;
    let _e241 = b;
    let _e252 = vViewPosition;
    let _e256 = global.U_DE[5];
    diffuseColor.w = (smoothstep(0.02f, 0.45f, (_e239.y + ((_e241.y - 0.5f) * 0.2f))) * (1f - smoothstep(0.78f, 1f, (length(_e252) / _e256.y))));
    let _e263 = gRo;
    roughnessFactor = _e263;
    let _e267 = global.U_DE[2];
    metalnessFactor = _e267.x;
    let _e270 = FrontFaP;
    if _e270 {
        local_1 = 1f;
    } else {
        local_1 = -1f;
    }
    let _e275 = local_1;
    faceDirection = _e275;
    let _e277 = vNormal;
    normal = normalize(_e277);
    let _e280 = normal;
    nonPerturbedNormal = _e280;
    let _e282 = normal;
    let _e283 = viewMatrix;
    let _e284 = gNo;
    let _e287 = gNo;
    normal = normalize((_e282 + ((_e283 * vec4<f32>(_e284.x, 0f, -(_e287.y), 0f)).xyz * 0.8f)));
    material.specularColor = vec3(0.04f);
    let _e304 = diffuseColor;
    let _e306 = metalnessFactor;
    material.specularColorBlended = mix(vec3(0.04f), _e304.xyz, vec3(_e306));
    let _e310 = diffuseColor;
    material.diffuseColor = _e310.xyz;
    let _e313 = roughnessFactor;
    material.roughness = _e313;
    directLight.color = vec3(1f);
    let _e317 = diffuseColor;
    oBase = _e317;
    let _e318 = totalEmissiveRadiance;
    oEmi = _e318;
    let _e319 = roughnessFactor;
    let _e320 = metalnessFactor;
    let _e321 = material;
    oRM = vec4<f32>(_e319, _e320, _e321.specularColor.x, 1f);
    let _e326 = normal;
    let _e332 = viewMatrix;
    oNor = normalize((vec4<f32>(_e326.x, _e326.y, _e326.z, 0f) * _e332).xyz);
    let _e336 = directLight;
    oSun = _e336.color;
    let _e338 = reflectedLight;
    oDif = _e338.indirectDiffuse;
    let _e340 = reflectedLight;
    oSpe = _e340.indirectSpecular;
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
  @location(1) wn: vec3<f32>,
  @location(2) vO: vec2<f32>,
  @location(3) vW: vec3<f32>,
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
  vO = i.vO;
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
