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
const ABRE: array<vec4<f32>, 28> = array<vec4<f32>, 28>(vec4<f32>(8f, 16.5f, 16.5f, 25f), vec4<f32>(7.5f, 15f, 15f, 22.3f), vec4<f32>(11.5f, 17f, 19f, 25.5f), vec4<f32>(9.5f, 14.2f, 16.6f, 21.8f), vec4<f32>(8.5f, 14.3f, 0f, 0f), vec4<f32>(9f, 14.5f, 17f, 21.2f), vec4<f32>(7.8f, 15f, 17.3f, 21f), vec4<f32>(9.5f, 14f, 16f, 20.5f), vec4<f32>(10f, 15.5f, 15.5f, 21.2f), vec4<f32>(9f, 14.4f, 17.3f, 20.6f), vec4<f32>(9f, 14.5f, 17.2f, 21f), vec4<f32>(8.5f, 14.2f, 16.5f, 20.8f), vec4<f32>(10f, 14f, 17f, 20.6f), vec4<f32>(10f, 14f, 17f, 20.6f), vec4<f32>(9.5f, 14.4f, 16.8f, 21f), vec4<f32>(9.3f, 13.8f, 16.5f, 20f), vec4<f32>(10f, 14f, 17f, 20.6f), vec4<f32>(9.5f, 16f, 16f, 21.8f), vec4<f32>(10f, 14f, 17f, 20.6f), vec4<f32>(10f, 14f, 17f, 20.8f), vec4<f32>(9.5f, 14f, 16.5f, 19.6f), vec4<f32>(9f, 14f, 16f, 20f), vec4<f32>(10f, 14f, 17f, 20.6f), vec4<f32>(10f, 14f, 16.8f, 20.5f), vec4<f32>(10f, 14.5f, 16.8f, 21f), vec4<f32>(9f, 13.8f, 16.8f, 20.2f), vec4<f32>(9f, 14f, 16.3f, 19f), vec4<f32>(7f, 15f, 15f, 23f));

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
@group(3) @binding(5) 
var tx_tRot: texture_2d<f32>;
@group(3) @binding(6) 
var tx_tVid: texture_2d<f32>;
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
var<private> vM: vec2<f32>;
var<private> vW: vec3<f32>;
var<private> vNw: vec3<f32>;
var<private> vK: vec4<f32>;
var<private> oBase: vec4<f32>;
var<private> oEmi: vec3<f32>;
var<private> oNor: vec3<f32>;
var<private> oSun: vec3<f32>;
var<private> oDif: vec3<f32>;
var<private> oSpe: vec3<f32>;
var<private> oRM: vec4<f32>;
var<private> oR: f32 = 0.85f;
var<private> oM: f32 = 0f;
var<private> oG: vec3<f32> = vec3(0f);
var<private> oN: vec2<f32> = vec2(0f);
var<private> oT: vec3<f32>;
var<private> oB: vec3<f32>;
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

fn turno(x_2: f32, a: vec4<f32>, d: f32) -> f32 {
    var x_3: f32;
    var a_1: vec4<f32>;
    var d_1: f32;
    var local_1: f32;

    x_3 = x_2;
    a_1 = a;
    d_1 = d;
    let _e42 = x_3;
    let _e43 = a_1;
    let _e46 = d_1;
    let _e53 = x_3;
    let _e54 = a_1;
    let _e57 = d_1;
    let _e63 = a_1;
    if (_e63.w > 0f) {
        let _e69 = x_3;
        let _e70 = a_1;
        let _e73 = d_1;
        let _e80 = x_3;
        let _e81 = a_1;
        let _e84 = d_1;
        local_1 = (smoothstep(0f, 1f, (((_e69 - _e70.z) - _e73) / 0.07f)) - smoothstep(0f, 1f, (((_e80 - _e81.w) - _e84) / 0.07f)));
    } else {
        local_1 = 0f;
    }
    let _e92 = local_1;
    return max((smoothstep(0f, 1f, (((_e42 - _e43.x) - _e46) / 0.07f)) - smoothstep(0f, 1f, (((_e53 - _e54.y) - _e57) / 0.07f))), _e92);
}

fn abierto(g: i32, s: f32) -> f32 {
    var g_1: i32;
    var s_1: f32;
    var local_2: array<vec4<f32>, 28> = ABRE;
    var a_2: vec4<f32>;
    var d_2: f32;
    var local_3: f32;

    g_1 = g;
    s_1 = s;
    let _e38 = g_1;
    let _e45 = local_2[clamp(_e38, 0i, 27i)];
    a_2 = _e45;
    let _e47 = s_1;
    d_2 = ((_e47 - 0.5f) * 0.5f);
    let _e56 = global.U_DE[7];
    let _e58 = a_2;
    let _e59 = d_2;
    let _e60 = turno(_e56.x, _e58, _e59);
    let _e63 = global.U_DE[7];
    let _e67 = a_2;
    let _e68 = d_2;
    let _e69 = turno((_e63.x + 24f), _e67, _e68);
    let _e71 = a_2;
    let _e73 = a_2;
    let _e78 = global.U_DE[7];
    let _e80 = a_2;
    if ((_e71.y == _e73.z) && (abs((_e78.x - _e80.y)) < 0.5f)) {
        local_3 = 1f;
    } else {
        local_3 = 0f;
    }
    let _e90 = local_3;
    return min(1f, (max(_e60, _e69) + _e90));
}

fn reja(m_2: vec2<f32>, px: f32) -> f32 {
    var m_3: vec2<f32>;
    var px_1: f32;
    var b: f32;
    var w: f32;
    var on: bool;
    var local_4: f32;

    m_3 = m_2;
    px_1 = px;
    let _e44 = m_3;
    b = (abs((fract((_e44.x / 0.115f)) - 0.5f)) * 0.115f);
    let _e56 = px_1;
    w = max(0.0075f, (_e56 * 0.3f));
    let _e61 = b;
    let _e62 = w;
    let _e64 = m_3;
    let _e69 = m_3;
    let _e74 = m_3;
    on = ((((_e61 < _e62) || (_e64.y > 0.97f)) || (_e69.y < 0.05f)) || (abs((_e74.y - 0.88f)) < 0.01f));
    let _e83 = px_1;
    if (_e83 > 0.045f) {
        let _e86 = m_3;
        let _e89 = px_1;
        let _e94 = FragCoP;
        let _e98 = FragCoP;
        let _e102 = (floor(_e94.x) + (2f * floor(_e98.y)));
        on = ((_e86.y > (1f - (_e89 * 1.2f))) || ((_e102 - (floor((_e102 / 4f)) * 4f)) < 1f));
    }
    let _e111 = on;
    if _e111 {
        local_4 = 1f;
    } else {
        local_4 = 0f;
    }
    let _e115 = local_4;
    return _e115;
}

fn h11_(n: f32) -> f32 {
    var n_1: f32;

    n_1 = n;
    let _e42 = n_1;
    return fract((sin(((_e42 * 12.9898f) + 4.1f)) * 43758.547f));
}

fn capa(c: vec3<f32>, l_4: i32, p_4: vec2<f32>, k: f32, nk: f32) -> vec3<f32> {
    var c_1: vec3<f32>;
    var l_5: i32;
    var p_5: vec2<f32>;
    var k_1: f32;
    var nk_1: f32;
    var q: vec3<f32>;

    c_1 = c;
    l_5 = l_4;
    p_5 = p_4;
    k_1 = k;
    nk_1 = nk;
    let _e51 = p_5;
    p_5.y = -(_e51.y);
    let _e54 = l_5;
    let _e55 = p_5;
    let _e56 = nrm(_e54, _e55);
    q = _e56;
    let _e58 = q;
    let _e60 = nk_1;
    oN = (_e58.xy * _e60);
    let _e62 = q;
    oR = clamp(_e62.z, 0.3f, 1f);
    let _e67 = c_1;
    let _e70 = l_5;
    let _e71 = p_5;
    let _e72 = rel(_e70, _e71);
    let _e73 = k_1;
    return (_e67 * mix(vec3(1f), _e72, vec3(_e73)));
}

fn bulto() -> vec3<f32> {
    var k_2: i32;
    var c_2: vec3<f32>;
    var m_4: vec2<f32>;
    var px_2: f32;
    var ho: bool;
    var local_5: vec3<f32>;
    var local_6: vec3<f32>;
    var local_7: vec2<f32>;
    var wp: vec2<f32>;
    var n1_: vec4<f32>;
    var n2_: vec4<f32>;
    var mu: f32;
    var t: vec2<f32>;
    var n_2: vec2<f32>;
    var u: vec2<f32>;
    var a_3: f32;
    var b_1: f32;
    var nl: f32;
    var ca: f32;
    var local_8: vec3<f32>;
    var local_9: vec3<f32>;
    var local_10: vec3<f32>;
    var local_11: vec3<f32>;
    var q_1: vec3<f32>;
    var li: f32;
    var s_2: vec2<f32>;
    var q_2: vec3<f32>;
    var viejo: f32;
    var man: f32;
    var li_1: f32;
    var r: f32;
    var q_3: vec2<f32>;
    var f: vec2<f32>;
    var nl_1: f32;
    var j: f32;
    var r_1: vec3<f32>;
    var local_12: f32;
    var r_2: vec4<f32>;
    var t_1: vec2<f32>;
    var f_1: vec2<f32>;
    var j_1: f32;
    var j_2: f32;
    var fo: f32;
    var f_2: vec2<f32>;
    var j_3: f32;
    var ox: f32;
    var q_4: vec2<f32>;
    var r_3: f32;
    var a_4: f32;
    var d_3: f32;
    var re: f32;
    var v_7: vec3<f32>;

    let _e40 = vK;
    k_2 = i32((_e40.w + 0.5f));
    let _e46 = vK;
    c_2 = pow((_e46.xyz / vec3(255f)), vec3(2.2f));
    let _e55 = vM;
    m_4 = _e55;
    let _e57 = m_4;
    let _e59 = fwidth(_e57.x);
    let _e60 = m_4;
    let _e62 = fwidth(_e60.y);
    px_2 = max(_e59, _e62);
    let _e65 = vNw;
    ho = (abs(_e65.y) > 0.7f);
    let _e71 = ho;
    if _e71 {
        local_5 = vec3<f32>(1f, 0f, 0f);
    } else {
        let _e76 = vNw;
        let _e80 = vNw;
        local_5 = normalize(vec3<f32>(-(_e76.z), 0f, _e80.x));
    }
    let _e85 = local_5;
    oT = _e85;
    let _e86 = ho;
    if _e86 {
        local_6 = vec3<f32>(0f, 0f, 1f);
    } else {
        local_6 = vec3<f32>(0f, 1f, 0f);
    }
    let _e96 = local_6;
    oB = _e96;
    let _e97 = ho;
    if _e97 {
        let _e98 = vW;
        local_7 = _e98.xz;
    } else {
        let _e100 = vW;
        let _e102 = oT;
        let _e105 = vW;
        local_7 = vec2<f32>(dot(_e100.xz, _e102.xz), _e105.y);
    }
    let _e109 = local_7;
    wp = _e109;
    let _e111 = vW;
    let _e115 = vW;
    let _e121 = textureSample(tx_tNoise, SR, ((_e111.xz * 0.021f) + vec2((_e115.y * 0.013f))));
    n1_ = _e121;
    let _e123 = wp;
    let _e128 = textureSample(tx_tNoise, SR, (_e123 * vec2<f32>(0.31f, 0.11f)));
    n2_ = _e128;
    let _e132 = n1_;
    let _e137 = n2_;
    mu = ((0.8f + (0.28f * _e132.x)) + (0.14f * _e137.y));
    let _e142 = k_2;
    if (_e142 == 5i) {
        {
            let _e145 = m_4;
            let _e146 = px_2;
            let _e147 = reja(_e145, _e146);
            if (_e147 < 0.5f) {
                discard;
            }
            oR = 0.5f;
            oM = 0.25f;
            let _e152 = c_2;
            return _e152;
        }
    }
    let _e153 = k_2;
    if (_e153 == 21i) {
        {
            let _e156 = vM;
            let _e160 = vM;
            t = vec2<f32>((_e156.x / 0.21f), (_e160.y / 0.34f));
            let _e167 = t;
            let _e170 = t;
            let _e173 = h11_(floor(_e170.x));
            t.y = (_e167.y + (0.35f * _e173));
            let _e176 = t;
            n_2 = floor(_e176);
            let _e179 = t;
            u = fract(_e179);
            let _e182 = n_2;
            let _e186 = n_2;
            let _e191 = h11_(((_e182.x * 3.1f) + (_e186.y * 17.7f)));
            a_3 = _e191;
            let _e193 = n_2;
            let _e197 = n_2;
            let _e204 = h11_((((_e193.x * 7.7f) + (_e197.y * 5.3f)) + 2f));
            b_1 = _e204;
            let _e209 = px_2;
            nl = (1f - smoothstep(0.07f, 0.26f, _e209));
            let _e213 = u;
            ca = sin((_e213.x * 3.14159f));
            let _e219 = c_2;
            let _e222 = a_3;
            if (_e222 < 0.22f) {
                local_11 = vec3<f32>(1.32f, 1.24f, 1.02f);
            } else {
                let _e229 = a_3;
                if (_e229 < 0.42f) {
                    local_10 = vec3<f32>(0.72f, 0.7f, 0.68f);
                } else {
                    let _e236 = a_3;
                    if (_e236 < 0.56f) {
                        local_9 = vec3<f32>(1.22f, 0.86f, 0.7f);
                    } else {
                        let _e243 = a_3;
                        if (_e243 < 0.62f) {
                            local_8 = vec3<f32>(0.42f, 0.42f, 0.4f);
                        } else {
                            local_8 = vec3(1f);
                        }
                        let _e253 = local_8;
                        local_9 = _e253;
                    }
                    let _e255 = local_9;
                    local_10 = _e255;
                }
                let _e257 = local_10;
                local_11 = _e257;
            }
            let _e259 = local_11;
            let _e260 = nl;
            let _e266 = b_1;
            let _e270 = nl;
            q_1 = ((_e219 * mix(vec3(1f), _e259, vec3(_e260))) * (1f + (((0.36f * _e266) - 0.18f) * _e270)));
            let _e275 = q_1;
            let _e279 = ca;
            let _e287 = u;
            let _e294 = nl;
            q_1 = (_e275 * mix(0.8f, ((0.34f + (0.78f * _e279)) * (1f - (0.45f * (1f - smoothstep(0f, 0.16f, _e287.y))))), _e294));
            let _e299 = n2_;
            let _e303 = vW;
            let _e307 = textureSample(tx_tNoise, SR, (_e303.xz * 0.31f));
            li = smoothstep(0.5f, 0.7f, ((_e299.z * 0.6f) + (_e307.x * 0.4f)));
            let _e314 = q_1;
            let _e321 = n2_;
            let _e326 = li;
            q_1 = mix(_e314, (vec3<f32>(0.33f, 0.31f, 0.19f) * (0.6f + (0.8f * _e321.w))), vec3((_e326 * 0.45f)));
            let _e332 = oN;
            let _e335 = u;
            let _e340 = nl;
            oN.x = (_e332.x + (((0.5f - _e335.x) * 1.5f) * _e340));
            let _e344 = oN;
            let _e346 = u;
            let _e352 = nl;
            oN.y = (_e344.y + (((_e346.y - 0.5f) * 0.4f) * _e352));
            oR = 0.9f;
            let _e356 = q_1;
            let _e359 = n1_;
            return (_e356 * (0.8f + (0.36f * _e359.z)));
        }
    }
    let _e364 = k_2;
    if (_e364 == 4i) {
        {
            let _e367 = vM;
            s_2 = _e367;
            let _e369 = c_2;
            let _e371 = s_2;
            let _e375 = vW;
            let _e384 = capa(_e369, 13i, ((_e371 / vec2(3.4f)) + vec2(floor((_e375.x * 0f)))), 0.62f, 1.5f);
            q_2 = _e384;
            let _e388 = vW;
            let _e392 = textureSample(tx_tNoise, SR, (_e388.xz * 0.045f));
            viejo = smoothstep(0.38f, 0.66f, _e392.y);
            let _e398 = s_2;
            let _e402 = s_2;
            let _e407 = textureSample(tx_tNoise, SR, vec2<f32>((_e398.x * 0.35f), (_e402.y * 0.05f)));
            man = smoothstep(0.5f, 0.72f, _e407.z);
            let _e413 = vW;
            let _e417 = textureSample(tx_tNoise, SR, (_e413.xz * 0.31f));
            li_1 = smoothstep(0.55f, 0.72f, _e417.x);
            let _e421 = q_2;
            let _e422 = q_2;
            let _e428 = viejo;
            q_2 = mix(_e421, (_e422 * vec3<f32>(0.62f, 0.66f, 0.68f)), vec3((_e428 * 0.75f)));
            let _e433 = q_2;
            let _e436 = man;
            q_2 = (_e433 * (1f - (0.34f * _e436)));
            let _e440 = q_2;
            let _e447 = n2_;
            let _e452 = li_1;
            let _e455 = viejo;
            q_2 = mix(_e440, (vec3<f32>(0.3f, 0.28f, 0.17f) * (0.6f + (0.8f * _e447.w))), vec3(((_e452 * 0.34f) * _e455)));
            let _e459 = oR;
            oR = max(_e459, 0.82f);
            let _e462 = q_2;
            let _e465 = n1_;
            return (_e462 * (0.74f + (0.44f * _e465.z)));
        }
    }
    let _e470 = k_2;
    let _e473 = k_2;
    let _e477 = FrontFaP;
    if (((_e470 == 6i) || (_e473 == 11i)) && !(_e477)) {
        {
            let _e480 = k_2;
            if (_e480 == 11i) {
                discard;
            }
            oR = 0.6f;
            let _e488 = mu;
            return (vec3<f32>(0.09f, 0.09f, 0.095f) * _e488);
        }
    }
    let _e490 = k_2;
    if (_e490 == 20i) {
        {
            let _e493 = vM;
            r = floor((_e493.y / 0.2f));
            let _e499 = vM;
            let _e504 = r;
            let _e512 = vM;
            q_3 = vec2<f32>(((_e499.x / 0.3f) + (0.5f * (_e504 - (floor((_e504 / 2f)) * 2f)))), (_e512.y / 0.2f));
            let _e518 = q_3;
            f = fract(_e518);
            let _e524 = px_2;
            nl_1 = (1f - smoothstep(0.05f, 0.2f, _e524));
            let _e528 = f;
            let _e531 = f;
            let _e537 = f;
            j = min((min(_e528.x, (1f - _e531.x)) * 0.3f), (_e537.y * 0.2f));
            let _e543 = c_2;
            let _e547 = q_3;
            let _e550 = r;
            let _e554 = h11_((floor(_e547.x) + (_e550 * 31f)));
            let _e562 = px_2;
            let _e564 = j;
            let _e570 = nl_1;
            c_2 = (_e543 * mix(1f, ((0.8f + (0.4f * _e554)) * (1f - (0.5f * (1f - smoothstep(0.003f, (0.012f + _e562), _e564))))), _e570));
            let _e574 = f;
            let _e580 = nl_1;
            oN.y = (((_e574.y - 0.5f) * 0.25f) * _e580);
            oR = 0.5f;
            let _e583 = c_2;
            let _e584 = mu;
            let _e588 = n1_;
            return ((_e583 * _e584) * mix(0.8f, 1.05f, _e588.y));
        }
    }
    let _e592 = k_2;
    if (_e592 == 6i) {
        {
            oR = 0.42f;
            let _e596 = vM;
            let _e597 = textureSample(tx_tRot, SC, _e596);
            r_1 = _e597.xyz;
            let _e600 = r_1;
            let _e603 = global.U_DE[4];
            let _e606 = vK;
            if (_e606.x > 0.5f) {
                let _e612 = vK;
                let _e620 = abierto((i32((_e612.x + 0.5f)) - 1i), 0.5f);
                local_12 = (0.05f + (1.1f * _e620));
            } else {
                local_12 = 0.04f;
            }
            let _e625 = local_12;
            oG = ((_e600 * _e603.x) * _e625);
            let _e627 = r_1;
            return _e627;
        }
    }
    let _e628 = k_2;
    if (_e628 == 11i) {
        {
            let _e631 = vM;
            let _e632 = textureSample(tx_tVid, SC, _e631);
            r_2 = _e632;
            let _e634 = r_2;
            if (_e634.w < 0.5f) {
                discard;
            }
            oR = 0.45f;
            let _e639 = r_2;
            return _e639.xyz;
        }
    }
    let _e641 = k_2;
    if (_e641 == 7i) {
        {
            let _e644 = c_2;
            let _e646 = vW;
            let _e653 = capa(_e644, 4i, (_e646.xz / vec2(1.6f)), 1f, 0.7f);
            c_2 = _e653;
            let _e654 = c_2;
            let _e655 = mu;
            let _e659 = n1_;
            return ((_e654 * _e655) * mix(0.7f, 1f, _e659.y));
        }
    }
    let _e663 = k_2;
    if (_e663 == 8i) {
        {
            let _e666 = vW;
            t_1 = (_e666.xz / vec2<f32>(0.28f, 0.14f));
            let _e673 = t_1;
            f_1 = fract(_e673);
            let _e676 = f_1;
            let _e679 = f_1;
            let _e685 = f_1;
            let _e688 = f_1;
            j_1 = min((min(_e676.x, (1f - _e679.x)) * 0.28f), (min(_e685.y, (1f - _e688.y)) * 0.14f));
            let _e696 = c_2;
            let _e702 = px_2;
            let _e704 = j_1;
            let _e711 = px_2;
            c_2 = (_e696 * (1f - ((0.35f * (1f - smoothstep(0f, (0.006f + _e702), _e704))) * (1f - smoothstep(0.04f, 0.15f, _e711)))));
            let _e717 = c_2;
            let _e720 = t_1;
            let _e723 = t_1;
            let _e729 = h11_((floor(_e720.x) + (floor(_e723.y) * 57f)));
            let _e734 = px_2;
            c_2 = (_e717 * (0.82f + ((0.3f * _e729) * (1f - smoothstep(0.05f, 0.2f, _e734)))));
            oR = 0.85f;
            let _e741 = c_2;
            let _e742 = mu;
            let _e748 = n1_;
            return ((_e741 * _e742) * mix(0.62f, 1.05f, smoothstep(0.3f, 0.7f, _e748.y)));
        }
    }
    let _e753 = k_2;
    if (_e753 == 9i) {
        {
            let _e756 = vW;
            j_2 = abs((fract((_e756.x / 1f)) - 0.5f));
            let _e765 = c_2;
            let _e771 = px_2;
            let _e774 = j_2;
            c_2 = (_e765 * (1f - (0.25f * (1f - smoothstep(0f, (0.02f + _e771), (0.5f - _e774))))));
            oR = 0.6f;
            let _e782 = c_2;
            let _e785 = n1_;
            let _e789 = mu;
            return ((_e782 * mix(0.6f, 1.05f, _e785.y)) * _e789);
        }
    }
    let _e791 = k_2;
    if (_e791 == 1i) {
        {
            oR = 0.42f;
            oM = 0.35f;
            let _e796 = c_2;
            let _e799 = n2_;
            return (_e796 * (0.85f + (0.2f * _e799.x)));
        }
    }
    let _e804 = k_2;
    if (_e804 == 2i) {
        {
            let _e807 = c_2;
            let _e809 = wp;
            let _e816 = capa(_e807, 18i, (_e809.yx / vec2(1.1f)), 0.8f, 0.4f);
            c_2 = _e816;
            let _e817 = c_2;
            let _e818 = mu;
            return (_e817 * _e818);
        }
    }
    let _e820 = k_2;
    let _e823 = k_2;
    if ((_e820 == 3i) || (_e823 == 16i)) {
        {
            let _e827 = vM;
            let _e831 = n2_;
            fo = ((sin(((_e827.x * 9f) + (_e831.x * 5f))) * 0.5f) + 0.5f);
            let _e842 = k_2;
            let _e845 = vM;
            if ((_e842 == 16i) && (fract((_e845.x / 0.24f)) < 0.5f)) {
                let _e853 = c_2;
                c_2 = mix(_e853, vec3<f32>(0.72f, 0.69f, 0.6f), vec3(0.9f));
            }
            oR = 0.95f;
            let _e862 = c_2;
            let _e865 = fo;
            let _e873 = vM;
            let _e880 = n1_;
            return (((_e862 * (0.8f + (0.2f * _e865))) * mix(0.75f, 1f, smoothstep(0f, 0.6f, _e873.y))) * (0.86f + (0.2f * _e880.y)));
        }
    }
    let _e885 = k_2;
    if (_e885 == 10i) {
        {
            let _e888 = c_2;
            let _e890 = wp;
            let _e896 = capa(_e888, 14i, (_e890 / vec2(2.4f)), 0.35f, 0.4f);
            c_2 = _e896;
            oR = 0.88f;
            let _e898 = c_2;
            let _e899 = mu;
            let _e905 = n2_;
            return ((_e898 * _e899) * mix(1f, 0.74f, smoothstep(0.45f, 0.7f, _e905.y)));
        }
    }
    let _e910 = k_2;
    if (_e910 == 12i) {
        {
            oR = 0.06f;
            let _e914 = vM;
            f_2 = fract((_e914 / vec2<f32>(0.33f, 0.24f)));
            let _e921 = f_2;
            let _e924 = f_2;
            let _e928 = f_2;
            let _e931 = f_2;
            j_3 = min(min(_e921.x, (1f - _e924.x)), min(_e928.y, (1f - _e931.y)));
            let _e937 = c_2;
            let _e942 = j_3;
            return (_e937 + vec3((0.05f * (1f - smoothstep(0.02f, 0.05f, _e942)))));
        }
    }
    let _e948 = k_2;
    if (_e948 == 13i) {
        {
            let _e951 = c_2;
            let _e956 = global.U_DE[4];
            oG = (_e951 * (0.55f + (2.6f * _e956.x)));
            let _e961 = c_2;
            return (_e961 * 0.4f);
        }
    }
    let _e964 = k_2;
    if (_e964 == 14i) {
        {
            let _e967 = c_2;
            let _e969 = wp;
            let _e971 = wp;
            let _e979 = capa(_e967, 16i, (vec2<f32>(_e969.x, _e971.y) / vec2(2f)), 1f, 0.8f);
            c_2 = _e979;
            let _e980 = c_2;
            let _e981 = mu;
            return (_e980 * _e981);
        }
    }
    let _e983 = k_2;
    if (_e983 == 15i) {
        {
            let _e986 = c_2;
            let _e988 = vM;
            let _e994 = capa(_e986, 19i, (_e988 / vec2(2.7f)), 0.6f, 1f);
            c_2 = _e994;
            oR = 0.5f;
            let _e998 = n2_;
            ox = smoothstep(0.58f, 0.75f, _e998.z);
            let _e1002 = c_2;
            let _e1007 = ox;
            c_2 = mix(_e1002, vec3<f32>(0.2f, 0.1f, 0.05f), vec3((_e1007 * 0.35f)));
            let _e1012 = c_2;
            let _e1013 = mu;
            return (_e1012 * _e1013);
        }
    }
    let _e1015 = k_2;
    if (_e1015 == 17i) {
        {
            let _e1018 = c_2;
            let _e1021 = global.U_DE[4];
            oG = ((_e1018 * _e1021.x) * 3.2f);
            let _e1026 = c_2;
            return (_e1026 * 0.8f);
        }
    }
    let _e1029 = k_2;
    if (_e1029 == 18i) {
        {
            let _e1032 = vM;
            let _e1038 = vM;
            q_4 = vec2<f32>(((_e1032.x / 0.4f) - 0.86f), ((_e1038.y / 0.28f) - 1f));
            let _e1046 = q_4;
            r_3 = length(_e1046);
            let _e1049 = q_4;
            let _e1051 = q_4;
            a_4 = atan2(_e1049.y, _e1051.x);
            let _e1057 = r_3;
            d_3 = smoothstep(0.92f, 0.86f, _e1057);
            let _e1061 = r_3;
            re = ((step(0.5f, fract((_e1061 * 9f))) * 0.5f) + 0.5f);
            let _e1073 = c_2;
            let _e1078 = r_3;
            v_7 = mix(vec3(0.05f), (_e1073 * 0.55f), vec3(((1f - step(0.25f, fract((_e1078 * 8f)))) * 0.8f)));
            let _e1089 = v_7;
            let _e1090 = c_2;
            let _e1095 = a_4;
            let _e1102 = r_3;
            v_7 = mix(_e1089, (_e1090 * 0.5f), vec3(smoothstep(0.03f, 0.01f, ((abs((fract((_e1095 / 1.5708f)) - 0.5f)) * _e1102) * 1.5f))));
            let _e1109 = v_7;
            let _e1110 = c_2;
            let _e1113 = r_3;
            v_7 = mix(_e1109, (_e1110 * 0.6f), vec3(step(_e1113, 0.16f)));
            let _e1118 = c_2;
            let _e1119 = v_7;
            let _e1120 = c_2;
            let _e1125 = px_2;
            let _e1129 = d_3;
            c_2 = mix(_e1118, mix(_e1119, (_e1120 * 0.25f), vec3(smoothstep(0.03f, 0.1f, _e1125))), vec3(_e1129));
            oR = 0.5f;
            let _e1133 = c_2;
            let _e1136 = n2_;
            return (_e1133 * (0.82f + (0.2f * _e1136.y)));
        }
    }
    let _e1141 = k_2;
    if (_e1141 == 19i) {
        {
            oR = 0.95f;
            let _e1145 = c_2;
            let _e1148 = vM;
            let _e1152 = n2_;
            c_2 = (_e1145 * (0.72f + (0.35f * ((sin(((_e1148.x * 17f) + (_e1152.x * 9f))) * 0.5f) + 0.5f))));
            let _e1165 = c_2;
            return _e1165;
        }
    }
    let _e1166 = c_2;
    let _e1168 = wp;
    let _e1174 = capa(_e1166, 11i, (_e1168 / vec2(3.2f)), 0.6f, 0.35f);
    c_2 = _e1174;
    oR = 0.85f;
    let _e1176 = c_2;
    let _e1177 = mu;
    let _e1183 = n2_;
    return ((_e1176 * _e1177) * mix(1f, 0.82f, smoothstep(0.5f, 0.75f, _e1183.y)));
}

fn frag_main() {
    var diffuseColor: vec4<f32>;
    var totalEmissiveRadiance: vec3<f32>;
    var dz: f32;
    var roughnessFactor: f32;
    var metalnessFactor: f32;
    var local_13: f32;
    var faceDirection: f32;
    var normal: vec3<f32>;
    var nonPerturbedNormal: vec3<f32>;
    var nf: f32;
    var local_14: f32;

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
    {
        let _e94 = vW;
        let _e96 = cameraPosition;
        dz = length((_e94.xz - _e96.xz));
        let _e101 = dz;
        let _e103 = FragCoP;
        let _e117 = global.U_DE[6];
        if ((_e101 + (fract((52.982918f * fract(dot(_e103.xy, vec2<f32>(0.06711056f, 0.00583715f))))) * 24f)) > _e117.x) {
            discard;
        }
    }
    let _e120 = diffuseColor;
    let _e122 = bulto();
    diffuseColor.x = _e122.x;
    diffuseColor.y = _e122.y;
    diffuseColor.z = _e122.z;
    let _e129 = oG;
    let _e130 = diffuseColor;
    let _e139 = global.U_DE[4];
    let _e144 = vW;
    oG = (_e129 + ((((_e130.xyz * vec3<f32>(1f, 0.82f, 0.62f)) * _e139.x) * 0.085f) * exp((-(max((_e144.y - 28f), 0f)) * 0.02f))));
    let _e156 = diffuseColor;
    let _e158 = diffuseColor;
    let _e164 = global.U_DE[5];
    let _e168 = (_e158.xyz * (1f - (0.26f * _e164.x)));
    diffuseColor.x = _e168.x;
    diffuseColor.y = _e168.y;
    diffuseColor.z = _e168.z;
    let _e175 = oR;
    let _e180 = global.U_DE[5];
    oR = (_e175 * (1f - (0.38f * _e180.x)));
    let _e185 = oR;
    roughnessFactor = _e185;
    let _e187 = oM;
    metalnessFactor = _e187;
    let _e189 = FrontFaP;
    if _e189 {
        local_13 = 1f;
    } else {
        local_13 = -1f;
    }
    let _e194 = local_13;
    faceDirection = _e194;
    let _e196 = vNormal;
    let _e198 = faceDirection;
    normal = (normalize(_e196) * _e198);
    let _e201 = normal;
    nonPerturbedNormal = _e201;
    {
        let _e205 = vViewPosition;
        nf = (1f / (1f + (length(_e205) * 0.02f)));
        let _e212 = viewMatrix;
        let _e213 = vNw;
        let _e214 = oT;
        let _e215 = oN;
        let _e218 = oB;
        let _e219 = oN;
        let _e223 = nf;
        let _e227 = FrontFaP;
        let _e228 = vK;
        if (_e227 || (abs((_e228.w - 19f)) < 0.5f)) {
            local_14 = 1f;
        } else {
            local_14 = -1f;
        }
        let _e240 = local_14;
        let _e241 = (normalize((_e213 + (((_e214 * _e215.x) + (_e218 * _e219.y)) * _e223))) * _e240);
        normal = normalize((_e212 * vec4<f32>(_e241.x, _e241.y, _e241.z, 0f)).xyz);
    }
    let _e250 = totalEmissiveRadiance;
    let _e251 = oG;
    totalEmissiveRadiance = (_e250 + _e251);
    material.specularColor = vec3(0.04f);
    let _e259 = diffuseColor;
    let _e261 = metalnessFactor;
    material.specularColorBlended = mix(vec3(0.04f), _e259.xyz, vec3(_e261));
    let _e265 = diffuseColor;
    material.diffuseColor = _e265.xyz;
    let _e268 = roughnessFactor;
    material.roughness = _e268;
    directLight.color = vec3(1f);
    let _e272 = diffuseColor;
    oBase = _e272;
    let _e273 = totalEmissiveRadiance;
    oEmi = _e273;
    let _e274 = roughnessFactor;
    let _e275 = metalnessFactor;
    let _e276 = material;
    oRM = vec4<f32>(_e274, _e275, _e276.specularColor.x, 1f);
    let _e281 = normal;
    let _e287 = viewMatrix;
    oNor = normalize((vec4<f32>(_e281.x, _e281.y, _e281.z, 0f) * _e287).xyz);
    let _e291 = directLight;
    oSun = _e291.color;
    let _e293 = reflectedLight;
    oDif = _e293.indirectDiffuse;
    let _e295 = reflectedLight;
    oSpe = _e295.indirectSpecular;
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
  @location(2) vM: vec2<f32>,
  @location(3) vW: vec3<f32>,
  @location(4) @interpolate(flat) vNw: vec3<f32>,
  @location(5) @interpolate(flat) vK: vec4<f32>,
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
  vM = i.vM;
  vW = i.vW;
  vNw = i.vNw;
  vK = i.vK;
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
