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
@group(3) @binding(4) 
var tx_tRoca: texture_2d<f32>;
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
    let _e12 = x_1;
    let _e13 = x_1;
    return (_e12 * _e13);
}

fn dYn(v: f32) -> f32 {
    var v_1: f32;

    v_1 = v;
    let _e12 = v_1;
    let _e13 = dpdy(_e12);
    return -(_e13);
}

fn dYn_1(v_2: vec2<f32>) -> vec2<f32> {
    var v_3: vec2<f32>;

    v_3 = v_2;
    let _e12 = v_3;
    let _e13 = dpdy(_e12);
    return -(_e13);
}

fn dYn_2(v_4: vec3<f32>) -> vec3<f32> {
    var v_5: vec3<f32>;

    v_5 = v_4;
    let _e12 = v_5;
    let _e13 = dpdy(_e12);
    return -(_e13);
}

fn inverseTransformDirection(dir: vec3<f32>, m: mat4x4<f32>) -> vec3<f32> {
    var dir_1: vec3<f32>;
    var m_1: mat4x4<f32>;

    dir_1 = dir;
    m_1 = m;
    let _e14 = dir_1;
    let _e20 = m_1;
    return normalize((vec4<f32>(_e14.x, _e14.y, _e14.z, 0f) * _e20).xyz);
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
    var w_2: vec3<f32>;
    var a: vec3<f32> = vec3(0f);
    var b: vec3<f32>;
    var d_1: vec3<f32>;
    var k_4: i32 = 0i;
    var local_3: vec2<f32>;
    var local_4: vec2<f32>;
    var u: vec2<f32>;
    var s: f32;
    var cr: f32;
    var l_10: f32;
    var i_1: f32;
    var fw: f32;
    var k_5: f32;
    var t: f32;
    var m_3: f32;
    var z: f32;
    var e_2: f32;
    var gr: f32;
    var ve: f32;
    var roughnessFactor: f32;
    var metalnessFactor: f32;
    var local_5: f32;
    var faceDirection: f32;
    var normal: vec3<f32>;
    var nonPerturbedNormal: vec3<f32>;
    var fc: vec3<f32>;
    var local_6: f32;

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
        {
            let _e111 = vK;
            w_2 = pow(abs(normalize(_e111)), vec3(4f));
            let _e118 = w_2;
            let _e119 = w_2;
            let _e121 = w_2;
            let _e124 = w_2;
            w_2 = (_e118 / vec3(((_e119.x + _e121.y) + _e124.z)));
            let _e132 = a;
            b = _e132;
            let _e134 = a;
            d_1 = _e134;
            loop {
                let _e138 = k_4;
                if !((_e138 < 3i)) {
                    break;
                }
                {
                    let _e145 = k_4;
                    if (_e145 == 0i) {
                        let _e148 = vW;
                        local_4 = _e148.zy;
                    } else {
                        let _e150 = k_4;
                        if (_e150 == 1i) {
                            let _e153 = vW;
                            local_3 = _e153.xz;
                        } else {
                            let _e155 = vW;
                            local_3 = _e155.xy;
                        }
                        let _e158 = local_3;
                        local_4 = _e158;
                    }
                    let _e160 = local_4;
                    u = _e160;
                    let _e162 = k_4;
                    let _e164 = w_2[_e162];
                    s = _e164;
                    let _e166 = s;
                    if (_e166 < 0.04f) {
                        continue;
                    }
                    let _e169 = a;
                    let _e170 = s;
                    let _e171 = u;
                    let _e175 = u;
                    let _e180 = u;
                    let _e184 = u;
                    let _e193 = textureSample(tx_tRoca, SR, (vec2<f32>(((_e171.x * 0.8f) + (_e175.y * 0.6f)), ((_e180.y * 0.8f) - (_e184.x * 0.6f))) / vec2(4.3f)));
                    a = (_e169 + (_e170 * _e193.xyz));
                    let _e197 = b;
                    let _e198 = s;
                    let _e199 = u;
                    let _e207 = textureSample(tx_tRoca, SR, ((_e199.yx / vec2(1.4f)) + vec2(0.4f)));
                    b = (_e197 + (_e198 * _e207.xyz));
                    let _e211 = d_1;
                    let _e212 = s;
                    let _e213 = u;
                    let _e217 = u;
                    let _e222 = u;
                    let _e226 = u;
                    let _e238 = textureSample(tx_tRoca, SR, ((vec2<f32>(((_e213.x * 0.6f) - (_e217.y * 0.8f)), ((_e222.y * 0.6f) + (_e226.x * 0.8f))) / vec2(0.46f)) + vec2(0.7f)));
                    d_1 = (_e211 + (_e212 * _e238.xyz));
                }
                continuing {
                    let _e142 = k_4;
                    k_4 = (_e142 + 1i);
                }
            }
            let _e245 = q_2;
            let _e247 = fwidth(_e245.x);
            let _e248 = q_2;
            let _e250 = fwidth(_e248.y);
            cr = (1f - smoothstep(0.004f, 0.03f, (_e247 + _e250)));
            let _e255 = q_2;
            let _e258 = q_2;
            let _e266 = fb(((_e258 * vec2<f32>(0.5f, 0.9f)) + vec2(3f)));
            let _e270 = q_2;
            let _e273 = vn((_e270 * 2.6f));
            let _e277 = q_2;
            let _e280 = vn((_e277 * 11f));
            let _e284 = q_2;
            let _e287 = vn((_e284 * 31f));
            l_10 = (((((_e255.y + (0.55f * _e266)) + (0.24f * _e273)) + (0.07f * _e280)) + (0.025f * _e287)) / 0.36f);
            let _e293 = l_10;
            i_1 = floor(_e293);
            let _e296 = l_10;
            let _e297 = fwidth(_e296);
            fw = _e297;
            let _e302 = fw;
            k_5 = (1f - smoothstep(0.35f, 1.1f, _e302));
            let _e306 = i_1;
            let _e309 = h2_(vec2<f32>(_e306, 7f));
            t = _e309;
            let _e311 = q_2;
            let _e314 = q_2;
            let _e322 = vn(((_e314 * vec2<f32>(2.3f, 3.1f)) + vec2(8f)));
            let _e326 = q_2;
            let _e329 = vn((_e326 * 13f));
            let _e334 = t;
            let _e338 = t;
            m_3 = ((((_e311.x + (0.4f * _e322)) + (0.06f * _e329)) / (0.7f + (2.2f * _e334))) + (_e338 * 9f));
            let _e343 = i_1;
            let _e344 = m_3;
            let _e347 = h2_(vec2<f32>(_e343, floor(_e344)));
            z = _e347;
            let _e349 = l_10;
            let _e352 = l_10;
            e_2 = min(fract(_e349), (1f - fract(_e352)));
            let _e361 = q_2;
            let _e364 = vn((_e361 * 7f));
            let _e366 = q_2;
            let _e372 = vn(((_e366 * 3f) + vec2(4f)));
            let _e375 = fw;
            let _e377 = e_2;
            let _e382 = q_2;
            let _e390 = vn(((_e382 * vec2<f32>(0.9f, 2.3f)) + vec2(5f)));
            gr = ((1f - smoothstep(0f, ((0.012f + ((0.05f * _e364) * _e372)) + _e375), _e377)) * smoothstep(0.3f, 0.62f, _e390));
            let _e397 = m_3;
            let _e398 = fwidth(_e397);
            let _e400 = m_3;
            let _e403 = m_3;
            let _e410 = i_1;
            let _e411 = m_3;
            let _e416 = h2_(vec2<f32>(_e410, (floor(_e411) + 4f)));
            ve = ((1f - smoothstep(0f, (0.009f + _e398), min(fract(_e400), (1f - fract(_e403))))) * step(0.55f, _e416));
            let _e420 = c_1;
            let _e423 = a;
            let _e429 = b;
            let _e437 = d_1;
            let _e443 = cr;
            c_1 = (_e420 * (((0.34f + (1.05f * _e423.z)) * (0.42f + (0.92f * _e429.z))) * mix(1f, (0.3f + (1.25f * _e437.z)), (0.35f + (0.65f * _e443)))));
            let _e449 = c_1;
            let _e453 = z;
            let _e458 = gr;
            let _e464 = ve;
            let _e468 = k_5;
            c_1 = (_e449 * mix(1f, (((0.8f + (0.4f * _e453)) * (1f - (0.62f * _e458))) * (1f - (0.4f * _e464))), _e468));
            let _e471 = c_1;
            let _e474 = q_2;
            let _e480 = fb(((_e474 * 0.33f) + vec2(21f)));
            c_1 = (_e471 * (0.62f + (0.56f * _e480)));
            let _e484 = c_1;
            let _e485 = c_1;
            let _e494 = q_2;
            let _e500 = fb(((_e494 * 1.3f) + vec2(9f)));
            let _e504 = d_1;
            c_1 = mix(_e484, (_e485 * vec3<f32>(1.45f, 1.43f, 1.36f)), vec3((0.55f * smoothstep(0.54f, 0.7f, ((_e500 * 0.75f) + (0.25f * _e504.z))))));
            let _e512 = c_1;
            let _e513 = c_1;
            let _e522 = q_2;
            let _e528 = fb(((_e522 * 0.3f) + vec2(40f)));
            c_1 = mix(_e512, (_e513 * vec3<f32>(1.35f, 1.02f, 0.62f)), vec3((0.55f * smoothstep(0.58f, 0.78f, _e528))));
            let _e533 = c_1;
            let _e534 = c_1;
            let _e545 = cr;
            let _e549 = q_2;
            let _e552 = vn((_e549 * 7f));
            let _e555 = q_2;
            let _e558 = vn((_e555 * 19f));
            c_1 = mix(_e533, (vec3(dot(_e534, vec3(0.33f))) * vec3<f32>(1.35f, 1.33f, 1.2f)), vec3(((0.5f * _e545) * smoothstep(0.63f, 0.7f, ((_e552 * 0.6f) + (_e558 * 0.4f))))));
            let _e566 = gN;
            let _e568 = gN;
            let _e570 = a;
            let _e579 = b;
            let _e589 = d_1;
            let _e598 = cr;
            let _e601 = (_e568.xy + (((((_e570.xy * 2f) - vec2(1f)) * 1.7f) + (((_e579.xy * 2f) - vec2(1f)) * 1.3f)) + ((((_e589.xy * 2f) - vec2(1f)) * 1.7f) * _e598)));
            gN.x = _e601.x;
            gN.y = _e601.y;
            let _e607 = gN;
            let _e609 = l_10;
            let _e615 = k_5;
            gN.y = (_e607.y + (((fract(_e609) - 0.5f) * 0.6f) * _e615));
            gR = 0.95f;
        }
        let _e619 = diffuseColor;
        let _e621 = c_1;
        diffuseColor.x = _e621.x;
        diffuseColor.y = _e621.y;
        diffuseColor.z = _e621.z;
    }
    let _e628 = gR;
    roughnessFactor = clamp(_e628, 0.05f, 1f);
    let _e635 = global.U_DE[2];
    metalnessFactor = _e635.x;
    let _e638 = FrontFaP;
    if _e638 {
        local_5 = 1f;
    } else {
        local_5 = -1f;
    }
    let _e643 = local_5;
    faceDirection = _e643;
    let _e645 = vNormal;
    let _e647 = faceDirection;
    normal = (normalize(_e645) * _e647);
    let _e650 = normal;
    nonPerturbedNormal = _e650;
    {
        let _e652 = vViewPosition;
        let _e653 = dpdx(_e652);
        let _e654 = vViewPosition;
        let _e655 = dYn_2(_e654);
        fc = normalize(cross(_e653, _e655));
        let _e659 = normal;
        let _e660 = fc;
        let _e661 = fc;
        let _e662 = normal;
        if (dot(_e661, _e662) < 0f) {
            local_6 = -1f;
        } else {
            local_6 = 1f;
        }
        let _e670 = local_6;
        normal = normalize(mix(_e659, (_e660 * _e670), vec3(0.45f)));
    }
    let _e676 = normal;
    let _e677 = vT;
    let _e678 = gN;
    let _e681 = vB;
    let _e682 = gN;
    normal = normalize((_e676 + (((_e677 * _e678.x) + (_e681 * _e682.y)) * 0.9f)));
    let _e690 = totalEmissiveRadiance;
    let _e691 = diffuseColor;
    let _e695 = global.U_DE[6];
    let _e709 = vW;
    let _e725 = global.U_DE[4];
    let _e730 = global.U_DE[4];
    let _e738 = vH;
    let _e741 = vU;
    let _e743 = vP;
    let _e749 = gN;
    let _e752 = (_e749.xy * 0.9f);
    let _e758 = foco(vec3<f32>(_e741.x, max(_e743.y, 0f), 0f), normalize(vec3<f32>(_e752.x, _e752.y, 1f)));
    let _e766 = vW;
    let _e767 = vK;
    let _e769 = torre(_e766, normalize(_e767));
    totalEmissiveRadiance = (_e690 + (((_e691.xyz * _e695.x) * 1f) * ((mix(mix(vec3<f32>(1f, 0.83f, 0.61f), vec3<f32>(1.25f, 0.7f, 0.3f), vec3(clamp(((370f - distance(_e709.xz, vec2<f32>(60f, 20f))) / 40f), 0f, 1f))), _e725.xyz, vec3(_e730.w)) * (0.075f + ((2.2f * (1f - _e738)) * _e758))) + (vec3<f32>(0.92f, 0.87f, 0.79f) * _e769))));
    material.specularColor = vec3(0.04f);
    let _e780 = diffuseColor;
    let _e782 = metalnessFactor;
    material.specularColorBlended = mix(vec3(0.04f), _e780.xyz, vec3(_e782));
    let _e786 = diffuseColor;
    material.diffuseColor = _e786.xyz;
    let _e789 = roughnessFactor;
    material.roughness = _e789;
    directLight.color = vec3(1f);
    let _e793 = diffuseColor;
    oBase = _e793;
    let _e794 = totalEmissiveRadiance;
    oEmi = _e794;
    let _e795 = roughnessFactor;
    let _e796 = metalnessFactor;
    let _e797 = material;
    oRM = vec4<f32>(_e795, _e796, _e797.specularColor.x, 1f);
    let _e802 = normal;
    let _e808 = viewMatrix;
    oNor = normalize((vec4<f32>(_e802.x, _e802.y, _e802.z, 0f) * _e808).xyz);
    let _e812 = directLight;
    oSun = _e812.color;
    let _e814 = reflectedLight;
    oDif = _e814.indirectDiffuse;
    let _e816 = reflectedLight;
    oSpe = _e816.indirectSpecular;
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
  @location(2) vU: vec2<f32>,
  @location(3) vP: vec3<f32>,
  @location(4) vT: vec3<f32>,
  @location(5) vB: vec3<f32>,
  @location(6) vW: vec3<f32>,
  @location(7) vK: vec3<f32>,
  @location(8) vH: f32,
  @location(9) vColor: vec3<f32>,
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
