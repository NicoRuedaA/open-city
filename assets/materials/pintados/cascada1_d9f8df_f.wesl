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
var<private> vF: vec4<f32>;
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
    var al: f32 = 1f;
    var ro: f32 = 0.5f;
    var col: vec3<f32>;
    var nn: vec2<f32>;
    var p: vec2<f32>;
    var t: f32;
    var q: vec2<f32>;
    var a: vec4<f32>;
    var b: vec4<f32>;
    var c: vec4<f32>;
    var e: f32;
    var u: f32;
    var k: f32;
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
    {
        let _e86 = vF;
        p = _e86.xy;
        let _e89 = uTime;
        let _e92 = vF;
        t = (_e89 * (0.55f + (0.7f * _e92.z)));
        let _e98 = p;
        let _e99 = p;
        let _e102 = uTime;
        let _e107 = textureSample(tx_tNoise, SR, ((_e99 * 0.05f) + vec2((_e102 * 0.01f))));
        q = (_e98 + ((_e107.xy - vec2(0.5f)) * 2.4f));
        let _e116 = q;
        let _e118 = t;
        let _e122 = q;
        let _e127 = textureSample(tx_tNoise, SR, vec2<f32>(((_e116.x - _e118) * 0.1f), (_e122.y * 0.34f)));
        a = _e127;
        let _e129 = q;
        let _e131 = t;
        let _e137 = q;
        let _e145 = textureSample(tx_tNoise, SR, (vec2<f32>(((_e129.x - (_e131 * 1.35f)) * 0.33f), (_e137.y * 0.72f)) + vec2(0.4f)));
        b = _e145;
        let _e147 = q;
        let _e149 = t;
        let _e155 = q;
        let _e160 = textureSample(tx_tNoise, SR, vec2<f32>(((_e147.x - (_e149 * 0.6f)) * 0.9f), (_e155.y * 1.1f)));
        c = _e160;
        let _e162 = a;
        let _e166 = b;
        let _e171 = c;
        e = (((_e162.y * 0.46f) + (_e166.y * 0.34f)) + (_e171.x * 0.2f));
        let _e179 = vF;
        u = (0.7f - (0.42f * _e179.z));
        let _e184 = u;
        let _e185 = u;
        let _e188 = e;
        k = smoothstep(_e184, (_e185 + 0.16f), _e188);
        let _e191 = k;
        let _e194 = vF;
        k = max(_e191, (smoothstep(0.8f, 1f, _e194.z) * 0.92f));
        let _e200 = k;
        let _e203 = vF;
        let _e210 = vF;
        al = (max((_e200 * 0.94f), (_e203.w * 0.55f)) * smoothstep(0f, 0.1f, _e210.z));
        let _e224 = c;
        let _e229 = k;
        col = mix(vec3<f32>(0.105f, 0.215f, 0.185f), (vec3<f32>(0.8f, 0.85f, 0.85f) * (0.8f + (0.28f * _e224.y))), vec3(_e229));
        let _e232 = b;
        let _e239 = k;
        nn = (((_e232.xy - vec2(0.5f)) * 0.9f) * _e239);
        let _e243 = k;
        ro = mix(0.12f, 0.6f, _e243);
    }
    let _e245 = al;
    if (_e245 < 0.01f) {
        discard;
    }
    let _e248 = col;
    let _e249 = al;
    diffuseColor = vec4<f32>(_e248.x, _e248.y, _e248.z, _e249);
    let _e254 = ro;
    roughnessFactor = _e254;
    let _e258 = global.U_DE[2];
    metalnessFactor = _e258.x;
    let _e261 = FrontFaP;
    if _e261 {
        local = 1f;
    } else {
        local = -1f;
    }
    let _e266 = local;
    faceDirection = _e266;
    let _e268 = vNormal;
    let _e270 = faceDirection;
    normal = (normalize(_e268) * _e270);
    let _e273 = normal;
    nonPerturbedNormal = _e273;
    let _e275 = normal;
    let _e276 = nn;
    normal = normalize((_e275 + vec3<f32>(_e276.x, _e276.y, 0f)));
    material.specularColor = vec3(0.04f);
    let _e289 = diffuseColor;
    let _e291 = metalnessFactor;
    material.specularColorBlended = mix(vec3(0.04f), _e289.xyz, vec3(_e291));
    let _e295 = diffuseColor;
    material.diffuseColor = _e295.xyz;
    let _e298 = roughnessFactor;
    material.roughness = _e298;
    directLight.color = vec3(1f);
    let _e302 = diffuseColor;
    oBase = _e302;
    let _e303 = totalEmissiveRadiance;
    oEmi = _e303;
    let _e304 = roughnessFactor;
    let _e305 = metalnessFactor;
    let _e306 = material;
    oRM = vec4<f32>(_e304, _e305, _e306.specularColor.x, 1f);
    let _e311 = normal;
    let _e317 = viewMatrix;
    oNor = normalize((vec4<f32>(_e311.x, _e311.y, _e311.z, 0f) * _e317).xyz);
    let _e321 = directLight;
    oSun = _e321.color;
    let _e323 = reflectedLight;
    oDif = _e323.indirectDiffuse;
    let _e325 = reflectedLight;
    oSpe = _e325.indirectSpecular;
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
  @location(2) vF: vec4<f32>,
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
  vF = i.vF;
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
