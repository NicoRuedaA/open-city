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
var<private> vO: vec3<f32>;
var<private> vQ: vec3<f32>;
var<private> vS: f32;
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

fn pq(u: vec2<f32>) -> vec3<f32> {
    var u_1: vec2<f32>;
    var v_6: vec3<f32>;

    u_1 = u;
    let _e30 = u_1;
    let _e31 = textureSample(tx_tRoca, SR, _e30);
    v_6 = _e31.xyz;
    let _e34 = v_6;
    let _e40 = ((_e34.xy * 2f) - vec2(1f));
    let _e41 = v_6;
    return vec3<f32>(_e40.x, _e40.y, (pow(_e41.z, 2.2f) * 2f));
}

fn frag_main() {
    var diffuseColor: vec4<f32>;
    var totalEmissiveRadiance: vec3<f32>;
    var w: vec3<f32>;
    var kt: vec3<f32>;
    var k2_: vec3<f32>;
    var jt: f32;
    var roughnessFactor: f32;
    var metalnessFactor: f32;
    var local: f32;
    var faceDirection: f32;
    var normal: vec3<f32>;
    var nonPerturbedNormal: vec3<f32>;

    reflectedLight.indirectDiffuse = vec3(1f);
    reflectedLight.indirectSpecular = vec3(1f);
    let _e36 = global.U_DE[0];
    let _e40 = global.U_DE[61];
    let _e44 = global.U_DE[61];
    let _e48 = global.U_DE[2];
    let _e52 = mix(_e36.xyz, _e40.xyz, vec3((_e44.w * _e48.w)));
    let _e55 = global.U_DE[0];
    diffuseColor = vec4<f32>(_e52.x, _e52.y, _e52.z, _e55.w);
    let _e64 = global.U_DE[1];
    let _e68 = global.U_DE[62];
    let _e72 = global.U_DE[61];
    let _e76 = global.U_DE[2];
    totalEmissiveRadiance = mix(_e64.xyz, _e68.xyz, vec3((_e72.w * _e76.w)));
    let _e82 = diffuseColor;
    let _e84 = diffuseColor;
    let _e86 = vColor;
    let _e87 = (_e84.xyz * _e86);
    diffuseColor.x = _e87.x;
    diffuseColor.y = _e87.y;
    diffuseColor.z = _e87.z;
    let _e94 = vQ;
    w = pow(abs(_e94), vec3(4f));
    let _e100 = w;
    let _e101 = w;
    let _e103 = w;
    let _e106 = w;
    w = (_e100 / vec3(((_e101.x + _e103.y) + _e106.z)));
    let _e111 = vO;
    let _e115 = pq((_e111.zy * 0.55f));
    let _e116 = w;
    let _e119 = vO;
    let _e123 = pq((_e119.xz * 0.55f));
    let _e124 = w;
    let _e128 = vO;
    let _e132 = pq((_e128.xy * 0.55f));
    let _e133 = w;
    kt = (((_e115 * _e116.x) + (_e123 * _e124.y)) + (_e132 * _e133.z));
    let _e138 = vO;
    let _e142 = pq((_e138.zy * 1.9f));
    let _e143 = w;
    let _e146 = vO;
    let _e150 = pq((_e146.xz * 1.9f));
    let _e151 = w;
    let _e155 = vO;
    let _e159 = pq((_e155.xy * 1.9f));
    let _e160 = w;
    k2_ = (((_e142 * _e143.x) + (_e150 * _e151.y)) + (_e159 * _e160.z));
    let _e167 = vO;
    let _e171 = vS;
    jt = smoothstep(0f, 0.07f, abs((fract((((_e167.y * 4.3f) / _e171) * 0.23f)) - 0.5f)));
    let _e181 = diffuseColor;
    let _e183 = diffuseColor;
    let _e187 = kt;
    let _e193 = k2_;
    let _e201 = jt;
    let _e205 = w;
    let _e214 = global.U_DE[4];
    let _e219 = (_e183.xyz * ((((0.3f + (0.7f * _e187.z)) * (0.6f + (0.4f * _e193.z))) * mix(1f, (0.72f + (0.28f * _e201)), (1f - _e205.y))) * (1f - (0.4f * _e214.x))));
    diffuseColor.x = _e219.x;
    diffuseColor.y = _e219.y;
    diffuseColor.z = _e219.z;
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
    let _e249 = kt;
    let _e251 = k2_;
    let _e255 = (_e249.xy + (_e251.xy * 0.6f));
    normal = normalize((_e248 + (vec3<f32>(_e255.x, _e255.y, 0f) * 0.7f)));
    material.specularColor = vec3(0.04f);
    let _e270 = diffuseColor;
    let _e272 = metalnessFactor;
    material.specularColorBlended = mix(vec3(0.04f), _e270.xyz, vec3(_e272));
    let _e276 = diffuseColor;
    material.diffuseColor = _e276.xyz;
    let _e279 = roughnessFactor;
    material.roughness = _e279;
    directLight.color = vec3(1f);
    let _e283 = diffuseColor;
    oBase = _e283;
    let _e284 = totalEmissiveRadiance;
    oEmi = _e284;
    let _e285 = roughnessFactor;
    let _e286 = metalnessFactor;
    let _e287 = material;
    oRM = vec4<f32>(_e285, _e286, _e287.specularColor.x, 1f);
    let _e292 = normal;
    let _e298 = viewMatrix;
    oNor = normalize((vec4<f32>(_e292.x, _e292.y, _e292.z, 0f) * _e298).xyz);
    let _e302 = directLight;
    oSun = _e302.color;
    let _e304 = reflectedLight;
    oDif = _e304.indirectDiffuse;
    let _e306 = reflectedLight;
    oSpe = _e306.indirectSpecular;
    return;
}

fn main_1() {
    frag_main();
    let _e29 = oBase;
    salP = _e29;
    return;
}


struct Sal {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec4<f32>,
  @location(1) wn: vec3<f32>,
  @location(2) vO: vec3<f32>,
  @location(3) vQ: vec3<f32>,
  @location(4) vS: f32,
  @location(5) vColor: vec3<f32>,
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
  vQ = i.vQ;
  vS = i.vS;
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
