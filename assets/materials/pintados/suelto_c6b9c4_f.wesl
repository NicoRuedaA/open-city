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
    let _e7 = x_1;
    let _e8 = x_1;
    return (_e7 * _e8);
}

fn dYn(v: f32) -> f32 {
    var v_1: f32;

    v_1 = v;
    let _e7 = v_1;
    let _e8 = dpdy(_e7);
    return -(_e8);
}

fn dYn_1(v_2: vec2<f32>) -> vec2<f32> {
    var v_3: vec2<f32>;

    v_3 = v_2;
    let _e7 = v_3;
    let _e8 = dpdy(_e7);
    return -(_e8);
}

fn dYn_2(v_4: vec3<f32>) -> vec3<f32> {
    var v_5: vec3<f32>;

    v_5 = v_4;
    let _e7 = v_5;
    let _e8 = dpdy(_e7);
    return -(_e8);
}

fn inverseTransformDirection(dir: vec3<f32>, m: mat4x4<f32>) -> vec3<f32> {
    var dir_1: vec3<f32>;
    var m_1: mat4x4<f32>;

    dir_1 = dir;
    m_1 = m;
    let _e9 = dir_1;
    let _e15 = m_1;
    return normalize((vec4<f32>(_e9.x, _e9.y, _e9.z, 0f) * _e15).xyz);
}

fn frag_main() {
    var diffuseColor: vec4<f32>;
    var totalEmissiveRadiance: vec3<f32>;
    var roughnessFactor: f32;
    var metalnessFactor: f32;
    var local: f32;
    var faceDirection: f32;
    var normal: vec3<f32>;
    var nonPerturbedNormal: vec3<f32>;

    reflectedLight.indirectDiffuse = vec3(1f);
    reflectedLight.indirectSpecular = vec3(1f);
    let _e31 = global.U_DE[0];
    let _e35 = global.U_DE[61];
    let _e39 = global.U_DE[61];
    let _e43 = global.U_DE[2];
    let _e47 = mix(_e31.xyz, _e35.xyz, vec3((_e39.w * _e43.w)));
    let _e50 = global.U_DE[0];
    diffuseColor = vec4<f32>(_e47.x, _e47.y, _e47.z, _e50.w);
    let _e59 = global.U_DE[1];
    let _e63 = global.U_DE[62];
    let _e67 = global.U_DE[61];
    let _e71 = global.U_DE[2];
    totalEmissiveRadiance = mix(_e59.xyz, _e63.xyz, vec3((_e67.w * _e71.w)));
    let _e79 = global.U_DE[1];
    roughnessFactor = _e79.w;
    let _e84 = global.U_DE[2];
    metalnessFactor = _e84.x;
    let _e87 = FrontFaP;
    if _e87 {
        local = 1f;
    } else {
        local = -1f;
    }
    let _e92 = local;
    faceDirection = _e92;
    let _e94 = vNormal;
    normal = normalize(_e94);
    let _e97 = normal;
    nonPerturbedNormal = _e97;
    material.specularColor = vec3(0.04f);
    let _e105 = diffuseColor;
    let _e107 = metalnessFactor;
    material.specularColorBlended = mix(vec3(0.04f), _e105.xyz, vec3(_e107));
    let _e111 = diffuseColor;
    material.diffuseColor = _e111.xyz;
    let _e114 = roughnessFactor;
    material.roughness = _e114;
    directLight.color = vec3(1f);
    let _e118 = diffuseColor;
    oBase = _e118;
    let _e119 = totalEmissiveRadiance;
    oEmi = _e119;
    let _e120 = roughnessFactor;
    let _e121 = metalnessFactor;
    let _e122 = material;
    oRM = vec4<f32>(_e120, _e121, _e122.specularColor.x, 1f);
    let _e127 = normal;
    let _e133 = viewMatrix;
    oNor = normalize((vec4<f32>(_e127.x, _e127.y, _e127.z, 0f) * _e133).xyz);
    let _e137 = directLight;
    oSun = _e137.color;
    let _e139 = reflectedLight;
    oDif = _e139.indirectDiffuse;
    let _e141 = reflectedLight;
    oSpe = _e141.indirectSpecular;
    let _e143 = diffuseColor;
    oEmi = _e143.xyz;
    let _e145 = oBase;
    oBase.x = 0f;
    oBase.y = 0f;
    oBase.z = 0f;
    return;
}

fn main_1() {
    frag_main();
    let _e24 = oBase;
    salP = _e24;
    return;
}


struct Sal {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec4<f32>,
  @location(1) wn: vec3<f32>,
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
