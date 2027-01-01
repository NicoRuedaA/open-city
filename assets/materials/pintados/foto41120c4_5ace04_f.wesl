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
var tx_map: texture_2d<f32>;
@group(3) @binding(5) 
var tx_tRel: texture_2d<f32>;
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
var<private> vL: vec3<f32>;
var<private> vW: vec3<f32>;
var<private> vK: vec3<f32>;
var<private> vM: mat3x3<f32>;
var<private> vMapUv: vec2<f32>;
var<private> oBase: vec4<f32>;
var<private> oEmi: vec3<f32>;
var<private> oNor: vec3<f32>;
var<private> oSun: vec3<f32>;
var<private> oDif: vec3<f32>;
var<private> oSpe: vec3<f32>;
var<private> oRM: vec4<f32>;
var<private> R0_: vec3<f32>;
var<private> som: f32 = 1f;
var<private> vid: f32;
var<private> salP: vec4<f32>;

fn pow2_(x: f32) -> f32 {
    var x_1: f32;

    x_1 = x;
    let _e11 = x_1;
    let _e12 = x_1;
    return (_e11 * _e12);
}

fn dYn(v: f32) -> f32 {
    var v_1: f32;

    v_1 = v;
    let _e11 = v_1;
    let _e12 = dpdy(_e11);
    return -(_e12);
}

fn dYn_1(v_2: vec2<f32>) -> vec2<f32> {
    var v_3: vec2<f32>;

    v_3 = v_2;
    let _e11 = v_3;
    let _e12 = dpdy(_e11);
    return -(_e12);
}

fn dYn_2(v_4: vec3<f32>) -> vec3<f32> {
    var v_5: vec3<f32>;

    v_5 = v_4;
    let _e11 = v_5;
    let _e12 = dpdy(_e11);
    return -(_e12);
}

fn inverseTransformDirection(dir: vec3<f32>, m: mat4x4<f32>) -> vec3<f32> {
    var dir_1: vec3<f32>;
    var m_1: mat4x4<f32>;

    dir_1 = dir;
    m_1 = m;
    let _e13 = dir_1;
    let _e19 = m_1;
    return normalize((vec4<f32>(_e13.x, _e13.y, _e13.z, 0f) * _e19).xyz);
}

fn rel(l: i32, p: vec2<f32>) -> vec3<f32> {
    var l_1: i32;
    var p_1: vec2<f32>;
    var local: array<vec3<f32>, 23> = MED;

    l_1 = l;
    p_1 = p;
    let _e37 = p_1;
    let _e38 = l_1;
    let _e42 = vec3<f32>(_e37.x, _e37.y, f32(_e38));
    let _e46 = textureSample(tx_tCol, SR, _e42.xy, i32(floor(_e42.z + 0.5)));
    let _e48 = l_1;
    let _e52 = local[_e48];
    return (_e46.xyz / _e52);
}

fn nrm(l_2: i32, p_2: vec2<f32>) -> vec3<f32> {
    var l_3: i32;
    var p_3: vec2<f32>;
    var v_6: vec3<f32>;

    l_3 = l_2;
    p_3 = p_2;
    let _e37 = p_3;
    let _e38 = l_3;
    let _e42 = vec3<f32>(_e37.x, _e37.y, f32(_e38));
    let _e46 = textureSample(tx_tNrm, SR, _e42.xy, i32(floor(_e42.z + 0.5)));
    v_6 = _e46.xyz;
    let _e49 = v_6;
    let _e55 = ((_e49.xy * 2f) - vec2(1f));
    let _e56 = v_6;
    return vec3<f32>(_e55.x, _e55.y, _e56.z);
}

fn foco(p_4: vec3<f32>, n: vec3<f32>) -> f32 {
    var p_5: vec3<f32>;
    var n_1: vec3<f32>;
    var e: f32 = 0f;
    var x0_: f32;
    var k: i32 = -1i;
    var l_4: vec3<f32>;
    var r: f32;

    p_5 = p_4;
    n_1 = n;
    let _e39 = p_5;
    x0_ = ((floor((_e39.x / 9f)) + 0.5f) * 9f);
    loop {
        let _e52 = k;
        if !((_e52 < 2i)) {
            break;
        }
        {
            let _e59 = x0_;
            let _e60 = k;
            let _e65 = p_5;
            let _e69 = p_5;
            let _e73 = p_5;
            l_4 = vec3<f32>(((_e59 + (f32(_e60) * 9f)) - _e65.x), (0.15f - _e69.y), (2.8f - _e73.z));
            let _e78 = l_4;
            r = length(_e78);
            let _e81 = e;
            let _e82 = n_1;
            let _e83 = l_4;
            let _e85 = r;
            let _e89 = r;
            e = (_e81 + (max((dot(_e82, _e83) / _e85), 0f) * pow(_e89, -1.35f)));
        }
        continuing {
            let _e56 = k;
            k = (_e56 + 1i);
        }
    }
    let _e95 = e;
    return _e95;
}

fn torre(w: vec3<f32>, n_2: vec3<f32>) -> vec3<f32> {
    var w_1: vec3<f32>;
    var n_3: vec3<f32>;
    var d: vec2<f32>;
    var r_1: f32;
    var h: f32;
    var l_5: vec3<f32>;
    var k_1: f32;
    var local_1: f32;
    var e_1: f32;

    w_1 = w;
    n_3 = n_2;
    let _e37 = w_1;
    let _e41 = global.U_DE[7];
    d = (_e37.xz - _e41.xy);
    let _e46 = d;
    r_1 = length(_e46);
    let _e49 = w_1;
    let _e53 = global.U_DE[7];
    h = (_e49.y - _e53.z);
    let _e58 = r_1;
    let _e61 = global.U_DE[7];
    if (_e58 > _e61.w) {
        return vec3(0f);
    }
    let _e67 = d;
    let _e70 = d;
    let _e73 = r_1;
    l_5 = normalize((((vec3<f32>(_e67.x, 0f, _e70.y) / vec3(max(_e73, 0.5f))) * 0.8f) + vec3<f32>(0f, -0.6f, 0f)));
    let _e90 = h;
    k_1 = smoothstep(48.6f, 49.6f, _e90);
    let _e93 = h;
    if (_e93 < 36f) {
        let _e100 = h;
        local_1 = mix(0.62f, 0.24f, smoothstep(4f, 34f, _e100));
    } else {
        let _e104 = h;
        let _e113 = h;
        let _e123 = k_1;
        local_1 = mix((0.34f * exp((-((_e104 - 36f)) / 30f))), ((0.7f * exp((-((_e113 - 49.5f)) / 7f))) + 0.01f), _e123);
    }
    let _e126 = local_1;
    e_1 = _e126;
    let _e136 = k_1;
    let _e139 = e_1;
    let _e143 = n_3;
    let _e144 = l_5;
    let _e154 = global.U_DE[7];
    let _e161 = global.U_DE[7];
    let _e164 = r_1;
    return (((mix(vec3<f32>(0.93f, 0.97f, 1f), vec3<f32>(1f, 0.72f, 0.3f), vec3(_e136)) * _e139) * (0.22f + (0.78f * max(dot(_e143, _e144), 0f)))) * (1f - smoothstep((_e154.w - 1.5f), _e161.w, _e164)));
}

fn hs(p_6: vec2<f32>) -> f32 {
    var p_7: vec2<f32>;

    p_7 = p_6;
    let _e38 = p_7;
    return fract((sin(dot(_e38, vec2<f32>(12.9f, 78.2f))) * 43758.5f));
}

fn frag_main() {
    var diffuseColor: vec4<f32>;
    var totalEmissiveRadiance: vec3<f32>;
    var r4_: vec4<f32>;
    var n_4: vec2<f32>;
    var lado: f32;
    var c: vec3<f32>;
    var roughnessFactor: f32;
    var metalnessFactor: f32;
    var local_2: f32;
    var faceDirection: f32;
    var normal: vec3<f32>;
    var nonPerturbedNormal: vec3<f32>;
    var n0_: vec2<f32>;
    var n1_: vec2<f32>;
    var K: vec3<f32>;

    reflectedLight.indirectDiffuse = vec3(1f);
    reflectedLight.indirectSpecular = vec3(1f);
    let _e44 = global.U_DE[0];
    let _e48 = global.U_DE[61];
    let _e52 = global.U_DE[61];
    let _e56 = global.U_DE[2];
    let _e60 = mix(_e44.xyz, _e48.xyz, vec3((_e52.w * _e56.w)));
    let _e63 = global.U_DE[0];
    diffuseColor = vec4<f32>(_e60.x, _e60.y, _e60.z, _e63.w);
    let _e72 = global.U_DE[1];
    let _e76 = global.U_DE[62];
    let _e80 = global.U_DE[61];
    let _e84 = global.U_DE[2];
    totalEmissiveRadiance = mix(_e72.xyz, _e76.xyz, vec3((_e80.w * _e84.w)));
    let _e90 = diffuseColor;
    let _e91 = vMapUv;
    let _e92 = textureSample(tx_map, SC, _e91);
    diffuseColor = (_e90 * _e92);
    {
        let _e94 = vMapUv;
        let _e95 = textureSample(tx_tRel, SC, _e94);
        r4_ = _e95;
        let _e97 = r4_;
        R0_ = _e97.xyz;
        let _e99 = r4_;
        som = clamp(((_e99.w * 2f) - 1f), 0f, 1f);
        let _e111 = R0_;
        vid = (1f - smoothstep(0.2f, 0.4f, _e111.z));
        let _e115 = R0_;
        n_4 = ((_e115.xy * 2f) - vec2(1f));
        let _e125 = n_4;
        lado = smoothstep(0.35f, 0.85f, length(_e125));
        let _e130 = vL;
        let _e135 = rel(12i, (_e130.xy / vec2(1.7f)));
        let _e137 = vL;
        let _e139 = vL;
        let _e144 = vL;
        let _e150 = rel(12i, (vec2<f32>((_e137.x + (_e139.z * 1.3f)), _e144.y) / vec2(1.7f)));
        let _e151 = lado;
        c = mix(_e135, _e150, vec3(_e151));
        let _e155 = diffuseColor;
        let _e157 = diffuseColor;
        let _e161 = c;
        let _e164 = lado;
        let _e168 = vid;
        let _e173 = (_e157.xyz * mix(vec3(1f), _e161, vec3(((0.35f + (0.45f * _e164)) * (1f - _e168)))));
        diffuseColor.x = _e173.x;
        diffuseColor.y = _e173.y;
        diffuseColor.z = _e173.z;
    }
    let _e180 = diffuseColor;
    let _e184 = global.U_DE[2];
    if (_e180.w < _e184.y) {
        discard;
    }
    let _e187 = R0_;
    roughnessFactor = _e187.z;
    let _e192 = global.U_DE[2];
    metalnessFactor = _e192.x;
    let _e195 = FrontFaP;
    if _e195 {
        local_2 = 1f;
    } else {
        local_2 = -1f;
    }
    let _e200 = local_2;
    faceDirection = _e200;
    let _e202 = vNormal;
    normal = normalize(_e202);
    let _e205 = normal;
    nonPerturbedNormal = _e205;
    let _e207 = R0_;
    n0_ = ((_e207.xy * 2f) - vec2(1f));
    let _e215 = vM;
    let _e216 = n0_;
    let _e219 = n0_;
    let _e220 = n0_;
    normal = normalize((_e215 * vec3<f32>(_e216.x, _e216.y, sqrt(max(0.02f, (1f - dot(_e219, _e220)))))));
    let _e230 = vid;
    if (_e230 > 0.5f) {
        let _e233 = vM;
        normal = normalize((_e233 * vec3<f32>(0f, 0f, 1f)));
    }
    let _e240 = R0_;
    n1_ = ((_e240.xy * 2f) - vec2(1f));
    let _e248 = totalEmissiveRadiance;
    let _e249 = diffuseColor;
    let _e260 = vW;
    let _e277 = global.U_DE[4];
    let _e282 = global.U_DE[5];
    let _e287 = vL;
    let _e291 = global.U_DE[6];
    let _e296 = n1_;
    let _e299 = n1_;
    let _e300 = n1_;
    let _e308 = foco((_e287 + vec3<f32>(0f, _e291.x, 0f)), vec3<f32>(_e296.x, _e296.y, sqrt(max(0.02f, (1f - dot(_e299, _e300))))));
    let _e312 = som;
    totalEmissiveRadiance = (_e248 + ((((_e249.xyz * mix(vec3<f32>(1f, 0.83f, 0.61f), vec3<f32>(1.25f, 0.7f, 0.3f), vec3(clamp(((370f - distance(_e260.xz, vec2<f32>(60f, 20f))) / 40f), 0f, 1f)))) * _e277.x) * _e282.x) * (0.075f + ((3f * _e308) * mix(0.12f, 1f, _e312)))));
    {
        let _e318 = vK;
        K = normalize(_e318);
        let _e321 = totalEmissiveRadiance;
        let _e322 = diffuseColor;
        let _e326 = global.U_DE[4];
        let _e331 = som;
        let _e334 = vW;
        let _e335 = K;
        let _e338 = n1_;
        let _e339 = n1_;
        let _e345 = K;
        let _e348 = K;
        let _e352 = n1_;
        let _e357 = n1_;
        let _e363 = torre(_e334, normalize((((_e335 * sqrt(max(0.02f, (1f - dot(_e338, _e339))))) + (vec3<f32>(_e345.z, 0f, -(_e348.x)) * _e352.x)) + vec3<f32>(0f, _e357.y, 0f))));
        totalEmissiveRadiance = (_e321 + (((_e322.xyz * _e326.x) * mix(0.3f, 1f, _e331)) * _e363));
    }
    let _e366 = totalEmissiveRadiance;
    let _e367 = vid;
    let _e370 = global.U_DE[4];
    let _e380 = diffuseColor;
    let _e390 = vL;
    let _e396 = hs(floor((_e390.xx / vec2(5.2f))));
    totalEmissiveRadiance = (_e366 + ((((_e367 * _e370.x) * vec3<f32>(1f, 0.62f, 0.28f)) * (0.018f + (0.42f * dot(_e380.xyz, vec3(0.33f))))) * (0.5f + (0.5f * _e396))));
    material.specularColor = vec3(0.04f);
    let _e407 = diffuseColor;
    let _e409 = metalnessFactor;
    material.specularColorBlended = mix(vec3(0.04f), _e407.xyz, vec3(_e409));
    let _e413 = diffuseColor;
    material.diffuseColor = _e413.xyz;
    let _e416 = roughnessFactor;
    material.roughness = _e416;
    directLight.color = vec3(1f);
    let _e420 = diffuseColor;
    oBase = _e420;
    let _e421 = totalEmissiveRadiance;
    oEmi = _e421;
    let _e422 = roughnessFactor;
    let _e423 = metalnessFactor;
    let _e424 = material;
    oRM = vec4<f32>(_e422, _e423, _e424.specularColor.x, 1f);
    let _e429 = normal;
    let _e435 = viewMatrix;
    oNor = normalize((vec4<f32>(_e429.x, _e429.y, _e429.z, 0f) * _e435).xyz);
    let _e439 = directLight;
    oSun = _e439.color;
    let _e441 = reflectedLight;
    oDif = _e441.indirectDiffuse;
    let _e443 = reflectedLight;
    oSpe = _e443.indirectSpecular;
    return;
}

fn main_1() {
    frag_main();
    let _e37 = oBase;
    salP = _e37;
    return;
}


struct Sal {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec4<f32>,
  @location(1) wn: vec3<f32>,
  @location(2) vL: vec3<f32>,
  @location(3) vW: vec3<f32>,
  @location(4) vK: vec3<f32>,
  @location(5) vM_0: vec3<f32>,
  @location(6) vM_1: vec3<f32>,
  @location(7) vM_2: vec3<f32>,
  @location(8) vMapUv: vec2<f32>,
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
  vL = i.vL;
  vW = i.vW;
  vK = i.vK;
  vM = mat3x3<f32>(i.vM_0, i.vM_1, i.vM_2);
  vMapUv = i.vMapUv;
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
