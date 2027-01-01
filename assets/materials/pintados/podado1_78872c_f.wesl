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
var<private> vVa: f32;
var<private> vQ: vec3<f32>;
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
    var q: vec2<f32>;
    var a: vec4<f32>;
    var b: vec4<f32>;
    var e: f32;
    var k: vec3<f32>;
    var roughnessFactor: f32;
    var metalnessFactor: f32;
    var local: f32;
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
    let _e80 = vNormal;
    let _e82 = vNormal;
    let _e87 = vQ;
    let _e92 = vQ;
    let _e97 = vQ;
    q = vec2<f32>((((atan2(_e80.z, _e82.x) * 0.12f) + (_e87.x * 0.7f)) + (_e92.z * 0.6f)), (_e97.y * 0.55f));
    let _e103 = q;
    let _e106 = textureSample(tx_tNoise, SR, (_e103 * 1.1f));
    a = _e106;
    let _e108 = q;
    let _e111 = textureSample(tx_tNoise, SR, (_e108 * 4.3f));
    b = _e111;
    let _e113 = a;
    let _e117 = b;
    e = ((_e113.x * 0.65f) + (_e117.y * 0.35f));
    let _e133 = e;
    k = mix(vec3<f32>(0.15f, 0.138f, 0.105f), vec3<f32>(0.25f, 0.235f, 0.18f), vec3(smoothstep(0.4f, 0.46f, _e133)));
    let _e138 = k;
    let _e145 = e;
    k = mix(_e138, vec3<f32>(0.36f, 0.335f, 0.255f), vec3(smoothstep(0.56f, 0.61f, _e145)));
    let _e149 = k;
    let _e156 = b;
    k = mix(_e149, vec3<f32>(0.085f, 0.078f, 0.062f), vec3((smoothstep(0.62f, 0.8f, _e156.z) * 0.7f)));
    let _e163 = k;
    let _e168 = vQ;
    let _e170 = vQ;
    k = (_e163 * mix(0.72f, 1f, smoothstep(0f, 0.9f, (_e168.y - floor((_e170.y * 0f))))));
    let _e179 = diffuseColor;
    let _e181 = k;
    let _e188 = b;
    let _e193 = vVa;
    let _e195 = mix(_e181, (vec3<f32>(0.12f, 0.078f, 0.048f) * (0.8f + (0.5f * _e188.x))), vec3(_e193));
    diffuseColor.x = _e195.x;
    diffuseColor.y = _e195.y;
    diffuseColor.z = _e195.z;
    let _e204 = global.U_DE[1];
    roughnessFactor = _e204.w;
    let _e209 = global.U_DE[2];
    metalnessFactor = _e209.x;
    let _e212 = FrontFaP;
    if _e212 {
        local = 1f;
    } else {
        local = -1f;
    }
    let _e217 = local;
    faceDirection = _e217;
    let _e219 = vNormal;
    normal = normalize(_e219);
    let _e222 = normal;
    nonPerturbedNormal = _e222;
    material.specularColor = vec3(0.04f);
    let _e230 = diffuseColor;
    let _e232 = metalnessFactor;
    material.specularColorBlended = mix(vec3(0.04f), _e230.xyz, vec3(_e232));
    let _e236 = diffuseColor;
    material.diffuseColor = _e236.xyz;
    let _e239 = roughnessFactor;
    material.roughness = _e239;
    directLight.color = vec3(1f);
    let _e243 = diffuseColor;
    oBase = _e243;
    let _e244 = totalEmissiveRadiance;
    oEmi = _e244;
    let _e245 = roughnessFactor;
    let _e246 = metalnessFactor;
    let _e247 = material;
    oRM = vec4<f32>(_e245, _e246, _e247.specularColor.x, 1f);
    let _e252 = normal;
    let _e258 = viewMatrix;
    oNor = normalize((vec4<f32>(_e252.x, _e252.y, _e252.z, 0f) * _e258).xyz);
    let _e262 = directLight;
    oSun = _e262.color;
    let _e264 = reflectedLight;
    oDif = _e264.indirectDiffuse;
    let _e266 = reflectedLight;
    oSpe = _e266.indirectSpecular;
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
  @location(2) vVa: f32,
  @location(3) vQ: vec3<f32>,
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
  vVa = i.vVa;
  vQ = i.vQ;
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
