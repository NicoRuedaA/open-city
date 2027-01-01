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
const BM: array<vec3<f32>, 6> = array<vec3<f32>, 6>(vec3<f32>(0.5715f, 0.3869f, 0.223f), vec3<f32>(0.3847f, 0.2952f, 0.1788f), vec3<f32>(0.4448f, 0.275f, 0.1758f), vec3<f32>(0.3952f, 0.2593f, 0.1491f), vec3<f32>(0.1752f, 0.1688f, 0.1489f), vec3<f32>(0.2048f, 0.1682f, 0.13f));

@group(3) @binding(0) 
var<uniform> global: Un;
@group(3) @binding(1) 
var SR: sampler;
@group(3) @binding(2) 
var SC: sampler;
@group(3) @binding(3) 
var SN: sampler;
@group(3) @binding(18) 
var tx_tCol: texture_2d_array<f32>;
@group(3) @binding(19) 
var tx_tNrm: texture_2d_array<f32>;
@group(3) @binding(20) 
var tx_bCol: texture_2d_array<f32>;
@group(3) @binding(21) 
var tx_bNrm: texture_2d_array<f32>;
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
var<private> vL: vec2<f32>;
var<private> vU: vec2<f32>;
var<private> vP: vec3<f32>;
var<private> vT: vec3<f32>;
var<private> vB: vec3<f32>;
var<private> vW: vec3<f32>;
var<private> vK: vec3<f32>;
var<private> vH: f32;
var<private> vColor: vec3<f32>;
var<private> oBase: vec4<f32>;
var<private> oEmi: vec3<f32>;
var<private> oNor: vec3<f32>;
var<private> oSun: vec3<f32>;
var<private> oDif: vec3<f32>;
var<private> oSpe: vec3<f32>;
var<private> oRM: vec4<f32>;
var<private> gN: vec3<f32> = vec3<f32>(0f, 0f, 1f);
var<private> gR: f32 = 0.86f;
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

fn torre(w: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    var w_1: vec3<f32>;
    var n_1: vec3<f32>;
    var d: vec2<f32>;
    var r: f32;
    var h: f32;
    var l: vec3<f32>;
    var k: f32;
    var local: f32;
    var e: f32;

    w_1 = w;
    n_1 = n;
    let _e40 = w_1;
    let _e44 = global.U_DE[5];
    d = (_e40.xz - _e44.xy);
    let _e49 = d;
    r = length(_e49);
    let _e52 = w_1;
    let _e56 = global.U_DE[5];
    h = (_e52.y - _e56.z);
    let _e61 = r;
    let _e64 = global.U_DE[5];
    if (_e61 > _e64.w) {
        return vec3(0f);
    }
    let _e70 = d;
    let _e73 = d;
    let _e76 = r;
    l = normalize((((vec3<f32>(_e70.x, 0f, _e73.y) / vec3(max(_e76, 0.5f))) * 0.8f) + vec3<f32>(0f, -0.6f, 0f)));
    let _e93 = h;
    k = smoothstep(48.6f, 49.6f, _e93);
    let _e96 = h;
    if (_e96 < 36f) {
        let _e103 = h;
        local = mix(0.62f, 0.24f, smoothstep(4f, 34f, _e103));
    } else {
        let _e107 = h;
        let _e116 = h;
        let _e126 = k;
        local = mix((0.34f * exp((-((_e107 - 36f)) / 30f))), ((0.7f * exp((-((_e116 - 49.5f)) / 7f))) + 0.01f), _e126);
    }
    let _e129 = local;
    e = _e129;
    let _e139 = k;
    let _e142 = e;
    let _e146 = n_1;
    let _e147 = l;
    let _e157 = global.U_DE[5];
    let _e164 = global.U_DE[5];
    let _e167 = r;
    return (((mix(vec3<f32>(0.93f, 0.97f, 1f), vec3<f32>(1f, 0.72f, 0.3f), vec3(_e139)) * _e142) * (0.22f + (0.78f * max(dot(_e146, _e147), 0f)))) * (1f - smoothstep((_e157.w - 1.5f), _e164.w, _e167)));
}

fn rel(l_1: i32, p: vec2<f32>) -> vec3<f32> {
    var l_2: i32;
    var p_1: vec2<f32>;
    var local_1: array<vec3<f32>, 23> = MED;

    l_2 = l_1;
    p_1 = p;
    let _e41 = p_1;
    let _e42 = l_2;
    let _e46 = vec3<f32>(_e41.x, _e41.y, f32(_e42));
    let _e50 = textureSample(tx_tCol, SR, _e46.xy, i32(floor(_e46.z + 0.5)));
    let _e52 = l_2;
    let _e56 = local_1[_e52];
    return (_e50.xyz / _e56);
}

fn nrm(l_3: i32, p_2: vec2<f32>) -> vec3<f32> {
    var l_4: i32;
    var p_3: vec2<f32>;
    var v_6: vec3<f32>;

    l_4 = l_3;
    p_3 = p_2;
    let _e41 = p_3;
    let _e42 = l_4;
    let _e46 = vec3<f32>(_e41.x, _e41.y, f32(_e42));
    let _e50 = textureSample(tx_tNrm, SR, _e46.xy, i32(floor(_e46.z + 0.5)));
    v_6 = _e50.xyz;
    let _e53 = v_6;
    let _e59 = ((_e53.xy * 2f) - vec2(1f));
    let _e60 = v_6;
    return vec3<f32>(_e59.x, _e59.y, _e60.z);
}

fn foco(p_4: vec3<f32>, n_2: vec3<f32>) -> f32 {
    var p_5: vec3<f32>;
    var n_3: vec3<f32>;
    var e_1: f32 = 0f;
    var x0_: f32;
    var k_1: i32 = -1i;
    var l_5: vec3<f32>;
    var r_1: f32;

    p_5 = p_4;
    n_3 = n_2;
    let _e43 = p_5;
    x0_ = ((floor((_e43.x / 9f)) + 0.5f) * 9f);
    loop {
        let _e56 = k_1;
        if !((_e56 < 2i)) {
            break;
        }
        {
            let _e63 = x0_;
            let _e64 = k_1;
            let _e69 = p_5;
            let _e73 = p_5;
            let _e77 = p_5;
            l_5 = vec3<f32>(((_e63 + (f32(_e64) * 9f)) - _e69.x), (0.15f - _e73.y), (2.8f - _e77.z));
            let _e82 = l_5;
            r_1 = length(_e82);
            let _e85 = e_1;
            let _e86 = n_3;
            let _e87 = l_5;
            let _e89 = r_1;
            let _e93 = r_1;
            e_1 = (_e85 + (max((dot(_e86, _e87) / _e89), 0f) * pow(_e93, -1.35f)));
        }
        continuing {
            let _e60 = k_1;
            k_1 = (_e60 + 1i);
        }
    }
    let _e99 = e_1;
    return _e99;
}

fn h2_(p_6: vec2<f32>) -> f32 {
    var p_7: vec2<f32>;

    p_7 = p_6;
    let _e42 = p_7;
    p_7 = fract((_e42 * vec2<f32>(0.1031f, 0.103f)));
    let _e48 = p_7;
    let _e49 = p_7;
    let _e50 = p_7;
    p_7 = (_e48 + vec2(dot(_e49, (_e50.yx + vec2(33.33f)))));
    let _e58 = p_7;
    let _e60 = p_7;
    let _e63 = p_7;
    return fract(((_e58.x + _e60.y) * _e63.y));
}

fn vn(p_8: vec2<f32>) -> f32 {
    var p_9: vec2<f32>;
    var i: vec2<f32>;
    var f: vec2<f32>;

    p_9 = p_8;
    let _e42 = p_9;
    i = floor(_e42);
    let _e45 = p_9;
    f = fract(_e45);
    let _e48 = f;
    let _e49 = f;
    let _e53 = f;
    f = ((_e48 * _e49) * (vec2(3f) - (2f * _e53)));
    let _e58 = i;
    let _e59 = h2_(_e58);
    let _e60 = i;
    let _e67 = h2_((_e60 + vec2<f32>(1f, 0f)));
    let _e68 = f;
    let _e71 = i;
    let _e78 = h2_((_e71 + vec2<f32>(0f, 1f)));
    let _e79 = i;
    let _e86 = h2_((_e79 + vec2<f32>(1f, 1f)));
    let _e87 = f;
    let _e90 = f;
    return mix(mix(_e59, _e67, _e68.x), mix(_e78, _e86, _e87.x), _e90.y);
}

fn fb(p_10: vec2<f32>) -> f32 {
    var p_11: vec2<f32>;

    p_11 = p_10;
    let _e42 = p_11;
    let _e43 = vn(_e42);
    let _e46 = p_11;
    let _e52 = vn(((_e46 * 2.13f) + vec2(7f)));
    let _e56 = p_11;
    let _e62 = vn(((_e56 * 4.7f) + vec2(3f)));
    return (((_e43 * 0.55f) + (_e52 * 0.29f)) + (_e62 * 0.16f));
}

fn br(l_6: i32, p_12: vec2<f32>) -> vec3<f32> {
    var l_7: i32;
    var p_13: vec2<f32>;
    var local_2: array<vec3<f32>, 6> = BM;

    l_7 = l_6;
    p_13 = p_12;
    let _e44 = p_13;
    let _e45 = l_7;
    let _e49 = vec3<f32>(_e44.x, _e44.y, f32(_e45));
    let _e53 = textureSample(tx_bCol, SR, _e49.xy, i32(floor(_e49.z + 0.5)));
    let _e55 = l_7;
    let _e59 = local_2[_e55];
    return (_e53.xyz / _e59);
}

fn bn(l_8: i32, p_14: vec2<f32>, k_2: f32) {
    var l_9: i32;
    var p_15: vec2<f32>;
    var k_3: f32;
    var n_4: vec3<f32>;

    l_9 = l_8;
    p_15 = p_14;
    k_3 = k_2;
    let _e46 = p_15;
    let _e47 = l_9;
    let _e51 = vec3<f32>(_e46.x, _e46.y, f32(_e47));
    let _e55 = textureSample(tx_bNrm, SR, _e51.xy, i32(floor(_e51.z + 0.5)));
    n_4 = _e55.xyz;
    let _e58 = gN;
    let _e60 = gN;
    let _e62 = n_4;
    let _e69 = k_3;
    let _e71 = (_e60.xy + (((_e62.xy * 2f) - vec2(1f)) * _e69));
    gN.x = _e71.x;
    gN.y = _e71.y;
    let _e76 = n_4;
    gR = _e76.z;
    return;
}

fn edad(q: vec2<f32>, y: f32) -> f32 {
    var q_1: vec2<f32>;
    var y_1: f32;
    var c: f32;
    var m_2: f32;

    q_1 = q;
    y_1 = y;
    let _e44 = q_1;
    let _e48 = q_1;
    let _e53 = fb(vec2<f32>((_e44.x * 1.7f), (_e48.y * 0.1f)));
    c = _e53;
    let _e55 = q_1;
    let _e61 = fb(((_e55 * 0.23f) + vec2(11f)));
    m_2 = _e61;
    let _e67 = c;
    let _e72 = m_2;
    let _e78 = m_2;
    let _e87 = y_1;
    let _e88 = m_2;
    return (((1f - ((0.34f * smoothstep(0.56f, 0.8f, _e67)) * smoothstep(0.35f, 0.6f, _e72))) * (0.8f + (0.4f * _e78))) * (0.74f + (0.26f * smoothstep(-0.2f, 2.2f, ((_e87 + (_e88 * 1.5f)) - 0.6f)))));
}

fn frag_main() {
    var diffuseColor: vec4<f32>;
    var totalEmissiveRadiance: vec3<f32>;
    var q_2: vec2<f32>;
    var c_1: vec3<f32>;
    var roughnessFactor: f32;
    var metalnessFactor: f32;
    var local_3: f32;
    var faceDirection: f32;
    var normal: vec3<f32>;
    var nonPerturbedNormal: vec3<f32>;

    reflectedLight.indirectDiffuse = vec3(1f);
    reflectedLight.indirectSpecular = vec3(1f);
    let _e48 = global.U_DE[0];
    let _e52 = global.U_DE[61];
    let _e56 = global.U_DE[61];
    let _e60 = global.U_DE[2];
    let _e64 = mix(_e48.xyz, _e52.xyz, vec3((_e56.w * _e60.w)));
    let _e67 = global.U_DE[0];
    diffuseColor = vec4<f32>(_e64.x, _e64.y, _e64.z, _e67.w);
    let _e76 = global.U_DE[1];
    let _e80 = global.U_DE[62];
    let _e84 = global.U_DE[61];
    let _e88 = global.U_DE[2];
    totalEmissiveRadiance = mix(_e76.xyz, _e80.xyz, vec3((_e84.w * _e88.w)));
    let _e94 = diffuseColor;
    let _e96 = diffuseColor;
    let _e98 = vColor;
    let _e99 = (_e96.xyz * _e98);
    diffuseColor.x = _e99.x;
    diffuseColor.y = _e99.y;
    diffuseColor.z = _e99.z;
    {
        let _e106 = vU;
        q_2 = _e106;
        let _e108 = diffuseColor;
        c_1 = _e108.xyz;
        let _e111 = c_1;
        let _e112 = vL;
        let _e114 = q_2;
        let _e115 = vP;
        let _e117 = edad(_e114, _e115.y);
        c_1 = (_e111 * (_e112.x * _e117));
        let _e122 = vL;
        gR = mix(0.92f, 0.2f, _e122.y);
        let _e125 = diffuseColor;
        let _e127 = c_1;
        diffuseColor.x = _e127.x;
        diffuseColor.y = _e127.y;
        diffuseColor.z = _e127.z;
    }
    let _e134 = gR;
    roughnessFactor = clamp(_e134, 0.05f, 1f);
    let _e141 = global.U_DE[2];
    metalnessFactor = _e141.x;
    let _e144 = FrontFaP;
    if _e144 {
        local_3 = 1f;
    } else {
        local_3 = -1f;
    }
    let _e149 = local_3;
    faceDirection = _e149;
    let _e151 = vNormal;
    let _e153 = faceDirection;
    normal = (normalize(_e151) * _e153);
    let _e156 = normal;
    nonPerturbedNormal = _e156;
    let _e158 = normal;
    let _e159 = vT;
    let _e160 = gN;
    let _e163 = vB;
    let _e164 = gN;
    normal = normalize((_e158 + (((_e159 * _e160.x) + (_e163 * _e164.y)) * 0.9f)));
    let _e172 = totalEmissiveRadiance;
    let _e173 = diffuseColor;
    let _e177 = global.U_DE[6];
    let _e191 = vW;
    let _e207 = global.U_DE[4];
    let _e212 = global.U_DE[4];
    let _e220 = vH;
    let _e223 = vU;
    let _e225 = vP;
    let _e231 = gN;
    let _e234 = (_e231.xy * 0.9f);
    let _e240 = foco(vec3<f32>(_e223.x, max(_e225.y, 0f), 0f), normalize(vec3<f32>(_e234.x, _e234.y, 1f)));
    let _e248 = vW;
    let _e249 = vK;
    let _e251 = torre(_e248, normalize(_e249));
    totalEmissiveRadiance = (_e172 + (((_e173.xyz * _e177.x) * 1f) * ((mix(mix(vec3<f32>(1f, 0.83f, 0.61f), vec3<f32>(1.25f, 0.7f, 0.3f), vec3(clamp(((370f - distance(_e191.xz, vec2<f32>(60f, 20f))) / 40f), 0f, 1f))), _e207.xyz, vec3(_e212.w)) * (0.075f + ((2.2f * (1f - _e220)) * _e240))) + (vec3<f32>(0.92f, 0.87f, 0.79f) * _e251))));
    let _e256 = totalEmissiveRadiance;
    let _e263 = global.U_DE[6];
    let _e269 = vP;
    let _e273 = vP;
    let _e280 = h2_(floor(((_e269.xz * 0.21f) + vec2((_e273.y * 0.13f)))));
    let _e283 = vL;
    totalEmissiveRadiance = mix(_e256, (((vec3<f32>(1f, 0.62f, 0.26f) * _e263.x) * 0.55f) * step(0.35f, _e280)), vec3(_e283.y));
    material.specularColor = vec3(0.04f);
    let _e293 = diffuseColor;
    let _e295 = metalnessFactor;
    material.specularColorBlended = mix(vec3(0.04f), _e293.xyz, vec3(_e295));
    let _e299 = diffuseColor;
    material.diffuseColor = _e299.xyz;
    let _e302 = roughnessFactor;
    material.roughness = _e302;
    directLight.color = vec3(1f);
    let _e306 = diffuseColor;
    oBase = _e306;
    let _e307 = totalEmissiveRadiance;
    oEmi = _e307;
    let _e308 = roughnessFactor;
    let _e309 = metalnessFactor;
    let _e310 = material;
    oRM = vec4<f32>(_e308, _e309, _e310.specularColor.x, 1f);
    let _e315 = normal;
    let _e321 = viewMatrix;
    oNor = normalize((vec4<f32>(_e315.x, _e315.y, _e315.z, 0f) * _e321).xyz);
    let _e325 = directLight;
    oSun = _e325.color;
    let _e327 = reflectedLight;
    oDif = _e327.indirectDiffuse;
    let _e329 = reflectedLight;
    oSpe = _e329.indirectSpecular;
    return;
}

fn main_1() {
    frag_main();
    let _e41 = oBase;
    salP = _e41;
    return;
}


struct Sal {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec4<f32>,
  @location(1) wn: vec3<f32>,
  @location(2) vL: vec2<f32>,
  @location(3) vU: vec2<f32>,
  @location(4) vP: vec3<f32>,
  @location(5) vT: vec3<f32>,
  @location(6) vB: vec3<f32>,
  @location(7) vW: vec3<f32>,
  @location(8) vK: vec3<f32>,
  @location(9) vH: f32,
  @location(10) vColor: vec3<f32>,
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
  vU = i.vU;
  vP = i.vP;
  vT = i.vT;
  vB = i.vB;
  vW = i.vW;
  vK = i.vK;
  vH = i.vH;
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
