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
var tx_tRoca: texture_2d<f32>;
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
var<private> vN3_: vec3<f32>;
var<private> vColor: vec3<f32>;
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

fn rh(p: vec2<f32>) -> f32 {
    var p_1: vec2<f32>;

    p_1 = p;
    let _e29 = p_1;
    p_1 = fract((_e29 * vec2<f32>(0.1031f, 0.103f)));
    let _e35 = p_1;
    let _e36 = p_1;
    let _e37 = p_1;
    p_1 = (_e35 + vec2(dot(_e36, (_e37.yx + vec2(33.33f)))));
    let _e45 = p_1;
    let _e47 = p_1;
    let _e50 = p_1;
    return fract(((_e45.x + _e47.y) * _e50.y));
}

fn rn(p_2: vec2<f32>) -> f32 {
    var p_3: vec2<f32>;
    var i: vec2<f32>;
    var f: vec2<f32>;

    p_3 = p_2;
    let _e29 = p_3;
    i = floor(_e29);
    let _e32 = p_3;
    f = fract(_e32);
    let _e35 = f;
    let _e36 = f;
    let _e40 = f;
    f = ((_e35 * _e36) * (vec2(3f) - (2f * _e40)));
    let _e45 = i;
    let _e46 = rh(_e45);
    let _e47 = i;
    let _e54 = rh((_e47 + vec2<f32>(1f, 0f)));
    let _e55 = f;
    let _e58 = i;
    let _e65 = rh((_e58 + vec2<f32>(0f, 1f)));
    let _e66 = i;
    let _e73 = rh((_e66 + vec2<f32>(1f, 1f)));
    let _e74 = f;
    let _e77 = f;
    return mix(mix(_e46, _e54, _e55.x), mix(_e65, _e73, _e74.x), _e77.y);
}

fn rT(e: f32) -> vec3<f32> {
    var e_1: f32;
    var w: vec3<f32>;

    e_1 = e;
    let _e29 = vN3_;
    w = pow(abs(_e29), vec3(4f));
    let _e35 = w;
    let _e36 = w;
    let _e38 = w;
    let _e41 = w;
    w = (_e35 / vec3(((_e36.x + _e38.y) + _e41.z)));
    let _e46 = vP;
    let _e48 = e_1;
    let _e51 = textureSample(tx_tRoca, SR, (_e46.zy / vec2(_e48)));
    let _e53 = w;
    let _e56 = vP;
    let _e58 = e_1;
    let _e61 = textureSample(tx_tRoca, SR, (_e56.xz / vec2(_e58)));
    let _e63 = w;
    let _e67 = vP;
    let _e69 = e_1;
    let _e72 = textureSample(tx_tRoca, SR, (_e67.xy / vec2(_e69)));
    let _e74 = w;
    return (((_e51.xyz * _e53.x) + (_e61.xyz * _e63.y)) + (_e72.xyz * _e74.z));
}

fn frag_main() {
    var diffuseColor: vec4<f32>;
    var totalEmissiveRadiance: vec3<f32>;
    var r1_: vec3<f32>;
    var r2_: vec3<f32>;
    var a: f32;
    var b: f32;
    var l: f32;
    var o: f32;
    var roughnessFactor: f32;
    var metalnessFactor: f32;
    var local: f32;
    var faceDirection: f32;
    var normal: vec3<f32>;
    var nonPerturbedNormal: vec3<f32>;

    reflectedLight.indirectDiffuse = vec3(1f);
    reflectedLight.indirectSpecular = vec3(1f);
    let _e35 = global.U_DE[0];
    let _e39 = global.U_DE[61];
    let _e43 = global.U_DE[61];
    let _e47 = global.U_DE[2];
    let _e51 = mix(_e35.xyz, _e39.xyz, vec3((_e43.w * _e47.w)));
    let _e54 = global.U_DE[0];
    diffuseColor = vec4<f32>(_e51.x, _e51.y, _e51.z, _e54.w);
    let _e63 = global.U_DE[1];
    let _e67 = global.U_DE[62];
    let _e71 = global.U_DE[61];
    let _e75 = global.U_DE[2];
    totalEmissiveRadiance = mix(_e63.xyz, _e67.xyz, vec3((_e71.w * _e75.w)));
    let _e81 = diffuseColor;
    let _e83 = diffuseColor;
    let _e85 = vColor;
    let _e86 = (_e83.xyz * _e85);
    diffuseColor.x = _e86.x;
    diffuseColor.y = _e86.y;
    diffuseColor.z = _e86.z;
    let _e94 = rT(3.1f);
    r1_ = _e94;
    let _e97 = rT(0.83f);
    r2_ = _e97;
    {
        let _e99 = r1_;
        a = (pow(_e99.z, 2.2f) * 2f);
        let _e106 = r2_;
        b = (pow(_e106.z, 2.2f) * 2f);
        let _e113 = vP;
        let _e117 = vP;
        let _e123 = rn(((_e113.xz * 1.9f) + vec2((_e117.y * 1.3f))));
        let _e126 = vP;
        let _e130 = vP;
        let _e134 = rn(((_e126.xy * 5.3f) + vec2(_e130.z)));
        l = ((_e123 * 0.6f) + (_e134 * 0.4f));
        let _e139 = diffuseColor;
        let _e141 = diffuseColor;
        let _e145 = a;
        let _e150 = b;
        let _e154 = (_e141.xyz * ((0.3f + (0.7f * _e145)) * (0.45f + (0.55f * _e150))));
        diffuseColor.x = _e154.x;
        diffuseColor.y = _e154.y;
        diffuseColor.z = _e154.z;
        let _e161 = diffuseColor;
        let _e163 = diffuseColor;
        let _e165 = diffuseColor;
        let _e174 = l;
        let _e179 = mix(_e163.xyz, (_e165.xyz * vec3<f32>(0.5f, 0.52f, 0.5f)), vec3((smoothstep(0.5f, 0.72f, _e174) * 0.8f)));
        diffuseColor.x = _e179.x;
        diffuseColor.y = _e179.y;
        diffuseColor.z = _e179.z;
        let _e186 = vP;
        let _e190 = vP;
        let _e196 = rn(((_e186.zx * 3.1f) + vec2((_e190.y * 2f))));
        o = _e196;
        let _e198 = diffuseColor;
        let _e200 = diffuseColor;
        let _e208 = b;
        let _e214 = o;
        let _e219 = mix(_e200.xyz, (vec3<f32>(0.27f, 0.135f, 0.045f) * (0.4f + (0.6f * _e208))), vec3((smoothstep(0.74f, 0.86f, _e214) * 0.55f)));
        diffuseColor.x = _e219.x;
        diffuseColor.y = _e219.y;
        diffuseColor.z = _e219.z;
    }
    let _e228 = global.U_DE[1];
    roughnessFactor = _e228.w;
    let _e233 = global.U_DE[2];
    metalnessFactor = _e233.x;
    let _e236 = FrontFaP;
    if _e236 {
        local = 1f;
    } else {
        local = -1f;
    }
    let _e241 = local;
    faceDirection = _e241;
    let _e243 = vNormal;
    normal = normalize(_e243);
    let _e246 = normal;
    nonPerturbedNormal = _e246;
    let _e248 = normal;
    let _e249 = viewMatrix;
    let _e250 = r1_;
    let _e259 = r2_;
    let _e268 = ((((_e250.xy * 2f) - vec2(1f)) * 0.9f) + (((_e259.xy * 2f) - vec2(1f)) * 0.7f));
    let _e269 = r2_;
    let _e271 = r1_;
    normal = normalize((_e248 + (_e249 * vec4<f32>(_e268.x, _e268.y, ((_e269.x - _e271.y) * 0.5f), 0f)).xyz));
    material.specularColor = vec3(0.04f);
    let _e290 = diffuseColor;
    let _e292 = metalnessFactor;
    material.specularColorBlended = mix(vec3(0.04f), _e290.xyz, vec3(_e292));
    let _e296 = diffuseColor;
    material.diffuseColor = _e296.xyz;
    let _e299 = roughnessFactor;
    material.roughness = _e299;
    directLight.color = vec3(1f);
    let _e303 = diffuseColor;
    oBase = _e303;
    let _e304 = totalEmissiveRadiance;
    oEmi = _e304;
    let _e305 = roughnessFactor;
    let _e306 = metalnessFactor;
    let _e307 = material;
    oRM = vec4<f32>(_e305, _e306, _e307.specularColor.x, 1f);
    let _e312 = normal;
    let _e318 = viewMatrix;
    oNor = normalize((vec4<f32>(_e312.x, _e312.y, _e312.z, 0f) * _e318).xyz);
    let _e322 = directLight;
    oSun = _e322.color;
    let _e324 = reflectedLight;
    oDif = _e324.indirectDiffuse;
    let _e326 = reflectedLight;
    oSpe = _e326.indirectSpecular;
    return;
}

fn main_1() {
    frag_main();
    let _e28 = oBase;
    salP = _e28;
    return;
}


struct Sal {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec4<f32>,
  @location(1) wn: vec3<f32>,
  @location(2) vP: vec3<f32>,
  @location(3) vN3: vec3<f32>,
  @location(4) vColor: vec3<f32>,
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
  vN3_ = i.vN3;
  vColor = i.vColor;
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
