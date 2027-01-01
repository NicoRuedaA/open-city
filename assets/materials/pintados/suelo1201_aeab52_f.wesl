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
var tx_tTono: texture_2d<f32>;
@group(3) @binding(6) 
var tx_tNoise: texture_2d<f32>;
@group(3) @binding(7) 
var tx_tHave: texture_2d<f32>;
@group(3) @binding(8) 
var tx_tCaI: texture_2d<f32>;
@group(3) @binding(9) 
var tx_tCaS: texture_2d<f32>;
@group(3) @binding(10) 
var tx_tBal: texture_2d<f32>;
@group(3) @binding(11) 
var tx_tBaN: texture_2d<f32>;
@group(3) @binding(12) 
var tx_tCamC: texture_2d<f32>;
@group(3) @binding(13) 
var tx_tCamM: texture_2d<f32>;
@group(3) @binding(14) 
var tx_tRoca: texture_2d<f32>;
@group(3) @binding(15) 
var tx_tCanto: texture_2d<f32>;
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
var<private> vTo: f32;
var<private> vW: vec3<f32>;
var<private> vN: vec3<f32>;
var<private> vD: vec3<f32>;
var<private> vK: f32;
var<private> vR: vec2<f32>;
var<private> vMapUv: vec2<f32>;
var<private> oBase: vec4<f32>;
var<private> oEmi: vec3<f32>;
var<private> oNor: vec3<f32>;
var<private> oSun: vec3<f32>;
var<private> oDif: vec3<f32>;
var<private> oSpe: vec3<f32>;
var<private> oRM: vec4<f32>;
var<private> gRough: f32 = 0.95f;
var<private> gRef: f32 = 0f;
var<private> gN: vec2<f32> = vec2(0f);
var<private> cascoR: f32 = 0f;
var<private> s1_: f32;
var<private> o1_: f32;
var<private> w1_: f32;
var<private> s2_: f32;
var<private> o2_: f32;
var<private> w2_: f32;
var<private> gA: vec3<f32> = vec3(0f);
var<private> gB: vec3<f32> = vec3(0f);
var<private> salP: vec4<f32>;

fn pow2_(x: f32) -> f32 {
    var x_1: f32;

    x_1 = x;
    let _e21 = x_1;
    let _e22 = x_1;
    return (_e21 * _e22);
}

fn dYn(v: f32) -> f32 {
    var v_1: f32;

    v_1 = v;
    let _e21 = v_1;
    let _e22 = dpdy(_e21);
    return -(_e22);
}

fn dYn_1(v_2: vec2<f32>) -> vec2<f32> {
    var v_3: vec2<f32>;

    v_3 = v_2;
    let _e21 = v_3;
    let _e22 = dpdy(_e21);
    return -(_e22);
}

fn dYn_2(v_4: vec3<f32>) -> vec3<f32> {
    var v_5: vec3<f32>;

    v_5 = v_4;
    let _e21 = v_5;
    let _e22 = dpdy(_e21);
    return -(_e22);
}

fn inverseTransformDirection(dir: vec3<f32>, m: mat4x4<f32>) -> vec3<f32> {
    var dir_1: vec3<f32>;
    var m_1: mat4x4<f32>;

    dir_1 = dir;
    m_1 = m;
    let _e23 = dir_1;
    let _e29 = m_1;
    return normalize((vec4<f32>(_e23.x, _e23.y, _e23.z, 0f) * _e29).xyz);
}

fn rel(l: i32, p: vec2<f32>) -> vec3<f32> {
    var l_1: i32;
    var p_1: vec2<f32>;
    var local: array<vec3<f32>, 23> = MED;

    l_1 = l;
    p_1 = p;
    let _e52 = p_1;
    let _e53 = l_1;
    let _e57 = vec3<f32>(_e52.x, _e52.y, f32(_e53));
    let _e61 = textureSample(tx_tCol, SR, _e57.xy, i32(floor(_e57.z + 0.5)));
    let _e63 = l_1;
    let _e67 = local[_e63];
    return (_e61.xyz / _e67);
}

fn nrm(l_2: i32, p_2: vec2<f32>) -> vec3<f32> {
    var l_3: i32;
    var p_3: vec2<f32>;
    var v_6: vec3<f32>;

    l_3 = l_2;
    p_3 = p_2;
    let _e52 = p_3;
    let _e53 = l_3;
    let _e57 = vec3<f32>(_e52.x, _e52.y, f32(_e53));
    let _e61 = textureSample(tx_tNrm, SR, _e57.xy, i32(floor(_e57.z + 0.5)));
    v_6 = _e61.xyz;
    let _e64 = v_6;
    let _e70 = ((_e64.xy * 2f) - vec2(1f));
    let _e71 = v_6;
    return vec3<f32>(_e70.x, _e70.y, _e71.z);
}

fn caS_s1_(k: f32, p_4: vec2<f32>) -> vec4<f32> {
    var k_1: f32;
    var p_5: vec2<f32>;
    var i: i32;
    var A: vec4<f32>;
    var B: vec4<f32>;
    var d: vec2<f32>;
    var q: vec2<f32>;
    var l_4: f32;
    var t: f32;

    k_1 = k;
    p_5 = p_4;
    let _e59 = k_1;
    i = (i32((_e59 + 0.5f)) - 1i);
    w1_ = 9f;
    o1_ = 0f;
    s1_ = 0f;
    let _e68 = i;
    if (_e68 < 0i) {
        return vec4(0f);
    }
    let _e74 = i;
    let _e77 = textureLoad(tx_tCaS, vec2<i32>(0i, _e74), 0i);
    A = _e77;
    let _e80 = i;
    let _e83 = textureLoad(tx_tCaS, vec2<i32>(1i, _e80), 0i);
    B = _e83;
    let _e85 = A;
    let _e87 = A;
    d = (_e85.zw - _e87.xy);
    let _e91 = p_5;
    let _e92 = A;
    q = (_e91 - _e92.xy);
    let _e96 = d;
    l_4 = length(_e96);
    let _e99 = q;
    let _e100 = d;
    let _e102 = l_4;
    t = (dot(_e99, _e100) / _e102);
    let _e105 = d;
    let _e106 = l_4;
    d = (_e105 / vec2(_e106));
    let _e109 = B;
    let _e111 = t;
    s1_ = (_e109.z + _e111);
    let _e113 = q;
    let _e116 = d;
    let _e119 = q;
    let _e121 = d;
    o1_ = ((-(_e113.x) * _e116.y) + (_e119.y * _e121.x));
    let _e125 = q;
    let _e126 = d;
    let _e127 = t;
    let _e129 = l_4;
    let _e134 = B;
    w1_ = (length((_e125 - (_e126 * clamp(_e127, 0f, _e129)))) - _e134.x);
    let _e137 = d;
    let _e138 = B;
    let _e140 = B;
    return vec4<f32>(_e137.x, _e137.y, _e138.y, _e140.x);
}

fn caS_s2_(k_2: f32, p_6: vec2<f32>) -> vec4<f32> {
    var k_3: f32;
    var p_7: vec2<f32>;
    var i_1: i32;
    var A_1: vec4<f32>;
    var B_1: vec4<f32>;
    var d_1: vec2<f32>;
    var q_1: vec2<f32>;
    var l_5: f32;
    var t_1: f32;

    k_3 = k_2;
    p_7 = p_6;
    let _e59 = k_3;
    i_1 = (i32((_e59 + 0.5f)) - 1i);
    w2_ = 9f;
    o2_ = 0f;
    s2_ = 0f;
    let _e68 = i_1;
    if (_e68 < 0i) {
        return vec4(0f);
    }
    let _e74 = i_1;
    let _e77 = textureLoad(tx_tCaS, vec2<i32>(0i, _e74), 0i);
    A_1 = _e77;
    let _e80 = i_1;
    let _e83 = textureLoad(tx_tCaS, vec2<i32>(1i, _e80), 0i);
    B_1 = _e83;
    let _e85 = A_1;
    let _e87 = A_1;
    d_1 = (_e85.zw - _e87.xy);
    let _e91 = p_7;
    let _e92 = A_1;
    q_1 = (_e91 - _e92.xy);
    let _e96 = d_1;
    l_5 = length(_e96);
    let _e99 = q_1;
    let _e100 = d_1;
    let _e102 = l_5;
    t_1 = (dot(_e99, _e100) / _e102);
    let _e105 = d_1;
    let _e106 = l_5;
    d_1 = (_e105 / vec2(_e106));
    let _e109 = B_1;
    let _e111 = t_1;
    s2_ = (_e109.z + _e111);
    let _e113 = q_1;
    let _e116 = d_1;
    let _e119 = q_1;
    let _e121 = d_1;
    o2_ = ((-(_e113.x) * _e116.y) + (_e119.y * _e121.x));
    let _e125 = q_1;
    let _e126 = d_1;
    let _e127 = t_1;
    let _e129 = l_5;
    let _e134 = B_1;
    w2_ = (length((_e125 - (_e126 * clamp(_e127, 0f, _e129)))) - _e134.x);
    let _e137 = d_1;
    let _e138 = B_1;
    let _e140 = B_1;
    return vec4<f32>(_e137.x, _e137.y, _e138.y, _e140.x);
}

fn caH(v_7: vec2<f32>) -> f32 {
    var v_8: vec2<f32>;

    v_8 = v_7;
    let _e57 = v_8;
    return fract((sin(dot(_e57, vec2<f32>(41.3f, 17.9f))) * 9137.3f));
}

fn caL(u: f32, v_9: f32, a: f32, g: f32) -> vec2<f32> {
    var u_1: f32;
    var v_10: f32;
    var a_1: f32;
    var g_1: f32;
    var f: f32;
    var h: f32;
    var L: f32;
    var i_2: f32;
    var y: f32;

    u_1 = u;
    v_10 = v_9;
    a_1 = a;
    g_1 = g;
    let _e63 = v_10;
    let _e64 = a_1;
    f = floor((_e63 / _e64));
    let _e68 = f;
    let _e69 = g_1;
    let _e71 = caH(vec2<f32>(_e68, _e69));
    h = _e71;
    let _e75 = h;
    L = (0.55f + (0.4f * _e75));
    let _e79 = u_1;
    let _e80 = L;
    let _e82 = h;
    u_1 = ((_e79 / _e80) + (_e82 * 7f));
    let _e86 = u_1;
    i_2 = floor(_e86);
    let _e89 = v_10;
    let _e90 = f;
    let _e91 = a_1;
    y = (_e89 - (_e90 * _e91));
    let _e95 = u_1;
    let _e96 = i_2;
    let _e98 = i_2;
    let _e101 = u_1;
    let _e104 = L;
    let _e106 = y;
    let _e107 = a_1;
    let _e108 = y;
    let _e112 = i_2;
    let _e115 = f;
    let _e116 = g_1;
    let _e121 = caH(vec2<f32>((_e112 + 3f), (_e115 + (_e116 * 7f))));
    return vec2<f32>(min((min((_e95 - _e96), ((_e98 + 1f) - _e101)) * _e104), min(_e106, (_e107 - _e108))), _e121);
}

fn caJ(d_2: f32, j: f32, f_1: f32) -> f32 {
    var d_3: f32;
    var j_1: f32;
    var f_2: f32;

    d_3 = d_2;
    j_1 = j;
    f_2 = f_1;
    let _e62 = j_1;
    let _e64 = f_2;
    let _e69 = j_1;
    let _e71 = f_2;
    let _e76 = d_3;
    let _e81 = j_1;
    let _e83 = f_2;
    return ((1f - smoothstep(((_e62 - (0.5f * _e64)) - 0.001f), ((_e69 + (0.5f * _e71)) + 0.0015f), _e76)) * min(1f, ((2.2f * _e81) / _e83)));
}

fn caG(p_8: vec2<f32>) -> vec3<f32> {
    var p_9: vec2<f32>;
    var n: vec2<f32>;
    var f_3: vec2<f32>;
    var a_2: f32 = 9f;
    var b: f32 = 9f;
    var h_1: f32 = 0f;
    var r: vec2<f32> = vec2(0f);
    var j_2: i32 = -1i;
    var i_3: i32;
    var g_2: vec2<f32>;
    var c: vec2<f32>;
    var d_4: f32;

    p_9 = p_8;
    let _e57 = p_9;
    n = floor(_e57);
    let _e60 = p_9;
    let _e61 = n;
    f_3 = (_e60 - _e61);
    loop {
        let _e76 = j_2;
        if !((_e76 <= 1i)) {
            break;
        }
        i_3 = -1i;
        loop {
            let _e86 = i_3;
            if !((_e86 <= 1i)) {
                break;
            }
            {
                let _e93 = i_3;
                let _e95 = j_2;
                g_2 = vec2<f32>(f32(_e93), f32(_e95));
                let _e99 = g_2;
                let _e104 = n;
                let _e105 = g_2;
                let _e107 = caH((_e104 + _e105));
                let _e108 = n;
                let _e109 = g_2;
                let _e114 = caH(((_e108 + _e109) + vec2(37f)));
                let _e118 = f_3;
                c = (((_e99 + vec2(0.15f)) + (0.7f * vec2<f32>(_e107, _e114))) - _e118);
                let _e121 = c;
                let _e122 = c;
                d_4 = dot(_e121, _e122);
                let _e125 = d_4;
                let _e126 = a_2;
                if (_e125 < _e126) {
                    {
                        let _e128 = a_2;
                        b = _e128;
                        let _e129 = d_4;
                        a_2 = _e129;
                        let _e130 = c;
                        r = _e130;
                        let _e131 = n;
                        let _e132 = g_2;
                        let _e137 = caH(((_e131 + _e132) + vec2(11f)));
                        h_1 = _e137;
                    }
                } else {
                    let _e138 = b;
                    let _e139 = d_4;
                    b = min(_e138, _e139);
                }
            }
            continuing {
                let _e90 = i_3;
                i_3 = (_e90 + 1i);
            }
        }
        continuing {
            let _e80 = j_2;
            j_2 = (_e80 + 1i);
        }
    }
    let _e141 = b;
    let _e143 = a_2;
    let _e146 = h_1;
    let _e147 = a_2;
    return vec3<f32>((sqrt(_e141) - sqrt(_e143)), _e146, sqrt(_e147));
}

fn az(v_11: vec2<f32>) -> f32 {
    var v_12: vec2<f32>;

    v_12 = v_11;
    let _e59 = v_12;
    return fract((sin(dot(_e59, vec2<f32>(41.3f, 17.9f))) * 9137.3f));
}

fn hiladas(q_2: vec2<f32>, g_3: f32) -> vec4<f32> {
    var q_3: vec2<f32>;
    var g_4: f32;
    var l_6: f32;
    var u_2: f32;
    var i_4: f32;
    var u_3: vec2<f32>;
    var i_5: vec2<f32>;
    var f_4: vec2<f32>;
    var n_1: f32;
    var y_1: f32;
    var local_1: vec3<f32>;
    var local_2: vec3<f32>;
    var local_3: vec3<f32>;
    var local_4: vec3<f32>;
    var r_1: vec3<f32>;
    var id: f32;
    var h_2: f32;
    var L_1: f32;
    var u_4: f32;
    var i_6: f32;
    var j_3: f32;
    var j2_: f32;

    q_3 = q_2;
    g_4 = g_3;
    let _e61 = g_4;
    let _e64 = g_4;
    if ((_e61 > 1.5f) && (_e64 < 2.5f)) {
        {
            let _e68 = q_3;
            l_6 = length(_e68);
            let _e71 = q_3;
            let _e73 = q_3;
            u_2 = (atan2(_e71.y, _e73.x) * 15.756f);
            let _e79 = u_2;
            i_4 = floor(_e79);
            let _e82 = u_2;
            let _e83 = i_4;
            let _e85 = i_4;
            let _e88 = u_2;
            let _e94 = l_6;
            let _e100 = i_4;
            let _e103 = az(vec2<f32>(_e100, 5f));
            let _e104 = i_4;
            return vec4<f32>(min((min((_e82 - _e83), ((_e85 + 1f) - _e88)) * 0.62f), (0.25f - abs((_e94 - 9.77f)))), _e103, _e104, 0f);
        }
    }
    let _e107 = g_4;
    let _e110 = g_4;
    if ((_e107 > 2.5f) && (_e110 < 3.5f)) {
        {
            let _e114 = q_3;
            u_3 = (_e114 / vec2(0.1f));
            let _e119 = u_3;
            i_5 = floor(_e119);
            let _e122 = u_3;
            let _e123 = i_5;
            let _e125 = i_5;
            let _e129 = u_3;
            f_4 = (min((_e122 - _e123), ((_e125 + vec2(1f)) - _e129)) * 0.1f);
            let _e135 = f_4;
            let _e137 = f_4;
            let _e140 = i_5;
            let _e141 = az(_e140);
            let _e142 = i_5;
            return vec4<f32>(min(_e135.x, _e137.y), _e141, _e142.x, _e142.y);
        }
    }
    let _e146 = q_3;
    n_1 = floor((_e146.y / 1.5f));
    let _e152 = q_3;
    let _e154 = n_1;
    y_1 = (_e152.y - (_e154 * 1.5f));
    let _e159 = y_1;
    if (_e159 < 0.3f) {
        local_4 = vec3<f32>(0f, 0f, 0.3f);
    } else {
        let _e166 = y_1;
        if (_e166 < 0.5f) {
            local_3 = vec3<f32>(1f, 0.3f, 0.5f);
        } else {
            let _e173 = y_1;
            if (_e173 < 0.9f) {
                local_2 = vec3<f32>(2f, 0.5f, 0.9f);
            } else {
                let _e180 = y_1;
                if (_e180 < 1.1f) {
                    local_1 = vec3<f32>(3f, 0.9f, 1.1f);
                } else {
                    local_1 = vec3<f32>(4f, 1.1f, 1.5f);
                }
                let _e192 = local_1;
                local_2 = _e192;
            }
            let _e194 = local_2;
            local_3 = _e194;
        }
        let _e196 = local_3;
        local_4 = _e196;
    }
    let _e198 = local_4;
    r_1 = _e198;
    let _e200 = n_1;
    let _e203 = r_1;
    id = ((_e200 * 5f) + _e203.x);
    let _e207 = id;
    let _e210 = az(vec2<f32>(_e207, 3f));
    h_2 = _e210;
    let _e214 = h_2;
    L_1 = (0.6f + (0.2f * _e214));
    let _e218 = q_3;
    let _e220 = L_1;
    let _e222 = h_2;
    u_4 = ((_e218.x / _e220) + (_e222 * 7f));
    let _e227 = u_4;
    i_6 = floor(_e227);
    let _e231 = i_6;
    let _e232 = id;
    let _e234 = az(vec2<f32>(_e231, _e232));
    j_3 = ((0.62f * (_e234 - 0.5f)) + 0.31f);
    let _e241 = u_4;
    let _e242 = i_6;
    let _e244 = j_3;
    if ((_e241 - _e242) < _e244) {
        {
            let _e246 = i_6;
            i_6 = (_e246 - 1f);
            let _e250 = i_6;
            let _e251 = id;
            let _e253 = az(vec2<f32>(_e250, _e251));
            j_3 = ((0.62f * (_e253 - 0.5f)) + 0.31f);
        }
    }
    let _e260 = i_6;
    let _e263 = id;
    let _e265 = az(vec2<f32>((_e260 + 1f), _e263));
    j2_ = ((0.62f * (_e265 - 0.5f)) + 0.31f);
    let _e272 = u_4;
    let _e273 = i_6;
    let _e275 = j_3;
    let _e277 = i_6;
    let _e280 = j2_;
    let _e282 = u_4;
    let _e285 = L_1;
    let _e287 = y_1;
    let _e288 = r_1;
    let _e291 = r_1;
    let _e293 = y_1;
    let _e297 = i_6;
    let _e300 = id;
    let _e302 = az(vec2<f32>((_e297 + 9f), _e300));
    let _e303 = i_6;
    let _e304 = id;
    return vec4<f32>(min((min(((_e272 - _e273) - _e275), (((_e277 + 1f) + _e280) - _e282)) * _e285), min((_e287 - _e288.y), (_e291.z - _e293))), _e302, _e303, _e304);
}

fn losas(q_4: vec2<f32>) -> vec4<f32> {
    var q_5: vec2<f32>;
    var n_2: f32;
    var y_2: f32;
    var local_5: vec3<f32>;
    var local_6: vec3<f32>;
    var local_7: vec3<f32>;
    var local_8: vec3<f32>;
    var r_2: vec3<f32>;
    var id_1: f32;
    var h_3: f32;
    var L_2: f32;
    var u_5: f32;
    var i_7: f32;
    var j_4: f32;
    var j2_1: f32;

    q_5 = q_4;
    let _e59 = q_5;
    n_2 = floor((_e59.y / 2.15f));
    let _e65 = q_5;
    let _e67 = n_2;
    y_2 = (_e65.y - (_e67 * 2.15f));
    let _e72 = y_2;
    if (_e72 < 0.35f) {
        local_8 = vec3<f32>(0f, 0f, 0.35f);
    } else {
        let _e79 = y_2;
        if (_e79 < 0.85f) {
            local_7 = vec3<f32>(1f, 0.35f, 0.85f);
        } else {
            let _e86 = y_2;
            if (_e86 < 1.25f) {
                local_6 = vec3<f32>(2f, 0.85f, 1.25f);
            } else {
                let _e93 = y_2;
                if (_e93 < 1.85f) {
                    local_5 = vec3<f32>(3f, 1.25f, 1.85f);
                } else {
                    local_5 = vec3<f32>(4f, 1.85f, 2.15f);
                }
                let _e105 = local_5;
                local_6 = _e105;
            }
            let _e107 = local_6;
            local_7 = _e107;
        }
        let _e109 = local_7;
        local_8 = _e109;
    }
    let _e111 = local_8;
    r_2 = _e111;
    let _e113 = n_2;
    let _e116 = r_2;
    id_1 = ((_e113 * 5f) + _e116.x);
    let _e120 = id_1;
    let _e123 = az(vec2<f32>(_e120, 3f));
    h_3 = _e123;
    let _e127 = h_3;
    L_2 = (0.52f + (0.44f * _e127));
    let _e131 = q_5;
    let _e133 = L_2;
    let _e135 = h_3;
    u_5 = ((_e131.x / _e133) + (_e135 * 7f));
    let _e140 = u_5;
    i_7 = floor(_e140);
    let _e144 = i_7;
    let _e145 = id_1;
    let _e147 = az(vec2<f32>(_e144, _e145));
    j_4 = ((0.34f * (_e147 - 0.5f)) + 0.2f);
    let _e154 = u_5;
    let _e155 = i_7;
    let _e157 = j_4;
    if ((_e154 - _e155) < _e157) {
        {
            let _e159 = i_7;
            i_7 = (_e159 - 1f);
            let _e163 = i_7;
            let _e164 = id_1;
            let _e166 = az(vec2<f32>(_e163, _e164));
            j_4 = ((0.34f * (_e166 - 0.5f)) + 0.2f);
        }
    }
    let _e173 = i_7;
    let _e176 = id_1;
    let _e178 = az(vec2<f32>((_e173 + 1f), _e176));
    j2_1 = ((0.34f * (_e178 - 0.5f)) + 0.2f);
    let _e185 = u_5;
    let _e186 = i_7;
    let _e188 = j_4;
    let _e190 = i_7;
    let _e193 = j2_1;
    let _e195 = u_5;
    let _e198 = L_2;
    let _e200 = y_2;
    let _e201 = r_2;
    let _e204 = r_2;
    let _e206 = y_2;
    let _e210 = i_7;
    let _e213 = id_1;
    let _e215 = az(vec2<f32>((_e210 + 9f), _e213));
    let _e216 = i_7;
    let _e217 = id_1;
    return vec4<f32>(min((min(((_e185 - _e186) - _e188), (((_e190 + 1f) + _e193) - _e195)) * _e198), min((_e200 - _e201.y), (_e204.z - _e206))), _e215, _e216, _e217);
}

fn lay(l_7: i32, w: f32, sc: f32, tint: vec3<f32>, amp: f32, mixer: f32) {
    var l_8: i32;
    var w_1: f32;
    var sc_1: f32;
    var tint_1: vec3<f32>;
    var amp_1: f32;
    var mixer_1: f32;
    var p_10: vec2<f32>;
    var c_1: vec3<f32>;
    var q_6: vec3<f32>;
    var p2_: vec2<f32>;

    l_8 = l_7;
    w_1 = w;
    sc_1 = sc;
    tint_1 = tint;
    amp_1 = amp;
    mixer_1 = mixer;
    let _e69 = w_1;
    if (_e69 < 0.004f) {
        return;
    }
    let _e72 = vW;
    let _e74 = sc_1;
    p_10 = (_e72.xz / vec2(_e74));
    let _e78 = l_8;
    let _e79 = p_10;
    let _e80 = rel(_e78, _e79);
    c_1 = _e80;
    let _e82 = l_8;
    let _e83 = p_10;
    let _e84 = nrm(_e82, _e83);
    q_6 = _e84;
    let _e86 = amp_1;
    if (_e86 > 0.5f) {
        {
            let _e89 = p_10;
            let _e93 = p_10;
            let _e98 = p_10;
            let _e102 = p_10;
            p2_ = ((vec2<f32>(((_e89.x * 0.73f) - (_e93.y * 0.68f)), ((_e98.x * 0.68f) + (_e102.y * 0.73f))) * 0.61f) + vec2(0.37f));
            let _e114 = c_1;
            let _e115 = l_8;
            let _e116 = p2_;
            let _e117 = rel(_e115, _e116);
            let _e118 = mixer_1;
            c_1 = mix(_e114, _e117, vec3(_e118));
            let _e121 = q_6;
            let _e122 = l_8;
            let _e123 = p2_;
            let _e124 = nrm(_e122, _e123);
            let _e125 = mixer_1;
            q_6 = mix(_e121, _e124, vec3(_e125));
        }
    }
    let _e128 = gA;
    let _e129 = c_1;
    let _e130 = tint_1;
    let _e132 = w_1;
    gA = (_e128 + ((_e129 * _e130) * _e132));
    let _e135 = gB;
    let _e136 = q_6;
    let _e137 = _e136.xy;
    let _e138 = q_6;
    let _e143 = w_1;
    gB = (_e135 + (vec3<f32>(_e137.x, _e137.y, _e138.z) * _e143));
    return;
}

fn piedra_tCanto_f(p_11: vec2<f32>) -> vec3<f32> {
    var p_12: vec2<f32>;
    var v_13: vec3<f32>;

    p_12 = p_11;
    let _e59 = p_12;
    let _e60 = textureSample(tx_tCanto, SR, _e59);
    v_13 = _e60.xyz;
    let _e63 = v_13;
    let _e69 = ((_e63.xy * 2f) - vec2(1f));
    let _e70 = v_13;
    return vec3<f32>(_e69.x, _e69.y, (pow(_e70.z, 2.2f) * 2f));
}

fn piedra_tRoca_f(p_13: vec2<f32>) -> vec3<f32> {
    var p_14: vec2<f32>;
    var v_14: vec3<f32>;

    p_14 = p_13;
    let _e59 = p_14;
    let _e60 = textureSample(tx_tRoca, SR, _e59);
    v_14 = _e60.xyz;
    let _e63 = v_14;
    let _e69 = ((_e63.xy * 2f) - vec2(1f));
    let _e70 = v_14;
    return vec3<f32>(_e69.x, _e69.y, (pow(_e70.z, 2.2f) * 2f));
}

fn campo(p_15: vec2<f32>, a_3: vec4<f32>, b_1: vec4<f32>, c_2: vec4<f32>, cc: vec4<f32>, pend: f32, nn: ptr<function, vec3<f32>>) -> vec3<f32> {
    var p_16: vec2<f32>;
    var a_4: vec4<f32>;
    var b_2: vec4<f32>;
    var c_3: vec4<f32>;
    var cc_1: vec4<f32>;
    var pend_1: f32;
    var dc: f32;
    var cer: f32;
    var S: vec2<f32> = vec2<f32>(6400f, 5200f);
    var O: vec2<f32> = vec2<f32>(-3600f, -2400f);
    var col: vec3<f32>;
    var po: vec2<f32>;
    var m_2: vec2<f32>;
    var bb: f32;
    var tipo: f32;
    var an: f32;
    var sx: f32;
    var su: f32;
    var tie: vec3<f32>;
    var hie: vec3<f32>;
    var nt: vec3<f32>;
    var nh: vec3<f32>;
    var cer2_: f32;
    var f_5: f32;
    var fw: f32;
    var s: f32;
    var k_4: vec3<f32>;
    var f_6: f32;
    var fw_1: f32;
    var s_1: f32;
    var cla: f32;
    var pas: f32;
    var f2_: f32;
    var fi: f32;
    var dx: vec2<f32>;
    var dy: vec2<f32>;
    var q1_: vec4<f32>;
    var q2_: vec4<f32>;
    var con: f32;
    var nace: f32;
    var v_15: f32;
    var so: vec3<f32>;
    var ve: vec3<f32>;
    var ce: vec3<f32>;
    var v_16: f32;
    var pj: vec3<f32>;
    var so_1: vec3<f32>;
    var rod: f32;
    var local_9: f32;
    var hb: f32;
    var ve_1: f32;
    var k_5: vec3<f32>;
    var su3_: vec3<f32>;
    var ca: f32;
    var d_5: f32;
    var mu: f32;
    var pe: f32;
    var ac: vec3<f32>;
    var le: f32;
    var mo: f32;
    var es: f32;
    var ban: f32;
    var r_3: f32;
    var e: vec2<f32>;
    var q_7: vec3<f32>;
    var q2_1: vec3<f32>;
    var g_5: f32;
    var cal: vec3<f32>;
    var gri: f32;

    p_16 = p_15;
    a_4 = a_3;
    b_2 = b_1;
    c_3 = c_2;
    cc_1 = cc;
    pend_1 = pend;
    let _e70 = vViewPosition;
    dc = length(_e70);
    let _e76 = dc;
    cer = (1f - smoothstep(60f, 220f, _e76));
    let _e90 = cc_1;
    col = (pow(_e90.xyz, vec3(2.2f)) / vec3(1.9f));
    let _e99 = S;
    let _e100 = p_16;
    let _e101 = O;
    let _e102 = (_e100 - _e101);
    let _e104 = S;
    let _e105 = (2f * _e104);
    let _e110 = S;
    po = (_e99 - abs(((_e102 - (floor((_e102 / _e105)) * _e105)) - _e110)));
    let _e115 = po;
    let _e116 = S;
    let _e118 = textureSample(tx_tCamM, SC, (_e115 / _e116));
    m_2 = _e118.xy;
    let _e121 = po;
    let _e122 = b_2;
    let _e124 = b_2;
    let _e135 = S;
    let _e145 = textureLoad(tx_tCamM, vec2<i32>((clamp((_e121 + ((vec2<f32>(_e122.x, _e124.y) - vec2(0.5f)) * 2.6f)), vec2(0f), (_e135 - vec2(1f))) / vec2(4f))), 0i);
    bb = floor(((_e145.z * 255f) + 0.5f));
    let _e153 = bb;
    tipo = floor((_e153 / 40f));
    let _e158 = bb;
    an = ((_e158 - (floor((_e158 / 40f)) * 40f)) * 0.087266f);
    let _e167 = p_16;
    let _e169 = an;
    let _e172 = p_16;
    let _e174 = an;
    sx = ((_e167.x * sin(_e169)) + (_e172.y * cos(_e174)));
    let _e179 = p_16;
    let _e181 = an;
    let _e184 = p_16;
    let _e186 = an;
    su = ((_e179.x * cos(_e181)) - (_e184.y * sin(_e186)));
    let _e191 = col;
    let _e194 = a_4;
    let _e199 = b_2;
    col = (_e191 * ((0.8f + (0.26f * _e194.y)) + (0.18f * _e199.x)));
    let _e204 = tipo;
    let _e207 = tipo;
    if ((_e204 < 0.5f) || (_e207 > 4.5f)) {
        let _e211 = col;
        let _e224 = a_4;
        let _e230 = m_2;
        col = (_e211 * mix(vec3(1f), mix(vec3<f32>(1.1f, 1.02f, 0.74f), vec3<f32>(0.98f, 1.06f, 0.7f), vec3(smoothstep(0.45f, 0.62f, _e224.z))), vec3(((1f - (_e230.x * 0.6f)) * 0.85f))));
    }
    (*nn) = vec3<f32>(0f, 0f, 0.95f);
    let _e245 = p_16;
    let _e249 = rel(6i, (_e245 / vec2(2.6f)));
    tie = _e249;
    let _e252 = p_16;
    let _e256 = rel(3i, (_e252 / vec2(2.1f)));
    hie = _e256;
    let _e259 = p_16;
    let _e263 = nrm(6i, (_e259 / vec2(2.6f)));
    nt = _e263;
    let _e266 = p_16;
    let _e270 = nrm(3i, (_e266 / vec2(2.1f)));
    nh = _e270;
    let _e272 = tipo;
    let _e275 = tipo;
    if ((_e272 > 0.5f) && (_e275 < 3.5f)) {
        {
            let _e282 = dc;
            cer2_ = (1f - smoothstep(25f, 90f, _e282));
            let _e286 = tipo;
            if (_e286 < 1.5f) {
                {
                    let _e289 = sx;
                    let _e290 = b_2;
                    f_5 = ((_e289 + ((_e290.y - 0.5f) * 0.26f)) / 0.72f);
                    let _e303 = f_5;
                    let _e304 = fwidth(_e303);
                    fw = (1f - smoothstep(0.25f, 0.9f, _e304));
                    let _e308 = f_5;
                    let _e312 = fw;
                    s = (sin((_e308 * 6.2832f)) * _e312);
                    let _e315 = p_16;
                    let _e318 = piedra_tCanto_f((_e315 * 0.9f));
                    k_4 = _e318;
                    let _e320 = col;
                    let _e323 = tie;
                    let _e329 = s;
                    let _e332 = b_2;
                    let _e341 = k_4;
                    let _e345 = cer2_;
                    col = (_e320 * ((mix(vec3(1f), _e323, vec3(0.75f)) * (1f + ((0.2f * _e329) * (0.5f + _e332.z)))) * mix(1f, (0.55f + (0.45f * _e341.z)), (_e345 * 0.8f))));
                    let _e351 = nt;
                    let _e355 = k_4;
                    let _e359 = cer2_;
                    let _e362 = an;
                    let _e364 = an;
                    let _e367 = f_5;
                    let _e372 = fw;
                    let _e376 = b_2;
                    let _e381 = (((_e351.xy * 1.3f) + ((_e355.xy * 0.8f) * _e359)) + (((vec2<f32>(sin(_e362), cos(_e364)) * cos((_e367 * 6.2832f))) * _e372) * (0.12f + (0.3f * _e376.z))));
                    (*nn) = vec3<f32>(_e381.x, _e381.y, 0.95f);
                }
            } else {
                {
                    let _e386 = sx;
                    let _e387 = c_3;
                    let _e394 = b_2;
                    f_6 = (((_e386 + ((_e387.x - 0.5f) * 0.035f)) + ((_e394.x - 0.5f) * 0.06f)) / 0.17f);
                    let _e407 = f_6;
                    let _e408 = fwidth(_e407);
                    fw_1 = (1f - smoothstep(0.22f, 0.65f, _e408));
                    let _e415 = f_6;
                    let _e421 = fw_1;
                    s_1 = mix(0.5f, (0.5f + (0.5f * cos((_e415 * 6.2832f)))), _e421);
                    let _e426 = c_3;
                    let _e430 = b_2;
                    cla = smoothstep(0.3f, 0.62f, ((_e426.y * 0.6f) + (_e430.y * 0.4f)));
                    let _e437 = tipo;
                    if (_e437 < 2.5f) {
                        {
                            let _e440 = sx;
                            pas = floor((_e440 / 3.6f));
                            let _e445 = f_6;
                            let _e446 = pas;
                            f2_ = (_e445 + fract((sin((_e446 * 12.99f)) * 437.5f)));
                            let _e455 = f2_;
                            fi = floor((_e455 + 0.5f));
                            let _e460 = su;
                            let _e463 = dpdx(vec2<f32>(_e460, 0f));
                            dx = _e463;
                            let _e465 = su;
                            let _e468 = dYn_1(vec2<f32>(_e465, 0f));
                            dy = _e468;
                            let _e470 = su;
                            let _e473 = fi;
                            let _e477 = dx;
                            let _e480 = dy;
                            let _e483 = textureSampleGrad(tx_tNoise, SR, vec2<f32>((_e470 * 0.75f), (_e473 * 0.371f)), (_e477 * 0.75f), (_e480 * 0.75f));
                            q1_ = _e483;
                            let _e485 = su;
                            let _e488 = fi;
                            let _e492 = dx;
                            let _e495 = dy;
                            let _e498 = textureSampleGrad(tx_tNoise, SR, vec2<f32>((_e485 * 0.11f), (_e488 * 0.173f)), (_e492 * 0.11f), (_e495 * 0.11f));
                            q2_ = _e498;
                            let _e503 = dc;
                            con = (1f - smoothstep(2.5f, 15f, _e503));
                            let _e510 = f2_;
                            let _e516 = fw_1;
                            let _e519 = con;
                            s_1 = mix(0.5f, (0.5f + (0.5f * cos((_e510 * 6.2832f)))), (_e516 * mix(0.12f, 1f, _e519)));
                            let _e525 = q1_;
                            let _e529 = q1_;
                            let _e534 = q2_;
                            let _e544 = a_4;
                            let _e548 = q2_;
                            nace = (smoothstep(0.34f, 0.66f, (((_e525.x * 0.5f) + (_e529.z * 0.25f)) + (_e534.y * 0.35f))) * mix(0.45f, 1f, smoothstep(0.25f, 0.6f, ((_e544.z * 0.5f) + (_e548.x * 0.5f)))));
                            let _e559 = s_1;
                            let _e562 = c_3;
                            let _e569 = nace;
                            let _e570 = con;
                            let _e575 = cla;
                            v_15 = ((smoothstep(0.5f, 0.92f, ((_e559 * 0.62f) + (_e562.z * 0.42f))) * mix(0.42f, _e569, _e570)) * mix(0.5f, 1f, _e575));
                            let _e579 = tie;
                            let _e584 = tie;
                            let _e595 = b_2;
                            so = ((mix(vec3(dot(_e579, vec3(0.33f))), _e584, vec3(0.5f)) * vec3<f32>(0.118f, 0.086f, 0.058f)) * (0.8f + (0.4f * _e595.y)));
                            let _e607 = c_3;
                            ve = (vec3<f32>(0.05f, 0.092f, 0.024f) * (0.65f + (0.7f * _e607.w)));
                            let _e613 = so;
                            let _e614 = ve;
                            let _e615 = v_15;
                            ce = mix(_e613, _e614, vec3(_e615));
                            let _e619 = col;
                            let _e622 = tie;
                            let _e627 = ce;
                            let _e629 = col;
                            let _e638 = cer2_;
                            let _e639 = fw_1;
                            col = mix((_e619 * mix(vec3(1f), _e622, vec3(0.35f))), (_e627 * mix(1f, (dot(_e629, vec3(0.33f)) / 0.062f), 0.6f)), vec3((_e638 * _e639)));
                            let _e643 = nt;
                            let _e648 = v_15;
                            let _e651 = an;
                            let _e653 = an;
                            let _e656 = s_1;
                            let _e662 = fw_1;
                            let _e664 = con;
                            let _e666 = (((_e643.xy * 0.8f) * (1f - _e648)) + ((((vec2<f32>(sin(_e651), cos(_e653)) * (_e656 - 0.5f)) * 0.24f) * _e662) * _e664));
                            (*nn) = vec3<f32>(_e666.x, _e666.y, 0.9f);
                        }
                    } else {
                        {
                            let _e673 = s_1;
                            let _e676 = c_3;
                            v_16 = smoothstep(0.5f, 0.78f, ((_e673 * 0.7f) + (_e676.z * 0.46f)));
                            let _e687 = hie;
                            let _e691 = c_3;
                            pj = ((vec3<f32>(0.3f, 0.235f, 0.125f) * _e687) * (0.7f + (0.5f * _e691.w)));
                            let _e701 = tie;
                            so_1 = (vec3<f32>(0.125f, 0.094f, 0.06f) * _e701);
                            let _e704 = col;
                            let _e707 = hie;
                            let _e712 = so_1;
                            let _e713 = pj;
                            let _e714 = v_16;
                            let _e716 = cla;
                            let _e722 = col;
                            let _e731 = cer2_;
                            let _e732 = fw_1;
                            col = mix((_e704 * mix(vec3(1f), _e707, vec3(0.55f))), (mix(_e712, _e713, vec3(max(_e714, (0.35f * _e716)))) * mix(1f, (dot(_e722, vec3(0.33f)) / 0.155f), 0.6f)), vec3((_e731 * max(_e732, 0.4f))));
                            let _e738 = nt;
                            let _e740 = nh;
                            let _e742 = v_16;
                            let _e746 = (mix(_e738.xy, _e740.xy, vec2(_e742)) * 0.9f);
                            (*nn) = vec3<f32>(_e746.x, _e746.y, 0.92f);
                        }
                    }
                }
            }
            let _e753 = sx;
            rod = smoothstep(0.93f, 0.97f, abs(((fract((_e753 / 18f)) * 2f) - 1f)));
            let _e764 = col;
            let _e767 = rod;
            let _e769 = tipo;
            if (_e769 < 1.5f) {
                local_9 = 0.4f;
            } else {
                local_9 = 1f;
            }
            let _e775 = local_9;
            col = (_e764 * (1f - ((0.22f * _e767) * _e775)));
        }
    } else {
        {
            let _e781 = a_4;
            let _e785 = b_2;
            hb = smoothstep(0.3f, 0.58f, ((_e781.x * 0.45f) + (_e785.y * 0.55f)));
            let _e792 = tipo;
            let _e795 = tipo;
            if ((_e792 < 3.5f) || (_e795 > 4.5f)) {
                {
                    let _e801 = a_4;
                    let _e805 = c_3;
                    ve_1 = smoothstep(0.46f, 0.66f, ((_e801.z * 0.6f) + (_e805.x * 0.4f)));
                    let _e812 = col;
                    let _e821 = ve_1;
                    let _e827 = col;
                    let _e838 = hb;
                    let _e842 = m_2;
                    col = mix(_e812, (mix(vec3<f32>(0.225f, 0.19f, 0.108f), vec3<f32>(0.098f, 0.112f, 0.046f), vec3((_e821 * 0.75f))) * mix(1f, (dot(_e827, vec3(0.33f)) / 0.13f), 0.6f)), vec3(((0.35f + (0.4f * _e838)) * (1f - (_e842.x * 0.8f)))));
                }
            }
            let _e850 = p_16;
            let _e853 = piedra_tCanto_f((_e850 * 0.42f));
            k_5 = _e853;
            let _e855 = tie;
            let _e856 = hie;
            let _e857 = hb;
            su3_ = mix(_e855, _e856, vec3((_e857 * 0.85f)));
            let _e864 = hb;
            let _e868 = cer;
            ca = ((1f - (_e864 * 0.7f)) * _e868);
            let _e871 = su3_;
            let _e872 = k_5;
            let _e877 = tie;
            let _e882 = ca;
            su3_ = mix(_e871, (vec3(_e872.z) * mix(vec3(1f), _e877, vec3(0.3f))), vec3((_e882 * 0.75f)));
            let _e887 = tipo;
            let _e890 = tipo;
            if ((_e887 > 3.5f) && (_e890 < 4.5f)) {
                {
                    let _e897 = dc;
                    d_5 = (1f - smoothstep(500f, 950f, _e897));
                    let _e903 = a_4;
                    let _e907 = b_2;
                    let _e912 = c_3;
                    mu = smoothstep(0.5f, 0.64f, (((_e903.z * 0.55f) + (_e907.y * 0.3f)) + (_e912.x * 0.18f)));
                    let _e921 = a_4;
                    let _e925 = b_2;
                    let _e930 = c_3;
                    pe = smoothstep(0.56f, 0.7f, (((_e921.x * 0.5f) + (_e925.x * 0.35f)) + (_e930.y * 0.18f)));
                    let _e945 = c_3;
                    let _e951 = b_2;
                    ac = (mix(vec3<f32>(0.118f, 0.074f, 0.043f), vec3<f32>(0.15f, 0.108f, 0.066f), vec3(_e945.z)) * (0.62f + (0.62f * _e951.z)));
                    let _e957 = ac;
                    let _e964 = c_3;
                    let _e969 = mu;
                    ac = mix(_e957, (vec3<f32>(0.058f, 0.068f, 0.026f) * (0.7f + (0.6f * _e964.w))), vec3((_e969 * 0.85f)));
                    let _e974 = ac;
                    let _e979 = pe;
                    let _e983 = mu;
                    ac = mix(_e974, vec3<f32>(0.135f, 0.112f, 0.084f), vec3(((_e979 * 0.7f) * (1f - _e983))));
                    let _e988 = col;
                    let _e989 = ac;
                    let _e996 = b_2;
                    let _e1003 = dc;
                    let _e1007 = d_5;
                    col = mix(_e988, mix(_e989, (vec3<f32>(0.052f, 0.04f, 0.024f) * (0.7f + (0.6f * _e996.z))), vec3(smoothstep(35f, 160f, _e1003))), vec3((_e1007 * 0.92f)));
                    let _e1012 = hie;
                    let _e1013 = tie;
                    su3_ = mix(mix(_e1012, _e1013, vec3(0.45f)), vec3(1f), vec3(0.1f));
                    let _e1023 = pe;
                    let _e1025 = cer;
                    ca = ((0.18f * _e1023) * _e1025);
                }
            }
            let _e1027 = col;
            let _e1028 = su3_;
            let _e1033 = su3_;
            col = (_e1027 * mix(vec3(dot(_e1028, vec3(0.33f))), _e1033, vec3(0.55f)));
            let _e1038 = nt;
            let _e1040 = nh;
            let _e1042 = hb;
            let _e1046 = ca;
            let _e1049 = k_5;
            let _e1053 = ca;
            let _e1055 = ((mix(_e1038.xy, _e1040.xy, vec2(_e1042)) * (1f - _e1046)) + ((_e1049.xy * 1.1f) * _e1053));
            (*nn) = vec3<f32>(_e1055.x, _e1055.y, 0.95f);
            let _e1060 = tipo;
            let _e1063 = tipo;
            if ((_e1060 < 3.5f) || (_e1063 > 4.5f)) {
                {
                    let _e1069 = dc;
                    le = smoothstep(35f, 110f, _e1069);
                    let _e1074 = p_16;
                    let _e1077 = textureSample(tx_tNoise, SR, (_e1074 * 0.31f));
                    let _e1081 = p_16;
                    let _e1087 = textureSample(tx_tNoise, SR, ((_e1081 * 0.083f) + vec2(0.4f)));
                    mo = smoothstep(0.5f, 0.6f, ((_e1077.z * 0.6f) + (_e1087.x * 0.4f)));
                    let _e1094 = col;
                    let _e1097 = mo;
                    let _e1099 = m_2;
                    let _e1102 = le;
                    let _e1107 = dc;
                    col = (_e1094 * (1f - ((((0.5f * _e1097) * _e1099.y) * _e1102) * (1f - (smoothstep(500f, 1100f, _e1107) * 0.7f)))));
                }
            }
            let _e1115 = vW;
            let _e1117 = a_4;
            let _e1124 = b_2;
            es = ((_e1115.y + ((_e1117.z - 0.5f) * 7f)) + ((_e1124.z - 0.5f) * 1.6f));
            let _e1134 = es;
            let _e1137 = a_4;
            ban = (0.5f + (0.5f * sin(((_e1134 * 1.45f) + (_e1137.x * 5f)))));
            let _e1146 = m_2;
            let _e1150 = ban;
            let _e1156 = m_2;
            let _e1161 = b_2;
            let _e1168 = c_3;
            r_3 = ((((_e1146.x * 0.95f) + (((_e1150 - 0.5f) * 0.55f) * step(0.02f, _e1156.x))) + ((_e1161.w - 0.5f) * 0.45f)) + ((_e1168.x - 0.5f) * 0.16f));
            let _e1178 = r_3;
            let _e1181 = pend_1;
            let _e1186 = m_2;
            r_3 = smoothstep(0.46f, 0.6f, (_e1178 + ((smoothstep(0.55f, 0.95f, _e1181) * 0.35f) * step(0.03f, _e1186.x))));
            let _e1192 = r_3;
            if (_e1192 > 0.003f) {
                {
                    let _e1195 = p_16;
                    let _e1199 = p_16;
                    let _e1204 = p_16;
                    let _e1209 = p_16;
                    e = vec2<f32>(((_e1195.x * 0.8f) + (_e1199.y * 0.6f)), ((-(_e1204.x) * 0.6f) + (_e1209.y * 0.8f)));
                    let _e1216 = e;
                    let _e1218 = e;
                    let _e1220 = vW;
                    let _e1229 = piedra_tRoca_f((vec2<f32>(_e1216.x, (_e1218.y + (_e1220.y * 0.9f))) / vec2(4.3f)));
                    q_7 = _e1229;
                    let _e1231 = e;
                    let _e1233 = e;
                    let _e1235 = vW;
                    let _e1245 = piedra_tRoca_f(((vec2<f32>(_e1231.y, (_e1233.x + _e1235.y)) / vec2(1.3f)) + vec2(0.4f)));
                    q2_1 = _e1245;
                    let _e1247 = col;
                    g_5 = dot(_e1247, vec3(0.33f));
                    let _e1257 = g_5;
                    let _e1265 = q_7;
                    let _e1273 = q2_1;
                    let _e1277 = cer;
                    cal = (((vec3<f32>(0.19f, 0.182f, 0.166f) * mix(1f, (_e1257 / 0.15f), 0.35f)) * (0.35f + (0.65f * _e1265.z))) * mix(1f, (0.55f + (0.45f * _e1273.z)), _e1277));
                    let _e1283 = b_2;
                    gri = smoothstep(0.45f, 0.7f, _e1283.x);
                    let _e1287 = cal;
                    let _e1294 = gri;
                    cal = (_e1287 * mix(vec3(1f), vec3<f32>(0.7f, 0.72f, 0.74f), vec3((_e1294 * 0.8f))));
                    let _e1300 = col;
                    let _e1301 = cal;
                    let _e1302 = r_3;
                    let _e1305 = cer;
                    col = mix(_e1300, _e1301, vec3((_e1302 * mix(0.55f, 1f, _e1305))));
                    let _e1310 = (*nn);
                    let _e1311 = q_7;
                    let _e1315 = q2_1;
                    let _e1319 = cer;
                    let _e1321 = ((_e1311.xy * 1.8f) + ((_e1315.xy * 0.7f) * _e1319));
                    let _e1326 = r_3;
                    (*nn) = mix(_e1310, vec3<f32>(_e1321.x, _e1321.y, 0.8f), vec3(_e1326));
                    let _e1329 = col;
                    let _e1334 = r_3;
                    let _e1340 = r_3;
                    let _e1344 = cer;
                    col = (_e1329 * (1f - (((0.35f * smoothstep(0.05f, 0.5f, _e1334)) * (1f - smoothstep(0.5f, 0.95f, _e1340))) * _e1344)));
                }
            }
        }
    }
    let _e1348 = col;
    return _e1348;
}

fn frag_main() {
    var diffuseColor: vec4<f32>;
    var totalEmissiveRadiance: vec3<f32>;
    var P: vec2<f32>;
    var d_6: bool = false;
    var d_7: bool = false;
    var d_8: bool = false;
    var d_9: bool = false;
    var d_10: bool = false;
    var d_11: bool = false;
    var d_12: bool = false;
    var d_13: bool = false;
    var d_14: bool = false;
    var kr: vec3<f32>;
    var du: vec2<f32>;
    var ks: vec3<f32>;
    var e_1: f32;
    var k_6: vec3<f32>;
    var i_8: vec3<f32>;
    var p_17: vec2<f32>;
    var a_5: vec4<f32>;
    var b_3: vec4<f32>;
    var c_4: vec4<f32>;
    var mx: f32;
    var wSoil: f32;
    var wRoad: f32;
    var wPave: f32;
    var wGrass: f32;
    var wLine: f32;
    var wBike: f32;
    var wSand: f32;
    var wStone: f32;
    var dentro: f32;
    var borde: f32;
    var w_2: f32;
    var cc_2: vec4<f32>;
    var kc: f32;
    var wCam: f32;
    var dry: f32;
    var cascoH: f32 = 0f;
    var cq: vec2<f32>;
    var ci: vec4<f32>;
    var A_2: vec4<f32>;
    var B_2: vec4<f32>;
    var t_2: vec4<f32>;
    var e_2: f32;
    var e_3: f32;
    var k_7: f32;
    var fw_2: f32;
    var lej: f32;
    var cer_1: f32;
    var fu: f32;
    var Wr: f32;
    var Wp: f32;
    var s_2: f32;
    var o: f32;
    var k_8: f32;
    var g3_: vec4<f32>;
    var L_3: vec2<f32>;
    var c1_: vec3<f32>;
    var local_10: f32;
    var f_7: f32;
    var u_6: f32;
    var i_9: f32;
    var y_3: f32;
    var z: f32;
    var j1_: f32;
    var M: vec2<f32>;
    var j2_2: f32;
    var c2_: vec3<f32>;
    var fw_3: f32;
    var lej_1: f32;
    var cer_2: f32;
    var a2_: f32;
    var fu_1: f32;
    var W: f32;
    var P_1: f32 = 5.2f;
    var f_8: f32;
    var h_4: f32;
    var local_11: f32;
    var lado: f32;
    var g3_1: vec4<f32>;
    var g4_: vec4<f32>;
    var js: f32;
    var k_9: f32;
    var j_5: f32;
    var z_1: f32;
    var gr: f32;
    var gri_1: f32;
    var col_1: vec3<f32>;
    var ori: f32;
    var local_12: f32;
    var W_1: f32;
    var fw_4: f32;
    var lej_2: f32;
    var cer_3: f32;
    var jt: f32;
    var s_3: f32;
    var o_1: f32;
    var h_5: f32;
    var j_6: f32 = 0f;
    var ru: f32 = 0.62f;
    var col_2: vec3<f32>;
    var L_4: vec2<f32>;
    var g3_2: vec4<f32>;
    var dn: vec2<f32> = vec2(0f);
    var crema: vec3<f32> = vec3<f32>(0.335f, 0.3f, 0.245f);
    var gris: vec3<f32> = vec3<f32>(0.3f, 0.29f, 0.272f);
    var pard: vec3<f32> = vec3<f32>(0.3f, 0.232f, 0.196f);
    var canto: bool;
    var P_2: f32 = 3.1f;
    var f_9: f32;
    var local_13: f32;
    var cin: f32;
    var local_14: f32;
    var r_4: vec2<f32>;
    var g_6: vec3<f32>;
    var bo: f32;
    var local_15: f32;
    var local_16: f32;
    var k_10: f32;
    var f_10: f32;
    var u_7: f32;
    var i_10: f32;
    var y_4: f32;
    var z_2: f32;
    var t_3: f32;
    var q_8: f32;
    var local_17: f32;
    var local_18: f32;
    var k_11: f32;
    var tr: f32;
    var lo: bool;
    var local_19: f32;
    var local_20: f32;
    var g_7: vec2<f32>;
    var P_3: f32 = 2.94f;
    var f_11: f32;
    var local_21: f32;
    var ca_1: f32;
    var g_8: vec2<f32>;
    var z_3: f32;
    var jm: f32;
    var re: f32;
    var cla_1: vec3<f32> = vec3(1f);
    var dc_1: f32 = 99f;
    var a_6: vec2<f32> = vec2<f32>(403f, -369f);
    var e_4: vec2<f32>;
    var a_7: vec2<f32> = vec2<f32>(411.3f, -388.1f);
    var e_5: vec2<f32>;
    var a_8: vec2<f32> = vec2<f32>(430.2f, -424.5f);
    var e_6: vec2<f32>;
    var a_9: vec2<f32> = vec2<f32>(436.8f, -439.6f);
    var e_7: vec2<f32>;
    var a_10: vec2<f32> = vec2<f32>(453.3f, -528f);
    var e_8: vec2<f32>;
    var a_11: vec2<f32> = vec2<f32>(518.7f, -678.5f);
    var e_9: vec2<f32>;
    var a_12: vec2<f32> = vec2<f32>(524.3f, -723.9f);
    var e_10: vec2<f32>;
    var a_13: vec2<f32> = vec2<f32>(530.2f, -741.3f);
    var e_11: vec2<f32>;
    var a_14: vec2<f32> = vec2<f32>(540.5f, -750.8f);
    var e_12: vec2<f32>;
    var a_15: vec2<f32> = vec2<f32>(555f, -752.4f);
    var e_13: vec2<f32>;
    var dc_2: f32 = 99f;
    var a_16: vec2<f32> = vec2<f32>(-630.9f, 260.2f);
    var e_14: vec2<f32>;
    var a_17: vec2<f32> = vec2<f32>(-662.3f, 282.8f);
    var e_15: vec2<f32>;
    var a_18: vec2<f32> = vec2<f32>(-747.5f, 365.3f);
    var e_16: vec2<f32>;
    var a_19: vec2<f32> = vec2<f32>(-770.8f, 386.6f);
    var e_17: vec2<f32>;
    var a_20: vec2<f32> = vec2<f32>(-810.9f, 431.8f);
    var e_18: vec2<f32>;
    var a_21: vec2<f32> = vec2<f32>(-831.8f, 460.4f);
    var e_19: vec2<f32>;
    var a_22: vec2<f32> = vec2<f32>(-844.1f, 490.7f);
    var e_20: vec2<f32>;
    var a_23: vec2<f32> = vec2<f32>(-853.3f, 513.4f);
    var e_21: vec2<f32>;
    var local_22: f32;
    var rb: f32;
    var losa: bool;
    var ocre: bool;
    var horm: bool;
    var local_23: f32;
    var local_24: f32;
    var local_25: f32;
    var cr: f32;
    var sr: f32;
    var q_9: vec2<f32>;
    var r2_: vec2<f32>;
    var t_4: vec3<f32>;
    var nn_1: vec3<f32>;
    var lz: vec4<f32>;
    var fw_5: f32;
    var jz: f32;
    var j_7: f32;
    var gr_1: f32;
    var g2_: f32;
    var cel: vec2<f32>;
    var hs: f32;
    var rep: f32;
    var tono: vec3<f32>;
    var mug: f32;
    var cer_4: f32;
    var gc: vec2<f32>;
    var gi: vec2<f32>;
    var gf: vec2<f32>;
    var gh: f32;
    var go: vec2<f32>;
    var chi: f32;
    var jk: f32;
    var fj: f32;
    var nq: vec2<f32>;
    var grn: f32 = 0f;
    var pt: vec3<f32> = vec3<f32>(0.3f, 0.278f, 0.248f);
    var q_10: vec2<f32>;
    var col_3: vec3<f32>;
    var esc: f32 = 1f;
    var mar: f32 = 0f;
    var mr2_: f32 = 0f;
    var gr_2: f32 = 0f;
    var ran: f32 = 9f;
    var d_15: vec2<f32>;
    var den: bool = true;
    var local_26: vec3<f32>;
    var local_27: f32;
    var d_16: vec2<f32>;
    var den_1: bool = true;
    var local_28: vec3<f32>;
    var local_29: f32;
    var d_17: vec2<f32>;
    var den_2: bool;
    var local_30: vec3<f32>;
    var local_31: f32;
    var l_9: f32;
    var an_1: f32;
    var e_22: vec2<f32> = vec2<f32>(0.84805f, 0.52992f);
    var t_5: f32;
    var e_23: vec2<f32> = vec2<f32>(0.43837f, 0.89879f);
    var t_6: f32;
    var e_24: vec2<f32> = vec2<f32>(-0.84805f, -0.52992f);
    var t_7: f32;
    var e_25: vec2<f32> = vec2<f32>(-0.45399f, -0.89101f);
    var t_8: f32;
    var a_24: vec2<f32> = vec2<f32>(-17.7f, -13.4f);
    var e_26: vec2<f32>;
    var a_25: vec2<f32> = vec2<f32>(16.5f, -22.7f);
    var e_27: vec2<f32>;
    var a_26: vec2<f32> = vec2<f32>(-22.5f, -21.6f);
    var e_28: vec2<f32>;
    var d_18: vec2<f32>;
    var den_3: bool = true;
    var local_32: vec3<f32>;
    var local_33: f32;
    var d_19: vec2<f32>;
    var den_4: bool;
    var local_34: vec3<f32>;
    var rl: f32;
    var ra: f32;
    var local_35: f32;
    var local_36: vec4<f32>;
    var lz_1: vec4<f32>;
    var fw_6: f32;
    var jz_1: f32;
    var j_8: f32;
    var g3_3: vec4<f32>;
    var h_6: f32;
    var h2_: f32;
    var lj: f32;
    var local_37: vec3<f32>;
    var local_38: vec3<f32>;
    var local_39: vec3<f32>;
    var local_40: vec3<f32>;
    var local_41: vec3<f32>;
    var local_42: vec3<f32>;
    var g_9: vec3<f32>;
    var local_43: vec3<f32>;
    var rn: f32;
    var q3_: vec4<f32>;
    var sg: f32;
    var cn: vec3<f32>;
    var ed: f32;
    var cu: f32;
    var gu: f32;
    var r_5: f32;
    var arr: f32;
    var vie: f32;
    var ac_1: f32;
    var sp: f32;
    var hard: f32;
    var up: f32;
    var pz: f32;
    var pw: f32;
    var pud: f32;
    var roughnessFactor: f32;
    var metalnessFactor: f32;
    var local_44: f32;
    var faceDirection: f32;
    var normal: vec3<f32>;
    var nonPerturbedNormal: vec3<f32>;
    var nf: f32;
    var wn: vec3<f32>;

    reflectedLight.indirectDiffuse = vec3(1f);
    reflectedLight.indirectSpecular = vec3(1f);
    let _e65 = global.U_DE[0];
    let _e69 = global.U_DE[61];
    let _e73 = global.U_DE[61];
    let _e77 = global.U_DE[2];
    let _e81 = mix(_e65.xyz, _e69.xyz, vec3((_e73.w * _e77.w)));
    let _e84 = global.U_DE[0];
    diffuseColor = vec4<f32>(_e81.x, _e81.y, _e81.z, _e84.w);
    let _e93 = global.U_DE[1];
    let _e97 = global.U_DE[62];
    let _e101 = global.U_DE[61];
    let _e105 = global.U_DE[2];
    totalEmissiveRadiance = mix(_e93.xyz, _e97.xyz, vec3((_e101.w * _e105.w)));
    {
        let _e111 = vW;
        P = _e111.xz;
        let _e114 = P;
        let _e119 = P;
        let _e125 = P;
        let _e130 = P;
        if ((((_e114.x > -235.3f) && (_e119.x < -141.3f)) && (_e125.y > 251.7f)) && (_e130.y < 345.2f)) {
            {
                let _e135 = P;
                let _e140 = P;
                let _e146 = P;
                let _e151 = P;
                if ((((_e135.x > -165.4f) && (_e140.x < -141.3f)) && (_e146.y > 251.7f)) && (_e151.y < 278.6f)) {
                    {
                        let _e158 = P;
                        let _e162 = P;
                        let _e167 = P;
                        let _e171 = P;
                        if (((_e158.y < 260f) != (_e162.y < 266.2f)) && (_e167.x < (-165.4f + ((_e171.y - 260f) * 1.387097f)))) {
                            let _e180 = d_6;
                            d_6 = !(_e180);
                        }
                        let _e182 = P;
                        let _e186 = P;
                        let _e191 = P;
                        let _e195 = P;
                        if (((_e182.y < 254.4f) != (_e186.y < 260f)) && (_e191.x < (-161.4f + ((_e195.y - 254.4f) * -0.714286f)))) {
                            let _e205 = d_6;
                            d_6 = !(_e205);
                        }
                        let _e207 = P;
                        let _e211 = P;
                        let _e216 = P;
                        let _e220 = P;
                        if (((_e207.y < 256.9f) != (_e211.y < 254.4f)) && (_e216.x < (-158.1f + ((_e220.y - 256.9f) * 1.32f)))) {
                            let _e229 = d_6;
                            d_6 = !(_e229);
                        }
                        let _e231 = P;
                        let _e235 = P;
                        let _e240 = P;
                        let _e244 = P;
                        if (((_e231.y < 251.7f) != (_e235.y < 256.9f)) && (_e240.x < (-154.4f + ((_e244.y - 251.7f) * -0.711538f)))) {
                            let _e254 = d_6;
                            d_6 = !(_e254);
                        }
                        let _e256 = P;
                        let _e260 = P;
                        let _e265 = P;
                        let _e269 = P;
                        if (((_e256.y < 254.1f) != (_e260.y < 251.7f)) && (_e265.x < (-151.1f + ((_e269.y - 254.1f) * 1.375f)))) {
                            let _e278 = d_6;
                            d_6 = !(_e278);
                        }
                        let _e280 = P;
                        let _e284 = P;
                        let _e289 = P;
                        let _e293 = P;
                        if (((_e280.y < 253.4f) != (_e284.y < 254.1f)) && (_e289.x < (-150.6f + ((_e293.y - 253.4f) * -0.714286f)))) {
                            let _e303 = d_6;
                            d_6 = !(_e303);
                        }
                        let _e305 = P;
                        let _e309 = P;
                        let _e314 = P;
                        let _e318 = P;
                        if (((_e305.y < 256.3f) != (_e309.y < 253.4f)) && (_e314.x < (-146.6f + ((_e318.y - 256.3f) * 1.37931f)))) {
                            let _e327 = d_6;
                            d_6 = !(_e327);
                        }
                        let _e329 = P;
                        let _e333 = P;
                        let _e338 = P;
                        let _e342 = P;
                        if (((_e329.y < 262.4f) != (_e333.y < 256.3f)) && (_e338.x < (-151.2f + ((_e342.y - 262.4f) * -0.754098f)))) {
                            let _e352 = d_6;
                            d_6 = !(_e352);
                        }
                        let _e354 = P;
                        let _e358 = P;
                        let _e363 = P;
                        let _e367 = P;
                        if (((_e354.y < 267f) != (_e358.y < 262.4f)) && (_e363.x < (-145.1f + ((_e367.y - 267f) * 1.326087f)))) {
                            let _e376 = d_6;
                            d_6 = !(_e376);
                        }
                        let _e378 = P;
                        let _e382 = P;
                        let _e387 = P;
                        let _e391 = P;
                        if (((_e378.y < 266.6f) != (_e382.y < 267f)) && (_e387.x < (-144.7f + ((_e391.y - 266.6f) * -1f)))) {
                            let _e401 = d_6;
                            d_6 = !(_e401);
                        }
                        let _e403 = P;
                        let _e407 = P;
                        let _e412 = P;
                        let _e416 = P;
                        if (((_e403.y < 269.2f) != (_e407.y < 266.6f)) && (_e412.x < (-141.3f + ((_e416.y - 269.2f) * 1.307692f)))) {
                            let _e425 = d_6;
                            d_6 = !(_e425);
                        }
                        let _e427 = P;
                        let _e431 = P;
                        let _e436 = P;
                        let _e440 = P;
                        if (((_e427.y < 274.2f) != (_e431.y < 269.2f)) && (_e436.x < (-144.7f + ((_e440.y - 274.2f) * -0.68f)))) {
                            let _e450 = d_6;
                            d_6 = !(_e450);
                        }
                        let _e452 = P;
                        let _e456 = P;
                        let _e461 = P;
                        let _e465 = P;
                        if (((_e452.y < 272.6f) != (_e456.y < 274.2f)) && (_e461.x < (-147f + ((_e465.y - 272.6f) * 1.4375f)))) {
                            let _e474 = d_6;
                            d_6 = !(_e474);
                        }
                        let _e476 = P;
                        let _e480 = P;
                        let _e485 = P;
                        let _e489 = P;
                        if (((_e476.y < 278.6f) != (_e480.y < 272.6f)) && (_e485.x < (-151.6f + ((_e489.y - 278.6f) * -0.766667f)))) {
                            let _e499 = d_6;
                            d_6 = !(_e499);
                        }
                        let _e501 = P;
                        let _e505 = P;
                        let _e510 = P;
                        let _e514 = P;
                        if (((_e501.y < 275.8f) != (_e505.y < 278.6f)) && (_e510.x < (-155.5f + ((_e514.y - 275.8f) * 1.392857f)))) {
                            let _e523 = d_6;
                            d_6 = !(_e523);
                        }
                        let _e525 = P;
                        let _e529 = P;
                        let _e534 = P;
                        let _e538 = P;
                        if (((_e525.y < 274.3f) != (_e529.y < 275.8f)) && (_e534.x < (-154.4f + ((_e538.y - 274.3f) * -0.733333f)))) {
                            let _e548 = d_6;
                            d_6 = !(_e548);
                        }
                        let _e550 = P;
                        let _e554 = P;
                        let _e559 = P;
                        let _e563 = P;
                        if (((_e550.y < 270.4f) != (_e554.y < 274.3f)) && (_e559.x < (-159.9f + ((_e563.y - 270.4f) * 1.410256f)))) {
                            let _e572 = d_6;
                            d_6 = !(_e572);
                        }
                        let _e574 = P;
                        let _e578 = P;
                        let _e583 = P;
                        let _e587 = P;
                        if (((_e574.y < 266.2f) != (_e578.y < 270.4f)) && (_e583.x < (-156.8f + ((_e587.y - 266.2f) * -0.738095f)))) {
                            let _e597 = d_6;
                            d_6 = !(_e597);
                        }
                        let _e599 = d_6;
                        if _e599 {
                            discard;
                        }
                    }
                }
                let _e600 = P;
                let _e605 = P;
                let _e611 = P;
                let _e616 = P;
                if ((((_e600.x > -167.9f) && (_e605.x < -164f)) && (_e611.y > 289.9f)) && (_e616.y < 293.3f)) {
                    {
                        let _e623 = P;
                        let _e627 = P;
                        let _e632 = P;
                        let _e636 = P;
                        if (((_e623.y < 293.3f) != (_e627.y < 292.2f)) && (_e632.x < (-164.8f + ((_e636.y - 293.3f) * -0.727273f)))) {
                            let _e646 = d_7;
                            d_7 = !(_e646);
                        }
                        let _e648 = P;
                        let _e652 = P;
                        let _e657 = P;
                        let _e661 = P;
                        if (((_e648.y < 291f) != (_e652.y < 293.3f)) && (_e657.x < (-167.9f + ((_e661.y - 291f) * 1.347826f)))) {
                            let _e670 = d_7;
                            d_7 = !(_e670);
                        }
                        let _e672 = P;
                        let _e676 = P;
                        let _e681 = P;
                        let _e685 = P;
                        if (((_e672.y < 289.9f) != (_e676.y < 291f)) && (_e681.x < (-167.1f + ((_e685.y - 289.9f) * -0.727273f)))) {
                            let _e695 = d_7;
                            d_7 = !(_e695);
                        }
                        let _e697 = P;
                        let _e701 = P;
                        let _e706 = P;
                        let _e710 = P;
                        if (((_e697.y < 292.2f) != (_e701.y < 289.9f)) && (_e706.x < (-164f + ((_e710.y - 292.2f) * 1.347826f)))) {
                            let _e719 = d_7;
                            d_7 = !(_e719);
                        }
                        let _e721 = d_7;
                        if _e721 {
                            discard;
                        }
                    }
                }
                let _e722 = P;
                let _e727 = P;
                let _e733 = P;
                let _e738 = P;
                if ((((_e722.x > -189.2f) && (_e727.x < -151.6f)) && (_e733.y > 266.9f)) && (_e738.y < 292.2f)) {
                    {
                        let _e745 = P;
                        let _e749 = P;
                        let _e754 = P;
                        let _e758 = P;
                        if (((_e745.y < 284.9f) != (_e749.y < 288f)) && (_e754.x < (-184.4f + ((_e758.y - 284.9f) * 1.354839f)))) {
                            let _e767 = d_8;
                            d_8 = !(_e767);
                        }
                        let _e769 = P;
                        let _e773 = P;
                        let _e778 = P;
                        let _e782 = P;
                        if (((_e769.y < 285.7f) != (_e773.y < 284.9f)) && (_e778.x < (-185f + ((_e782.y - 285.7f) * -0.75f)))) {
                            let _e792 = d_8;
                            d_8 = !(_e792);
                        }
                        let _e794 = P;
                        let _e798 = P;
                        let _e803 = P;
                        let _e807 = P;
                        if (((_e794.y < 282.6f) != (_e798.y < 285.7f)) && (_e803.x < (-189.2f + ((_e807.y - 282.6f) * 1.354839f)))) {
                            let _e816 = d_8;
                            d_8 = !(_e816);
                        }
                        let _e818 = P;
                        let _e822 = P;
                        let _e827 = P;
                        let _e831 = P;
                        if (((_e818.y < 276.4f) != (_e822.y < 282.6f)) && (_e827.x < (-184.5f + ((_e831.y - 276.4f) * -0.758065f)))) {
                            let _e841 = d_8;
                            d_8 = !(_e841);
                        }
                        let _e843 = P;
                        let _e847 = P;
                        let _e852 = P;
                        let _e856 = P;
                        if (((_e843.y < 276.8f) != (_e847.y < 276.4f)) && (_e852.x < (-184.2f + ((_e856.y - 276.8f) * 0.75f)))) {
                            let _e865 = d_8;
                            d_8 = !(_e865);
                        }
                        let _e867 = P;
                        let _e871 = P;
                        let _e876 = P;
                        let _e880 = P;
                        if (((_e867.y < 272.4f) != (_e871.y < 276.8f)) && (_e876.x < (-181f + ((_e880.y - 272.4f) * -0.727273f)))) {
                            let _e890 = d_8;
                            d_8 = !(_e890);
                        }
                        let _e892 = P;
                        let _e896 = P;
                        let _e901 = P;
                        let _e905 = P;
                        if (((_e892.y < 272.8f) != (_e896.y < 272.4f)) && (_e901.x < (-180.5f + ((_e905.y - 272.8f) * 1.25f)))) {
                            let _e914 = d_8;
                            d_8 = !(_e914);
                        }
                        let _e916 = P;
                        let _e920 = P;
                        let _e925 = P;
                        let _e929 = P;
                        if (((_e916.y < 266.9f) != (_e920.y < 272.8f)) && (_e925.x < (-176.3f + ((_e929.y - 266.9f) * -0.711864f)))) {
                            let _e939 = d_8;
                            d_8 = !(_e939);
                        }
                        let _e941 = P;
                        let _e945 = P;
                        let _e950 = P;
                        let _e954 = P;
                        if (((_e941.y < 271.5f) != (_e945.y < 266.9f)) && (_e950.x < (-170.1f + ((_e954.y - 271.5f) * 1.347826f)))) {
                            let _e963 = d_8;
                            d_8 = !(_e963);
                        }
                        let _e965 = P;
                        let _e969 = P;
                        let _e974 = P;
                        let _e978 = P;
                        if (((_e965.y < 272.4f) != (_e969.y < 271.5f)) && (_e974.x < (-170.8f + ((_e978.y - 272.4f) * -0.777778f)))) {
                            let _e988 = d_8;
                            d_8 = !(_e988);
                        }
                        let _e990 = P;
                        let _e994 = P;
                        let _e999 = P;
                        let _e1003 = P;
                        if (((_e990.y < 276.8f) != (_e994.y < 272.4f)) && (_e999.x < (-164.7f + ((_e1003.y - 276.8f) * 1.386364f)))) {
                            let _e1012 = d_8;
                            d_8 = !(_e1012);
                        }
                        let _e1014 = P;
                        let _e1018 = P;
                        let _e1023 = P;
                        let _e1027 = P;
                        if (((_e1014.y < 270.4f) != (_e1018.y < 276.8f)) && (_e1023.x < (-159.9f + ((_e1027.y - 270.4f) * -0.75f)))) {
                            let _e1037 = d_8;
                            d_8 = !(_e1037);
                        }
                        let _e1039 = P;
                        let _e1043 = P;
                        let _e1048 = P;
                        let _e1052 = P;
                        if (((_e1039.y < 274.3f) != (_e1043.y < 270.4f)) && (_e1048.x < (-154.4f + ((_e1052.y - 274.3f) * 1.410256f)))) {
                            let _e1061 = d_8;
                            d_8 = !(_e1061);
                        }
                        let _e1063 = P;
                        let _e1067 = P;
                        let _e1072 = P;
                        let _e1076 = P;
                        if (((_e1063.y < 275.8f) != (_e1067.y < 274.3f)) && (_e1072.x < (-155.5f + ((_e1076.y - 275.8f) * -0.733333f)))) {
                            let _e1086 = d_8;
                            d_8 = !(_e1086);
                        }
                        let _e1088 = P;
                        let _e1092 = P;
                        let _e1097 = P;
                        let _e1101 = P;
                        if (((_e1088.y < 278.6f) != (_e1092.y < 275.8f)) && (_e1097.x < (-151.6f + ((_e1101.y - 278.6f) * 1.392857f)))) {
                            let _e1110 = d_8;
                            d_8 = !(_e1110);
                        }
                        let _e1112 = P;
                        let _e1116 = P;
                        let _e1121 = P;
                        let _e1125 = P;
                        if (((_e1112.y < 283.7f) != (_e1116.y < 278.6f)) && (_e1121.x < (-155.4f + ((_e1125.y - 283.7f) * -0.745098f)))) {
                            let _e1135 = d_8;
                            d_8 = !(_e1135);
                        }
                        let _e1137 = P;
                        let _e1141 = P;
                        let _e1146 = P;
                        let _e1150 = P;
                        if (((_e1137.y < 282.7f) != (_e1141.y < 283.7f)) && (_e1146.x < (-156.8f + ((_e1150.y - 282.7f) * 1.4f)))) {
                            let _e1159 = d_8;
                            d_8 = !(_e1159);
                        }
                        let _e1161 = P;
                        let _e1165 = P;
                        let _e1170 = P;
                        let _e1174 = P;
                        if (((_e1161.y < 292.2f) != (_e1165.y < 282.7f)) && (_e1170.x < (-164f + ((_e1174.y - 292.2f) * -0.757895f)))) {
                            let _e1184 = d_8;
                            d_8 = !(_e1184);
                        }
                        let _e1186 = P;
                        let _e1190 = P;
                        let _e1195 = P;
                        let _e1199 = P;
                        if (((_e1186.y < 289.9f) != (_e1190.y < 292.2f)) && (_e1195.x < (-167.1f + ((_e1199.y - 289.9f) * 1.347826f)))) {
                            let _e1208 = d_8;
                            d_8 = !(_e1208);
                        }
                        let _e1210 = P;
                        let _e1214 = P;
                        let _e1219 = P;
                        let _e1223 = P;
                        if (((_e1210.y < 283f) != (_e1214.y < 289.9f)) && (_e1219.x < (-176.6f + ((_e1223.y - 283f) * 1.376812f)))) {
                            let _e1232 = d_8;
                            d_8 = !(_e1232);
                        }
                        let _e1234 = P;
                        let _e1238 = P;
                        let _e1243 = P;
                        let _e1247 = P;
                        if (((_e1234.y < 288f) != (_e1238.y < 283f)) && (_e1243.x < (-180.2f + ((_e1247.y - 288f) * -0.72f)))) {
                            let _e1257 = d_8;
                            d_8 = !(_e1257);
                        }
                        let _e1259 = d_8;
                        if _e1259 {
                            discard;
                        }
                    }
                }
                let _e1260 = P;
                let _e1265 = P;
                let _e1271 = P;
                let _e1276 = P;
                if ((((_e1260.x > -200.4f) && (_e1265.x < -195.7f)) && (_e1271.y > 290.5f)) && (_e1276.y < 294.2f)) {
                    {
                        let _e1283 = P;
                        let _e1287 = P;
                        let _e1292 = P;
                        let _e1296 = P;
                        if (((_e1283.y < 294.2f) != (_e1287.y < 293.4f)) && (_e1292.x < (-196.3f + ((_e1296.y - 294.2f) * -0.75f)))) {
                            let _e1306 = d_9;
                            d_9 = !(_e1306);
                        }
                        let _e1308 = P;
                        let _e1312 = P;
                        let _e1317 = P;
                        let _e1321 = P;
                        if (((_e1308.y < 291.3f) != (_e1312.y < 294.2f)) && (_e1317.x < (-200.4f + ((_e1321.y - 291.3f) * 1.413793f)))) {
                            let _e1330 = d_9;
                            d_9 = !(_e1330);
                        }
                        let _e1332 = P;
                        let _e1336 = P;
                        let _e1341 = P;
                        let _e1345 = P;
                        if (((_e1332.y < 290.5f) != (_e1336.y < 291.3f)) && (_e1341.x < (-199.8f + ((_e1345.y - 290.5f) * -0.75f)))) {
                            let _e1355 = d_9;
                            d_9 = !(_e1355);
                        }
                        let _e1357 = P;
                        let _e1361 = P;
                        let _e1366 = P;
                        let _e1370 = P;
                        if (((_e1357.y < 293.4f) != (_e1361.y < 290.5f)) && (_e1366.x < (-195.7f + ((_e1370.y - 293.4f) * 1.413793f)))) {
                            let _e1379 = d_9;
                            d_9 = !(_e1379);
                        }
                        let _e1381 = d_9;
                        if _e1381 {
                            discard;
                        }
                    }
                }
                let _e1382 = P;
                let _e1387 = P;
                let _e1393 = P;
                let _e1398 = P;
                if ((((_e1382.x > -199.8f) && (_e1387.x < -174.8f)) && (_e1393.y > 282.6f)) && (_e1398.y < 308.4f)) {
                    {
                        let _e1405 = P;
                        let _e1409 = P;
                        let _e1414 = P;
                        let _e1418 = P;
                        if (((_e1405.y < 290.5f) != (_e1409.y < 293.4f)) && (_e1414.x < (-199.8f + ((_e1418.y - 290.5f) * 1.413793f)))) {
                            let _e1427 = d_10;
                            d_10 = !(_e1427);
                        }
                        let _e1429 = P;
                        let _e1433 = P;
                        let _e1438 = P;
                        let _e1442 = P;
                        if (((_e1429.y < 284.4f) != (_e1433.y < 290.5f)) && (_e1438.x < (-195.4f + ((_e1442.y - 284.4f) * -0.721311f)))) {
                            let _e1452 = d_10;
                            d_10 = !(_e1452);
                        }
                        let _e1454 = P;
                        let _e1458 = P;
                        let _e1463 = P;
                        let _e1467 = P;
                        if (((_e1454.y < 286.7f) != (_e1458.y < 284.4f)) && (_e1463.x < (-192.2f + ((_e1467.y - 286.7f) * 1.391304f)))) {
                            let _e1476 = d_10;
                            d_10 = !(_e1476);
                        }
                        let _e1478 = P;
                        let _e1482 = P;
                        let _e1487 = P;
                        let _e1491 = P;
                        if (((_e1478.y < 282.6f) != (_e1482.y < 286.7f)) && (_e1487.x < (-189.2f + ((_e1491.y - 282.6f) * -0.731707f)))) {
                            let _e1501 = d_10;
                            d_10 = !(_e1501);
                        }
                        let _e1503 = P;
                        let _e1507 = P;
                        let _e1512 = P;
                        let _e1516 = P;
                        if (((_e1503.y < 285.7f) != (_e1507.y < 282.6f)) && (_e1512.x < (-185f + ((_e1516.y - 285.7f) * 1.354839f)))) {
                            let _e1525 = d_10;
                            d_10 = !(_e1525);
                        }
                        let _e1527 = P;
                        let _e1531 = P;
                        let _e1536 = P;
                        let _e1540 = P;
                        if (((_e1527.y < 284.9f) != (_e1531.y < 285.7f)) && (_e1536.x < (-184.4f + ((_e1540.y - 284.9f) * -0.75f)))) {
                            let _e1550 = d_10;
                            d_10 = !(_e1550);
                        }
                        let _e1552 = P;
                        let _e1556 = P;
                        let _e1561 = P;
                        let _e1565 = P;
                        if (((_e1552.y < 288f) != (_e1556.y < 284.9f)) && (_e1561.x < (-180.2f + ((_e1565.y - 288f) * 1.354839f)))) {
                            let _e1574 = d_10;
                            d_10 = !(_e1574);
                        }
                        let _e1576 = P;
                        let _e1580 = P;
                        let _e1585 = P;
                        let _e1589 = P;
                        if (((_e1576.y < 293.6f) != (_e1580.y < 288f)) && (_e1585.x < (-184.3f + ((_e1589.y - 293.6f) * -0.732143f)))) {
                            let _e1599 = d_10;
                            d_10 = !(_e1599);
                        }
                        let _e1601 = P;
                        let _e1605 = P;
                        let _e1610 = P;
                        let _e1614 = P;
                        if (((_e1601.y < 298.2f) != (_e1605.y < 293.6f)) && (_e1610.x < (-178.3f + ((_e1614.y - 298.2f) * 1.304348f)))) {
                            let _e1623 = d_10;
                            d_10 = !(_e1623);
                        }
                        let _e1625 = P;
                        let _e1629 = P;
                        let _e1634 = P;
                        let _e1638 = P;
                        if (((_e1625.y < 297.6f) != (_e1629.y < 298.2f)) && (_e1634.x < (-178f + ((_e1638.y - 297.6f) * -0.5f)))) {
                            let _e1648 = d_10;
                            d_10 = !(_e1648);
                        }
                        let _e1650 = P;
                        let _e1654 = P;
                        let _e1659 = P;
                        let _e1663 = P;
                        if (((_e1650.y < 300f) != (_e1654.y < 297.6f)) && (_e1659.x < (-174.8f + ((_e1663.y - 300f) * 1.333333f)))) {
                            let _e1672 = d_10;
                            d_10 = !(_e1672);
                        }
                        let _e1674 = P;
                        let _e1678 = P;
                        let _e1683 = P;
                        let _e1687 = P;
                        if (((_e1674.y < 305f) != (_e1678.y < 300f)) && (_e1683.x < (-178.5f + ((_e1687.y - 305f) * -0.74f)))) {
                            let _e1697 = d_10;
                            d_10 = !(_e1697);
                        }
                        let _e1699 = P;
                        let _e1703 = P;
                        let _e1708 = P;
                        let _e1712 = P;
                        if (((_e1699.y < 303.3f) != (_e1703.y < 305f)) && (_e1708.x < (-181.2f + ((_e1712.y - 303.3f) * 1.588235f)))) {
                            let _e1721 = d_10;
                            d_10 = !(_e1721);
                        }
                        let _e1723 = P;
                        let _e1727 = P;
                        let _e1732 = P;
                        let _e1736 = P;
                        if (((_e1723.y < 308.4f) != (_e1727.y < 303.3f)) && (_e1732.x < (-184.9f + ((_e1736.y - 308.4f) * -0.72549f)))) {
                            let _e1746 = d_10;
                            d_10 = !(_e1746);
                        }
                        let _e1748 = P;
                        let _e1752 = P;
                        let _e1757 = P;
                        let _e1761 = P;
                        if (((_e1748.y < 304.9f) != (_e1752.y < 308.4f)) && (_e1757.x < (-189.7f + ((_e1761.y - 304.9f) * 1.371429f)))) {
                            let _e1770 = d_10;
                            d_10 = !(_e1770);
                        }
                        let _e1772 = P;
                        let _e1776 = P;
                        let _e1781 = P;
                        let _e1785 = P;
                        if (((_e1772.y < 304.3f) != (_e1776.y < 304.9f)) && (_e1781.x < (-189.3f + ((_e1785.y - 304.3f) * -0.666667f)))) {
                            let _e1795 = d_10;
                            d_10 = !(_e1795);
                        }
                        let _e1797 = P;
                        let _e1801 = P;
                        let _e1806 = P;
                        let _e1810 = P;
                        if (((_e1797.y < 300.9f) != (_e1801.y < 304.3f)) && (_e1806.x < (-194f + ((_e1810.y - 300.9f) * 1.382353f)))) {
                            let _e1819 = d_10;
                            d_10 = !(_e1819);
                        }
                        let _e1821 = P;
                        let _e1825 = P;
                        let _e1830 = P;
                        let _e1834 = P;
                        if (((_e1821.y < 296.9f) != (_e1825.y < 300.9f)) && (_e1830.x < (-190.9f + ((_e1834.y - 296.9f) * -0.775f)))) {
                            let _e1844 = d_10;
                            d_10 = !(_e1844);
                        }
                        let _e1846 = P;
                        let _e1850 = P;
                        let _e1855 = P;
                        let _e1859 = P;
                        if (((_e1846.y < 293.4f) != (_e1850.y < 296.9f)) && (_e1855.x < (-195.7f + ((_e1859.y - 293.4f) * 1.371429f)))) {
                            let _e1868 = d_10;
                            d_10 = !(_e1868);
                        }
                        let _e1870 = d_10;
                        if _e1870 {
                            discard;
                        }
                    }
                }
                let _e1871 = P;
                let _e1876 = P;
                let _e1882 = P;
                let _e1887 = P;
                if ((((_e1871.x > -223.5f) && (_e1876.x < -184.9f)) && (_e1882.y > 297.4f)) && (_e1887.y < 323.1f)) {
                    {
                        let _e1894 = P;
                        let _e1898 = P;
                        let _e1903 = P;
                        let _e1907 = P;
                        if (((_e1894.y < 314f) != (_e1898.y < 323.1f)) && (_e1903.x < (-210.5f + ((_e1907.y - 314f) * 1.384615f)))) {
                            let _e1916 = d_11;
                            d_11 = !(_e1916);
                        }
                        let _e1918 = P;
                        let _e1922 = P;
                        let _e1927 = P;
                        let _e1931 = P;
                        if (((_e1918.y < 318.9f) != (_e1922.y < 314f)) && (_e1927.x < (-214.2f + ((_e1931.y - 318.9f) * -0.755102f)))) {
                            let _e1941 = d_11;
                            d_11 = !(_e1941);
                        }
                        let _e1943 = P;
                        let _e1947 = P;
                        let _e1952 = P;
                        let _e1956 = P;
                        if (((_e1943.y < 315.7f) != (_e1947.y < 318.9f)) && (_e1952.x < (-218.7f + ((_e1956.y - 315.7f) * 1.40625f)))) {
                            let _e1965 = d_11;
                            d_11 = !(_e1965);
                        }
                        let _e1967 = P;
                        let _e1971 = P;
                        let _e1976 = P;
                        let _e1980 = P;
                        if (((_e1967.y < 316.6f) != (_e1971.y < 315.7f)) && (_e1976.x < (-219.3f + ((_e1980.y - 316.6f) * -0.666667f)))) {
                            let _e1990 = d_11;
                            d_11 = !(_e1990);
                        }
                        let _e1992 = P;
                        let _e1996 = P;
                        let _e2001 = P;
                        let _e2005 = P;
                        if (((_e1992.y < 313.5f) != (_e1996.y < 316.6f)) && (_e2001.x < (-223.5f + ((_e2005.y - 313.5f) * 1.354839f)))) {
                            let _e2014 = d_11;
                            d_11 = !(_e2014);
                        }
                        let _e2016 = P;
                        let _e2020 = P;
                        let _e2025 = P;
                        let _e2029 = P;
                        if (((_e2016.y < 307.1f) != (_e2020.y < 313.5f)) && (_e2025.x < (-218.9f + ((_e2029.y - 307.1f) * -0.71875f)))) {
                            let _e2039 = d_11;
                            d_11 = !(_e2039);
                        }
                        let _e2041 = P;
                        let _e2045 = P;
                        let _e2050 = P;
                        let _e2054 = P;
                        if (((_e2041.y < 307.4f) != (_e2045.y < 307.1f)) && (_e2050.x < (-218.5f + ((_e2054.y - 307.4f) * 1.333333f)))) {
                            let _e2063 = d_11;
                            d_11 = !(_e2063);
                        }
                        let _e2065 = P;
                        let _e2069 = P;
                        let _e2074 = P;
                        let _e2078 = P;
                        if (((_e2065.y < 302.9f) != (_e2069.y < 307.4f)) && (_e2074.x < (-214.9f + ((_e2078.y - 302.9f) * -0.8f)))) {
                            let _e2088 = d_11;
                            d_11 = !(_e2088);
                        }
                        let _e2090 = P;
                        let _e2094 = P;
                        let _e2099 = P;
                        let _e2103 = P;
                        if (((_e2090.y < 303f) != (_e2094.y < 302.9f)) && (_e2099.x < (-214.6f + ((_e2103.y - 303f) * 3f)))) {
                            let _e2112 = d_11;
                            d_11 = !(_e2112);
                        }
                        let _e2114 = P;
                        let _e2118 = P;
                        let _e2123 = P;
                        let _e2127 = P;
                        if (((_e2114.y < 297.4f) != (_e2118.y < 303f)) && (_e2123.x < (-210.4f + ((_e2127.y - 297.4f) * -0.75f)))) {
                            let _e2137 = d_11;
                            d_11 = !(_e2137);
                        }
                        let _e2139 = P;
                        let _e2143 = P;
                        let _e2148 = P;
                        let _e2152 = P;
                        if (((_e2139.y < 302.3f) != (_e2143.y < 297.4f)) && (_e2148.x < (-204f + ((_e2152.y - 302.3f) * 1.306122f)))) {
                            let _e2161 = d_11;
                            d_11 = !(_e2161);
                        }
                        let _e2163 = P;
                        let _e2167 = P;
                        let _e2172 = P;
                        let _e2176 = P;
                        if (((_e2163.y < 303.4f) != (_e2167.y < 302.3f)) && (_e2172.x < (-204.7f + ((_e2176.y - 303.4f) * -0.636364f)))) {
                            let _e2186 = d_11;
                            d_11 = !(_e2186);
                        }
                        let _e2188 = P;
                        let _e2192 = P;
                        let _e2197 = P;
                        let _e2201 = P;
                        if (((_e2188.y < 307.2f) != (_e2192.y < 303.4f)) && (_e2197.x < (-198.8f + ((_e2201.y - 307.2f) * 1.552632f)))) {
                            let _e2210 = d_11;
                            d_11 = !(_e2210);
                        }
                        let _e2212 = P;
                        let _e2216 = P;
                        let _e2221 = P;
                        let _e2225 = P;
                        if (((_e2212.y < 300.9f) != (_e2216.y < 307.2f)) && (_e2221.x < (-194f + ((_e2225.y - 300.9f) * -0.761905f)))) {
                            let _e2235 = d_11;
                            d_11 = !(_e2235);
                        }
                        let _e2237 = P;
                        let _e2241 = P;
                        let _e2246 = P;
                        let _e2250 = P;
                        if (((_e2237.y < 304.3f) != (_e2241.y < 300.9f)) && (_e2246.x < (-189.3f + ((_e2250.y - 304.3f) * 1.382353f)))) {
                            let _e2259 = d_11;
                            d_11 = !(_e2259);
                        }
                        let _e2261 = P;
                        let _e2265 = P;
                        let _e2270 = P;
                        let _e2274 = P;
                        if (((_e2261.y < 304.9f) != (_e2265.y < 304.3f)) && (_e2270.x < (-189.7f + ((_e2274.y - 304.9f) * -0.666667f)))) {
                            let _e2284 = d_11;
                            d_11 = !(_e2284);
                        }
                        let _e2286 = P;
                        let _e2290 = P;
                        let _e2295 = P;
                        let _e2299 = P;
                        if (((_e2286.y < 308.4f) != (_e2290.y < 304.9f)) && (_e2295.x < (-184.9f + ((_e2299.y - 308.4f) * 1.371429f)))) {
                            let _e2308 = d_11;
                            d_11 = !(_e2308);
                        }
                        let _e2310 = P;
                        let _e2314 = P;
                        let _e2319 = P;
                        let _e2323 = P;
                        if (((_e2310.y < 314.8f) != (_e2314.y < 308.4f)) && (_e2319.x < (-189.5f + ((_e2323.y - 314.8f) * -0.71875f)))) {
                            let _e2333 = d_11;
                            d_11 = !(_e2333);
                        }
                        let _e2335 = P;
                        let _e2339 = P;
                        let _e2344 = P;
                        let _e2348 = P;
                        if (((_e2335.y < 313.6f) != (_e2339.y < 314.8f)) && (_e2344.x < (-191f + ((_e2348.y - 313.6f) * 1.25f)))) {
                            let _e2357 = d_11;
                            d_11 = !(_e2357);
                        }
                        let _e2359 = P;
                        let _e2363 = P;
                        let _e2368 = P;
                        let _e2372 = P;
                        if (((_e2359.y < 323.1f) != (_e2363.y < 313.6f)) && (_e2368.x < (-197.9f + ((_e2372.y - 323.1f) * -0.726316f)))) {
                            let _e2382 = d_11;
                            d_11 = !(_e2382);
                        }
                        let _e2384 = d_11;
                        if _e2384 {
                            discard;
                        }
                    }
                }
                let _e2385 = P;
                let _e2390 = P;
                let _e2396 = P;
                let _e2401 = P;
                if ((((_e2385.x > -234.6f) && (_e2390.x < -209.1f)) && (_e2396.y > 313.5f)) && (_e2401.y < 345.2f)) {
                    {
                        let _e2408 = P;
                        let _e2412 = P;
                        let _e2417 = P;
                        let _e2421 = P;
                        if (((_e2408.y < 336.7f) != (_e2412.y < 340.1f)) && (_e2417.x < (-234.6f + ((_e2421.y - 336.7f) * 1.323529f)))) {
                            let _e2430 = d_12;
                            d_12 = !(_e2430);
                        }
                        let _e2432 = P;
                        let _e2436 = P;
                        let _e2441 = P;
                        let _e2445 = P;
                        if (((_e2432.y < 332.2f) != (_e2436.y < 336.7f)) && (_e2441.x < (-231.4f + ((_e2445.y - 332.2f) * -0.711111f)))) {
                            let _e2455 = d_12;
                            d_12 = !(_e2455);
                        }
                        let _e2457 = P;
                        let _e2461 = P;
                        let _e2466 = P;
                        let _e2470 = P;
                        if (((_e2457.y < 333.4f) != (_e2461.y < 332.2f)) && (_e2466.x < (-229.8f + ((_e2470.y - 333.4f) * 1.333333f)))) {
                            let _e2479 = d_12;
                            d_12 = !(_e2479);
                        }
                        let _e2481 = P;
                        let _e2485 = P;
                        let _e2490 = P;
                        let _e2494 = P;
                        if (((_e2481.y < 327.4f) != (_e2485.y < 333.4f)) && (_e2490.x < (-225.2f + ((_e2494.y - 327.4f) * -0.766667f)))) {
                            let _e2504 = d_12;
                            d_12 = !(_e2504);
                        }
                        let _e2506 = P;
                        let _e2510 = P;
                        let _e2515 = P;
                        let _e2519 = P;
                        if (((_e2506.y < 324.1f) != (_e2510.y < 327.4f)) && (_e2515.x < (-229.7f + ((_e2519.y - 324.1f) * 1.363636f)))) {
                            let _e2528 = d_12;
                            d_12 = !(_e2528);
                        }
                        let _e2530 = P;
                        let _e2534 = P;
                        let _e2539 = P;
                        let _e2543 = P;
                        if (((_e2530.y < 321f) != (_e2534.y < 324.1f)) && (_e2539.x < (-233.8f + ((_e2543.y - 321f) * 1.322581f)))) {
                            let _e2552 = d_12;
                            d_12 = !(_e2552);
                        }
                        let _e2554 = P;
                        let _e2558 = P;
                        let _e2563 = P;
                        let _e2567 = P;
                        if (((_e2554.y < 315f) != (_e2558.y < 321f)) && (_e2563.x < (-229.5f + ((_e2567.y - 315f) * -0.716667f)))) {
                            let _e2577 = d_12;
                            d_12 = !(_e2577);
                        }
                        let _e2579 = P;
                        let _e2583 = P;
                        let _e2588 = P;
                        let _e2592 = P;
                        if (((_e2579.y < 317.4f) != (_e2583.y < 315f)) && (_e2588.x < (-226.3f + ((_e2592.y - 317.4f) * 1.333333f)))) {
                            let _e2601 = d_12;
                            d_12 = !(_e2601);
                        }
                        let _e2603 = P;
                        let _e2607 = P;
                        let _e2612 = P;
                        let _e2616 = P;
                        if (((_e2603.y < 313.5f) != (_e2607.y < 317.4f)) && (_e2612.x < (-223.5f + ((_e2616.y - 313.5f) * -0.717949f)))) {
                            let _e2626 = d_12;
                            d_12 = !(_e2626);
                        }
                        let _e2628 = P;
                        let _e2632 = P;
                        let _e2637 = P;
                        let _e2641 = P;
                        if (((_e2628.y < 316.6f) != (_e2632.y < 313.5f)) && (_e2637.x < (-219.3f + ((_e2641.y - 316.6f) * 1.354839f)))) {
                            let _e2650 = d_12;
                            d_12 = !(_e2650);
                        }
                        let _e2652 = P;
                        let _e2656 = P;
                        let _e2661 = P;
                        let _e2665 = P;
                        if (((_e2652.y < 315.7f) != (_e2656.y < 316.6f)) && (_e2661.x < (-218.7f + ((_e2665.y - 315.7f) * -0.666667f)))) {
                            let _e2675 = d_12;
                            d_12 = !(_e2675);
                        }
                        let _e2677 = P;
                        let _e2681 = P;
                        let _e2686 = P;
                        let _e2690 = P;
                        if (((_e2677.y < 318.9f) != (_e2681.y < 315.7f)) && (_e2686.x < (-214.2f + ((_e2690.y - 318.9f) * 1.40625f)))) {
                            let _e2699 = d_12;
                            d_12 = !(_e2699);
                        }
                        let _e2701 = P;
                        let _e2705 = P;
                        let _e2710 = P;
                        let _e2714 = P;
                        if (((_e2701.y < 324.6f) != (_e2705.y < 318.9f)) && (_e2710.x < (-218.5f + ((_e2714.y - 324.6f) * -0.754386f)))) {
                            let _e2724 = d_12;
                            d_12 = !(_e2724);
                        }
                        let _e2726 = P;
                        let _e2730 = P;
                        let _e2735 = P;
                        let _e2739 = P;
                        if (((_e2726.y < 328.9f) != (_e2730.y < 324.6f)) && (_e2735.x < (-212.5f + ((_e2739.y - 328.9f) * 1.395349f)))) {
                            let _e2748 = d_12;
                            d_12 = !(_e2748);
                        }
                        let _e2750 = P;
                        let _e2754 = P;
                        let _e2759 = P;
                        let _e2763 = P;
                        if (((_e2750.y < 328.4f) != (_e2754.y < 328.9f)) && (_e2759.x < (-212.2f + ((_e2763.y - 328.4f) * -0.6f)))) {
                            let _e2773 = d_12;
                            d_12 = !(_e2773);
                        }
                        let _e2775 = P;
                        let _e2779 = P;
                        let _e2784 = P;
                        let _e2788 = P;
                        if (((_e2775.y < 330.8f) != (_e2779.y < 328.4f)) && (_e2784.x < (-209.1f + ((_e2788.y - 330.8f) * 1.291667f)))) {
                            let _e2797 = d_12;
                            d_12 = !(_e2797);
                        }
                        let _e2799 = P;
                        let _e2803 = P;
                        let _e2808 = P;
                        let _e2812 = P;
                        if (((_e2799.y < 335.9f) != (_e2803.y < 330.8f)) && (_e2808.x < (-212.8f + ((_e2812.y - 335.9f) * -0.72549f)))) {
                            let _e2822 = d_12;
                            d_12 = !(_e2822);
                        }
                        let _e2824 = P;
                        let _e2828 = P;
                        let _e2833 = P;
                        let _e2837 = P;
                        if (((_e2824.y < 334f) != (_e2828.y < 335.9f)) && (_e2833.x < (-215.5f + ((_e2837.y - 334f) * 1.421053f)))) {
                            let _e2846 = d_12;
                            d_12 = !(_e2846);
                        }
                        let _e2848 = P;
                        let _e2852 = P;
                        let _e2857 = P;
                        let _e2861 = P;
                        if (((_e2848.y < 345.2f) != (_e2852.y < 334f)) && (_e2857.x < (-223.3f + ((_e2861.y - 345.2f) * -0.696429f)))) {
                            let _e2871 = d_12;
                            d_12 = !(_e2871);
                        }
                        let _e2873 = P;
                        let _e2877 = P;
                        let _e2882 = P;
                        let _e2886 = P;
                        if (((_e2873.y < 340.1f) != (_e2877.y < 345.2f)) && (_e2882.x < (-230.1f + ((_e2886.y - 340.1f) * 1.333333f)))) {
                            let _e2895 = d_12;
                            d_12 = !(_e2895);
                        }
                        let _e2897 = d_12;
                        if _e2897 {
                            discard;
                        }
                    }
                }
                let _e2898 = P;
                let _e2903 = P;
                let _e2909 = P;
                let _e2914 = P;
                if ((((_e2898.x > -235.3f) && (_e2903.x < -230.1f)) && (_e2909.y > 336.7f)) && (_e2914.y < 341.1f)) {
                    {
                        let _e2921 = P;
                        let _e2925 = P;
                        let _e2930 = P;
                        let _e2934 = P;
                        if (((_e2921.y < 341.1f) != (_e2925.y < 340.1f)) && (_e2930.x < (-231f + ((_e2934.y - 341.1f) * -0.9f)))) {
                            let _e2944 = d_13;
                            d_13 = !(_e2944);
                        }
                        let _e2946 = P;
                        let _e2950 = P;
                        let _e2955 = P;
                        let _e2959 = P;
                        if (((_e2946.y < 337.8f) != (_e2950.y < 341.1f)) && (_e2955.x < (-235.3f + ((_e2959.y - 337.8f) * 1.30303f)))) {
                            let _e2968 = d_13;
                            d_13 = !(_e2968);
                        }
                        let _e2970 = P;
                        let _e2974 = P;
                        let _e2979 = P;
                        let _e2983 = P;
                        if (((_e2970.y < 336.7f) != (_e2974.y < 337.8f)) && (_e2979.x < (-234.6f + ((_e2983.y - 336.7f) * -0.636364f)))) {
                            let _e2993 = d_13;
                            d_13 = !(_e2993);
                        }
                        let _e2995 = P;
                        let _e2999 = P;
                        let _e3004 = P;
                        let _e3008 = P;
                        if (((_e2995.y < 340.1f) != (_e2999.y < 336.7f)) && (_e3004.x < (-230.1f + ((_e3008.y - 340.1f) * 1.323529f)))) {
                            let _e3017 = d_13;
                            d_13 = !(_e3017);
                        }
                        let _e3019 = d_13;
                        if _e3019 {
                            discard;
                        }
                    }
                }
                let _e3020 = P;
                let _e3025 = P;
                let _e3031 = P;
                let _e3036 = P;
                if ((((_e3020.x > -234.7f) && (_e3025.x < -229.7f)) && (_e3031.y > 321f)) && (_e3036.y < 325.2f)) {
                    {
                        let _e3043 = P;
                        let _e3047 = P;
                        let _e3052 = P;
                        let _e3056 = P;
                        if (((_e3043.y < 325.2f) != (_e3047.y < 324.1f)) && (_e3052.x < (-230.7f + ((_e3056.y - 325.2f) * -0.909091f)))) {
                            let _e3066 = d_14;
                            d_14 = !(_e3066);
                        }
                        let _e3068 = P;
                        let _e3072 = P;
                        let _e3077 = P;
                        let _e3081 = P;
                        if (((_e3068.y < 322.3f) != (_e3072.y < 325.2f)) && (_e3077.x < (-234.7f + ((_e3081.y - 322.3f) * 1.37931f)))) {
                            let _e3090 = d_14;
                            d_14 = !(_e3090);
                        }
                        let _e3092 = P;
                        let _e3096 = P;
                        let _e3101 = P;
                        let _e3105 = P;
                        if (((_e3092.y < 321f) != (_e3096.y < 322.3f)) && (_e3101.x < (-233.8f + ((_e3105.y - 321f) * -0.692308f)))) {
                            let _e3115 = d_14;
                            d_14 = !(_e3115);
                        }
                        let _e3117 = P;
                        let _e3121 = P;
                        let _e3126 = P;
                        let _e3130 = P;
                        if (((_e3117.y < 324.1f) != (_e3121.y < 321f)) && (_e3126.x < (-229.7f + ((_e3130.y - 324.1f) * 1.322581f)))) {
                            let _e3139 = d_14;
                            d_14 = !(_e3139);
                        }
                        let _e3141 = d_14;
                        if _e3141 {
                            discard;
                        }
                    }
                }
            }
        }
    }
    let _e3142 = vMapUv;
    let _e3143 = textureSample(tx_map, SC, _e3142);
    kr = _e3143.xyz;
    let _e3146 = kr;
    let _e3148 = kr;
    let _e3150 = kr;
    if (max(_e3146.x, (_e3148.y - _e3150.z)) < 0.5f) {
        {
            let _e3156 = vW;
            let _e3160 = textureSample(tx_tNoise, SR, (_e3156.xz * 0.11f));
            let _e3167 = vW;
            let _e3171 = textureSample(tx_tNoise, SR, (_e3167.xz * 0.9f));
            let _e3179 = vW;
            let _e3183 = textureSample(tx_tNoise, SR, (_e3179.xz * 5.7f));
            du = ((((_e3160.xy - vec2(0.5f)) * 1.5f) + ((_e3171.xy - vec2(0.5f)) * 0.7f)) + ((_e3183.xy - vec2(0.5f)) * 0.75f));
            let _e3192 = vMapUv;
            let _e3193 = du;
            let _e3198 = textureSample(tx_map, SC, (_e3192 + (_e3193 / vec2(200f))));
            ks = _e3198.xyz;
            let _e3201 = ks;
            let _e3203 = ks;
            let _e3205 = ks;
            if (max(_e3201.x, (_e3203.y - _e3205.z)) < 0.35f) {
                let _e3211 = ks;
                kr = _e3211;
            }
        }
    }
    let _e3212 = vMapUv;
    let _e3214 = fwidth(_e3212.x);
    e_1 = clamp((_e3214 * 300f), 0.02f, 0.4f);
    let _e3224 = e_1;
    let _e3231 = e_1;
    let _e3235 = kr;
    k_6 = smoothstep(vec3((0.4f - (_e3224 * 0.4f))), vec3((0.6f + (_e3231 * 0.4f))), _e3235);
    let _e3241 = k_6;
    i_8 = (vec3(1f) - _e3241);
    let _e3245 = vW;
    p_17 = _e3245.xz;
    let _e3248 = p_17;
    let _e3251 = textureSample(tx_tNoise, SR, (_e3248 * 0.0125f));
    a_5 = _e3251;
    let _e3253 = p_17;
    let _e3256 = textureSample(tx_tNoise, SR, (_e3253 * 0.11f));
    b_3 = _e3256;
    let _e3258 = p_17;
    let _e3261 = textureSample(tx_tNoise, SR, (_e3258 * 0.9f));
    c_4 = _e3261;
    let _e3265 = b_3;
    let _e3269 = a_5;
    mx = smoothstep(0.4f, 0.62f, ((_e3265.y * 0.6f) + (_e3269.x * 0.4f)));
    let _e3276 = i_8;
    let _e3278 = i_8;
    let _e3281 = i_8;
    wSoil = ((_e3276.x * _e3278.y) * _e3281.z);
    let _e3285 = k_6;
    let _e3287 = i_8;
    let _e3290 = i_8;
    wRoad = ((_e3285.x * _e3287.y) * _e3290.z);
    let _e3294 = i_8;
    let _e3296 = k_6;
    let _e3299 = i_8;
    wPave = ((_e3294.x * _e3296.y) * _e3299.z);
    let _e3303 = i_8;
    let _e3305 = i_8;
    let _e3308 = k_6;
    wGrass = ((_e3303.x * _e3305.y) * _e3308.z);
    let _e3312 = k_6;
    let _e3314 = k_6;
    let _e3317 = i_8;
    wLine = ((_e3312.x * _e3314.y) * _e3317.z);
    let _e3321 = k_6;
    let _e3323 = i_8;
    let _e3326 = k_6;
    wBike = ((_e3321.x * _e3323.y) * _e3326.z);
    let _e3330 = i_8;
    let _e3332 = k_6;
    let _e3335 = k_6;
    wSand = ((_e3330.x * _e3332.y) * _e3335.z);
    let _e3339 = k_6;
    let _e3341 = k_6;
    let _e3344 = k_6;
    wStone = ((_e3339.x * _e3341.y) * _e3344.z);
    let _e3349 = vD;
    dentro = step(0.5f, _e3349.z);
    let _e3354 = dentro;
    let _e3357 = vD;
    let _e3364 = vD;
    borde = (((1f - _e3354) * step(0.02f, _e3357.y)) * (1f - smoothstep(3.4f, 3.6f, _e3364.x)));
    let _e3370 = dentro;
    if (_e3370 > 0.5f) {
        {
            wStone = 0f;
            wSand = 0f;
            wBike = 0f;
            wLine = 0f;
            wGrass = 0f;
            wPave = 0f;
            wSoil = 0f;
            wRoad = 1f;
        }
    } else {
        {
            let _e3375 = wRoad;
            let _e3376 = borde;
            w_2 = (_e3375 * _e3376);
            let _e3379 = wRoad;
            let _e3380 = w_2;
            wRoad = (_e3379 - _e3380);
            let _e3382 = wPave;
            let _e3383 = w_2;
            wPave = (_e3382 + _e3383);
            let _e3385 = wLine;
            let _e3386 = borde;
            let _e3389 = vD;
            w_2 = (_e3385 * max(_e3386, (1f - step(0.4f, _e3389.y))));
            let _e3395 = wLine;
            let _e3396 = w_2;
            wLine = (_e3395 - _e3396);
            let _e3398 = vD;
            if (_e3398.y < 0.4f) {
                let _e3402 = wRoad;
                let _e3403 = w_2;
                wRoad = (_e3402 + _e3403);
            } else {
                let _e3405 = wPave;
                let _e3406 = w_2;
                wPave = (_e3405 + _e3406);
            }
            let _e3411 = vD;
            let _e3416 = vD;
            w_2 = ((1f - smoothstep(0.16f, 0.2f, _e3411.x)) * step(0.02f, _e3416.y));
            let _e3420 = wPave;
            let _e3422 = w_2;
            wPave = mix(_e3420, 1f, _e3422);
            let _e3424 = wSoil;
            let _e3426 = w_2;
            wSoil = (_e3424 * (1f - _e3426));
            let _e3429 = wGrass;
            let _e3431 = w_2;
            wGrass = (_e3429 * (1f - _e3431));
            let _e3434 = wSand;
            let _e3436 = w_2;
            wSand = (_e3434 * (1f - _e3436));
            let _e3439 = wBike;
            let _e3441 = w_2;
            wBike = (_e3439 * (1f - _e3441));
            let _e3444 = wStone;
            let _e3446 = w_2;
            wStone = (_e3444 * (1f - _e3446));
            let _e3449 = wRoad;
            let _e3451 = w_2;
            wRoad = (_e3449 * (1f - _e3451));
        }
    }
    let _e3454 = p_17;
    let _e3465 = textureSample(tx_tCamC, SC, ((_e3454 - vec2<f32>(-3600f, -2400f)) / vec2<f32>(6400f, 5200f)));
    cc_2 = _e3465;
    let _e3469 = cc_2;
    kc = smoothstep(0.15f, 0.85f, _e3469.w);
    let _e3473 = wSoil;
    let _e3474 = wGrass;
    let _e3476 = kc;
    wCam = ((_e3473 + _e3474) * _e3476);
    let _e3479 = wSoil;
    let _e3481 = kc;
    wSoil = (_e3479 * (1f - _e3481));
    let _e3484 = wGrass;
    let _e3486 = kc;
    wGrass = (_e3484 * (1f - _e3486));
    let _e3491 = a_5;
    let _e3495 = b_3;
    dry = smoothstep(0.36f, 0.7f, ((_e3491.x * 0.7f) + (_e3495.y * 0.3f)));
    {
        let _e3504 = p_17;
        cq = ((_e3504 - vec2<f32>(-1440f, -492f)) / vec2<f32>(2012f, 1352f));
        let _e3516 = cq;
        let _e3520 = cq;
        let _e3525 = cq;
        let _e3530 = cq;
        if ((((_e3516.x > 0f) && (_e3520.y > 0f)) && (_e3525.x < 1f)) && (_e3530.y < 1f)) {
            {
                let _e3535 = cq;
                let _e3542 = textureLoad(tx_tCaI, vec2<i32>((_e3535 * vec2<f32>(2012f, 1352f))), 0i);
                ci = floor(((_e3542 * 255f) + vec4(0.5f)));
                let _e3550 = ci;
                let _e3552 = ci;
                let _e3557 = p_17;
                let _e3558 = caS_s1_((_e3550.x + (_e3552.y * 256f)), _e3557);
                A_2 = _e3558;
                let _e3560 = ci;
                let _e3562 = ci;
                let _e3567 = p_17;
                let _e3568 = caS_s2_((_e3560.z + (_e3562.w * 256f)), _e3567);
                B_2 = _e3568;
                let _e3570 = w2_;
                let _e3571 = w1_;
                if (_e3570 < _e3571) {
                    {
                        let _e3573 = A_2;
                        t_2 = _e3573;
                        let _e3575 = B_2;
                        A_2 = _e3575;
                        let _e3576 = t_2;
                        B_2 = _e3576;
                        let _e3577 = s1_;
                        e_2 = _e3577;
                        let _e3579 = s2_;
                        s1_ = _e3579;
                        let _e3580 = e_2;
                        s2_ = _e3580;
                        let _e3581 = o1_;
                        e_2 = _e3581;
                        let _e3582 = o2_;
                        o1_ = _e3582;
                        let _e3583 = e_2;
                        o2_ = _e3583;
                        let _e3584 = w1_;
                        e_2 = _e3584;
                        let _e3585 = w2_;
                        w1_ = _e3585;
                        let _e3586 = e_2;
                        w2_ = _e3586;
                    }
                }
                let _e3587 = A_2;
                let _e3592 = w1_;
                let _e3596 = B_2;
                let _e3601 = w2_;
                if (((_e3587.z < -0.5f) && (_e3592 < 0f)) || ((_e3596.z < -0.5f) && (_e3601 < 0f))) {
                    B_2.z = 0f;
                    A_2.z = 0f;
                }
                let _e3609 = A_2;
                let _e3613 = A_2;
                let _e3618 = w1_;
                if (((_e3609.z > 0.2f) && (_e3613.z < 0.5f)) && (_e3618 < 14f)) {
                    {
                        let _e3622 = wPave;
                        let _e3623 = wRoad;
                        let _e3628 = w1_;
                        let _e3633 = dentro;
                        e_3 = (((_e3622 + _e3623) * (1f - smoothstep(11f, 13.9f, _e3628))) * (1f - _e3633));
                        let _e3637 = e_3;
                        let _e3638 = wPave;
                        let _e3639 = wRoad;
                        e_3 = min(_e3637, (_e3638 + _e3639));
                        let _e3642 = wStone;
                        let _e3643 = e_3;
                        wStone = (_e3642 + _e3643);
                        let _e3646 = e_3;
                        let _e3647 = e_3;
                        let _e3648 = wPave;
                        let _e3649 = wRoad;
                        k_7 = (1f - (_e3646 / max(_e3647, ((_e3648 + _e3649) + 0.0001f))));
                        let _e3657 = wPave;
                        let _e3658 = k_7;
                        wPave = (_e3657 * _e3658);
                        let _e3660 = wRoad;
                        let _e3661 = k_7;
                        wRoad = (_e3660 * _e3661);
                    }
                }
                let _e3663 = A_2;
                let _e3667 = A_2;
                let _e3671 = A_2;
                let _e3677 = B_2;
                let _e3682 = B_2;
                let _e3687 = wRoad;
                if (((((_e3663.z < 0.5f) && ((_e3667.z < 0.05f) || (_e3671.z > 0.15f))) && (_e3677.z > 7.5f)) && (_e3682.z < 8.5f)) && (_e3687 > 0.4f)) {
                    {
                        let _e3691 = B_2;
                        A_2 = _e3691;
                        let _e3692 = s2_;
                        s1_ = _e3692;
                        let _e3693 = o2_;
                        o1_ = _e3693;
                        let _e3694 = w2_;
                        w1_ = _e3694;
                    }
                }
                let _e3695 = A_2;
                let _e3699 = A_2;
                let _e3704 = w1_;
                if (((_e3695.z > 7.5f) && (_e3699.z < 8.5f)) && (_e3704 < 5f)) {
                    {
                        let _e3708 = p_17;
                        let _e3710 = fwidth(_e3708.x);
                        let _e3711 = p_17;
                        let _e3713 = fwidth(_e3711.y);
                        fw_2 = max(_e3710, _e3713);
                        let _e3718 = fw_2;
                        lej = smoothstep(0.1f, 0.45f, _e3718);
                        let _e3724 = fw_2;
                        cer_1 = (1f - smoothstep(0.03f, 0.14f, _e3724));
                        let _e3731 = w1_;
                        fu = (1f - smoothstep(4.2f, 5f, _e3731));
                        let _e3735 = wRoad;
                        let _e3736 = fu;
                        Wr = (_e3735 * _e3736);
                        let _e3739 = wPave;
                        let _e3740 = fu;
                        Wp = (_e3739 * _e3740);
                        let _e3743 = s1_;
                        s_2 = _e3743;
                        let _e3745 = o1_;
                        o = _e3745;
                        let _e3747 = o;
                        let _e3749 = A_2;
                        let _e3757 = s_2;
                        k_8 = min((abs(((abs(_e3747) - _e3749.w) + 0.55f)) - 0.2f), ((abs((fract((_e3757 / 13f)) - 0.5f)) * 13f) - 0.26f));
                        let _e3770 = p_17;
                        let _e3773 = textureSample(tx_tNoise, SR, (_e3770 * 3.1f));
                        g3_ = _e3773;
                        let _e3777 = k_8;
                        if (_e3777 < 0f) {
                            {
                                let _e3780 = o;
                                let _e3782 = A_2;
                                if (abs(((abs(_e3780) - _e3782.w) + 0.55f)) < 0.2f) {
                                    let _e3790 = s_2;
                                    local_10 = _e3790;
                                } else {
                                    let _e3791 = o;
                                    local_10 = _e3791;
                                }
                                let _e3793 = local_10;
                                let _e3797 = caL(_e3793, 0.26f, 0.6f, 2f);
                                L_3 = _e3797;
                                let _e3799 = L_3;
                                let _e3801 = k_8;
                                L_3.x = min(_e3799.x, -(_e3801));
                                let _e3810 = L_3;
                                c1_ = (vec3<f32>(0.235f, 0.24f, 0.245f) * (0.86f + (0.26f * _e3810.y)));
                            }
                        } else {
                            {
                                let _e3815 = s_2;
                                f_7 = floor((_e3815 / 0.105f));
                                let _e3820 = o;
                                let _e3824 = f_7;
                                u_6 = ((_e3820 / 0.21f) + (0.5f * (_e3824 - (floor((_e3824 / 2f)) * 2f))));
                                let _e3833 = u_6;
                                i_9 = floor(_e3833);
                                let _e3836 = s_2;
                                let _e3837 = f_7;
                                y_3 = (_e3836 - (_e3837 * 0.105f));
                                let _e3842 = i_9;
                                let _e3843 = f_7;
                                let _e3845 = caH(vec2<f32>(_e3842, _e3843));
                                z = _e3845;
                                let _e3847 = u_6;
                                let _e3848 = i_9;
                                let _e3850 = i_9;
                                let _e3853 = u_6;
                                let _e3858 = y_3;
                                let _e3860 = y_3;
                                let _e3864 = z;
                                L_3 = vec2<f32>(min((min((_e3847 - _e3848), ((_e3850 + 1f) - _e3853)) * 0.21f), min(_e3858, (0.105f - _e3860))), _e3864);
                                let _e3872 = z;
                                c1_ = (vec3<f32>(0.3f, 0.284f, 0.258f) * (0.84f + (0.32f * _e3872)));
                            }
                        }
                        let _e3876 = L_3;
                        let _e3879 = fw_2;
                        let _e3880 = caJ(_e3876.x, 0.003f, _e3879);
                        j1_ = (_e3880 * 0.8f);
                        let _e3884 = c1_;
                        let _e3887 = g3_;
                        let _e3893 = b_3;
                        let _e3902 = a_5;
                        let _e3906 = b_3;
                        let _e3917 = j1_;
                        let _e3920 = lej;
                        c1_ = (_e3884 * ((((0.8f + (0.4f * _e3887.w)) * (0.88f + (0.24f * _e3893.x))) * (1f - (0.18f * smoothstep(0.42f, 0.66f, ((_e3902.y * 0.55f) + (_e3906.x * 0.5f)))))) * (1f - ((0.5f * _e3917) * (1f - _e3920)))));
                        let _e3926 = s_2;
                        let _e3927 = o;
                        let _e3930 = caL(_e3926, _e3927, 0.4f, 3f);
                        M = _e3930;
                        let _e3932 = M;
                        let _e3935 = fw_2;
                        let _e3936 = caJ(_e3932.x, 0.0035f, _e3935);
                        j2_2 = _e3936;
                        let _e3944 = M;
                        let _e3951 = g3_;
                        let _e3958 = b_3;
                        let _e3967 = a_5;
                        let _e3971 = b_3;
                        let _e3982 = j2_2;
                        let _e3985 = lej;
                        c2_ = (((((vec3<f32>(0.425f, 0.418f, 0.4f) * (0.88f + (0.22f * _e3944.y))) * (0.84f + (0.32f * _e3951.w))) * (0.9f + (0.2f * _e3958.x))) * (1f - (0.14f * smoothstep(0.42f, 0.66f, ((_e3967.y * 0.55f) + (_e3971.x * 0.5f)))))) * (1f - ((0.5f * _e3982) * (1f - _e3985))));
                        let _e3991 = gA;
                        let _e3992 = c1_;
                        let _e3993 = Wr;
                        let _e3995 = c2_;
                        let _e3996 = Wp;
                        gA = (_e3991 + ((_e3992 * _e3993) + (_e3995 * _e3996)));
                        let _e4000 = gB;
                        let _e4001 = g3_;
                        let _e4009 = cer_1;
                        let _e4010 = ((-((_e4001.xy - vec2(0.5f))) * 0.1f) * _e4009);
                        let _e4013 = j1_;
                        let _e4019 = Wr;
                        let _e4021 = g3_;
                        let _e4029 = cer_1;
                        let _e4030 = ((-((_e4021.xy - vec2(0.5f))) * 0.08f) * _e4029);
                        let _e4033 = j2_2;
                        let _e4039 = Wp;
                        gB = (_e4000 + ((vec3<f32>(_e4010.x, _e4010.y, (0.72f + (0.1f * _e4013))) * _e4019) + (vec3<f32>(_e4030.x, _e4030.y, (0.66f + (0.1f * _e4033))) * _e4039)));
                        let _e4043 = Wr;
                        let _e4044 = Wp;
                        cascoR = (_e4043 + _e4044);
                        let _e4046 = wRoad;
                        let _e4047 = Wr;
                        wRoad = (_e4046 - _e4047);
                        let _e4049 = wPave;
                        let _e4050 = Wp;
                        wPave = (_e4049 - _e4050);
                    }
                }
                let _e4052 = A_2;
                let _e4056 = w1_;
                if ((_e4052.z > 8.5f) && (_e4056 < 4.5f)) {
                    {
                        let _e4060 = p_17;
                        let _e4062 = fwidth(_e4060.x);
                        let _e4063 = p_17;
                        let _e4065 = fwidth(_e4063.y);
                        fw_3 = max(_e4062, _e4065);
                        let _e4070 = fw_3;
                        lej_1 = smoothstep(0.1f, 0.45f, _e4070);
                        let _e4076 = fw_3;
                        cer_2 = (1f - smoothstep(0.03f, 0.14f, _e4076));
                        let _e4082 = kr;
                        let _e4084 = kr;
                        a2_ = smoothstep(0.45f, 0.85f, (_e4082.x + _e4084.y));
                        let _e4092 = w1_;
                        let _e4093 = b_3;
                        fu_1 = (1f - smoothstep(3.2f, 4.4f, (_e4092 + ((_e4093.y - 0.5f) * 1.6f))));
                        let _e4103 = wRoad;
                        let _e4104 = wPave;
                        let _e4106 = wBike;
                        let _e4108 = wSoil;
                        let _e4109 = wLine;
                        let _e4111 = wGrass;
                        let _e4113 = wCam;
                        let _e4115 = a2_;
                        let _e4118 = fu_1;
                        W = ((((_e4103 + _e4104) + _e4106) + ((((_e4108 + _e4109) + _e4111) + _e4113) * _e4115)) * _e4118);
                        let _e4123 = s1_;
                        let _e4124 = P_1;
                        f_8 = floor((_e4123 / _e4124));
                        let _e4128 = f_8;
                        let _e4129 = A_2;
                        let _e4135 = caH(vec2<f32>(_e4128, floor((_e4129.x * 57f))));
                        h_4 = _e4135;
                        let _e4137 = h_4;
                        if (_e4137 > 0.35f) {
                            let _e4141 = o1_;
                            let _e4142 = h_4;
                            local_11 = step(0f, (_e4141 + ((_e4142 - 0.5f) * 1.2f)));
                        } else {
                            local_11 = 0f;
                        }
                        let _e4151 = local_11;
                        lado = _e4151;
                        let _e4153 = p_17;
                        let _e4156 = textureSample(tx_tNoise, SR, (_e4153 * 3.1f));
                        g3_1 = _e4156;
                        let _e4158 = p_17;
                        let _e4161 = h_4;
                        let _e4164 = textureSample(tx_tNoise, SR, ((_e4158 * 0.31f) + vec2(_e4161)));
                        g4_ = _e4164;
                        let _e4166 = s1_;
                        let _e4167 = P_1;
                        let _e4173 = P_1;
                        js = (abs((fract((_e4166 / _e4167)) - 0.5f)) * _e4173);
                        let _e4176 = P_1;
                        let _e4179 = js;
                        k_9 = ((_e4176 * 0.5f) - _e4179);
                        let _e4182 = h_4;
                        if (_e4182 > 0.35f) {
                            let _e4185 = k_9;
                            let _e4186 = o1_;
                            let _e4187 = h_4;
                            k_9 = min(_e4185, abs((_e4186 + ((_e4187 - 0.5f) * 1.2f))));
                        }
                        let _e4198 = fw_3;
                        let _e4200 = k_9;
                        let _e4201 = c_4;
                        let _e4211 = lej_1;
                        j_5 = ((1f - smoothstep(0.003f, (0.007f + _e4198), (_e4200 + ((_e4201.x - 0.5f) * 0.012f)))) * (1f - _e4211));
                        let _e4215 = f_8;
                        let _e4218 = lado;
                        let _e4222 = caH(vec2<f32>((_e4215 + 7f), (_e4218 + 3f)));
                        z_1 = _e4222;
                        let _e4224 = g4_;
                        let _e4231 = c_4;
                        let _e4239 = b_3;
                        gr = (((abs((_e4224.x - 0.5f)) * 2f) + (abs((_e4231.z - 0.5f)) * 0.3f)) + (abs((_e4239.w - 0.5f)) * 0.5f));
                        let _e4251 = fw_3;
                        let _e4255 = gr;
                        let _e4258 = cer_2;
                        let _e4261 = z_1;
                        gri_1 = (((1f - smoothstep(0.008f, (0.022f + (_e4251 * 0.5f)), _e4255)) * _e4258) * step(0.3f, _e4261));
                        let _e4273 = z_1;
                        let _e4278 = g3_1;
                        let _e4285 = b_3;
                        col_1 = ((mix(vec3<f32>(0.375f, 0.352f, 0.3f), vec3<f32>(0.475f, 0.44f, 0.365f), vec3(_e4273)) * (0.8f + (0.3f * _e4278.w))) * (0.86f + (0.28f * _e4285.x)));
                        let _e4291 = col_1;
                        let _e4298 = g3_1;
                        let _e4305 = p_17;
                        let _e4311 = textureSample(tx_tNoise, SR, ((_e4305 * 0.043f) + vec2(0.21f)));
                        col_1 = mix(_e4291, (vec3<f32>(0.3f, 0.292f, 0.268f) * (0.8f + (0.35f * _e4298.w))), vec3((smoothstep(0.6f, 0.64f, _e4311.y) * 0.75f)));
                        let _e4318 = col_1;
                        let _e4323 = a_5;
                        let _e4327 = b_3;
                        col_1 = (_e4318 * (1f - (0.26f * smoothstep(0.42f, 0.7f, ((_e4323.y * 0.5f) + (_e4327.x * 0.5f))))));
                        let _e4336 = col_1;
                        let _e4342 = o1_;
                        let _e4350 = b_3;
                        col_1 = (_e4336 * (1f - ((0.17f * (1f - smoothstep(0f, 0.55f, abs((abs(_e4342) - 1.05f))))) * _e4350.y)));
                        let _e4358 = w1_;
                        let _e4359 = b_3;
                        ori = smoothstep(-0.6f, 2.6f, (_e4358 + ((_e4359.z - 0.5f) * 2f)));
                        let _e4368 = col_1;
                        let _e4375 = g3_1;
                        let _e4380 = ori;
                        let _e4383 = c_4;
                        let _e4387 = b_3;
                        col_1 = mix(_e4368, (vec3<f32>(0.205f, 0.176f, 0.13f) * (0.7f + (0.6f * _e4375.w))), vec3(((_e4380 * smoothstep(0.4f, 0.62f, ((_e4383.y * 0.5f) + (_e4387.y * 0.5f)))) * 0.65f)));
                        let _e4398 = col_1;
                        let _e4401 = j_5;
                        col_1 = (_e4398 * (1f - (0.42f * _e4401)));
                        let _e4405 = col_1;
                        let _e4408 = gri_1;
                        col_1 = (_e4405 * (1f - (0.55f * _e4408)));
                        let _e4412 = gA;
                        let _e4413 = col_1;
                        let _e4414 = W;
                        gA = (_e4412 + (_e4413 * _e4414));
                        let _e4417 = gB;
                        let _e4418 = g3_1;
                        let _e4426 = cer_2;
                        let _e4427 = ((-((_e4418.xy - vec2(0.5f))) * 0.14f) * _e4426);
                        let _e4430 = j_5;
                        let _e4436 = W;
                        gB = (_e4417 + (vec3<f32>(_e4427.x, _e4427.y, (0.8f + (0.08f * _e4430))) * _e4436));
                        let _e4439 = W;
                        cascoH = _e4439;
                        let _e4440 = wRoad;
                        let _e4442 = fu_1;
                        wRoad = (_e4440 * (1f - _e4442));
                        let _e4445 = wPave;
                        let _e4447 = fu_1;
                        wPave = (_e4445 * (1f - _e4447));
                        let _e4450 = wBike;
                        let _e4452 = fu_1;
                        wBike = (_e4450 * (1f - _e4452));
                        let _e4456 = a2_;
                        let _e4457 = fu_1;
                        a2_ = (1f - (_e4456 * _e4457));
                        let _e4460 = wSoil;
                        let _e4461 = a2_;
                        wSoil = (_e4460 * _e4461);
                        let _e4463 = wLine;
                        let _e4464 = a2_;
                        wLine = (_e4463 * _e4464);
                        let _e4466 = wGrass;
                        let _e4467 = a2_;
                        wGrass = (_e4466 * _e4467);
                        let _e4469 = wCam;
                        let _e4470 = a2_;
                        wCam = (_e4469 * _e4470);
                    }
                }
                let _e4472 = wPave;
                let _e4473 = wStone;
                let _e4475 = wRoad;
                let _e4477 = wSoil;
                let _e4479 = wLine;
                let _e4482 = A_2;
                let _e4486 = A_2;
                let _e4494 = w1_;
                let _e4498 = A_2;
                if (_e4498.z > 6.5f) {
                    local_12 = 1f;
                } else {
                    let _e4504 = dentro;
                    local_12 = (1f - _e4504);
                }
                let _e4507 = local_12;
                W_1 = ((((((((_e4472 + _e4473) + _e4475) + _e4477) + _e4479) * step(0.5f, _e4482.z)) * step(_e4486.z, 7.5f)) * (1f - smoothstep(3.6f, 3.9f, _e4494))) * _e4507);
                let _e4510 = W_1;
                if (_e4510 > 0.01f) {
                    {
                        let _e4513 = p_17;
                        let _e4515 = fwidth(_e4513.x);
                        let _e4516 = p_17;
                        let _e4518 = fwidth(_e4516.y);
                        fw_4 = max(_e4515, _e4518);
                        let _e4523 = fw_4;
                        lej_2 = smoothstep(0.1f, 0.45f, _e4523);
                        let _e4529 = fw_4;
                        cer_3 = (1f - smoothstep(0.03f, 0.14f, _e4529));
                        let _e4535 = b_3;
                        jt = (0.0032f + (0.0035f * _e4535.y));
                        let _e4540 = s1_;
                        let _e4541 = c_4;
                        s_3 = (_e4540 + ((_e4541.x - 0.5f) * 0.015f));
                        let _e4549 = o1_;
                        let _e4550 = c_4;
                        o_1 = (_e4549 + ((_e4550.y - 0.5f) * 0.015f));
                        let _e4558 = A_2;
                        h_5 = _e4558.w;
                        let _e4567 = p_17;
                        let _e4570 = textureSample(tx_tNoise, SR, (_e4567 * 3.1f));
                        g3_2 = _e4570;
                        let _e4590 = A_2;
                        let _e4594 = A_2;
                        let _e4599 = A_2;
                        let _e4603 = o_1;
                        canto = (((_e4590.z > 2.5f) && (_e4594.z < 4.5f)) && ((_e4599.z < 3.5f) || (abs(_e4603) > 0.45f)));
                        let _e4610 = canto;
                        if _e4610 {
                            {
                                let _e4613 = s_3;
                                let _e4614 = P_2;
                                let _e4620 = P_2;
                                f_9 = (abs((fract((_e4613 / _e4614)) - 0.5f)) * _e4620);
                                let _e4623 = A_2;
                                if (_e4623.z < 3.5f) {
                                    let _e4627 = P_2;
                                    let _e4630 = f_9;
                                    let _e4635 = o_1;
                                    local_13 = min((((_e4627 * 0.5f) - _e4630) - 0.16f), (1.12f - abs(_e4635)));
                                } else {
                                    local_13 = 9f;
                                }
                                let _e4641 = local_13;
                                cin = _e4641;
                                let _e4643 = cin;
                                if (_e4643 < 0f) {
                                    {
                                        let _e4646 = cin;
                                        let _e4647 = P_2;
                                        let _e4650 = f_9;
                                        if (_e4646 < (((_e4647 * 0.5f) - _e4650) - 0.161f)) {
                                            let _e4655 = s_3;
                                            local_14 = _e4655;
                                        } else {
                                            let _e4656 = o_1;
                                            local_14 = _e4656;
                                        }
                                        let _e4658 = local_14;
                                        let _e4661 = s_3;
                                        let _e4662 = P_2;
                                        let _e4665 = caL(_e4658, 0.16f, 0.4f, floor((_e4661 / _e4662)));
                                        L_4 = _e4665;
                                        let _e4667 = L_4;
                                        let _e4669 = cin;
                                        L_4.x = min(_e4667.x, abs(_e4669));
                                        let _e4678 = L_4;
                                        col_2 = (vec3<f32>(0.265f, 0.255f, 0.24f) * (0.84f + (0.3f * _e4678.y)));
                                        let _e4683 = L_4;
                                        let _e4685 = jt;
                                        let _e4686 = fw_4;
                                        let _e4687 = caJ(_e4683.x, _e4685, _e4686);
                                        j_6 = _e4687;
                                    }
                                } else {
                                    {
                                        let _e4688 = p_17;
                                        r_4 = (floor((_e4688 * 2f)) * 0f);
                                        let _e4695 = s_3;
                                        let _e4698 = o_1;
                                        let _e4702 = c_4;
                                        let _e4710 = caG((vec2<f32>((_e4695 * 13f), (_e4698 * 17f)) + ((_e4702.xy - vec2(0.5f)) * 0.6f)));
                                        g_6 = _e4710;
                                        let _e4714 = g_6;
                                        bo = smoothstep(0.02f, 0.28f, _e4714.x);
                                        let _e4734 = g_6;
                                        let _e4741 = g_6;
                                        let _e4747 = g_6;
                                        let _e4757 = g_6;
                                        let _e4760 = g_6;
                                        let _e4766 = bo;
                                        let _e4767 = cer_3;
                                        col_2 = mix(vec3<f32>(0.105f, 0.092f, 0.074f), ((mix(vec3<f32>(0.3f, 0.265f, 0.215f), mix(vec3<f32>(0.225f, 0.215f, 0.2f), vec3<f32>(0.33f, 0.25f, 0.19f), vec3(fract((_e4734.y * 7.3f)))), vec3(_e4741.y)) * (0.7f + (0.6f * fract((_e4747.y * 13.7f))))) * (1.08f - ((0.5f * _e4757.z) * _e4760.z))), vec3(mix(0.62f, _e4766, _e4767)));
                                        j_6 = 0f;
                                        let _e4774 = bo;
                                        let _e4775 = cer_3;
                                        ru = mix(0.8f, 0.52f, (_e4774 * _e4775));
                                        let _e4778 = p_17;
                                        let _e4782 = caH(floor((_e4778 * 9f)));
                                        let _e4783 = p_17;
                                        let _e4790 = caH((floor((_e4783 * 9f)) + vec2(5f)));
                                        let _e4797 = cer_3;
                                        dn = (((vec2<f32>(_e4782, _e4790) - vec2(0.5f)) * 0.5f) * _e4797);
                                    }
                                }
                            }
                        } else {
                            let _e4799 = A_2;
                            if (_e4799.z > 4.5f) {
                                {
                                    let _e4803 = A_2;
                                    if (_e4803.z > 6.5f) {
                                        local_16 = 9f;
                                    } else {
                                        let _e4808 = A_2;
                                        if (_e4808.z > 5.5f) {
                                            let _e4812 = o_1;
                                            let _e4815 = h_5;
                                            local_15 = abs((abs(_e4812) - max(1.6f, (_e4815 - 1.1f))));
                                        } else {
                                            local_15 = 9f;
                                        }
                                        let _e4823 = local_15;
                                        local_16 = _e4823;
                                    }
                                    let _e4825 = local_16;
                                    k_10 = _e4825;
                                    let _e4827 = A_2;
                                    let _e4831 = o_1;
                                    if ((_e4827.z > 6.5f) && (abs(_e4831) < 0.2f)) {
                                        {
                                            let _e4836 = s_3;
                                            let _e4837 = o_1;
                                            let _e4842 = caL(_e4836, (_e4837 + 0.2f), 0.4f, 4f);
                                            L_4 = _e4842;
                                            let _e4849 = L_4;
                                            col_2 = (vec3<f32>(0.425f, 0.418f, 0.4f) * (0.88f + (0.2f * _e4849.y)));
                                        }
                                    } else {
                                        let _e4854 = k_10;
                                        if (_e4854 < 0.07f) {
                                            {
                                                let _e4857 = s_3;
                                                let _e4860 = o_1;
                                                let _e4862 = caL(_e4857, 0.05f, 0.6f, sign(_e4860));
                                                L_4 = _e4862;
                                                let _e4869 = L_4;
                                                col_2 = (vec3<f32>(0.3f, 0.295f, 0.28f) * (0.85f + (0.25f * _e4869.y)));
                                                let _e4875 = L_4;
                                                let _e4878 = k_10;
                                                L_4.x = min(_e4875.x, (0.07f - _e4878));
                                            }
                                        } else {
                                            {
                                                let _e4881 = s_3;
                                                f_10 = floor((_e4881 / 0.105f));
                                                let _e4886 = o_1;
                                                let _e4890 = f_10;
                                                u_7 = ((_e4886 / 0.21f) + (0.5f * (_e4890 - (floor((_e4890 / 2f)) * 2f))));
                                                let _e4899 = u_7;
                                                i_10 = floor(_e4899);
                                                let _e4902 = s_3;
                                                let _e4903 = f_10;
                                                y_4 = (_e4902 - (_e4903 * 0.105f));
                                                let _e4908 = i_10;
                                                let _e4909 = f_10;
                                                let _e4911 = caH(vec2<f32>(_e4908, _e4909));
                                                z_2 = _e4911;
                                                let _e4913 = u_7;
                                                let _e4914 = i_10;
                                                let _e4916 = i_10;
                                                let _e4919 = u_7;
                                                let _e4924 = y_4;
                                                let _e4926 = y_4;
                                                let _e4930 = z_2;
                                                L_4 = vec2<f32>(min((min((_e4913 - _e4914), ((_e4916 + 1f) - _e4919)) * 0.21f), min(_e4924, (0.105f - _e4926))), _e4930);
                                                let _e4938 = z_2;
                                                let _e4945 = z_2;
                                                col_2 = ((vec3<f32>(0.288f, 0.27f, 0.244f) * (0.8f + (0.4f * _e4938))) * mix(1f, 1.12f, step(0.86f, _e4945)));
                                            }
                                        }
                                    }
                                    let _e4949 = A_2;
                                    let _e4953 = A_2;
                                    if ((_e4949.z > 5.2f) && (_e4953.z < 5.5f)) {
                                        {
                                            let _e4959 = s_3;
                                            t_3 = (0.22f - (abs((fract((_e4959 / 6.8f)) - 0.5f)) * 6.8f));
                                            let _e4971 = o_1;
                                            q_8 = (0.2f - abs((abs(_e4971) - 1.75f)));
                                            let _e4978 = t_3;
                                            let _e4979 = q_8;
                                            if (max(_e4978, _e4979) > 0f) {
                                                {
                                                    let _e4983 = q_8;
                                                    if (_e4983 > 0f) {
                                                        let _e4986 = s_3;
                                                        local_17 = _e4986;
                                                    } else {
                                                        let _e4987 = o_1;
                                                        local_17 = _e4987;
                                                    }
                                                    let _e4989 = local_17;
                                                    let _e4992 = o_1;
                                                    let _e4994 = caL(_e4989, 0.1f, 0.44f, sign(_e4992));
                                                    L_4 = _e4994;
                                                    let _e4996 = L_4;
                                                    let _e4998 = q_8;
                                                    if (_e4998 > 0f) {
                                                        let _e5001 = q_8;
                                                        local_18 = _e5001;
                                                    } else {
                                                        let _e5002 = t_3;
                                                        local_18 = _e5002;
                                                    }
                                                    let _e5004 = local_18;
                                                    L_4.x = min(_e4996.x, _e5004);
                                                    let _e5012 = L_4;
                                                    col_2 = (vec3<f32>(0.4f, 0.375f, 0.33f) * (0.86f + (0.22f * _e5012.y)));
                                                }
                                            }
                                        }
                                    }
                                    let _e5017 = L_4;
                                    let _e5019 = jt;
                                    let _e5022 = fw_4;
                                    let _e5023 = caJ(_e5017.x, (_e5019 * 0.75f), _e5022);
                                    j_6 = (_e5023 * 0.8f);
                                    ru = 0.72f;
                                }
                            } else {
                                let _e5027 = A_2;
                                if (_e5027.z < 1.5f) {
                                    {
                                        let _e5031 = o_1;
                                        k_11 = (abs(_e5031) - 1.75f);
                                        let _e5036 = s_3;
                                        tr = ((fract((_e5036 / 7.2f)) - 0.5f) * 7.2f);
                                        let _e5045 = k_11;
                                        let _e5049 = tr;
                                        let _e5053 = k_11;
                                        if ((abs(_e5045) < 0.24f) || ((abs(_e5049) < 0.24f) && (_e5053 < 0f))) {
                                            {
                                                let _e5058 = k_11;
                                                lo = (abs(_e5058) < 0.24f);
                                                let _e5063 = lo;
                                                if _e5063 {
                                                    let _e5064 = s_3;
                                                    local_19 = _e5064;
                                                } else {
                                                    let _e5065 = o_1;
                                                    local_19 = _e5065;
                                                }
                                                let _e5067 = local_19;
                                                let _e5070 = o_1;
                                                let _e5074 = caL(_e5067, 0.05f, 0.48f, (sign(_e5070) * 3f));
                                                L_4 = _e5074;
                                                let _e5076 = L_4;
                                                let _e5079 = lo;
                                                if _e5079 {
                                                    let _e5080 = k_11;
                                                    local_20 = _e5080;
                                                } else {
                                                    let _e5081 = tr;
                                                    local_20 = _e5081;
                                                }
                                                let _e5083 = local_20;
                                                L_4.x = min(_e5076.x, (0.24f - abs(_e5083)));
                                                let _e5087 = pard;
                                                let _e5090 = L_4;
                                                col_2 = (_e5087 * (0.9f + (0.2f * _e5090.y)));
                                            }
                                        } else {
                                            let _e5095 = k_11;
                                            if (_e5095 < 0f) {
                                                {
                                                    let _e5098 = s_3;
                                                    let _e5099 = o_1;
                                                    let _e5103 = losas(vec2<f32>(_e5098, (_e5099 + 1.4f)));
                                                    L_4 = _e5103.xy;
                                                    let _e5105 = gris;
                                                    let _e5108 = L_4;
                                                    col_2 = (_e5105 * (0.84f + (0.3f * _e5108.y)));
                                                }
                                            } else {
                                                {
                                                    let _e5113 = o_1;
                                                    let _e5114 = s_3;
                                                    let _e5116 = losas(vec2<f32>(_e5113, _e5114));
                                                    L_4 = _e5116.xy;
                                                    let _e5118 = gris;
                                                    let _e5123 = L_4;
                                                    col_2 = ((_e5118 * 1.1f) * (0.82f + (0.34f * _e5123.y)));
                                                }
                                            }
                                        }
                                        let _e5128 = L_4;
                                        let _e5130 = jt;
                                        let _e5131 = fw_4;
                                        let _e5132 = caJ(_e5128.x, _e5130, _e5131);
                                        j_6 = _e5132;
                                        let _e5133 = o_1;
                                        let _e5137 = s_3;
                                        if ((abs(_e5133) < 0.24f) && ((abs((fract((_e5137 / 21f)) - 0.5f)) * 21f) > 10.26f)) {
                                            {
                                                let _e5149 = s_3;
                                                let _e5150 = o_1;
                                                g_7 = fract((vec2<f32>(_e5149, _e5150) * vec2<f32>(21f, 4.2f)));
                                                let _e5163 = g_7;
                                                let _e5167 = g_7;
                                                col_2 = mix(vec3(0.055f), vec3(0.012f), vec3((step(0.42f, _e5163.x) * step(0.12f, _e5167.y))));
                                                j_6 = 0f;
                                                ru = 0.5f;
                                            }
                                        }
                                    }
                                } else {
                                    {
                                        let _e5177 = s_3;
                                        let _e5178 = P_3;
                                        f_11 = (_e5177 - (floor((_e5177 / _e5178)) * _e5178));
                                        let _e5184 = A_2;
                                        if (_e5184.z > 3.5f) {
                                            local_21 = 0.45f;
                                        } else {
                                            local_21 = 0.27f;
                                        }
                                        let _e5191 = local_21;
                                        ca_1 = _e5191;
                                        let _e5193 = o_1;
                                        let _e5195 = ca_1;
                                        if (abs(_e5193) < _e5195) {
                                            {
                                                let _e5197 = s_3;
                                                let _e5201 = caL(_e5197, 0.05f, 2f, 2f);
                                                L_4 = _e5201;
                                                let _e5203 = L_4;
                                                let _e5205 = ca_1;
                                                let _e5206 = o_1;
                                                L_4.x = min(_e5203.x, (_e5205 - abs(_e5206)));
                                                let _e5210 = crema;
                                                let _e5218 = L_4;
                                                col_2 = ((_e5210 * vec3<f32>(1.05f, 1.05f, 1.06f)) * (0.88f + (0.22f * _e5218.y)));
                                                let _e5223 = L_4;
                                                let _e5225 = jt;
                                                let _e5226 = fw_4;
                                                let _e5227 = caJ(_e5223.x, _e5225, _e5226);
                                                j_6 = _e5227;
                                                let _e5228 = A_2;
                                                let _e5232 = s_3;
                                                if ((_e5228.z < 2.5f) && ((abs((fract((_e5232 / 17f)) - 0.5f)) * 17f) > 8.22f)) {
                                                    {
                                                        let _e5244 = s_3;
                                                        let _e5245 = o_1;
                                                        g_8 = fract((vec2<f32>(_e5244, _e5245) * vec2<f32>(16f, 3.8f)));
                                                        let _e5260 = g_8;
                                                        let _e5264 = g_8;
                                                        col_2 = mix(vec3<f32>(0.06f, 0.058f, 0.055f), vec3(0.012f), vec3((step(0.4f, _e5260.x) * step(0.13f, _e5264.y))));
                                                        j_6 = 0f;
                                                        ru = 0.5f;
                                                    }
                                                }
                                            }
                                        } else {
                                            let _e5272 = f_11;
                                            let _e5275 = o_1;
                                            let _e5277 = h_5;
                                            if ((_e5272 < 0.1f) && (abs(_e5275) < (_e5277 + 2.4f))) {
                                                {
                                                    let _e5282 = o_1;
                                                    let _e5283 = f_11;
                                                    let _e5285 = s_3;
                                                    let _e5286 = P_3;
                                                    let _e5289 = caL(_e5282, _e5283, 0.1f, floor((_e5285 / _e5286)));
                                                    L_4 = _e5289;
                                                    let _e5290 = o_1;
                                                    let _e5294 = s_3;
                                                    let _e5295 = P_3;
                                                    let _e5299 = caH(vec2<f32>(floor((_e5290 * 17f)), floor((_e5294 / _e5295))));
                                                    z_3 = _e5299;
                                                    let _e5307 = z_3;
                                                    col_2 = (vec3<f32>(0.12f, 0.118f, 0.112f) * (0.55f + (0.9f * _e5307)));
                                                    let _e5315 = o_1;
                                                    let _e5325 = cer_3;
                                                    j_6 = ((0.7f * (1f - smoothstep(0f, 0.35f, abs((fract((_e5315 * 17f)) - 0f))))) * _e5325);
                                                }
                                            } else {
                                                {
                                                    let _e5327 = o_1;
                                                    let _e5328 = f_11;
                                                    let _e5336 = s_3;
                                                    let _e5337 = P_3;
                                                    let _e5343 = losas(vec2<f32>(_e5327, ((((_e5328 - 0.1f) / 2.84f) * 2.15f) + (2.15f * floor((_e5336 / _e5337))))));
                                                    L_4 = _e5343.xy;
                                                    let _e5345 = crema;
                                                    let _e5348 = L_4;
                                                    let _e5359 = L_4;
                                                    let _e5376 = L_4;
                                                    col_2 = (((_e5345 * (0.8f + (0.32f * _e5348.y))) * mix(vec3(1f), vec3<f32>(1.09f, 0.95f, 0.8f), vec3((fract((_e5359.y * 17.3f)) * 0.75f)))) * mix(vec3(1f), vec3<f32>(0.88f, 0.92f, 0.98f), vec3(step(0.72f, fract((_e5376.y * 7.7f))))));
                                                    let _e5385 = L_4;
                                                    let _e5387 = jt;
                                                    let _e5388 = fw_4;
                                                    let _e5389 = caJ(_e5385.x, _e5387, _e5388);
                                                    j_6 = _e5389;
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        let _e5393 = fw_4;
                        let _e5395 = w1_;
                        let _e5396 = w2_;
                        jm = (1f - smoothstep(0.008f, (0.012f + _e5393), (abs((_e5395 - _e5396)) * 0.7f)));
                        let _e5404 = B_2;
                        let _e5408 = w2_;
                        if ((_e5404.z > 0.5f) || (_e5408 > 8f)) {
                            let _e5412 = j_6;
                            let _e5413 = jm;
                            let _e5414 = w2_;
                            j_6 = max(_e5412, (_e5413 * step(_e5414, 3f)));
                        }
                        let _e5419 = col_2;
                        let _e5422 = g3_2;
                        let _e5428 = b_3;
                        let _e5437 = a_5;
                        let _e5441 = b_3;
                        col_2 = (_e5419 * (((0.8f + (0.4f * _e5422.w)) * (0.9f + (0.2f * _e5428.x))) * (1f - (0.16f * smoothstep(0.42f, 0.66f, ((_e5437.y * 0.55f) + (_e5441.x * 0.5f)))))));
                        let _e5451 = col_2;
                        let _e5456 = o_1;
                        let _e5461 = b_3;
                        col_2 = (_e5451 * (1f - ((0.1f * smoothstep(0.9f, 0f, abs(_e5456))) * (0.5f + _e5461.y))));
                        let _e5467 = col_2;
                        let _e5470 = j_6;
                        let _e5476 = c_4;
                        let _e5483 = lej_2;
                        col_2 = (_e5467 * (1f - (((0.58f * _e5470) * (0.55f + (0.45f * smoothstep(0.3f, 0.6f, _e5476.z)))) * (1f - _e5483))));
                        let _e5488 = gA;
                        let _e5489 = col_2;
                        let _e5490 = W_1;
                        gA = (_e5488 + (_e5489 * _e5490));
                        let _e5493 = gB;
                        let _e5494 = dn;
                        let _e5495 = g3_2;
                        let _e5502 = cer_3;
                        let _e5504 = (_e5494 - (((_e5495.xy - vec2(0.5f)) * 0.1f) * _e5502));
                        let _e5505 = ru;
                        let _e5507 = j_6;
                        let _e5513 = W_1;
                        gB = (_e5493 + (vec3<f32>(_e5504.x, _e5504.y, (_e5505 + (0.12f * _e5507))) * _e5513));
                        let _e5517 = W_1;
                        let _e5518 = W_1;
                        let _e5519 = wPave;
                        let _e5520 = wStone;
                        let _e5522 = wRoad;
                        let _e5524 = wSoil;
                        let _e5526 = wLine;
                        re = (1f - (_e5517 / max(_e5518, (((((_e5519 + _e5520) + _e5522) + _e5524) + _e5526) + 0.0001f))));
                        let _e5534 = W_1;
                        cascoH = _e5534;
                        let _e5535 = wPave;
                        let _e5536 = re;
                        wPave = (_e5535 * _e5536);
                        let _e5538 = wStone;
                        let _e5539 = re;
                        wStone = (_e5538 * _e5539);
                        let _e5541 = wRoad;
                        let _e5542 = re;
                        wRoad = (_e5541 * _e5542);
                        let _e5544 = wSoil;
                        let _e5545 = re;
                        wSoil = (_e5544 * _e5545);
                        let _e5547 = wLine;
                        let _e5548 = re;
                        wLine = (_e5547 * _e5548);
                    }
                }
            }
        }
    }
    let _e5553 = p_17;
    let _e5557 = p_17;
    let _e5562 = p_17;
    let _e5568 = p_17;
    if ((((_e5553.x > 398f) && (_e5557.x < 745.2f)) && (_e5562.y > -757.4f)) && (_e5568.y < -364f)) {
        {
            {
                let _e5585 = a_6;
                e_4 = (vec2<f32>(411.3f, -388.1f) - _e5585);
                let _e5588 = dc_1;
                let _e5589 = p_17;
                let _e5590 = a_6;
                let _e5592 = e_4;
                let _e5593 = p_17;
                let _e5594 = a_6;
                let _e5596 = e_4;
                let _e5598 = e_4;
                let _e5599 = e_4;
                dc_1 = min(_e5588, length(((_e5589 - _e5590) - (_e5592 * clamp((dot((_e5593 - _e5594), _e5596) / dot(_e5598, _e5599)), 0f, 1f)))));
            }
            {
                let _e5618 = a_7;
                e_5 = (vec2<f32>(430.2f, -424.5f) - _e5618);
                let _e5621 = dc_1;
                let _e5622 = p_17;
                let _e5623 = a_7;
                let _e5625 = e_5;
                let _e5626 = p_17;
                let _e5627 = a_7;
                let _e5629 = e_5;
                let _e5631 = e_5;
                let _e5632 = e_5;
                dc_1 = min(_e5621, length(((_e5622 - _e5623) - (_e5625 * clamp((dot((_e5626 - _e5627), _e5629) / dot(_e5631, _e5632)), 0f, 1f)))));
            }
            {
                let _e5651 = a_8;
                e_6 = (vec2<f32>(436.8f, -439.6f) - _e5651);
                let _e5654 = dc_1;
                let _e5655 = p_17;
                let _e5656 = a_8;
                let _e5658 = e_6;
                let _e5659 = p_17;
                let _e5660 = a_8;
                let _e5662 = e_6;
                let _e5664 = e_6;
                let _e5665 = e_6;
                dc_1 = min(_e5654, length(((_e5655 - _e5656) - (_e5658 * clamp((dot((_e5659 - _e5660), _e5662) / dot(_e5664, _e5665)), 0f, 1f)))));
            }
            {
                let _e5684 = a_9;
                e_7 = (vec2<f32>(453.3f, -528f) - _e5684);
                let _e5687 = dc_1;
                let _e5688 = p_17;
                let _e5689 = a_9;
                let _e5691 = e_7;
                let _e5692 = p_17;
                let _e5693 = a_9;
                let _e5695 = e_7;
                let _e5697 = e_7;
                let _e5698 = e_7;
                dc_1 = min(_e5687, length(((_e5688 - _e5689) - (_e5691 * clamp((dot((_e5692 - _e5693), _e5695) / dot(_e5697, _e5698)), 0f, 1f)))));
            }
            {
                let _e5717 = a_10;
                e_8 = (vec2<f32>(518.7f, -678.5f) - _e5717);
                let _e5720 = dc_1;
                let _e5721 = p_17;
                let _e5722 = a_10;
                let _e5724 = e_8;
                let _e5725 = p_17;
                let _e5726 = a_10;
                let _e5728 = e_8;
                let _e5730 = e_8;
                let _e5731 = e_8;
                dc_1 = min(_e5720, length(((_e5721 - _e5722) - (_e5724 * clamp((dot((_e5725 - _e5726), _e5728) / dot(_e5730, _e5731)), 0f, 1f)))));
            }
            {
                let _e5750 = a_11;
                e_9 = (vec2<f32>(524.3f, -723.9f) - _e5750);
                let _e5753 = dc_1;
                let _e5754 = p_17;
                let _e5755 = a_11;
                let _e5757 = e_9;
                let _e5758 = p_17;
                let _e5759 = a_11;
                let _e5761 = e_9;
                let _e5763 = e_9;
                let _e5764 = e_9;
                dc_1 = min(_e5753, length(((_e5754 - _e5755) - (_e5757 * clamp((dot((_e5758 - _e5759), _e5761) / dot(_e5763, _e5764)), 0f, 1f)))));
            }
            {
                let _e5783 = a_12;
                e_10 = (vec2<f32>(530.2f, -741.3f) - _e5783);
                let _e5786 = dc_1;
                let _e5787 = p_17;
                let _e5788 = a_12;
                let _e5790 = e_10;
                let _e5791 = p_17;
                let _e5792 = a_12;
                let _e5794 = e_10;
                let _e5796 = e_10;
                let _e5797 = e_10;
                dc_1 = min(_e5786, length(((_e5787 - _e5788) - (_e5790 * clamp((dot((_e5791 - _e5792), _e5794) / dot(_e5796, _e5797)), 0f, 1f)))));
            }
            {
                let _e5816 = a_13;
                e_11 = (vec2<f32>(540.5f, -750.8f) - _e5816);
                let _e5819 = dc_1;
                let _e5820 = p_17;
                let _e5821 = a_13;
                let _e5823 = e_11;
                let _e5824 = p_17;
                let _e5825 = a_13;
                let _e5827 = e_11;
                let _e5829 = e_11;
                let _e5830 = e_11;
                dc_1 = min(_e5819, length(((_e5820 - _e5821) - (_e5823 * clamp((dot((_e5824 - _e5825), _e5827) / dot(_e5829, _e5830)), 0f, 1f)))));
            }
            {
                let _e5849 = a_14;
                e_12 = (vec2<f32>(555f, -752.4f) - _e5849);
                let _e5852 = dc_1;
                let _e5853 = p_17;
                let _e5854 = a_14;
                let _e5856 = e_12;
                let _e5857 = p_17;
                let _e5858 = a_14;
                let _e5860 = e_12;
                let _e5862 = e_12;
                let _e5863 = e_12;
                dc_1 = min(_e5852, length(((_e5853 - _e5854) - (_e5856 * clamp((dot((_e5857 - _e5858), _e5860) / dot(_e5862, _e5863)), 0f, 1f)))));
            }
            {
                let _e5882 = a_15;
                e_13 = (vec2<f32>(740.2f, -696.2f) - _e5882);
                let _e5885 = dc_1;
                let _e5886 = p_17;
                let _e5887 = a_15;
                let _e5889 = e_13;
                let _e5890 = p_17;
                let _e5891 = a_15;
                let _e5893 = e_13;
                let _e5895 = e_13;
                let _e5896 = e_13;
                dc_1 = min(_e5885, length(((_e5886 - _e5887) - (_e5889 * clamp((dot((_e5890 - _e5891), _e5893) / dot(_e5895, _e5896)), 0f, 1f)))));
            }
            let _e5906 = cla_1;
            let _e5914 = dc_1;
            cla_1 = mix(_e5906, vec3<f32>(1.58f, 1.53f, 1.42f), vec3((1f - smoothstep(2.5f, 3.3f, _e5914))));
        }
    }
    let _e5919 = p_17;
    let _e5924 = p_17;
    let _e5930 = p_17;
    let _e5935 = p_17;
    if ((((_e5919.x > -864.6f) && (_e5924.x < -626.4f)) && (_e5930.y > 255.7f)) && (_e5935.y < 528.1f)) {
        {
            {
                let _e5951 = a_16;
                e_14 = (vec2<f32>(-662.3f, 282.8f) - _e5951);
                let _e5954 = dc_2;
                let _e5955 = p_17;
                let _e5956 = a_16;
                let _e5958 = e_14;
                let _e5959 = p_17;
                let _e5960 = a_16;
                let _e5962 = e_14;
                let _e5964 = e_14;
                let _e5965 = e_14;
                dc_2 = min(_e5954, length(((_e5955 - _e5956) - (_e5958 * clamp((dot((_e5959 - _e5960), _e5962) / dot(_e5964, _e5965)), 0f, 1f)))));
            }
            {
                let _e5984 = a_17;
                e_15 = (vec2<f32>(-747.5f, 365.3f) - _e5984);
                let _e5987 = dc_2;
                let _e5988 = p_17;
                let _e5989 = a_17;
                let _e5991 = e_15;
                let _e5992 = p_17;
                let _e5993 = a_17;
                let _e5995 = e_15;
                let _e5997 = e_15;
                let _e5998 = e_15;
                dc_2 = min(_e5987, length(((_e5988 - _e5989) - (_e5991 * clamp((dot((_e5992 - _e5993), _e5995) / dot(_e5997, _e5998)), 0f, 1f)))));
            }
            {
                let _e6017 = a_18;
                e_16 = (vec2<f32>(-770.8f, 386.6f) - _e6017);
                let _e6020 = dc_2;
                let _e6021 = p_17;
                let _e6022 = a_18;
                let _e6024 = e_16;
                let _e6025 = p_17;
                let _e6026 = a_18;
                let _e6028 = e_16;
                let _e6030 = e_16;
                let _e6031 = e_16;
                dc_2 = min(_e6020, length(((_e6021 - _e6022) - (_e6024 * clamp((dot((_e6025 - _e6026), _e6028) / dot(_e6030, _e6031)), 0f, 1f)))));
            }
            {
                let _e6050 = a_19;
                e_17 = (vec2<f32>(-810.9f, 431.8f) - _e6050);
                let _e6053 = dc_2;
                let _e6054 = p_17;
                let _e6055 = a_19;
                let _e6057 = e_17;
                let _e6058 = p_17;
                let _e6059 = a_19;
                let _e6061 = e_17;
                let _e6063 = e_17;
                let _e6064 = e_17;
                dc_2 = min(_e6053, length(((_e6054 - _e6055) - (_e6057 * clamp((dot((_e6058 - _e6059), _e6061) / dot(_e6063, _e6064)), 0f, 1f)))));
            }
            {
                let _e6083 = a_20;
                e_18 = (vec2<f32>(-831.8f, 460.4f) - _e6083);
                let _e6086 = dc_2;
                let _e6087 = p_17;
                let _e6088 = a_20;
                let _e6090 = e_18;
                let _e6091 = p_17;
                let _e6092 = a_20;
                let _e6094 = e_18;
                let _e6096 = e_18;
                let _e6097 = e_18;
                dc_2 = min(_e6086, length(((_e6087 - _e6088) - (_e6090 * clamp((dot((_e6091 - _e6092), _e6094) / dot(_e6096, _e6097)), 0f, 1f)))));
            }
            {
                let _e6116 = a_21;
                e_19 = (vec2<f32>(-844.1f, 490.7f) - _e6116);
                let _e6119 = dc_2;
                let _e6120 = p_17;
                let _e6121 = a_21;
                let _e6123 = e_19;
                let _e6124 = p_17;
                let _e6125 = a_21;
                let _e6127 = e_19;
                let _e6129 = e_19;
                let _e6130 = e_19;
                dc_2 = min(_e6119, length(((_e6120 - _e6121) - (_e6123 * clamp((dot((_e6124 - _e6125), _e6127) / dot(_e6129, _e6130)), 0f, 1f)))));
            }
            {
                let _e6149 = a_22;
                e_20 = (vec2<f32>(-853.3f, 513.4f) - _e6149);
                let _e6152 = dc_2;
                let _e6153 = p_17;
                let _e6154 = a_22;
                let _e6156 = e_20;
                let _e6157 = p_17;
                let _e6158 = a_22;
                let _e6160 = e_20;
                let _e6162 = e_20;
                let _e6163 = e_20;
                dc_2 = min(_e6152, length(((_e6153 - _e6154) - (_e6156 * clamp((dot((_e6157 - _e6158), _e6160) / dot(_e6162, _e6163)), 0f, 1f)))));
            }
            {
                let _e6182 = a_23;
                e_21 = (vec2<f32>(-860.1f, 523.6f) - _e6182);
                let _e6185 = dc_2;
                let _e6186 = p_17;
                let _e6187 = a_23;
                let _e6189 = e_21;
                let _e6190 = p_17;
                let _e6191 = a_23;
                let _e6193 = e_21;
                let _e6195 = e_21;
                let _e6196 = e_21;
                dc_2 = min(_e6185, length(((_e6186 - _e6187) - (_e6189 * clamp((dot((_e6190 - _e6191), _e6193) / dot(_e6195, _e6196)), 0f, 1f)))));
            }
            let _e6206 = cla_1;
            let _e6214 = dc_2;
            cla_1 = mix(_e6206, vec3<f32>(1.58f, 1.53f, 1.42f), vec3((1f - smoothstep(2.3f, 3f, _e6214))));
        }
    }
    let _e6219 = cla_1;
    let _e6220 = cla_1;
    let _e6226 = vTo;
    let _e6234 = vTo;
    cla_1 = max((_e6219 - vec3(step(_e6220.x, 1.01f))), (vec3(_e6226) * mix(vec3(1f), vec3<f32>(1.05f, 1f, 0.92f), vec3(clamp(((_e6234 * 1.6f) - 1.2f), 0f, 1f)))));
    let _e6247 = wRoad;
    let _e6253 = cla_1;
    let _e6257 = b_3;
    let _e6266 = a_5;
    let _e6273 = mx;
    lay(0i, _e6247, 2.6f, (((vec3<f32>(0.078f, 0.078f, 0.08f) * _e6253) * (0.82f + (0.4f * _e6257.x))) * (1f - (0.22f * smoothstep(0.55f, 0.63f, _e6266.y)))), 1f, _e6273);
    let _e6275 = wLine;
    let _e6285 = c_4;
    lay(0i, _e6275, 2.6f, (vec3<f32>(0.52f, 0.52f, 0.5f) * (0.7f + (0.5f * smoothstep(0.25f, 0.55f, _e6285.y)))), 0f, 0f);
    let _e6293 = p_17;
    if (distance(_e6293, vec2<f32>(728f, -134f)) < 67f) {
        {
            let _e6301 = wStone;
            let _e6302 = wPave;
            wStone = (_e6301 + _e6302);
            wPave = 0f;
        }
    }
    let _e6305 = p_17;
    if (distance(_e6305, vec2<f32>(-1024f, 535f)) < 30f) {
        {
            let _e6313 = wStone;
            let _e6314 = wPave;
            wStone = (_e6313 + _e6314);
            wPave = 0f;
        }
    }
    let _e6317 = p_17;
    if (distance(_e6317, vec2<f32>(219.1f, -38.6f)) < 42f) {
        {
            let _e6325 = wStone;
            let _e6326 = wPave;
            wStone = (_e6325 + _e6326);
            wPave = 0f;
        }
    }
    let _e6329 = p_17;
    if (distance(_e6329, vec2<f32>(-60f, 112f)) < 110f) {
        {
            let _e6337 = wStone;
            let _e6338 = wPave;
            wStone = (_e6337 + _e6338);
            wPave = 0f;
        }
    }
    let _e6341 = p_17;
    if (distance(_e6341, vec2<f32>(175f, 37.9f)) < 24f) {
        {
            let _e6348 = wStone;
            let _e6349 = wPave;
            wStone = (_e6348 + _e6349);
            wPave = 0f;
        }
    }
    let _e6352 = wPave;
    if (_e6352 > 0.004f) {
        {
            let _e6355 = vK;
            if (_e6355 > 0f) {
                let _e6358 = vR;
                local_22 = _e6358.x;
            } else {
                let _e6360 = vR;
                local_22 = _e6360.y;
            }
            let _e6363 = local_22;
            rb = _e6363;
            let _e6365 = rb;
            losa = (_e6365 > 6f);
            let _e6369 = rb;
            ocre = (_e6369 > 16f);
            let _e6373 = rb;
            horm = (_e6373 > 26f);
            let _e6377 = horm;
            if _e6377 {
                {
                    losa = false;
                    ocre = false;
                }
            }
            let _e6380 = rb;
            let _e6381 = horm;
            if _e6381 {
                local_25 = 30f;
            } else {
                let _e6383 = ocre;
                if _e6383 {
                    local_24 = 20f;
                } else {
                    let _e6385 = losa;
                    if _e6385 {
                        local_23 = 10f;
                    } else {
                        local_23 = 0f;
                    }
                    let _e6389 = local_23;
                    local_24 = _e6389;
                }
                let _e6391 = local_24;
                local_25 = _e6391;
            }
            let _e6393 = local_25;
            rb = (_e6380 - _e6393);
            let _e6395 = rb;
            cr = cos(_e6395);
            let _e6398 = rb;
            sr = sin(_e6398);
            let _e6401 = p_17;
            let _e6403 = cr;
            let _e6405 = p_17;
            let _e6407 = sr;
            let _e6410 = p_17;
            let _e6413 = sr;
            let _e6415 = p_17;
            let _e6417 = cr;
            q_9 = vec2<f32>(((_e6401.x * _e6403) + (_e6405.y * _e6407)), ((-(_e6410.x) * _e6413) + (_e6415.y * _e6417)));
            let _e6422 = q_9;
            r2_ = _e6422;
            let _e6424 = r2_;
            let _e6425 = textureSample(tx_tBal, SR, _e6424);
            t_4 = _e6425.xyz;
            let _e6428 = r2_;
            let _e6429 = textureSample(tx_tBaN, SR, _e6428);
            nn_1 = _e6429.xyz;
            let _e6432 = losa;
            if _e6432 {
                {
                    let _e6433 = q_9;
                    let _e6434 = c_4;
                    let _e6442 = losas((_e6433 + ((_e6434.xy - vec2(0.5f)) * 0.012f)));
                    lz = _e6442;
                    let _e6444 = q_9;
                    let _e6446 = fwidth(_e6444.x);
                    let _e6447 = q_9;
                    let _e6449 = fwidth(_e6447.y);
                    fw_5 = max(_e6446, _e6449);
                    let _e6454 = b_3;
                    let _e6459 = lz;
                    jz = ((0.0035f + (0.007f * _e6454.y)) + (0.004f * _e6459.y));
                    let _e6465 = jz;
                    let _e6468 = jz;
                    let _e6471 = fw_5;
                    let _e6473 = lz;
                    let _e6480 = fw_5;
                    let _e6488 = c_4;
                    j_7 = (((1f - smoothstep((_e6465 - 0.001f), ((_e6468 + 0.003f) + _e6471), _e6473.x)) * (1f - smoothstep(0.05f, 0.22f, _e6480))) * (0.45f + (0.55f * smoothstep(0.3f, 0.6f, _e6488.z))));
                    let _e6495 = q_9;
                    let _e6498 = textureSample(tx_tNoise, SR, (_e6495 * 3.3f));
                    gr_1 = _e6498.w;
                    let _e6501 = q_9;
                    let _e6507 = textureSample(tx_tNoise, SR, ((_e6501 * 5.1f) + vec2(0.3f)));
                    g2_ = _e6507.w;
                    let _e6516 = lz;
                    let _e6527 = lz;
                    let _e6542 = gr_1;
                    let _e6551 = g2_;
                    t_4 = ((((vec3<f32>(0.265f, 0.255f, 0.235f) * (0.78f + (0.34f * _e6516.y))) * mix(vec3(1f), vec3<f32>(1.07f, 1f, 0.9f), vec3(((fract((_e6527.y * 13.7f)) * 0.7f) + 0.6f)))) * mix(1f, (0.72f + (0.5f * _e6542)), 0.6f)) * (1f - (0.35f * step(0.8f, _e6551))));
                    let _e6556 = t_4;
                    let _e6559 = j_7;
                    t_4 = (_e6556 * (1f - (0.55f * _e6559)));
                    let _e6563 = ocre;
                    if _e6563 {
                        let _e6564 = t_4;
                        t_4 = (_e6564 * vec3<f32>(1.22f, 0.98f, 0.7f));
                    }
                    nn_1 = vec3<f32>(0.5f, 0.5f, 0.74f);
                }
            }
            let _e6574 = r2_;
            cel = floor((_e6574 * 5f));
            let _e6579 = cel;
            hs = fract((sin(dot(_e6579, vec2<f32>(12.9898f, 78.233f))) * 43758.5f));
            let _e6590 = r2_;
            let _e6602 = textureSample(tx_tNoise, SR, ((floor(((_e6590 * 5f) / vec2(6f))) * 0.137f) + vec2(0.21f)));
            rep = step(0.62f, _e6602.x);
            let _e6612 = rep;
            let _e6617 = hs;
            tono = (mix(vec3(1f), vec3<f32>(1.12f, 1.1f, 1.06f), vec3(_e6612)) * (0.9f + (0.18f * _e6617)));
            let _e6624 = a_5;
            let _e6628 = b_3;
            mug = smoothstep(0.4f, 0.66f, ((_e6624.y * 0.55f) + (_e6628.x * 0.5f)));
            let _e6635 = t_4;
            let _e6636 = tono;
            let _e6639 = mug;
            let _e6644 = b_3;
            t_4 = (_e6635 * ((_e6636 * mix(1f, 0.66f, _e6639)) * (0.86f + (0.3f * _e6644.y))));
            let _e6653 = vViewPosition;
            cer_4 = (1f - smoothstep(9f, 26f, length(_e6653)));
            let _e6658 = p_17;
            gc = (_e6658 * 1.9f);
            let _e6662 = gc;
            gi = floor(_e6662);
            let _e6665 = gc;
            gf = (fract(_e6665) - vec2(0.5f));
            let _e6671 = gi;
            gh = fract((sin(dot(_e6671, vec2<f32>(39.3f, 11.7f))) * 24634.6f));
            let _e6681 = gh;
            let _e6685 = gh;
            go = (vec2<f32>(fract((_e6681 * 7.3f)), fract((_e6685 * 13.7f))) - vec2(0.5f));
            let _e6695 = gh;
            let _e6700 = gf;
            let _e6701 = go;
            chi = (step(0.72f, _e6695) * (1f - smoothstep(0.02f, 0.03f, length((_e6700 - (_e6701 * 0.7f))))));
            let _e6710 = t_4;
            let _e6715 = chi;
            let _e6718 = cer_4;
            t_4 = mix(_e6710, vec3<f32>(0.075f, 0.07f, 0.068f), vec3(((_e6715 * 0.75f) * _e6718)));
            let _e6722 = vR;
            let _e6724 = vR;
            if (_e6722.x != _e6724.y) {
                {
                    let _e6730 = vK;
                    let _e6731 = fwidth(_e6730);
                    let _e6733 = vK;
                    jk = (1f - smoothstep(0.014f, (0.022f + _e6731), abs(_e6733)));
                    let _e6738 = t_4;
                    let _e6741 = jk;
                    let _e6746 = vK;
                    let _e6747 = fwidth(_e6746);
                    t_4 = (_e6738 * (1f - ((0.55f * _e6741) * (1f - smoothstep(0.1f, 0.5f, _e6747)))));
                }
            }
            let _e6753 = horm;
            if _e6753 {
                {
                    let _e6754 = q_9;
                    let _e6756 = fwidth(_e6754.x);
                    fj = _e6756;
                    let _e6764 = c_4;
                    let _e6771 = q_9;
                    let _e6774 = textureSample(tx_tNoise, SR, (_e6771 * 1.7f));
                    let _e6784 = fj;
                    let _e6786 = q_9;
                    let _e6802 = fj;
                    t_4 = (((vec3<f32>(0.4f, 0.385f, 0.35f) * (0.8f + (0.3f * _e6764.z))) * (0.88f + (0.24f * _e6774.w))) * (1f - ((0.45f * (1f - smoothstep(0.008f, (0.014f + _e6784), (abs((fract((_e6786.x / 3f)) - 0.5f)) * 3f)))) * (1f - smoothstep(0.05f, 0.3f, _e6802)))));
                    nn_1 = vec3<f32>(0.5f, 0.5f, 0.8f);
                }
            }
            let _e6812 = gA;
            let _e6813 = t_4;
            let _e6816 = wPave;
            gA = (_e6812 + ((_e6813 * 1.02f) * _e6816));
            let _e6819 = nn_1;
            nq = ((_e6819.xy * 2f) - vec2(1f));
            let _e6827 = gB;
            let _e6828 = nq;
            let _e6830 = cr;
            let _e6832 = nq;
            let _e6834 = sr;
            let _e6837 = nq;
            let _e6840 = sr;
            let _e6842 = nq;
            let _e6844 = cr;
            let _e6847 = vec2<f32>(((_e6828.x * _e6830) + (_e6832.y * _e6834)), ((-(_e6837.x) * _e6840) + (_e6842.y * _e6844)));
            let _e6848 = nn_1;
            let _e6853 = wPave;
            gB = (_e6827 + (vec3<f32>(_e6847.x, _e6847.y, _e6848.z) * _e6853));
        }
    }
    {
        let _e6863 = p_17;
        q_10 = _e6863;
        let _e6865 = pt;
        col_3 = _e6865;
        let _e6877 = p_17;
        if (distance(_e6877, vec2<f32>(728f, -134f)) < 67f) {
            {
                let _e6885 = p_17;
                d_15 = (_e6885 - vec2<f32>(728f, -134f));
                let _e6892 = d_15;
                let _e6896 = d_15;
                let _e6901 = d_15;
                let _e6906 = d_15;
                q_10 = vec2<f32>(((_e6892.x * 0.99f) + (_e6896.y * 0.14f)), ((-(_e6901.x) * 0.14f) + (_e6906.y * 0.99f)));
                let _e6914 = den;
                if _e6914 {
                    local_26 = vec3<f32>(0.345f, 0.255f, 0.215f);
                } else {
                    local_26 = vec3<f32>(0.345f, 0.255f, 0.215f);
                }
                let _e6924 = local_26;
                col_3 = _e6924;
                let _e6925 = den;
                if _e6925 {
                    local_27 = 1.3f;
                } else {
                    local_27 = 1f;
                }
                let _e6929 = local_27;
                esc = _e6929;
            }
        }
        let _e6930 = p_17;
        if (distance(_e6930, vec2<f32>(-1024f, 535f)) < 30f) {
            {
                let _e6938 = p_17;
                d_16 = (_e6938 - vec2<f32>(-1024f, 535f));
                let _e6945 = d_16;
                let _e6949 = d_16;
                let _e6954 = d_16;
                let _e6959 = d_16;
                q_10 = vec2<f32>(((_e6945.x * 0.95f) + (_e6949.y * 0.31f)), ((-(_e6954.x) * 0.31f) + (_e6959.y * 0.95f)));
                let _e6967 = den_1;
                if _e6967 {
                    local_28 = vec3<f32>(0.4f, 0.375f, 0.335f);
                } else {
                    local_28 = vec3<f32>(0.4f, 0.375f, 0.335f);
                }
                let _e6977 = local_28;
                col_3 = _e6977;
                let _e6978 = den_1;
                if _e6978 {
                    local_29 = 0.5f;
                } else {
                    local_29 = 1f;
                }
                let _e6982 = local_29;
                esc = _e6982;
            }
        }
        let _e6983 = p_17;
        if (distance(_e6983, vec2<f32>(219.1f, -38.6f)) < 42f) {
            {
                let _e6991 = p_17;
                d_17 = (_e6991 - vec2<f32>(219.1f, -38.6f));
                let _e6998 = d_17;
                let _e7002 = d_17;
                let _e7008 = d_17;
                let _e7014 = d_17;
                q_10 = vec2<f32>(((_e6998.x * 0.8325f) + (_e7002.y * -0.5541f)), ((-(_e7008.x) * -0.5541f) + (_e7014.y * 0.8325f)));
                let _e7020 = q_10;
                let _e7025 = q_10;
                let _e7031 = q_10;
                let _e7036 = q_10;
                den_2 = ((((_e7020.x > -17.7f) && (_e7025.y > -13.4f)) && (_e7031.x < 17.5f)) && (_e7036.y < 11.3f));
                let _e7042 = den_2;
                if _e7042 {
                    local_30 = vec3<f32>(0.4f, 0.35f, 0.27f);
                } else {
                    local_30 = vec3<f32>(0.42f, 0.42f, 0.405f);
                }
                let _e7052 = local_30;
                col_3 = _e7052;
                let _e7053 = den_2;
                if _e7053 {
                    local_31 = 1f;
                } else {
                    local_31 = 1f;
                }
                let _e7057 = local_31;
                esc = _e7057;
                gr_2 = 1f;
                {
                    let _e7059 = q_10;
                    l_9 = length(_e7059);
                    let _e7062 = l_9;
                    an_1 = abs((_e7062 - 9.77f));
                    let _e7067 = an_1;
                    if (_e7067 < 0.25f) {
                        gr_2 = 2f;
                    } else {
                        let _e7071 = l_9;
                        if (_e7071 < 1.53f) {
                            gr_2 = 3f;
                        } else {
                            let _e7075 = den_2;
                            if !(_e7075) {
                                gr_2 = 4f;
                            }
                        }
                    }
                    {
                        let _e7082 = q_10;
                        let _e7083 = e_22;
                        t_5 = dot(_e7082, _e7083);
                        let _e7086 = ran;
                        let _e7087 = q_10;
                        let _e7089 = e_22;
                        let _e7092 = q_10;
                        let _e7094 = e_22;
                        let _e7100 = t_5;
                        let _e7102 = t_5;
                        ran = min(_e7086, max(abs(((_e7087.x * _e7089.y) - (_e7092.y * _e7094.x))), max((4.5f - _e7100), (_e7102 - 7.5f))));
                    }
                    {
                        let _e7112 = q_10;
                        let _e7113 = e_23;
                        t_6 = dot(_e7112, _e7113);
                        let _e7116 = ran;
                        let _e7117 = q_10;
                        let _e7119 = e_23;
                        let _e7122 = q_10;
                        let _e7124 = e_23;
                        let _e7130 = t_6;
                        let _e7132 = t_6;
                        ran = min(_e7116, max(abs(((_e7117.x * _e7119.y) - (_e7122.y * _e7124.x))), max((4.5f - _e7130), (_e7132 - 7.5f))));
                    }
                    {
                        let _e7144 = q_10;
                        let _e7145 = e_24;
                        t_7 = dot(_e7144, _e7145);
                        let _e7148 = ran;
                        let _e7149 = q_10;
                        let _e7151 = e_24;
                        let _e7154 = q_10;
                        let _e7156 = e_24;
                        let _e7162 = t_7;
                        let _e7164 = t_7;
                        ran = min(_e7148, max(abs(((_e7149.x * _e7151.y) - (_e7154.y * _e7156.x))), max((4.5f - _e7162), (_e7164 - 7.5f))));
                    }
                    {
                        let _e7176 = q_10;
                        let _e7177 = e_25;
                        t_8 = dot(_e7176, _e7177);
                        let _e7180 = ran;
                        let _e7181 = q_10;
                        let _e7183 = e_25;
                        let _e7186 = q_10;
                        let _e7188 = e_25;
                        let _e7194 = t_8;
                        let _e7196 = t_8;
                        ran = min(_e7180, max(abs(((_e7181.x * _e7183.y) - (_e7186.y * _e7188.x))), max((4.5f - _e7194), (_e7196 - 7.5f))));
                    }
                    {
                        let _e7212 = a_24;
                        e_26 = (vec2<f32>(-17.7f, 11.3f) - _e7212);
                        let _e7215 = ran;
                        let _e7216 = q_10;
                        let _e7217 = a_24;
                        let _e7219 = e_26;
                        let _e7220 = q_10;
                        let _e7221 = a_24;
                        let _e7223 = e_26;
                        let _e7225 = e_26;
                        let _e7226 = e_26;
                        ran = min(_e7215, length(((_e7216 - _e7217) - (_e7219 * clamp((dot((_e7220 - _e7221), _e7223) / dot(_e7225, _e7226)), 0f, 1f)))));
                    }
                    {
                        let _e7245 = a_25;
                        e_27 = (vec2<f32>(21.5f, -22.7f) - _e7245);
                        let _e7248 = ran;
                        let _e7249 = q_10;
                        let _e7250 = a_25;
                        let _e7252 = e_27;
                        let _e7253 = q_10;
                        let _e7254 = a_25;
                        let _e7256 = e_27;
                        let _e7258 = e_27;
                        let _e7259 = e_27;
                        ran = min(_e7248, length(((_e7249 - _e7250) - (_e7252 * clamp((dot((_e7253 - _e7254), _e7256) / dot(_e7258, _e7259)), 0f, 1f)))));
                    }
                    {
                        let _e7280 = a_26;
                        e_28 = (vec2<f32>(-18f, -21.6f) - _e7280);
                        let _e7283 = ran;
                        let _e7284 = q_10;
                        let _e7285 = a_26;
                        let _e7287 = e_28;
                        let _e7288 = q_10;
                        let _e7289 = a_26;
                        let _e7291 = e_28;
                        let _e7293 = e_28;
                        let _e7294 = e_28;
                        ran = min(_e7283, length(((_e7284 - _e7285) - (_e7287 * clamp((dot((_e7288 - _e7289), _e7291) / dot(_e7293, _e7294)), 0f, 1f)))));
                    }
                }
            }
        }
        let _e7304 = p_17;
        if (distance(_e7304, vec2<f32>(-60f, 112f)) < 110f) {
            {
                let _e7312 = p_17;
                d_18 = (_e7312 - vec2<f32>(-60f, 112f));
                let _e7319 = d_18;
                let _e7323 = d_18;
                let _e7328 = d_18;
                let _e7333 = d_18;
                q_10 = vec2<f32>(((_e7319.x * 0.985f) + (_e7323.y * 0.17f)), ((-(_e7328.x) * 0.17f) + (_e7333.y * 0.985f)));
                let _e7341 = den_3;
                if _e7341 {
                    local_32 = vec3<f32>(0.385f, 0.35f, 0.292f);
                } else {
                    local_32 = vec3<f32>(0.385f, 0.35f, 0.292f);
                }
                let _e7351 = local_32;
                col_3 = _e7351;
                let _e7352 = den_3;
                if _e7352 {
                    local_33 = 1.25f;
                } else {
                    local_33 = 1f;
                }
                let _e7356 = local_33;
                esc = _e7356;
            }
        }
        let _e7357 = p_17;
        if (distance(_e7357, vec2<f32>(175f, 37.9f)) < 24f) {
            {
                let _e7364 = p_17;
                d_19 = (_e7364 - vec2<f32>(175f, 37.9f));
                let _e7370 = d_19;
                let _e7374 = d_19;
                let _e7379 = d_19;
                let _e7384 = d_19;
                q_10 = vec2<f32>(((_e7370.x * 0.707f) + (_e7374.y * 0.707f)), ((-(_e7379.x) * 0.707f) + (_e7384.y * 0.707f)));
                let _e7390 = q_10;
                let _e7395 = q_10;
                let _e7401 = q_10;
                let _e7406 = q_10;
                den_4 = ((((_e7390.x > -9.2f) && (_e7395.y > -5.5f)) && (_e7401.x < 12.7f)) && (_e7406.y < 9f));
                let _e7412 = den_4;
                if _e7412 {
                    local_34 = vec3<f32>(0.36f, 0.285f, 0.235f);
                } else {
                    local_34 = vec3<f32>(0.262f, 0.25f, 0.232f);
                }
                let _e7422 = local_34;
                col_3 = _e7422;
                let _e7423 = den_4;
                if _e7423 {
                    {
                        let _e7424 = q_10;
                        rl = length(_e7424);
                        let _e7427 = q_10;
                        let _e7429 = q_10;
                        let _e7440 = rl;
                        ra = ((abs((fract((atan2(_e7427.y, _e7429.x) * 1.27324f)) - 0.5f)) * 0.7854f) * _e7440);
                        let _e7443 = rl;
                        let _e7446 = ra;
                        if ((_e7443 > 2.4f) && (_e7446 < 0.15f)) {
                            col_3 = vec3<f32>(0.262f, 0.25f, 0.232f);
                        }
                    }
                }
                let _e7454 = den_4;
                if _e7454 {
                    local_35 = 0.5f;
                } else {
                    local_35 = 1f;
                }
                let _e7458 = local_35;
                esc = _e7458;
            }
        }
        let _e7459 = gr_2;
        if (_e7459 > 0.5f) {
            let _e7462 = q_10;
            let _e7463 = gr_2;
            let _e7464 = hiladas(_e7462, _e7463);
            local_36 = _e7464;
        } else {
            let _e7465 = q_10;
            let _e7466 = esc;
            let _e7469 = c_4;
            let _e7477 = losas(((_e7465 / vec2(_e7466)) + ((_e7469.xy - vec2(0.5f)) * 0.012f)));
            local_36 = _e7477;
        }
        let _e7479 = local_36;
        lz_1 = _e7479;
        let _e7482 = lz_1;
        let _e7484 = esc;
        lz_1.x = (_e7482.x * _e7484);
        let _e7486 = p_17;
        let _e7488 = fwidth(_e7486.x);
        let _e7489 = p_17;
        let _e7491 = fwidth(_e7489.y);
        fw_6 = max(_e7488, _e7491);
        let _e7496 = b_3;
        let _e7502 = esc;
        jz_1 = ((0.004f + (0.007f * _e7496.y)) * mix(1f, 0.8f, step(_e7502, 0.9f)));
        let _e7509 = jz_1;
        let _e7510 = jz_1;
        let _e7513 = fw_6;
        let _e7515 = lz_1;
        let _e7522 = fw_6;
        let _e7530 = c_4;
        j_8 = (((1f - smoothstep(_e7509, ((_e7510 + 0.003f) + _e7513), _e7515.x)) * (1f - smoothstep(0.04f, 0.18f, _e7522))) * (0.5f + (0.5f * smoothstep(0.3f, 0.6f, _e7530.z))));
        let _e7537 = p_17;
        let _e7540 = textureSample(tx_tNoise, SR, (_e7537 * 3.1f));
        g3_3 = _e7540;
        let _e7542 = col_3;
        let _e7545 = lz_1;
        let _e7556 = lz_1;
        let _e7568 = g3_3;
        let _e7577 = a_5;
        let _e7585 = j_8;
        pt = (((((_e7542 * (0.8f + (0.36f * _e7545.y))) * mix(vec3(1f), vec3<f32>(1.1f, 0.97f, 0.86f), vec3((fract((_e7556.y * 17.3f)) * 0.7f)))) * (0.84f + (0.32f * _e7568.w))) * (1f - (0.12f * smoothstep(0.5f, 0.7f, _e7577.y)))) * (1f - (0.52f * _e7585)));
        let _e7589 = gr_2;
        if (_e7589 > 0.5f) {
            {
                let _e7592 = lz_1;
                h_6 = _e7592.y;
                let _e7595 = h_6;
                h2_ = fract((_e7595 * 17.3f));
                let _e7603 = fw_6;
                lj = (1f - smoothstep(0.05f, 0.3f, _e7603));
                let _e7609 = b_3;
                jz_1 = (0.0022f + (0.0022f * _e7609.y));
                let _e7614 = jz_1;
                let _e7615 = jz_1;
                let _e7618 = fw_6;
                let _e7620 = lz_1;
                let _e7627 = fw_6;
                j_8 = ((1f - smoothstep(_e7614, ((_e7615 + 0.002f) + _e7618), _e7620.x)) * (1f - smoothstep(0.03f, 0.14f, _e7627)));
                let _e7631 = gr_2;
                if (_e7631 < 1.5f) {
                    let _e7634 = h_6;
                    if (_e7634 < 0.52f) {
                        local_39 = vec3<f32>(0.405f, 0.36f, 0.278f);
                    } else {
                        let _e7641 = h_6;
                        if (_e7641 < 0.7f) {
                            local_38 = vec3<f32>(0.455f, 0.375f, 0.245f);
                        } else {
                            let _e7648 = h_6;
                            if (_e7648 < 0.86f) {
                                local_37 = vec3<f32>(0.415f, 0.395f, 0.345f);
                            } else {
                                local_37 = vec3<f32>(0.315f, 0.262f, 0.185f);
                            }
                            let _e7660 = local_37;
                            local_38 = _e7660;
                        }
                        let _e7662 = local_38;
                        local_39 = _e7662;
                    }
                    let _e7664 = local_39;
                    local_42 = _e7664;
                } else {
                    let _e7665 = gr_2;
                    if (_e7665 < 2.5f) {
                        local_41 = vec3<f32>(0.5f, 0.495f, 0.47f);
                    } else {
                        let _e7672 = gr_2;
                        if (_e7672 < 3.5f) {
                            local_40 = vec3<f32>(0.17f, 0.17f, 0.165f);
                        } else {
                            local_40 = vec3<f32>(0.425f, 0.425f, 0.41f);
                        }
                        let _e7684 = local_40;
                        local_41 = _e7684;
                    }
                    let _e7686 = local_41;
                    local_42 = _e7686;
                }
                let _e7688 = local_42;
                g_9 = _e7688;
                grn = 1f;
                let _e7691 = gr_2;
                if (_e7691 < 1.5f) {
                    local_43 = vec3<f32>(0.402f, 0.354f, 0.271f);
                } else {
                    let _e7698 = g_9;
                    local_43 = _e7698;
                }
                let _e7700 = local_43;
                let _e7701 = g_9;
                let _e7702 = lj;
                let _e7706 = h2_;
                let _e7711 = lj;
                let _e7717 = g3_3;
                let _e7726 = a_5;
                let _e7734 = j_8;
                pt = ((((mix(_e7700, _e7701, vec3(_e7702)) * (1f + (((_e7706 - 0.5f) * 0.2f) * _e7711))) * (0.88f + (0.24f * _e7717.w))) * (1f - (0.1f * smoothstep(0.5f, 0.7f, _e7726.y)))) * (1f - (0.5f * _e7734)));
                let _e7741 = fw_6;
                let _e7743 = ran;
                rn = (1f - smoothstep(0.028f, (0.034f + _e7741), _e7743));
                let _e7747 = pt;
                let _e7750 = rn;
                let _e7752 = fw_6;
                pt = mix(_e7747, vec3(0.018f), vec3((_e7750 * clamp((0.06f / (_e7752 + 0.03f)), 0f, 1f))));
            }
        }
    }
    let _e7763 = wStone;
    let _e7765 = grn;
    let _e7769 = pt;
    let _e7772 = b_3;
    lay(14i, (_e7763 * (1f - _e7765)), 3.2f, (_e7769 * (0.82f + (0.36f * _e7772.x))), 0f, 0f);
    let _e7779 = grn;
    if (_e7779 > 0.5f) {
        {
            let _e7782 = p_17;
            let _e7785 = textureSample(tx_tNoise, SR, (_e7782 * 7.3f));
            q3_ = _e7785;
            let _e7787 = gA;
            let _e7788 = pt;
            let _e7791 = q3_;
            let _e7796 = wStone;
            gA = (_e7787 + ((_e7788 * (0.9f + (0.2f * _e7791.z))) * _e7796));
            let _e7799 = gB;
            let _e7800 = q3_;
            let _e7811 = p_17;
            let _e7813 = fwidth(_e7811.x);
            let _e7814 = p_17;
            let _e7816 = fwidth(_e7814.y);
            let _e7820 = ((-((_e7800.xy - vec2(0.5f))) * 0.07f) * (1f - smoothstep(0.02f, 0.1f, (_e7813 + _e7816))));
            let _e7825 = wStone;
            gB = (_e7799 + (vec3<f32>(_e7820.x, _e7820.y, 0.7f) * _e7825));
        }
    }
    let _e7829 = wGrass;
    let _e7831 = dry;
    let _e7843 = b_3;
    let _e7849 = a_5;
    let _e7855 = mx;
    lay(2i, (_e7829 * (1f - _e7831)), 2.3f, (mix(vec3<f32>(0.054f, 0.08f, 0.026f), vec3<f32>(0.084f, 0.106f, 0.038f), vec3(_e7843.x)) * (0.8f + (0.4f * _e7849.y))), 1f, _e7855);
    let _e7857 = wGrass;
    let _e7858 = dry;
    let _e7867 = a_5;
    let _e7873 = mx;
    lay(3i, (_e7857 * _e7858), 1.9f, (vec3<f32>(0.128f, 0.118f, 0.066f) * (0.8f + (0.4f * _e7867.y))), 1f, _e7873);
    let _e7875 = wBike;
    lay(4i, _e7875, 2f, vec3<f32>(0.245f, 0.08f, 0.058f), 0f, 0f);
    let _e7884 = wSand;
    let _e7892 = b_3;
    let _e7898 = mx;
    lay(4i, _e7884, 2.4f, (vec3<f32>(0.345f, 0.262f, 0.165f) * (0.82f + (0.36f * _e7892.y))), 1f, _e7898);
    let _e7901 = a_5;
    let _e7905 = b_3;
    sg = smoothstep(0.44f, 0.6f, ((_e7901.x * 0.6f) + (_e7905.y * 0.4f)));
    let _e7913 = wSoil;
    let _e7915 = sg;
    let _e7924 = mx;
    lay(6i, (_e7913 * (1f - _e7915)), 2.6f, vec3<f32>(0.185f, 0.142f, 0.092f), 1f, _e7924);
    let _e7926 = wSoil;
    let _e7927 = sg;
    let _e7935 = mx;
    lay(3i, (_e7926 * _e7927), 2.1f, vec3<f32>(0.135f, 0.128f, 0.058f), 1f, _e7935);
    let _e7936 = wCam;
    if (_e7936 > 0.004f) {
        {
            let _e7940 = gA;
            let _e7941 = p_17;
            let _e7942 = a_5;
            let _e7943 = b_3;
            let _e7944 = c_4;
            let _e7945 = cc_2;
            let _e7947 = vN;
            let _e7953 = campo(_e7941, _e7942, _e7943, _e7944, _e7945, (1f - normalize(_e7947).y), (&cn));
            let _e7954 = wCam;
            gA = (_e7940 + (_e7953 * _e7954));
            let _e7957 = gB;
            let _e7958 = cn;
            let _e7959 = wCam;
            gB = (_e7957 + (_e7958 * _e7959));
        }
    }
    let _e7962 = kr;
    let _e7965 = kr;
    let _e7971 = cascoH;
    ed = ((_e7962.x * (1f - _e7965.z)) * (1f - min(1f, _e7971)));
    let _e7976 = ed;
    let _e7978 = dentro;
    let _e7979 = borde;
    ed = (_e7976 * (1f - max(_e7978, _e7979)));
    let _e7985 = ed;
    let _e7990 = ed;
    let _e7995 = e_1;
    let _e8001 = kr;
    let _e8003 = kr;
    cu = (((smoothstep(0.16f, 0.26f, _e7985) * (1f - smoothstep(0.4f, 0.5f, _e7990))) * (1f - (_e7995 * 2f))) * step(0.35f, (_e8001.y + _e8003.x)));
    let _e8011 = ed;
    let _e8016 = ed;
    let _e8021 = k_6;
    gu = ((smoothstep(0.46f, 0.58f, _e8011) * (1f - smoothstep(0.72f, 0.95f, _e8016))) * (1f - _e8021.y));
    let _e8026 = gA;
    let _e8033 = c_4;
    let _e8038 = cu;
    gA = mix(_e8026, (vec3<f32>(0.31f, 0.3f, 0.28f) * (0.75f + (0.5f * _e8033.x))), vec3((clamp(_e8038, 0f, 1f) * 0.75f)));
    let _e8046 = gA;
    let _e8049 = gu;
    gA = (_e8046 * (1f - (0.38f * _e8049)));
    let _e8053 = dentro;
    if (_e8053 > 0.5f) {
        {
            let _e8056 = vD;
            r_5 = -(_e8056.x);
            let _e8063 = r_5;
            let _e8065 = b_3;
            let _e8075 = c_4;
            let _e8079 = b_3;
            arr = ((1f - smoothstep(0.02f, 0.45f, (_e8063 + (0.35f * (_e8065.z - 0.5f))))) * smoothstep(0.35f, 0.62f, ((_e8075.y * 0.6f) + (_e8079.x * 0.5f))));
            let _e8087 = gA;
            let _e8094 = c_4;
            let _e8099 = arr;
            gA = mix(_e8087, (vec3<f32>(0.105f, 0.085f, 0.06f) * (0.6f + (0.8f * _e8094.w))), vec3((_e8099 * 0.62f)));
            let _e8106 = a_5;
            vie = smoothstep(0.4f, 0.62f, _e8106.z);
            let _e8110 = gA;
            let _e8113 = vie;
            gA = (_e8110 * (0.94f + (0.3f * _e8113)));
            let _e8117 = gA;
            let _e8120 = b_3;
            gA = (_e8117 * (1f + (0.1f * (_e8120.y - 0.5f))));
            let _e8129 = c_4;
            let _e8133 = b_3;
            ac_1 = smoothstep(0.6f, 0.72f, ((_e8129.z * 0.6f) + (_e8133.z * 0.5f)));
            let _e8140 = gA;
            let _e8143 = ac_1;
            gA = (_e8140 * (1f - (0.13f * _e8143)));
        }
    } else {
        {
            let _e8147 = gA;
            let _e8150 = borde;
            let _e8155 = vD;
            let _e8162 = b_3;
            gA = (_e8147 * (1f - (((0.3f * _e8150) * (1f - smoothstep(0.15f, 0.4f, _e8155.x))) * (0.4f + (0.6f * _e8162.y)))));
        }
    }
    let _e8171 = p_17;
    let _e8177 = textureSample(tx_tNoise, SR, ((_e8171 * 0.37f) + vec2(0.3f)));
    let _e8180 = wPave;
    let _e8181 = wStone;
    sp = (smoothstep(0.8f, 0.84f, _e8177.w) * (_e8180 + _e8181));
    let _e8185 = gA;
    let _e8188 = sp;
    gA = (_e8185 * (1f - (0.3f * _e8188)));
    let _e8192 = diffuseColor;
    let _e8194 = gA;
    diffuseColor.x = _e8194.x;
    diffuseColor.y = _e8194.y;
    diffuseColor.z = _e8194.z;
    let _e8201 = gB;
    gRough = clamp(_e8201.z, 0.35f, 1f);
    let _e8206 = gRough;
    let _e8208 = gRough;
    let _e8212 = wRoad;
    let _e8213 = wStone;
    gRough = mix(_e8206, max(0.42f, (_e8208 - 0.12f)), (_e8212 + (_e8213 * 0.5f)));
    let _e8218 = gB;
    gN = _e8218.xy;
    {
        let _e8220 = cascoR;
        let _e8221 = cascoH;
        let _e8223 = wRoad;
        let _e8225 = wPave;
        let _e8227 = wStone;
        let _e8229 = wLine;
        let _e8231 = wBike;
        hard = ((((((_e8220 + _e8221) + _e8223) + _e8225) + _e8227) + _e8229) + (_e8231 * 0.6f));
        let _e8238 = vN;
        up = smoothstep(0.965f, 0.995f, normalize(_e8238).y);
        let _e8243 = a_5;
        let _e8247 = b_3;
        let _e8252 = c_4;
        pz = (((_e8243.y * 0.5f) + (_e8247.y * 0.34f)) + (_e8252.x * 0.16f));
        let _e8258 = dentro;
        if (_e8258 > 0.5f) {
            let _e8261 = pz;
            let _e8266 = vD;
            let _e8275 = vD;
            pz = (_e8261 + ((0.085f * (1f - smoothstep(0.1f, 1.5f, -(_e8266.x)))) - (0.055f * smoothstep(1.2f, 3f, -(_e8275.x)))));
        }
        let _e8283 = pz;
        let _e8284 = fwidth(_e8283);
        pw = (0.018f + min((_e8284 * 1.5f), 0.06f));
        let _e8293 = wRoad;
        let _e8296 = pw;
        let _e8300 = wRoad;
        let _e8303 = pw;
        let _e8305 = pz;
        let _e8306 = gu;
        let _e8311 = c_4;
        let _e8318 = hard;
        let _e8320 = up;
        let _e8326 = global.U_DE[6];
        pud = (((smoothstep(((0.583f - (0.045f * _e8293)) - _e8296), ((0.583f - (0.045f * _e8300)) + _e8303), ((_e8305 + (_e8306 * 0.1f)) + (0.018f * (_e8311.z - 0.5f)))) * _e8318) * _e8320) * smoothstep(0.25f, 0.8f, _e8326.x));
        let _e8331 = diffuseColor;
        let _e8333 = diffuseColor;
        let _e8338 = hard;
        let _e8342 = global.U_DE[6];
        let _e8347 = pud;
        let _e8351 = (_e8333.xyz * (mix(1f, mix(0.72f, 0.56f, _e8338), _e8342.x) * (1f - (0.35f * _e8347))));
        diffuseColor.x = _e8351.x;
        diffuseColor.y = _e8351.y;
        diffuseColor.z = _e8351.z;
        let _e8358 = gRough;
        let _e8361 = hard;
        let _e8365 = global.U_DE[6];
        gRough = mix(_e8358, mix(0.62f, 0.34f, _e8361), _e8365.x);
        let _e8368 = gRough;
        let _e8370 = pud;
        gRough = mix(_e8368, 0.06f, _e8370);
        let _e8372 = gN;
        let _e8375 = pud;
        gN = (_e8372 * (1f - (0.96f * _e8375)));
        let _e8379 = gN;
        let _e8384 = global.U_DE[6];
        gN = (_e8379 * (1f - (0.35f * _e8384.x)));
        let _e8389 = pud;
        let _e8392 = hard;
        let _e8395 = global.U_DE[6];
        let _e8404 = vViewPosition;
        gRef = (max((_e8389 * 0.82f), ((_e8392 * _e8395.x) * 0.17f)) * (1f - smoothstep(260f, 420f, length(_e8404))));
    }
    let _e8409 = gRough;
    roughnessFactor = _e8409;
    let _e8413 = global.U_DE[2];
    metalnessFactor = _e8413.x;
    let _e8416 = FrontFaP;
    if _e8416 {
        local_44 = 1f;
    } else {
        local_44 = -1f;
    }
    let _e8421 = local_44;
    faceDirection = _e8421;
    let _e8423 = vNormal;
    normal = normalize(_e8423);
    let _e8426 = normal;
    nonPerturbedNormal = _e8426;
    {
        let _e8430 = vViewPosition;
        nf = (1f / (1f + (length(_e8430) * 0.012f)));
        let _e8437 = vN;
        let _e8439 = gN;
        let _e8442 = gN;
        let _e8448 = nf;
        wn = normalize((normalize(_e8437) + ((vec3<f32>(_e8439.x, 0f, -(_e8442.y)) * 0.95f) * _e8448)));
        let _e8453 = viewMatrix;
        let _e8454 = wn;
        normal = normalize((_e8453 * vec4<f32>(_e8454.x, _e8454.y, _e8454.z, 0f)).xyz);
    }
    material.specularColor = vec3(0.04f);
    let _e8469 = diffuseColor;
    let _e8471 = metalnessFactor;
    material.specularColorBlended = mix(vec3(0.04f), _e8469.xyz, vec3(_e8471));
    let _e8475 = diffuseColor;
    material.diffuseColor = _e8475.xyz;
    let _e8478 = roughnessFactor;
    material.roughness = _e8478;
    directLight.color = vec3(1f);
    let _e8482 = diffuseColor;
    oBase = _e8482;
    let _e8483 = totalEmissiveRadiance;
    oEmi = _e8483;
    let _e8484 = roughnessFactor;
    let _e8485 = metalnessFactor;
    let _e8486 = material;
    oRM = vec4<f32>(_e8484, _e8485, _e8486.specularColor.x, 1f);
    let _e8491 = normal;
    let _e8497 = viewMatrix;
    oNor = normalize((vec4<f32>(_e8491.x, _e8491.y, _e8491.z, 0f) * _e8497).xyz);
    let _e8501 = directLight;
    oSun = _e8501.color;
    let _e8503 = reflectedLight;
    oDif = _e8503.indirectDiffuse;
    let _e8505 = reflectedLight;
    oSpe = _e8505.indirectSpecular;
    let _e8509 = gRef;
    FragColP.w = (1f - _e8509);
    return;
}

fn main_1() {
    frag_main();
    let _e58 = oBase;
    salP = _e58;
    return;
}


struct Sal {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec4<f32>,
  @location(1) wn: vec3<f32>,
  @location(2) vTo: f32,
  @location(3) vW: vec3<f32>,
  @location(4) vN: vec3<f32>,
  @location(5) vD: vec3<f32>,
  @location(6) vK: f32,
  @location(7) @interpolate(flat) vR: vec2<f32>,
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
  vTo = i.vTo;
  vW = i.vW;
  vN = i.vN;
  vD = i.vD;
  vK = i.vK;
  vR = i.vR;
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
