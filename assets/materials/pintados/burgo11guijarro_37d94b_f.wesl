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
    let _e39 = w_1;
    let _e43 = global.U_DE[5];
    d = (_e39.xz - _e43.xy);
    let _e48 = d;
    r = length(_e48);
    let _e51 = w_1;
    let _e55 = global.U_DE[5];
    h = (_e51.y - _e55.z);
    let _e60 = r;
    let _e63 = global.U_DE[5];
    if (_e60 > _e63.w) {
        return vec3(0f);
    }
    let _e69 = d;
    let _e72 = d;
    let _e75 = r;
    l = normalize((((vec3<f32>(_e69.x, 0f, _e72.y) / vec3(max(_e75, 0.5f))) * 0.8f) + vec3<f32>(0f, -0.6f, 0f)));
    let _e92 = h;
    k = smoothstep(48.6f, 49.6f, _e92);
    let _e95 = h;
    if (_e95 < 36f) {
        let _e102 = h;
        local = mix(0.62f, 0.24f, smoothstep(4f, 34f, _e102));
    } else {
        let _e106 = h;
        let _e115 = h;
        let _e125 = k;
        local = mix((0.34f * exp((-((_e106 - 36f)) / 30f))), ((0.7f * exp((-((_e115 - 49.5f)) / 7f))) + 0.01f), _e125);
    }
    let _e128 = local;
    e = _e128;
    let _e138 = k;
    let _e141 = e;
    let _e145 = n_1;
    let _e146 = l;
    let _e156 = global.U_DE[5];
    let _e163 = global.U_DE[5];
    let _e166 = r;
    return (((mix(vec3<f32>(0.93f, 0.97f, 1f), vec3<f32>(1f, 0.72f, 0.3f), vec3(_e138)) * _e141) * (0.22f + (0.78f * max(dot(_e145, _e146), 0f)))) * (1f - smoothstep((_e156.w - 1.5f), _e163.w, _e166)));
}

fn rel(l_1: i32, p: vec2<f32>) -> vec3<f32> {
    var l_2: i32;
    var p_1: vec2<f32>;
    var local_1: array<vec3<f32>, 23> = MED;

    l_2 = l_1;
    p_1 = p;
    let _e40 = p_1;
    let _e41 = l_2;
    let _e45 = vec3<f32>(_e40.x, _e40.y, f32(_e41));
    let _e49 = textureSample(tx_tCol, SR, _e45.xy, i32(floor(_e45.z + 0.5)));
    let _e51 = l_2;
    let _e55 = local_1[_e51];
    return (_e49.xyz / _e55);
}

fn nrm(l_3: i32, p_2: vec2<f32>) -> vec3<f32> {
    var l_4: i32;
    var p_3: vec2<f32>;
    var v_6: vec3<f32>;

    l_4 = l_3;
    p_3 = p_2;
    let _e40 = p_3;
    let _e41 = l_4;
    let _e45 = vec3<f32>(_e40.x, _e40.y, f32(_e41));
    let _e49 = textureSample(tx_tNrm, SR, _e45.xy, i32(floor(_e45.z + 0.5)));
    v_6 = _e49.xyz;
    let _e52 = v_6;
    let _e58 = ((_e52.xy * 2f) - vec2(1f));
    let _e59 = v_6;
    return vec3<f32>(_e58.x, _e58.y, _e59.z);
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
    let _e42 = p_5;
    x0_ = ((floor((_e42.x / 9f)) + 0.5f) * 9f);
    loop {
        let _e55 = k_1;
        if !((_e55 < 2i)) {
            break;
        }
        {
            let _e62 = x0_;
            let _e63 = k_1;
            let _e68 = p_5;
            let _e72 = p_5;
            let _e76 = p_5;
            l_5 = vec3<f32>(((_e62 + (f32(_e63) * 9f)) - _e68.x), (0.15f - _e72.y), (2.8f - _e76.z));
            let _e81 = l_5;
            r_1 = length(_e81);
            let _e84 = e_1;
            let _e85 = n_3;
            let _e86 = l_5;
            let _e88 = r_1;
            let _e92 = r_1;
            e_1 = (_e84 + (max((dot(_e85, _e86) / _e88), 0f) * pow(_e92, -1.35f)));
        }
        continuing {
            let _e59 = k_1;
            k_1 = (_e59 + 1i);
        }
    }
    let _e98 = e_1;
    return _e98;
}

fn h2_(p_6: vec2<f32>) -> f32 {
    var p_7: vec2<f32>;

    p_7 = p_6;
    let _e41 = p_7;
    p_7 = fract((_e41 * vec2<f32>(0.1031f, 0.103f)));
    let _e47 = p_7;
    let _e48 = p_7;
    let _e49 = p_7;
    p_7 = (_e47 + vec2(dot(_e48, (_e49.yx + vec2(33.33f)))));
    let _e57 = p_7;
    let _e59 = p_7;
    let _e62 = p_7;
    return fract(((_e57.x + _e59.y) * _e62.y));
}

fn vn(p_8: vec2<f32>) -> f32 {
    var p_9: vec2<f32>;
    var i: vec2<f32>;
    var f: vec2<f32>;

    p_9 = p_8;
    let _e41 = p_9;
    i = floor(_e41);
    let _e44 = p_9;
    f = fract(_e44);
    let _e47 = f;
    let _e48 = f;
    let _e52 = f;
    f = ((_e47 * _e48) * (vec2(3f) - (2f * _e52)));
    let _e57 = i;
    let _e58 = h2_(_e57);
    let _e59 = i;
    let _e66 = h2_((_e59 + vec2<f32>(1f, 0f)));
    let _e67 = f;
    let _e70 = i;
    let _e77 = h2_((_e70 + vec2<f32>(0f, 1f)));
    let _e78 = i;
    let _e85 = h2_((_e78 + vec2<f32>(1f, 1f)));
    let _e86 = f;
    let _e89 = f;
    return mix(mix(_e58, _e66, _e67.x), mix(_e77, _e85, _e86.x), _e89.y);
}

fn fb(p_10: vec2<f32>) -> f32 {
    var p_11: vec2<f32>;

    p_11 = p_10;
    let _e41 = p_11;
    let _e42 = vn(_e41);
    let _e45 = p_11;
    let _e51 = vn(((_e45 * 2.13f) + vec2(7f)));
    let _e55 = p_11;
    let _e61 = vn(((_e55 * 4.7f) + vec2(3f)));
    return (((_e42 * 0.55f) + (_e51 * 0.29f)) + (_e61 * 0.16f));
}

fn br(l_6: i32, p_12: vec2<f32>) -> vec3<f32> {
    var l_7: i32;
    var p_13: vec2<f32>;
    var local_2: array<vec3<f32>, 6> = BM;

    l_7 = l_6;
    p_13 = p_12;
    let _e43 = p_13;
    let _e44 = l_7;
    let _e48 = vec3<f32>(_e43.x, _e43.y, f32(_e44));
    let _e52 = textureSample(tx_bCol, SR, _e48.xy, i32(floor(_e48.z + 0.5)));
    let _e54 = l_7;
    let _e58 = local_2[_e54];
    return (_e52.xyz / _e58);
}

fn bn(l_8: i32, p_14: vec2<f32>, k_2: f32) {
    var l_9: i32;
    var p_15: vec2<f32>;
    var k_3: f32;
    var n_4: vec3<f32>;

    l_9 = l_8;
    p_15 = p_14;
    k_3 = k_2;
    let _e45 = p_15;
    let _e46 = l_9;
    let _e50 = vec3<f32>(_e45.x, _e45.y, f32(_e46));
    let _e54 = textureSample(tx_bNrm, SR, _e50.xy, i32(floor(_e50.z + 0.5)));
    n_4 = _e54.xyz;
    let _e57 = gN;
    let _e59 = gN;
    let _e61 = n_4;
    let _e68 = k_3;
    let _e70 = (_e59.xy + (((_e61.xy * 2f) - vec2(1f)) * _e68));
    gN.x = _e70.x;
    gN.y = _e70.y;
    let _e75 = n_4;
    gR = _e75.z;
    return;
}

fn edad(q: vec2<f32>, y: f32) -> f32 {
    var q_1: vec2<f32>;
    var y_1: f32;
    var c: f32;
    var m_2: f32;

    q_1 = q;
    y_1 = y;
    let _e43 = q_1;
    let _e47 = q_1;
    let _e52 = fb(vec2<f32>((_e43.x * 1.7f), (_e47.y * 0.1f)));
    c = _e52;
    let _e54 = q_1;
    let _e60 = fb(((_e54 * 0.23f) + vec2(11f)));
    m_2 = _e60;
    let _e66 = c;
    let _e71 = m_2;
    let _e77 = m_2;
    let _e86 = y_1;
    let _e87 = m_2;
    return (((1f - ((0.34f * smoothstep(0.56f, 0.8f, _e66)) * smoothstep(0.35f, 0.6f, _e71))) * (0.8f + (0.4f * _e77))) * (0.74f + (0.26f * smoothstep(-0.2f, 2.2f, ((_e86 + (_e87 * 1.5f)) - 0.6f)))));
}

fn frag_main() {
    var diffuseColor: vec4<f32>;
    var totalEmissiveRadiance: vec3<f32>;
    var q_2: vec2<f32>;
    var c_1: vec3<f32>;
    var p_16: vec2<f32>;
    var n_5: vec2<f32>;
    var f_1: vec2<f32>;
    var a: f32 = 9f;
    var b: f32 = 9f;
    var h_1: f32 = 0f;
    var h3_: f32 = 0f;
    var r_2: vec2<f32> = vec2(0f);
    var j: i32 = -1i;
    var i_1: i32;
    var g: vec2<f32>;
    var t: vec2<f32>;
    var d_1: f32;
    var w_2: f32;
    var k_4: f32;
    var bo: f32;
    var ve: f32;
    var pi: f32;
    var st: vec3<f32>;
    var ti: vec3<f32> = vec3<f32>(0.125f, 0.108f, 0.082f);
    var hi: vec3<f32>;
    var ju: vec3<f32>;
    var ta: f32;
    var ce: vec3<f32>;
    var le: vec3<f32>;
    var roughnessFactor: f32;
    var metalnessFactor: f32;
    var local_3: f32;
    var faceDirection: f32;
    var normal: vec3<f32>;
    var nonPerturbedNormal: vec3<f32>;

    reflectedLight.indirectDiffuse = vec3(1f);
    reflectedLight.indirectSpecular = vec3(1f);
    let _e47 = global.U_DE[0];
    let _e51 = global.U_DE[61];
    let _e55 = global.U_DE[61];
    let _e59 = global.U_DE[2];
    let _e63 = mix(_e47.xyz, _e51.xyz, vec3((_e55.w * _e59.w)));
    let _e66 = global.U_DE[0];
    diffuseColor = vec4<f32>(_e63.x, _e63.y, _e63.z, _e66.w);
    let _e75 = global.U_DE[1];
    let _e79 = global.U_DE[62];
    let _e83 = global.U_DE[61];
    let _e87 = global.U_DE[2];
    totalEmissiveRadiance = mix(_e75.xyz, _e79.xyz, vec3((_e83.w * _e87.w)));
    let _e93 = diffuseColor;
    let _e95 = diffuseColor;
    let _e97 = vColor;
    let _e98 = (_e95.xyz * _e97);
    diffuseColor.x = _e98.x;
    diffuseColor.y = _e98.y;
    diffuseColor.z = _e98.z;
    {
        let _e105 = vU;
        q_2 = _e105;
        let _e107 = diffuseColor;
        c_1 = _e107.xyz;
        {
            let _e110 = q_2;
            let _e115 = q_2;
            let _e118 = vn((_e115 * 2.3f));
            let _e119 = q_2;
            let _e125 = vn(((_e119 * 2.3f) + vec2(9f)));
            p_16 = ((_e110 * vec2<f32>(15f, 19f)) + ((vec2<f32>(_e118, _e125) - vec2(0.5f)) * 1.6f));
            let _e134 = p_16;
            n_5 = floor(_e134);
            let _e137 = p_16;
            let _e138 = n_5;
            f_1 = (_e137 - _e138);
            loop {
                let _e155 = j;
                if !((_e155 <= 1i)) {
                    break;
                }
                i_1 = -1i;
                loop {
                    let _e165 = i_1;
                    if !((_e165 <= 1i)) {
                        break;
                    }
                    {
                        let _e172 = i_1;
                        let _e174 = j;
                        g = vec2<f32>(f32(_e172), f32(_e174));
                        let _e178 = g;
                        let _e183 = n_5;
                        let _e184 = g;
                        let _e186 = h2_((_e183 + _e184));
                        let _e187 = n_5;
                        let _e188 = g;
                        let _e193 = h2_(((_e187 + _e188) + vec2(37f)));
                        let _e197 = f_1;
                        t = (((_e178 + vec2(0.16f)) + (0.68f * vec2<f32>(_e186, _e193))) - _e197);
                        let _e200 = t;
                        let _e201 = t;
                        d_1 = dot(_e200, _e201);
                        let _e204 = d_1;
                        let _e205 = a;
                        if (_e204 < _e205) {
                            {
                                let _e207 = a;
                                b = _e207;
                                let _e208 = d_1;
                                a = _e208;
                                let _e209 = t;
                                r_2 = _e209;
                                let _e210 = n_5;
                                let _e211 = g;
                                let _e216 = h2_(((_e210 + _e211) + vec2(11f)));
                                h_1 = _e216;
                                let _e217 = n_5;
                                let _e218 = g;
                                let _e223 = h2_(((_e217 + _e218) + vec2(71f)));
                                h3_ = _e223;
                            }
                        } else {
                            let _e224 = b;
                            let _e225 = d_1;
                            b = min(_e224, _e225);
                        }
                    }
                    continuing {
                        let _e169 = i_1;
                        i_1 = (_e169 + 1i);
                    }
                }
                continuing {
                    let _e159 = j;
                    j = (_e159 + 1i);
                }
            }
            let _e227 = q_2;
            let _e229 = fwidth(_e227.x);
            let _e230 = q_2;
            let _e232 = fwidth(_e230.y);
            w_2 = (_e229 + _e232);
            let _e238 = w_2;
            k_4 = (1f - smoothstep(0.02f, 0.09f, _e238));
            let _e244 = b;
            let _e246 = a;
            let _e253 = a;
            bo = (smoothstep(0.02f, 0.2f, (sqrt(_e244) - sqrt(_e246))) * (1f - smoothstep(0.36f, 0.56f, sqrt(_e253))));
            let _e261 = q_2;
            let _e267 = fb(((_e261 * 0.42f) + vec2(3f)));
            let _e271 = q_2;
            let _e274 = vn((_e271 * 2.1f));
            ve = smoothstep(0.4f, 0.62f, ((_e267 * 0.62f) + (0.38f * _e274)));
            let _e281 = q_2;
            let _e289 = fb(((_e281 * vec2<f32>(0.3f, 0.5f)) + vec2(20f)));
            pi = smoothstep(0.45f, 0.62f, _e289);
            let _e304 = h3_;
            let _e307 = h_1;
            let _e312 = h_1;
            let _e321 = a;
            st = ((mix(vec3<f32>(0.36f, 0.305f, 0.235f), mix(vec3<f32>(0.27f, 0.25f, 0.225f), vec3<f32>(0.42f, 0.315f, 0.225f), vec3(_e304)), vec3(_e307)) * (0.72f + (0.6f * fract((_e312 * 13.7f))))) * (1.08f - (0.5f * _e321)));
            let _e339 = q_2;
            let _e342 = vn((_e339 * 17f));
            let _e347 = q_2;
            let _e350 = vn((_e347 * 70f));
            hi = (mix(vec3<f32>(0.105f, 0.118f, 0.05f), vec3<f32>(0.165f, 0.16f, 0.08f), vec3(_e342)) * (0.6f + (0.8f * _e350)));
            let _e355 = ti;
            let _e356 = hi;
            let _e357 = ve;
            ju = mix(_e355, _e356, vec3(_e357));
            let _e361 = ve;
            let _e363 = pi;
            let _e370 = q_2;
            let _e373 = vn((_e370 * 9f));
            let _e376 = q_2;
            let _e379 = vn((_e376 * 23f));
            ta = ((_e361 * (1f - (_e363 * 0.6f))) * smoothstep(0.58f, 0.74f, ((_e373 * 0.5f) + (_e379 * 0.5f))));
            let _e386 = ju;
            let _e387 = st;
            let _e388 = bo;
            ce = mix(_e386, _e387, vec3(_e388));
            let _e392 = ce;
            let _e393 = hi;
            let _e394 = ta;
            ce = mix(_e392, _e393, vec3(_e394));
            let _e397 = ti;
            let _e398 = st;
            let _e402 = hi;
            let _e403 = ve;
            le = mix(mix(_e397, _e398, vec3(0.66f)), _e402, vec3((_e403 * 0.42f)));
            let _e409 = c_1;
            let _e410 = le;
            let _e411 = ce;
            let _e412 = k_4;
            let _e417 = q_2;
            let _e423 = fb(((_e417 * 0.8f) + vec2(40f)));
            c_1 = (_e409 * ((mix(_e410, _e411, vec3(_e412)) * (0.8f + (0.4f * _e423))) * 2.7f));
            let _e430 = gN;
            let _e432 = gN;
            let _e434 = r_2;
            let _e438 = bo;
            let _e440 = k_4;
            let _e443 = ta;
            let _e446 = q_2;
            let _e449 = vn((_e446 * 60f));
            let _e450 = q_2;
            let _e456 = vn(((_e450 * 60f) + vec2(31f)));
            let _e463 = ta;
            let _e465 = k_4;
            let _e468 = (_e432.xy + (((((_e434 * -1.5f) * _e438) * _e440) * (1f - _e443)) + ((((vec2<f32>(_e449, _e456) - vec2(0.5f)) * 0.7f) * _e463) * _e465)));
            gN.x = _e468.x;
            gN.y = _e468.y;
            let _e475 = bo;
            let _e476 = k_4;
            let _e479 = ta;
            gR = mix(0.93f, 0.7f, ((_e475 * _e476) * (1f - _e479)));
        }
        let _e483 = diffuseColor;
        let _e485 = c_1;
        diffuseColor.x = _e485.x;
        diffuseColor.y = _e485.y;
        diffuseColor.z = _e485.z;
    }
    let _e492 = gR;
    roughnessFactor = clamp(_e492, 0.05f, 1f);
    let _e499 = global.U_DE[2];
    metalnessFactor = _e499.x;
    let _e502 = FrontFaP;
    if _e502 {
        local_3 = 1f;
    } else {
        local_3 = -1f;
    }
    let _e507 = local_3;
    faceDirection = _e507;
    let _e509 = vNormal;
    let _e511 = faceDirection;
    normal = (normalize(_e509) * _e511);
    let _e514 = normal;
    nonPerturbedNormal = _e514;
    let _e516 = normal;
    let _e517 = vT;
    let _e518 = gN;
    let _e521 = vB;
    let _e522 = gN;
    normal = normalize((_e516 + (((_e517 * _e518.x) + (_e521 * _e522.y)) * 0.9f)));
    let _e530 = totalEmissiveRadiance;
    let _e531 = diffuseColor;
    let _e535 = global.U_DE[6];
    let _e549 = vW;
    let _e565 = global.U_DE[4];
    let _e570 = global.U_DE[4];
    let _e578 = vH;
    let _e581 = vU;
    let _e583 = vP;
    let _e589 = gN;
    let _e592 = (_e589.xy * 0.9f);
    let _e598 = foco(vec3<f32>(_e581.x, max(_e583.y, 0f), 0f), normalize(vec3<f32>(_e592.x, _e592.y, 1f)));
    let _e606 = vW;
    let _e607 = vK;
    let _e609 = torre(_e606, normalize(_e607));
    totalEmissiveRadiance = (_e530 + (((_e531.xyz * _e535.x) * 1f) * ((mix(mix(vec3<f32>(1f, 0.83f, 0.61f), vec3<f32>(1.25f, 0.7f, 0.3f), vec3(clamp(((370f - distance(_e549.xz, vec2<f32>(60f, 20f))) / 40f), 0f, 1f))), _e565.xyz, vec3(_e570.w)) * (0.075f + ((2.2f * (1f - _e578)) * _e598))) + (vec3<f32>(0.92f, 0.87f, 0.79f) * _e609))));
    material.specularColor = vec3(0.04f);
    let _e620 = diffuseColor;
    let _e622 = metalnessFactor;
    material.specularColorBlended = mix(vec3(0.04f), _e620.xyz, vec3(_e622));
    let _e626 = diffuseColor;
    material.diffuseColor = _e626.xyz;
    let _e629 = roughnessFactor;
    material.roughness = _e629;
    directLight.color = vec3(1f);
    let _e633 = diffuseColor;
    oBase = _e633;
    let _e634 = totalEmissiveRadiance;
    oEmi = _e634;
    let _e635 = roughnessFactor;
    let _e636 = metalnessFactor;
    let _e637 = material;
    oRM = vec4<f32>(_e635, _e636, _e637.specularColor.x, 1f);
    let _e642 = normal;
    let _e648 = viewMatrix;
    oNor = normalize((vec4<f32>(_e642.x, _e642.y, _e642.z, 0f) * _e648).xyz);
    let _e652 = directLight;
    oSun = _e652.color;
    let _e654 = reflectedLight;
    oDif = _e654.indirectDiffuse;
    let _e656 = reflectedLight;
    oSpe = _e656.indirectSpecular;
    return;
}

fn main_1() {
    frag_main();
    let _e40 = oBase;
    salP = _e40;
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
