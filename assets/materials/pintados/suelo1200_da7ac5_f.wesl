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
var tx_tCamC: texture_2d<f32>;
@group(3) @binding(11) 
var tx_tCamM: texture_2d<f32>;
@group(3) @binding(12) 
var tx_tRoca: texture_2d<f32>;
@group(3) @binding(13) 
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
    let _e19 = x_1;
    let _e20 = x_1;
    return (_e19 * _e20);
}

fn dYn(v: f32) -> f32 {
    var v_1: f32;

    v_1 = v;
    let _e19 = v_1;
    let _e20 = dpdy(_e19);
    return -(_e20);
}

fn dYn_1(v_2: vec2<f32>) -> vec2<f32> {
    var v_3: vec2<f32>;

    v_3 = v_2;
    let _e19 = v_3;
    let _e20 = dpdy(_e19);
    return -(_e20);
}

fn dYn_2(v_4: vec3<f32>) -> vec3<f32> {
    var v_5: vec3<f32>;

    v_5 = v_4;
    let _e19 = v_5;
    let _e20 = dpdy(_e19);
    return -(_e20);
}

fn inverseTransformDirection(dir: vec3<f32>, m: mat4x4<f32>) -> vec3<f32> {
    var dir_1: vec3<f32>;
    var m_1: mat4x4<f32>;

    dir_1 = dir;
    m_1 = m;
    let _e21 = dir_1;
    let _e27 = m_1;
    return normalize((vec4<f32>(_e21.x, _e21.y, _e21.z, 0f) * _e27).xyz);
}

fn rel(l: i32, p: vec2<f32>) -> vec3<f32> {
    var l_1: i32;
    var p_1: vec2<f32>;
    var local: array<vec3<f32>, 23> = MED;

    l_1 = l;
    p_1 = p;
    let _e47 = p_1;
    let _e48 = l_1;
    let _e52 = vec3<f32>(_e47.x, _e47.y, f32(_e48));
    let _e56 = textureSample(tx_tCol, SR, _e52.xy, i32(floor(_e52.z + 0.5)));
    let _e58 = l_1;
    let _e62 = local[_e58];
    return (_e56.xyz / _e62);
}

fn nrm(l_2: i32, p_2: vec2<f32>) -> vec3<f32> {
    var l_3: i32;
    var p_3: vec2<f32>;
    var v_6: vec3<f32>;

    l_3 = l_2;
    p_3 = p_2;
    let _e47 = p_3;
    let _e48 = l_3;
    let _e52 = vec3<f32>(_e47.x, _e47.y, f32(_e48));
    let _e56 = textureSample(tx_tNrm, SR, _e52.xy, i32(floor(_e52.z + 0.5)));
    v_6 = _e56.xyz;
    let _e59 = v_6;
    let _e65 = ((_e59.xy * 2f) - vec2(1f));
    let _e66 = v_6;
    return vec3<f32>(_e65.x, _e65.y, _e66.z);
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
    let _e54 = k_1;
    i = (i32((_e54 + 0.5f)) - 1i);
    w1_ = 9f;
    o1_ = 0f;
    s1_ = 0f;
    let _e63 = i;
    if (_e63 < 0i) {
        return vec4(0f);
    }
    let _e69 = i;
    let _e72 = textureLoad(tx_tCaS, vec2<i32>(0i, _e69), 0i);
    A = _e72;
    let _e75 = i;
    let _e78 = textureLoad(tx_tCaS, vec2<i32>(1i, _e75), 0i);
    B = _e78;
    let _e80 = A;
    let _e82 = A;
    d = (_e80.zw - _e82.xy);
    let _e86 = p_5;
    let _e87 = A;
    q = (_e86 - _e87.xy);
    let _e91 = d;
    l_4 = length(_e91);
    let _e94 = q;
    let _e95 = d;
    let _e97 = l_4;
    t = (dot(_e94, _e95) / _e97);
    let _e100 = d;
    let _e101 = l_4;
    d = (_e100 / vec2(_e101));
    let _e104 = B;
    let _e106 = t;
    s1_ = (_e104.z + _e106);
    let _e108 = q;
    let _e111 = d;
    let _e114 = q;
    let _e116 = d;
    o1_ = ((-(_e108.x) * _e111.y) + (_e114.y * _e116.x));
    let _e120 = q;
    let _e121 = d;
    let _e122 = t;
    let _e124 = l_4;
    let _e129 = B;
    w1_ = (length((_e120 - (_e121 * clamp(_e122, 0f, _e124)))) - _e129.x);
    let _e132 = d;
    let _e133 = B;
    let _e135 = B;
    return vec4<f32>(_e132.x, _e132.y, _e133.y, _e135.x);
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
    let _e54 = k_3;
    i_1 = (i32((_e54 + 0.5f)) - 1i);
    w2_ = 9f;
    o2_ = 0f;
    s2_ = 0f;
    let _e63 = i_1;
    if (_e63 < 0i) {
        return vec4(0f);
    }
    let _e69 = i_1;
    let _e72 = textureLoad(tx_tCaS, vec2<i32>(0i, _e69), 0i);
    A_1 = _e72;
    let _e75 = i_1;
    let _e78 = textureLoad(tx_tCaS, vec2<i32>(1i, _e75), 0i);
    B_1 = _e78;
    let _e80 = A_1;
    let _e82 = A_1;
    d_1 = (_e80.zw - _e82.xy);
    let _e86 = p_7;
    let _e87 = A_1;
    q_1 = (_e86 - _e87.xy);
    let _e91 = d_1;
    l_5 = length(_e91);
    let _e94 = q_1;
    let _e95 = d_1;
    let _e97 = l_5;
    t_1 = (dot(_e94, _e95) / _e97);
    let _e100 = d_1;
    let _e101 = l_5;
    d_1 = (_e100 / vec2(_e101));
    let _e104 = B_1;
    let _e106 = t_1;
    s2_ = (_e104.z + _e106);
    let _e108 = q_1;
    let _e111 = d_1;
    let _e114 = q_1;
    let _e116 = d_1;
    o2_ = ((-(_e108.x) * _e111.y) + (_e114.y * _e116.x));
    let _e120 = q_1;
    let _e121 = d_1;
    let _e122 = t_1;
    let _e124 = l_5;
    let _e129 = B_1;
    w2_ = (length((_e120 - (_e121 * clamp(_e122, 0f, _e124)))) - _e129.x);
    let _e132 = d_1;
    let _e133 = B_1;
    let _e135 = B_1;
    return vec4<f32>(_e132.x, _e132.y, _e133.y, _e135.x);
}

fn caH(v_7: vec2<f32>) -> f32 {
    var v_8: vec2<f32>;

    v_8 = v_7;
    let _e52 = v_8;
    return fract((sin(dot(_e52, vec2<f32>(41.3f, 17.9f))) * 9137.3f));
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
    let _e58 = v_10;
    let _e59 = a_1;
    f = floor((_e58 / _e59));
    let _e63 = f;
    let _e64 = g_1;
    let _e66 = caH(vec2<f32>(_e63, _e64));
    h = _e66;
    let _e70 = h;
    L = (0.55f + (0.4f * _e70));
    let _e74 = u_1;
    let _e75 = L;
    let _e77 = h;
    u_1 = ((_e74 / _e75) + (_e77 * 7f));
    let _e81 = u_1;
    i_2 = floor(_e81);
    let _e84 = v_10;
    let _e85 = f;
    let _e86 = a_1;
    y = (_e84 - (_e85 * _e86));
    let _e90 = u_1;
    let _e91 = i_2;
    let _e93 = i_2;
    let _e96 = u_1;
    let _e99 = L;
    let _e101 = y;
    let _e102 = a_1;
    let _e103 = y;
    let _e107 = i_2;
    let _e110 = f;
    let _e111 = g_1;
    let _e116 = caH(vec2<f32>((_e107 + 3f), (_e110 + (_e111 * 7f))));
    return vec2<f32>(min((min((_e90 - _e91), ((_e93 + 1f) - _e96)) * _e99), min(_e101, (_e102 - _e103))), _e116);
}

fn caJ(d_2: f32, j: f32, f_1: f32) -> f32 {
    var d_3: f32;
    var j_1: f32;
    var f_2: f32;

    d_3 = d_2;
    j_1 = j;
    f_2 = f_1;
    let _e57 = j_1;
    let _e59 = f_2;
    let _e64 = j_1;
    let _e66 = f_2;
    let _e71 = d_3;
    let _e76 = j_1;
    let _e78 = f_2;
    return ((1f - smoothstep(((_e57 - (0.5f * _e59)) - 0.001f), ((_e64 + (0.5f * _e66)) + 0.0015f), _e71)) * min(1f, ((2.2f * _e76) / _e78)));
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
    let _e52 = p_9;
    n = floor(_e52);
    let _e55 = p_9;
    let _e56 = n;
    f_3 = (_e55 - _e56);
    loop {
        let _e71 = j_2;
        if !((_e71 <= 1i)) {
            break;
        }
        i_3 = -1i;
        loop {
            let _e81 = i_3;
            if !((_e81 <= 1i)) {
                break;
            }
            {
                let _e88 = i_3;
                let _e90 = j_2;
                g_2 = vec2<f32>(f32(_e88), f32(_e90));
                let _e94 = g_2;
                let _e99 = n;
                let _e100 = g_2;
                let _e102 = caH((_e99 + _e100));
                let _e103 = n;
                let _e104 = g_2;
                let _e109 = caH(((_e103 + _e104) + vec2(37f)));
                let _e113 = f_3;
                c = (((_e94 + vec2(0.15f)) + (0.7f * vec2<f32>(_e102, _e109))) - _e113);
                let _e116 = c;
                let _e117 = c;
                d_4 = dot(_e116, _e117);
                let _e120 = d_4;
                let _e121 = a_2;
                if (_e120 < _e121) {
                    {
                        let _e123 = a_2;
                        b = _e123;
                        let _e124 = d_4;
                        a_2 = _e124;
                        let _e125 = c;
                        r = _e125;
                        let _e126 = n;
                        let _e127 = g_2;
                        let _e132 = caH(((_e126 + _e127) + vec2(11f)));
                        h_1 = _e132;
                    }
                } else {
                    let _e133 = b;
                    let _e134 = d_4;
                    b = min(_e133, _e134);
                }
            }
            continuing {
                let _e85 = i_3;
                i_3 = (_e85 + 1i);
            }
        }
        continuing {
            let _e75 = j_2;
            j_2 = (_e75 + 1i);
        }
    }
    let _e136 = b;
    let _e138 = a_2;
    let _e141 = h_1;
    let _e142 = a_2;
    return vec3<f32>((sqrt(_e136) - sqrt(_e138)), _e141, sqrt(_e142));
}

fn az(v_11: vec2<f32>) -> f32 {
    var v_12: vec2<f32>;

    v_12 = v_11;
    let _e54 = v_12;
    return fract((sin(dot(_e54, vec2<f32>(41.3f, 17.9f))) * 9137.3f));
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
    let _e56 = g_4;
    let _e59 = g_4;
    if ((_e56 > 1.5f) && (_e59 < 2.5f)) {
        {
            let _e63 = q_3;
            l_6 = length(_e63);
            let _e66 = q_3;
            let _e68 = q_3;
            u_2 = (atan2(_e66.y, _e68.x) * 15.756f);
            let _e74 = u_2;
            i_4 = floor(_e74);
            let _e77 = u_2;
            let _e78 = i_4;
            let _e80 = i_4;
            let _e83 = u_2;
            let _e89 = l_6;
            let _e95 = i_4;
            let _e98 = az(vec2<f32>(_e95, 5f));
            let _e99 = i_4;
            return vec4<f32>(min((min((_e77 - _e78), ((_e80 + 1f) - _e83)) * 0.62f), (0.25f - abs((_e89 - 9.77f)))), _e98, _e99, 0f);
        }
    }
    let _e102 = g_4;
    let _e105 = g_4;
    if ((_e102 > 2.5f) && (_e105 < 3.5f)) {
        {
            let _e109 = q_3;
            u_3 = (_e109 / vec2(0.1f));
            let _e114 = u_3;
            i_5 = floor(_e114);
            let _e117 = u_3;
            let _e118 = i_5;
            let _e120 = i_5;
            let _e124 = u_3;
            f_4 = (min((_e117 - _e118), ((_e120 + vec2(1f)) - _e124)) * 0.1f);
            let _e130 = f_4;
            let _e132 = f_4;
            let _e135 = i_5;
            let _e136 = az(_e135);
            let _e137 = i_5;
            return vec4<f32>(min(_e130.x, _e132.y), _e136, _e137.x, _e137.y);
        }
    }
    let _e141 = q_3;
    n_1 = floor((_e141.y / 1.5f));
    let _e147 = q_3;
    let _e149 = n_1;
    y_1 = (_e147.y - (_e149 * 1.5f));
    let _e154 = y_1;
    if (_e154 < 0.3f) {
        local_4 = vec3<f32>(0f, 0f, 0.3f);
    } else {
        let _e161 = y_1;
        if (_e161 < 0.5f) {
            local_3 = vec3<f32>(1f, 0.3f, 0.5f);
        } else {
            let _e168 = y_1;
            if (_e168 < 0.9f) {
                local_2 = vec3<f32>(2f, 0.5f, 0.9f);
            } else {
                let _e175 = y_1;
                if (_e175 < 1.1f) {
                    local_1 = vec3<f32>(3f, 0.9f, 1.1f);
                } else {
                    local_1 = vec3<f32>(4f, 1.1f, 1.5f);
                }
                let _e187 = local_1;
                local_2 = _e187;
            }
            let _e189 = local_2;
            local_3 = _e189;
        }
        let _e191 = local_3;
        local_4 = _e191;
    }
    let _e193 = local_4;
    r_1 = _e193;
    let _e195 = n_1;
    let _e198 = r_1;
    id = ((_e195 * 5f) + _e198.x);
    let _e202 = id;
    let _e205 = az(vec2<f32>(_e202, 3f));
    h_2 = _e205;
    let _e209 = h_2;
    L_1 = (0.6f + (0.2f * _e209));
    let _e213 = q_3;
    let _e215 = L_1;
    let _e217 = h_2;
    u_4 = ((_e213.x / _e215) + (_e217 * 7f));
    let _e222 = u_4;
    i_6 = floor(_e222);
    let _e226 = i_6;
    let _e227 = id;
    let _e229 = az(vec2<f32>(_e226, _e227));
    j_3 = ((0.62f * (_e229 - 0.5f)) + 0.31f);
    let _e236 = u_4;
    let _e237 = i_6;
    let _e239 = j_3;
    if ((_e236 - _e237) < _e239) {
        {
            let _e241 = i_6;
            i_6 = (_e241 - 1f);
            let _e245 = i_6;
            let _e246 = id;
            let _e248 = az(vec2<f32>(_e245, _e246));
            j_3 = ((0.62f * (_e248 - 0.5f)) + 0.31f);
        }
    }
    let _e255 = i_6;
    let _e258 = id;
    let _e260 = az(vec2<f32>((_e255 + 1f), _e258));
    j2_ = ((0.62f * (_e260 - 0.5f)) + 0.31f);
    let _e267 = u_4;
    let _e268 = i_6;
    let _e270 = j_3;
    let _e272 = i_6;
    let _e275 = j2_;
    let _e277 = u_4;
    let _e280 = L_1;
    let _e282 = y_1;
    let _e283 = r_1;
    let _e286 = r_1;
    let _e288 = y_1;
    let _e292 = i_6;
    let _e295 = id;
    let _e297 = az(vec2<f32>((_e292 + 9f), _e295));
    let _e298 = i_6;
    let _e299 = id;
    return vec4<f32>(min((min(((_e267 - _e268) - _e270), (((_e272 + 1f) + _e275) - _e277)) * _e280), min((_e282 - _e283.y), (_e286.z - _e288))), _e297, _e298, _e299);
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
    let _e54 = q_5;
    n_2 = floor((_e54.y / 2.15f));
    let _e60 = q_5;
    let _e62 = n_2;
    y_2 = (_e60.y - (_e62 * 2.15f));
    let _e67 = y_2;
    if (_e67 < 0.35f) {
        local_8 = vec3<f32>(0f, 0f, 0.35f);
    } else {
        let _e74 = y_2;
        if (_e74 < 0.85f) {
            local_7 = vec3<f32>(1f, 0.35f, 0.85f);
        } else {
            let _e81 = y_2;
            if (_e81 < 1.25f) {
                local_6 = vec3<f32>(2f, 0.85f, 1.25f);
            } else {
                let _e88 = y_2;
                if (_e88 < 1.85f) {
                    local_5 = vec3<f32>(3f, 1.25f, 1.85f);
                } else {
                    local_5 = vec3<f32>(4f, 1.85f, 2.15f);
                }
                let _e100 = local_5;
                local_6 = _e100;
            }
            let _e102 = local_6;
            local_7 = _e102;
        }
        let _e104 = local_7;
        local_8 = _e104;
    }
    let _e106 = local_8;
    r_2 = _e106;
    let _e108 = n_2;
    let _e111 = r_2;
    id_1 = ((_e108 * 5f) + _e111.x);
    let _e115 = id_1;
    let _e118 = az(vec2<f32>(_e115, 3f));
    h_3 = _e118;
    let _e122 = h_3;
    L_2 = (0.52f + (0.44f * _e122));
    let _e126 = q_5;
    let _e128 = L_2;
    let _e130 = h_3;
    u_5 = ((_e126.x / _e128) + (_e130 * 7f));
    let _e135 = u_5;
    i_7 = floor(_e135);
    let _e139 = i_7;
    let _e140 = id_1;
    let _e142 = az(vec2<f32>(_e139, _e140));
    j_4 = ((0.34f * (_e142 - 0.5f)) + 0.2f);
    let _e149 = u_5;
    let _e150 = i_7;
    let _e152 = j_4;
    if ((_e149 - _e150) < _e152) {
        {
            let _e154 = i_7;
            i_7 = (_e154 - 1f);
            let _e158 = i_7;
            let _e159 = id_1;
            let _e161 = az(vec2<f32>(_e158, _e159));
            j_4 = ((0.34f * (_e161 - 0.5f)) + 0.2f);
        }
    }
    let _e168 = i_7;
    let _e171 = id_1;
    let _e173 = az(vec2<f32>((_e168 + 1f), _e171));
    j2_1 = ((0.34f * (_e173 - 0.5f)) + 0.2f);
    let _e180 = u_5;
    let _e181 = i_7;
    let _e183 = j_4;
    let _e185 = i_7;
    let _e188 = j2_1;
    let _e190 = u_5;
    let _e193 = L_2;
    let _e195 = y_2;
    let _e196 = r_2;
    let _e199 = r_2;
    let _e201 = y_2;
    let _e205 = i_7;
    let _e208 = id_1;
    let _e210 = az(vec2<f32>((_e205 + 9f), _e208));
    let _e211 = i_7;
    let _e212 = id_1;
    return vec4<f32>(min((min(((_e180 - _e181) - _e183), (((_e185 + 1f) + _e188) - _e190)) * _e193), min((_e195 - _e196.y), (_e199.z - _e201))), _e210, _e211, _e212);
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
    let _e64 = w_1;
    if (_e64 < 0.004f) {
        return;
    }
    let _e67 = vW;
    let _e69 = sc_1;
    p_10 = (_e67.xz / vec2(_e69));
    let _e73 = l_8;
    let _e74 = p_10;
    let _e75 = rel(_e73, _e74);
    c_1 = _e75;
    let _e77 = l_8;
    let _e78 = p_10;
    let _e79 = nrm(_e77, _e78);
    q_6 = _e79;
    let _e81 = amp_1;
    if (_e81 > 0.5f) {
        {
            let _e84 = p_10;
            let _e88 = p_10;
            let _e93 = p_10;
            let _e97 = p_10;
            p2_ = ((vec2<f32>(((_e84.x * 0.73f) - (_e88.y * 0.68f)), ((_e93.x * 0.68f) + (_e97.y * 0.73f))) * 0.61f) + vec2(0.37f));
            let _e109 = c_1;
            let _e110 = l_8;
            let _e111 = p2_;
            let _e112 = rel(_e110, _e111);
            let _e113 = mixer_1;
            c_1 = mix(_e109, _e112, vec3(_e113));
            let _e116 = q_6;
            let _e117 = l_8;
            let _e118 = p2_;
            let _e119 = nrm(_e117, _e118);
            let _e120 = mixer_1;
            q_6 = mix(_e116, _e119, vec3(_e120));
        }
    }
    let _e123 = gA;
    let _e124 = c_1;
    let _e125 = tint_1;
    let _e127 = w_1;
    gA = (_e123 + ((_e124 * _e125) * _e127));
    let _e130 = gB;
    let _e131 = q_6;
    let _e132 = _e131.xy;
    let _e133 = q_6;
    let _e138 = w_1;
    gB = (_e130 + (vec3<f32>(_e132.x, _e132.y, _e133.z) * _e138));
    return;
}

fn piedra_tCanto_f(p_11: vec2<f32>) -> vec3<f32> {
    var p_12: vec2<f32>;
    var v_13: vec3<f32>;

    p_12 = p_11;
    let _e54 = p_12;
    let _e55 = textureSample(tx_tCanto, SR, _e54);
    v_13 = _e55.xyz;
    let _e58 = v_13;
    let _e64 = ((_e58.xy * 2f) - vec2(1f));
    let _e65 = v_13;
    return vec3<f32>(_e64.x, _e64.y, (pow(_e65.z, 2.2f) * 2f));
}

fn piedra_tRoca_f(p_13: vec2<f32>) -> vec3<f32> {
    var p_14: vec2<f32>;
    var v_14: vec3<f32>;

    p_14 = p_13;
    let _e54 = p_14;
    let _e55 = textureSample(tx_tRoca, SR, _e54);
    v_14 = _e55.xyz;
    let _e58 = v_14;
    let _e64 = ((_e58.xy * 2f) - vec2(1f));
    let _e65 = v_14;
    return vec3<f32>(_e64.x, _e64.y, (pow(_e65.z, 2.2f) * 2f));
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
    let _e65 = vViewPosition;
    dc = length(_e65);
    let _e71 = dc;
    cer = (1f - smoothstep(60f, 220f, _e71));
    let _e85 = cc_1;
    col = (pow(_e85.xyz, vec3(2.2f)) / vec3(1.9f));
    let _e94 = S;
    let _e95 = p_16;
    let _e96 = O;
    let _e97 = (_e95 - _e96);
    let _e99 = S;
    let _e100 = (2f * _e99);
    let _e105 = S;
    po = (_e94 - abs(((_e97 - (floor((_e97 / _e100)) * _e100)) - _e105)));
    let _e110 = po;
    let _e111 = S;
    let _e113 = textureSample(tx_tCamM, SC, (_e110 / _e111));
    m_2 = _e113.xy;
    let _e116 = po;
    let _e117 = b_2;
    let _e119 = b_2;
    let _e130 = S;
    let _e140 = textureLoad(tx_tCamM, vec2<i32>((clamp((_e116 + ((vec2<f32>(_e117.x, _e119.y) - vec2(0.5f)) * 2.6f)), vec2(0f), (_e130 - vec2(1f))) / vec2(4f))), 0i);
    bb = floor(((_e140.z * 255f) + 0.5f));
    let _e148 = bb;
    tipo = floor((_e148 / 40f));
    let _e153 = bb;
    an = ((_e153 - (floor((_e153 / 40f)) * 40f)) * 0.087266f);
    let _e162 = p_16;
    let _e164 = an;
    let _e167 = p_16;
    let _e169 = an;
    sx = ((_e162.x * sin(_e164)) + (_e167.y * cos(_e169)));
    let _e174 = p_16;
    let _e176 = an;
    let _e179 = p_16;
    let _e181 = an;
    su = ((_e174.x * cos(_e176)) - (_e179.y * sin(_e181)));
    let _e186 = col;
    let _e189 = a_4;
    let _e194 = b_2;
    col = (_e186 * ((0.8f + (0.26f * _e189.y)) + (0.18f * _e194.x)));
    let _e199 = tipo;
    let _e202 = tipo;
    if ((_e199 < 0.5f) || (_e202 > 4.5f)) {
        let _e206 = col;
        let _e219 = a_4;
        let _e225 = m_2;
        col = (_e206 * mix(vec3(1f), mix(vec3<f32>(1.1f, 1.02f, 0.74f), vec3<f32>(0.98f, 1.06f, 0.7f), vec3(smoothstep(0.45f, 0.62f, _e219.z))), vec3(((1f - (_e225.x * 0.6f)) * 0.85f))));
    }
    (*nn) = vec3<f32>(0f, 0f, 0.95f);
    let _e240 = p_16;
    let _e244 = rel(6i, (_e240 / vec2(2.6f)));
    tie = _e244;
    let _e247 = p_16;
    let _e251 = rel(3i, (_e247 / vec2(2.1f)));
    hie = _e251;
    let _e254 = p_16;
    let _e258 = nrm(6i, (_e254 / vec2(2.6f)));
    nt = _e258;
    let _e261 = p_16;
    let _e265 = nrm(3i, (_e261 / vec2(2.1f)));
    nh = _e265;
    let _e267 = tipo;
    let _e270 = tipo;
    if ((_e267 > 0.5f) && (_e270 < 3.5f)) {
        {
            let _e277 = dc;
            cer2_ = (1f - smoothstep(25f, 90f, _e277));
            let _e281 = tipo;
            if (_e281 < 1.5f) {
                {
                    let _e284 = sx;
                    let _e285 = b_2;
                    f_5 = ((_e284 + ((_e285.y - 0.5f) * 0.26f)) / 0.72f);
                    let _e298 = f_5;
                    let _e299 = fwidth(_e298);
                    fw = (1f - smoothstep(0.25f, 0.9f, _e299));
                    let _e303 = f_5;
                    let _e307 = fw;
                    s = (sin((_e303 * 6.2832f)) * _e307);
                    let _e310 = p_16;
                    let _e313 = piedra_tCanto_f((_e310 * 0.9f));
                    k_4 = _e313;
                    let _e315 = col;
                    let _e318 = tie;
                    let _e324 = s;
                    let _e327 = b_2;
                    let _e336 = k_4;
                    let _e340 = cer2_;
                    col = (_e315 * ((mix(vec3(1f), _e318, vec3(0.75f)) * (1f + ((0.2f * _e324) * (0.5f + _e327.z)))) * mix(1f, (0.55f + (0.45f * _e336.z)), (_e340 * 0.8f))));
                    let _e346 = nt;
                    let _e350 = k_4;
                    let _e354 = cer2_;
                    let _e357 = an;
                    let _e359 = an;
                    let _e362 = f_5;
                    let _e367 = fw;
                    let _e371 = b_2;
                    let _e376 = (((_e346.xy * 1.3f) + ((_e350.xy * 0.8f) * _e354)) + (((vec2<f32>(sin(_e357), cos(_e359)) * cos((_e362 * 6.2832f))) * _e367) * (0.12f + (0.3f * _e371.z))));
                    (*nn) = vec3<f32>(_e376.x, _e376.y, 0.95f);
                }
            } else {
                {
                    let _e381 = sx;
                    let _e382 = c_3;
                    let _e389 = b_2;
                    f_6 = (((_e381 + ((_e382.x - 0.5f) * 0.035f)) + ((_e389.x - 0.5f) * 0.06f)) / 0.17f);
                    let _e402 = f_6;
                    let _e403 = fwidth(_e402);
                    fw_1 = (1f - smoothstep(0.22f, 0.65f, _e403));
                    let _e410 = f_6;
                    let _e416 = fw_1;
                    s_1 = mix(0.5f, (0.5f + (0.5f * cos((_e410 * 6.2832f)))), _e416);
                    let _e421 = c_3;
                    let _e425 = b_2;
                    cla = smoothstep(0.3f, 0.62f, ((_e421.y * 0.6f) + (_e425.y * 0.4f)));
                    let _e432 = tipo;
                    if (_e432 < 2.5f) {
                        {
                            let _e435 = sx;
                            pas = floor((_e435 / 3.6f));
                            let _e440 = f_6;
                            let _e441 = pas;
                            f2_ = (_e440 + fract((sin((_e441 * 12.99f)) * 437.5f)));
                            let _e450 = f2_;
                            fi = floor((_e450 + 0.5f));
                            let _e455 = su;
                            let _e458 = dpdx(vec2<f32>(_e455, 0f));
                            dx = _e458;
                            let _e460 = su;
                            let _e463 = dYn_1(vec2<f32>(_e460, 0f));
                            dy = _e463;
                            let _e465 = su;
                            let _e468 = fi;
                            let _e472 = dx;
                            let _e475 = dy;
                            let _e478 = textureSampleGrad(tx_tNoise, SR, vec2<f32>((_e465 * 0.75f), (_e468 * 0.371f)), (_e472 * 0.75f), (_e475 * 0.75f));
                            q1_ = _e478;
                            let _e480 = su;
                            let _e483 = fi;
                            let _e487 = dx;
                            let _e490 = dy;
                            let _e493 = textureSampleGrad(tx_tNoise, SR, vec2<f32>((_e480 * 0.11f), (_e483 * 0.173f)), (_e487 * 0.11f), (_e490 * 0.11f));
                            q2_ = _e493;
                            let _e498 = dc;
                            con = (1f - smoothstep(2.5f, 15f, _e498));
                            let _e505 = f2_;
                            let _e511 = fw_1;
                            let _e514 = con;
                            s_1 = mix(0.5f, (0.5f + (0.5f * cos((_e505 * 6.2832f)))), (_e511 * mix(0.12f, 1f, _e514)));
                            let _e520 = q1_;
                            let _e524 = q1_;
                            let _e529 = q2_;
                            let _e539 = a_4;
                            let _e543 = q2_;
                            nace = (smoothstep(0.34f, 0.66f, (((_e520.x * 0.5f) + (_e524.z * 0.25f)) + (_e529.y * 0.35f))) * mix(0.45f, 1f, smoothstep(0.25f, 0.6f, ((_e539.z * 0.5f) + (_e543.x * 0.5f)))));
                            let _e554 = s_1;
                            let _e557 = c_3;
                            let _e564 = nace;
                            let _e565 = con;
                            let _e570 = cla;
                            v_15 = ((smoothstep(0.5f, 0.92f, ((_e554 * 0.62f) + (_e557.z * 0.42f))) * mix(0.42f, _e564, _e565)) * mix(0.5f, 1f, _e570));
                            let _e574 = tie;
                            let _e579 = tie;
                            let _e590 = b_2;
                            so = ((mix(vec3(dot(_e574, vec3(0.33f))), _e579, vec3(0.5f)) * vec3<f32>(0.118f, 0.086f, 0.058f)) * (0.8f + (0.4f * _e590.y)));
                            let _e602 = c_3;
                            ve = (vec3<f32>(0.05f, 0.092f, 0.024f) * (0.65f + (0.7f * _e602.w)));
                            let _e608 = so;
                            let _e609 = ve;
                            let _e610 = v_15;
                            ce = mix(_e608, _e609, vec3(_e610));
                            let _e614 = col;
                            let _e617 = tie;
                            let _e622 = ce;
                            let _e624 = col;
                            let _e633 = cer2_;
                            let _e634 = fw_1;
                            col = mix((_e614 * mix(vec3(1f), _e617, vec3(0.35f))), (_e622 * mix(1f, (dot(_e624, vec3(0.33f)) / 0.062f), 0.6f)), vec3((_e633 * _e634)));
                            let _e638 = nt;
                            let _e643 = v_15;
                            let _e646 = an;
                            let _e648 = an;
                            let _e651 = s_1;
                            let _e657 = fw_1;
                            let _e659 = con;
                            let _e661 = (((_e638.xy * 0.8f) * (1f - _e643)) + ((((vec2<f32>(sin(_e646), cos(_e648)) * (_e651 - 0.5f)) * 0.24f) * _e657) * _e659));
                            (*nn) = vec3<f32>(_e661.x, _e661.y, 0.9f);
                        }
                    } else {
                        {
                            let _e668 = s_1;
                            let _e671 = c_3;
                            v_16 = smoothstep(0.5f, 0.78f, ((_e668 * 0.7f) + (_e671.z * 0.46f)));
                            let _e682 = hie;
                            let _e686 = c_3;
                            pj = ((vec3<f32>(0.3f, 0.235f, 0.125f) * _e682) * (0.7f + (0.5f * _e686.w)));
                            let _e696 = tie;
                            so_1 = (vec3<f32>(0.125f, 0.094f, 0.06f) * _e696);
                            let _e699 = col;
                            let _e702 = hie;
                            let _e707 = so_1;
                            let _e708 = pj;
                            let _e709 = v_16;
                            let _e711 = cla;
                            let _e717 = col;
                            let _e726 = cer2_;
                            let _e727 = fw_1;
                            col = mix((_e699 * mix(vec3(1f), _e702, vec3(0.55f))), (mix(_e707, _e708, vec3(max(_e709, (0.35f * _e711)))) * mix(1f, (dot(_e717, vec3(0.33f)) / 0.155f), 0.6f)), vec3((_e726 * max(_e727, 0.4f))));
                            let _e733 = nt;
                            let _e735 = nh;
                            let _e737 = v_16;
                            let _e741 = (mix(_e733.xy, _e735.xy, vec2(_e737)) * 0.9f);
                            (*nn) = vec3<f32>(_e741.x, _e741.y, 0.92f);
                        }
                    }
                }
            }
            let _e748 = sx;
            rod = smoothstep(0.93f, 0.97f, abs(((fract((_e748 / 18f)) * 2f) - 1f)));
            let _e759 = col;
            let _e762 = rod;
            let _e764 = tipo;
            if (_e764 < 1.5f) {
                local_9 = 0.4f;
            } else {
                local_9 = 1f;
            }
            let _e770 = local_9;
            col = (_e759 * (1f - ((0.22f * _e762) * _e770)));
        }
    } else {
        {
            let _e776 = a_4;
            let _e780 = b_2;
            hb = smoothstep(0.3f, 0.58f, ((_e776.x * 0.45f) + (_e780.y * 0.55f)));
            let _e787 = tipo;
            let _e790 = tipo;
            if ((_e787 < 3.5f) || (_e790 > 4.5f)) {
                {
                    let _e796 = a_4;
                    let _e800 = c_3;
                    ve_1 = smoothstep(0.46f, 0.66f, ((_e796.z * 0.6f) + (_e800.x * 0.4f)));
                    let _e807 = col;
                    let _e816 = ve_1;
                    let _e822 = col;
                    let _e833 = hb;
                    let _e837 = m_2;
                    col = mix(_e807, (mix(vec3<f32>(0.225f, 0.19f, 0.108f), vec3<f32>(0.098f, 0.112f, 0.046f), vec3((_e816 * 0.75f))) * mix(1f, (dot(_e822, vec3(0.33f)) / 0.13f), 0.6f)), vec3(((0.35f + (0.4f * _e833)) * (1f - (_e837.x * 0.8f)))));
                }
            }
            let _e845 = p_16;
            let _e848 = piedra_tCanto_f((_e845 * 0.42f));
            k_5 = _e848;
            let _e850 = tie;
            let _e851 = hie;
            let _e852 = hb;
            su3_ = mix(_e850, _e851, vec3((_e852 * 0.85f)));
            let _e859 = hb;
            let _e863 = cer;
            ca = ((1f - (_e859 * 0.7f)) * _e863);
            let _e866 = su3_;
            let _e867 = k_5;
            let _e872 = tie;
            let _e877 = ca;
            su3_ = mix(_e866, (vec3(_e867.z) * mix(vec3(1f), _e872, vec3(0.3f))), vec3((_e877 * 0.75f)));
            let _e882 = tipo;
            let _e885 = tipo;
            if ((_e882 > 3.5f) && (_e885 < 4.5f)) {
                {
                    let _e892 = dc;
                    d_5 = (1f - smoothstep(500f, 950f, _e892));
                    let _e898 = a_4;
                    let _e902 = b_2;
                    let _e907 = c_3;
                    mu = smoothstep(0.5f, 0.64f, (((_e898.z * 0.55f) + (_e902.y * 0.3f)) + (_e907.x * 0.18f)));
                    let _e916 = a_4;
                    let _e920 = b_2;
                    let _e925 = c_3;
                    pe = smoothstep(0.56f, 0.7f, (((_e916.x * 0.5f) + (_e920.x * 0.35f)) + (_e925.y * 0.18f)));
                    let _e940 = c_3;
                    let _e946 = b_2;
                    ac = (mix(vec3<f32>(0.118f, 0.074f, 0.043f), vec3<f32>(0.15f, 0.108f, 0.066f), vec3(_e940.z)) * (0.62f + (0.62f * _e946.z)));
                    let _e952 = ac;
                    let _e959 = c_3;
                    let _e964 = mu;
                    ac = mix(_e952, (vec3<f32>(0.058f, 0.068f, 0.026f) * (0.7f + (0.6f * _e959.w))), vec3((_e964 * 0.85f)));
                    let _e969 = ac;
                    let _e974 = pe;
                    let _e978 = mu;
                    ac = mix(_e969, vec3<f32>(0.135f, 0.112f, 0.084f), vec3(((_e974 * 0.7f) * (1f - _e978))));
                    let _e983 = col;
                    let _e984 = ac;
                    let _e991 = b_2;
                    let _e998 = dc;
                    let _e1002 = d_5;
                    col = mix(_e983, mix(_e984, (vec3<f32>(0.052f, 0.04f, 0.024f) * (0.7f + (0.6f * _e991.z))), vec3(smoothstep(35f, 160f, _e998))), vec3((_e1002 * 0.92f)));
                    let _e1007 = hie;
                    let _e1008 = tie;
                    su3_ = mix(mix(_e1007, _e1008, vec3(0.45f)), vec3(1f), vec3(0.1f));
                    let _e1018 = pe;
                    let _e1020 = cer;
                    ca = ((0.18f * _e1018) * _e1020);
                }
            }
            let _e1022 = col;
            let _e1023 = su3_;
            let _e1028 = su3_;
            col = (_e1022 * mix(vec3(dot(_e1023, vec3(0.33f))), _e1028, vec3(0.55f)));
            let _e1033 = nt;
            let _e1035 = nh;
            let _e1037 = hb;
            let _e1041 = ca;
            let _e1044 = k_5;
            let _e1048 = ca;
            let _e1050 = ((mix(_e1033.xy, _e1035.xy, vec2(_e1037)) * (1f - _e1041)) + ((_e1044.xy * 1.1f) * _e1048));
            (*nn) = vec3<f32>(_e1050.x, _e1050.y, 0.95f);
            let _e1055 = tipo;
            let _e1058 = tipo;
            if ((_e1055 < 3.5f) || (_e1058 > 4.5f)) {
                {
                    let _e1064 = dc;
                    le = smoothstep(35f, 110f, _e1064);
                    let _e1069 = p_16;
                    let _e1072 = textureSample(tx_tNoise, SR, (_e1069 * 0.31f));
                    let _e1076 = p_16;
                    let _e1082 = textureSample(tx_tNoise, SR, ((_e1076 * 0.083f) + vec2(0.4f)));
                    mo = smoothstep(0.5f, 0.6f, ((_e1072.z * 0.6f) + (_e1082.x * 0.4f)));
                    let _e1089 = col;
                    let _e1092 = mo;
                    let _e1094 = m_2;
                    let _e1097 = le;
                    let _e1102 = dc;
                    col = (_e1089 * (1f - ((((0.5f * _e1092) * _e1094.y) * _e1097) * (1f - (smoothstep(500f, 1100f, _e1102) * 0.7f)))));
                }
            }
            let _e1110 = vW;
            let _e1112 = a_4;
            let _e1119 = b_2;
            es = ((_e1110.y + ((_e1112.z - 0.5f) * 7f)) + ((_e1119.z - 0.5f) * 1.6f));
            let _e1129 = es;
            let _e1132 = a_4;
            ban = (0.5f + (0.5f * sin(((_e1129 * 1.45f) + (_e1132.x * 5f)))));
            let _e1141 = m_2;
            let _e1145 = ban;
            let _e1151 = m_2;
            let _e1156 = b_2;
            let _e1163 = c_3;
            r_3 = ((((_e1141.x * 0.95f) + (((_e1145 - 0.5f) * 0.55f) * step(0.02f, _e1151.x))) + ((_e1156.w - 0.5f) * 0.45f)) + ((_e1163.x - 0.5f) * 0.16f));
            let _e1173 = r_3;
            let _e1176 = pend_1;
            let _e1181 = m_2;
            r_3 = smoothstep(0.46f, 0.6f, (_e1173 + ((smoothstep(0.55f, 0.95f, _e1176) * 0.35f) * step(0.03f, _e1181.x))));
            let _e1187 = r_3;
            if (_e1187 > 0.003f) {
                {
                    let _e1190 = p_16;
                    let _e1194 = p_16;
                    let _e1199 = p_16;
                    let _e1204 = p_16;
                    e = vec2<f32>(((_e1190.x * 0.8f) + (_e1194.y * 0.6f)), ((-(_e1199.x) * 0.6f) + (_e1204.y * 0.8f)));
                    let _e1211 = e;
                    let _e1213 = e;
                    let _e1215 = vW;
                    let _e1224 = piedra_tRoca_f((vec2<f32>(_e1211.x, (_e1213.y + (_e1215.y * 0.9f))) / vec2(4.3f)));
                    q_7 = _e1224;
                    let _e1226 = e;
                    let _e1228 = e;
                    let _e1230 = vW;
                    let _e1240 = piedra_tRoca_f(((vec2<f32>(_e1226.y, (_e1228.x + _e1230.y)) / vec2(1.3f)) + vec2(0.4f)));
                    q2_1 = _e1240;
                    let _e1242 = col;
                    g_5 = dot(_e1242, vec3(0.33f));
                    let _e1252 = g_5;
                    let _e1260 = q_7;
                    let _e1268 = q2_1;
                    let _e1272 = cer;
                    cal = (((vec3<f32>(0.19f, 0.182f, 0.166f) * mix(1f, (_e1252 / 0.15f), 0.35f)) * (0.35f + (0.65f * _e1260.z))) * mix(1f, (0.55f + (0.45f * _e1268.z)), _e1272));
                    let _e1278 = b_2;
                    gri = smoothstep(0.45f, 0.7f, _e1278.x);
                    let _e1282 = cal;
                    let _e1289 = gri;
                    cal = (_e1282 * mix(vec3(1f), vec3<f32>(0.7f, 0.72f, 0.74f), vec3((_e1289 * 0.8f))));
                    let _e1295 = col;
                    let _e1296 = cal;
                    let _e1297 = r_3;
                    let _e1300 = cer;
                    col = mix(_e1295, _e1296, vec3((_e1297 * mix(0.55f, 1f, _e1300))));
                    let _e1305 = (*nn);
                    let _e1306 = q_7;
                    let _e1310 = q2_1;
                    let _e1314 = cer;
                    let _e1316 = ((_e1306.xy * 1.8f) + ((_e1310.xy * 0.7f) * _e1314));
                    let _e1321 = r_3;
                    (*nn) = mix(_e1305, vec3<f32>(_e1316.x, _e1316.y, 0.8f), vec3(_e1321));
                    let _e1324 = col;
                    let _e1329 = r_3;
                    let _e1335 = r_3;
                    let _e1339 = cer;
                    col = (_e1324 * (1f - (((0.35f * smoothstep(0.05f, 0.5f, _e1329)) * (1f - smoothstep(0.5f, 0.95f, _e1335))) * _e1339)));
                }
            }
        }
    }
    let _e1343 = col;
    return _e1343;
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
    var grn: f32 = 0f;
    var pt: vec3<f32> = vec3<f32>(0.3f, 0.278f, 0.248f);
    var q_9: vec2<f32>;
    var col_3: vec3<f32>;
    var esc: f32 = 1f;
    var mar: f32 = 0f;
    var mr2_: f32 = 0f;
    var gr_1: f32 = 0f;
    var ran: f32 = 9f;
    var d_15: vec2<f32>;
    var den: bool = true;
    var local_22: vec3<f32>;
    var local_23: f32;
    var d_16: vec2<f32>;
    var den_1: bool = true;
    var local_24: vec3<f32>;
    var local_25: f32;
    var d_17: vec2<f32>;
    var den_2: bool;
    var local_26: vec3<f32>;
    var local_27: f32;
    var l_9: f32;
    var an_1: f32;
    var e_22: vec2<f32> = vec2<f32>(0.84805f, 0.52992f);
    var t_4: f32;
    var e_23: vec2<f32> = vec2<f32>(0.43837f, 0.89879f);
    var t_5: f32;
    var e_24: vec2<f32> = vec2<f32>(-0.84805f, -0.52992f);
    var t_6: f32;
    var e_25: vec2<f32> = vec2<f32>(-0.45399f, -0.89101f);
    var t_7: f32;
    var a_24: vec2<f32> = vec2<f32>(-17.7f, -13.4f);
    var e_26: vec2<f32>;
    var a_25: vec2<f32> = vec2<f32>(16.5f, -22.7f);
    var e_27: vec2<f32>;
    var a_26: vec2<f32> = vec2<f32>(-22.5f, -21.6f);
    var e_28: vec2<f32>;
    var d_18: vec2<f32>;
    var den_3: bool = true;
    var local_28: vec3<f32>;
    var local_29: f32;
    var d_19: vec2<f32>;
    var den_4: bool;
    var local_30: vec3<f32>;
    var rl: f32;
    var ra: f32;
    var local_31: f32;
    var local_32: vec4<f32>;
    var lz: vec4<f32>;
    var fw_5: f32;
    var jz: f32;
    var j_7: f32;
    var g3_3: vec4<f32>;
    var h_6: f32;
    var h2_: f32;
    var lj: f32;
    var local_33: vec3<f32>;
    var local_34: vec3<f32>;
    var local_35: vec3<f32>;
    var local_36: vec3<f32>;
    var local_37: vec3<f32>;
    var local_38: vec3<f32>;
    var g_9: vec3<f32>;
    var local_39: vec3<f32>;
    var rn: f32;
    var q3_: vec4<f32>;
    var sg: f32;
    var cn: vec3<f32>;
    var ed: f32;
    var cu: f32;
    var gu: f32;
    var sp: f32;
    var hard: f32;
    var up: f32;
    var pz: f32;
    var pw: f32;
    var pud: f32;
    var roughnessFactor: f32;
    var metalnessFactor: f32;
    var local_40: f32;
    var faceDirection: f32;
    var normal: vec3<f32>;
    var nonPerturbedNormal: vec3<f32>;
    var nf: f32;
    var wn: vec3<f32>;

    reflectedLight.indirectDiffuse = vec3(1f);
    reflectedLight.indirectSpecular = vec3(1f);
    let _e60 = global.U_DE[0];
    let _e64 = global.U_DE[61];
    let _e68 = global.U_DE[61];
    let _e72 = global.U_DE[2];
    let _e76 = mix(_e60.xyz, _e64.xyz, vec3((_e68.w * _e72.w)));
    let _e79 = global.U_DE[0];
    diffuseColor = vec4<f32>(_e76.x, _e76.y, _e76.z, _e79.w);
    let _e88 = global.U_DE[1];
    let _e92 = global.U_DE[62];
    let _e96 = global.U_DE[61];
    let _e100 = global.U_DE[2];
    totalEmissiveRadiance = mix(_e88.xyz, _e92.xyz, vec3((_e96.w * _e100.w)));
    {
        let _e106 = vW;
        P = _e106.xz;
        let _e109 = P;
        let _e114 = P;
        let _e120 = P;
        let _e125 = P;
        if ((((_e109.x > -235.3f) && (_e114.x < -141.3f)) && (_e120.y > 251.7f)) && (_e125.y < 345.2f)) {
            {
                let _e130 = P;
                let _e135 = P;
                let _e141 = P;
                let _e146 = P;
                if ((((_e130.x > -165.4f) && (_e135.x < -141.3f)) && (_e141.y > 251.7f)) && (_e146.y < 278.6f)) {
                    {
                        let _e153 = P;
                        let _e157 = P;
                        let _e162 = P;
                        let _e166 = P;
                        if (((_e153.y < 260f) != (_e157.y < 266.2f)) && (_e162.x < (-165.4f + ((_e166.y - 260f) * 1.387097f)))) {
                            let _e175 = d_6;
                            d_6 = !(_e175);
                        }
                        let _e177 = P;
                        let _e181 = P;
                        let _e186 = P;
                        let _e190 = P;
                        if (((_e177.y < 254.4f) != (_e181.y < 260f)) && (_e186.x < (-161.4f + ((_e190.y - 254.4f) * -0.714286f)))) {
                            let _e200 = d_6;
                            d_6 = !(_e200);
                        }
                        let _e202 = P;
                        let _e206 = P;
                        let _e211 = P;
                        let _e215 = P;
                        if (((_e202.y < 256.9f) != (_e206.y < 254.4f)) && (_e211.x < (-158.1f + ((_e215.y - 256.9f) * 1.32f)))) {
                            let _e224 = d_6;
                            d_6 = !(_e224);
                        }
                        let _e226 = P;
                        let _e230 = P;
                        let _e235 = P;
                        let _e239 = P;
                        if (((_e226.y < 251.7f) != (_e230.y < 256.9f)) && (_e235.x < (-154.4f + ((_e239.y - 251.7f) * -0.711538f)))) {
                            let _e249 = d_6;
                            d_6 = !(_e249);
                        }
                        let _e251 = P;
                        let _e255 = P;
                        let _e260 = P;
                        let _e264 = P;
                        if (((_e251.y < 254.1f) != (_e255.y < 251.7f)) && (_e260.x < (-151.1f + ((_e264.y - 254.1f) * 1.375f)))) {
                            let _e273 = d_6;
                            d_6 = !(_e273);
                        }
                        let _e275 = P;
                        let _e279 = P;
                        let _e284 = P;
                        let _e288 = P;
                        if (((_e275.y < 253.4f) != (_e279.y < 254.1f)) && (_e284.x < (-150.6f + ((_e288.y - 253.4f) * -0.714286f)))) {
                            let _e298 = d_6;
                            d_6 = !(_e298);
                        }
                        let _e300 = P;
                        let _e304 = P;
                        let _e309 = P;
                        let _e313 = P;
                        if (((_e300.y < 256.3f) != (_e304.y < 253.4f)) && (_e309.x < (-146.6f + ((_e313.y - 256.3f) * 1.37931f)))) {
                            let _e322 = d_6;
                            d_6 = !(_e322);
                        }
                        let _e324 = P;
                        let _e328 = P;
                        let _e333 = P;
                        let _e337 = P;
                        if (((_e324.y < 262.4f) != (_e328.y < 256.3f)) && (_e333.x < (-151.2f + ((_e337.y - 262.4f) * -0.754098f)))) {
                            let _e347 = d_6;
                            d_6 = !(_e347);
                        }
                        let _e349 = P;
                        let _e353 = P;
                        let _e358 = P;
                        let _e362 = P;
                        if (((_e349.y < 267f) != (_e353.y < 262.4f)) && (_e358.x < (-145.1f + ((_e362.y - 267f) * 1.326087f)))) {
                            let _e371 = d_6;
                            d_6 = !(_e371);
                        }
                        let _e373 = P;
                        let _e377 = P;
                        let _e382 = P;
                        let _e386 = P;
                        if (((_e373.y < 266.6f) != (_e377.y < 267f)) && (_e382.x < (-144.7f + ((_e386.y - 266.6f) * -1f)))) {
                            let _e396 = d_6;
                            d_6 = !(_e396);
                        }
                        let _e398 = P;
                        let _e402 = P;
                        let _e407 = P;
                        let _e411 = P;
                        if (((_e398.y < 269.2f) != (_e402.y < 266.6f)) && (_e407.x < (-141.3f + ((_e411.y - 269.2f) * 1.307692f)))) {
                            let _e420 = d_6;
                            d_6 = !(_e420);
                        }
                        let _e422 = P;
                        let _e426 = P;
                        let _e431 = P;
                        let _e435 = P;
                        if (((_e422.y < 274.2f) != (_e426.y < 269.2f)) && (_e431.x < (-144.7f + ((_e435.y - 274.2f) * -0.68f)))) {
                            let _e445 = d_6;
                            d_6 = !(_e445);
                        }
                        let _e447 = P;
                        let _e451 = P;
                        let _e456 = P;
                        let _e460 = P;
                        if (((_e447.y < 272.6f) != (_e451.y < 274.2f)) && (_e456.x < (-147f + ((_e460.y - 272.6f) * 1.4375f)))) {
                            let _e469 = d_6;
                            d_6 = !(_e469);
                        }
                        let _e471 = P;
                        let _e475 = P;
                        let _e480 = P;
                        let _e484 = P;
                        if (((_e471.y < 278.6f) != (_e475.y < 272.6f)) && (_e480.x < (-151.6f + ((_e484.y - 278.6f) * -0.766667f)))) {
                            let _e494 = d_6;
                            d_6 = !(_e494);
                        }
                        let _e496 = P;
                        let _e500 = P;
                        let _e505 = P;
                        let _e509 = P;
                        if (((_e496.y < 275.8f) != (_e500.y < 278.6f)) && (_e505.x < (-155.5f + ((_e509.y - 275.8f) * 1.392857f)))) {
                            let _e518 = d_6;
                            d_6 = !(_e518);
                        }
                        let _e520 = P;
                        let _e524 = P;
                        let _e529 = P;
                        let _e533 = P;
                        if (((_e520.y < 274.3f) != (_e524.y < 275.8f)) && (_e529.x < (-154.4f + ((_e533.y - 274.3f) * -0.733333f)))) {
                            let _e543 = d_6;
                            d_6 = !(_e543);
                        }
                        let _e545 = P;
                        let _e549 = P;
                        let _e554 = P;
                        let _e558 = P;
                        if (((_e545.y < 270.4f) != (_e549.y < 274.3f)) && (_e554.x < (-159.9f + ((_e558.y - 270.4f) * 1.410256f)))) {
                            let _e567 = d_6;
                            d_6 = !(_e567);
                        }
                        let _e569 = P;
                        let _e573 = P;
                        let _e578 = P;
                        let _e582 = P;
                        if (((_e569.y < 266.2f) != (_e573.y < 270.4f)) && (_e578.x < (-156.8f + ((_e582.y - 266.2f) * -0.738095f)))) {
                            let _e592 = d_6;
                            d_6 = !(_e592);
                        }
                        let _e594 = d_6;
                        if _e594 {
                            discard;
                        }
                    }
                }
                let _e595 = P;
                let _e600 = P;
                let _e606 = P;
                let _e611 = P;
                if ((((_e595.x > -167.9f) && (_e600.x < -164f)) && (_e606.y > 289.9f)) && (_e611.y < 293.3f)) {
                    {
                        let _e618 = P;
                        let _e622 = P;
                        let _e627 = P;
                        let _e631 = P;
                        if (((_e618.y < 293.3f) != (_e622.y < 292.2f)) && (_e627.x < (-164.8f + ((_e631.y - 293.3f) * -0.727273f)))) {
                            let _e641 = d_7;
                            d_7 = !(_e641);
                        }
                        let _e643 = P;
                        let _e647 = P;
                        let _e652 = P;
                        let _e656 = P;
                        if (((_e643.y < 291f) != (_e647.y < 293.3f)) && (_e652.x < (-167.9f + ((_e656.y - 291f) * 1.347826f)))) {
                            let _e665 = d_7;
                            d_7 = !(_e665);
                        }
                        let _e667 = P;
                        let _e671 = P;
                        let _e676 = P;
                        let _e680 = P;
                        if (((_e667.y < 289.9f) != (_e671.y < 291f)) && (_e676.x < (-167.1f + ((_e680.y - 289.9f) * -0.727273f)))) {
                            let _e690 = d_7;
                            d_7 = !(_e690);
                        }
                        let _e692 = P;
                        let _e696 = P;
                        let _e701 = P;
                        let _e705 = P;
                        if (((_e692.y < 292.2f) != (_e696.y < 289.9f)) && (_e701.x < (-164f + ((_e705.y - 292.2f) * 1.347826f)))) {
                            let _e714 = d_7;
                            d_7 = !(_e714);
                        }
                        let _e716 = d_7;
                        if _e716 {
                            discard;
                        }
                    }
                }
                let _e717 = P;
                let _e722 = P;
                let _e728 = P;
                let _e733 = P;
                if ((((_e717.x > -189.2f) && (_e722.x < -151.6f)) && (_e728.y > 266.9f)) && (_e733.y < 292.2f)) {
                    {
                        let _e740 = P;
                        let _e744 = P;
                        let _e749 = P;
                        let _e753 = P;
                        if (((_e740.y < 284.9f) != (_e744.y < 288f)) && (_e749.x < (-184.4f + ((_e753.y - 284.9f) * 1.354839f)))) {
                            let _e762 = d_8;
                            d_8 = !(_e762);
                        }
                        let _e764 = P;
                        let _e768 = P;
                        let _e773 = P;
                        let _e777 = P;
                        if (((_e764.y < 285.7f) != (_e768.y < 284.9f)) && (_e773.x < (-185f + ((_e777.y - 285.7f) * -0.75f)))) {
                            let _e787 = d_8;
                            d_8 = !(_e787);
                        }
                        let _e789 = P;
                        let _e793 = P;
                        let _e798 = P;
                        let _e802 = P;
                        if (((_e789.y < 282.6f) != (_e793.y < 285.7f)) && (_e798.x < (-189.2f + ((_e802.y - 282.6f) * 1.354839f)))) {
                            let _e811 = d_8;
                            d_8 = !(_e811);
                        }
                        let _e813 = P;
                        let _e817 = P;
                        let _e822 = P;
                        let _e826 = P;
                        if (((_e813.y < 276.4f) != (_e817.y < 282.6f)) && (_e822.x < (-184.5f + ((_e826.y - 276.4f) * -0.758065f)))) {
                            let _e836 = d_8;
                            d_8 = !(_e836);
                        }
                        let _e838 = P;
                        let _e842 = P;
                        let _e847 = P;
                        let _e851 = P;
                        if (((_e838.y < 276.8f) != (_e842.y < 276.4f)) && (_e847.x < (-184.2f + ((_e851.y - 276.8f) * 0.75f)))) {
                            let _e860 = d_8;
                            d_8 = !(_e860);
                        }
                        let _e862 = P;
                        let _e866 = P;
                        let _e871 = P;
                        let _e875 = P;
                        if (((_e862.y < 272.4f) != (_e866.y < 276.8f)) && (_e871.x < (-181f + ((_e875.y - 272.4f) * -0.727273f)))) {
                            let _e885 = d_8;
                            d_8 = !(_e885);
                        }
                        let _e887 = P;
                        let _e891 = P;
                        let _e896 = P;
                        let _e900 = P;
                        if (((_e887.y < 272.8f) != (_e891.y < 272.4f)) && (_e896.x < (-180.5f + ((_e900.y - 272.8f) * 1.25f)))) {
                            let _e909 = d_8;
                            d_8 = !(_e909);
                        }
                        let _e911 = P;
                        let _e915 = P;
                        let _e920 = P;
                        let _e924 = P;
                        if (((_e911.y < 266.9f) != (_e915.y < 272.8f)) && (_e920.x < (-176.3f + ((_e924.y - 266.9f) * -0.711864f)))) {
                            let _e934 = d_8;
                            d_8 = !(_e934);
                        }
                        let _e936 = P;
                        let _e940 = P;
                        let _e945 = P;
                        let _e949 = P;
                        if (((_e936.y < 271.5f) != (_e940.y < 266.9f)) && (_e945.x < (-170.1f + ((_e949.y - 271.5f) * 1.347826f)))) {
                            let _e958 = d_8;
                            d_8 = !(_e958);
                        }
                        let _e960 = P;
                        let _e964 = P;
                        let _e969 = P;
                        let _e973 = P;
                        if (((_e960.y < 272.4f) != (_e964.y < 271.5f)) && (_e969.x < (-170.8f + ((_e973.y - 272.4f) * -0.777778f)))) {
                            let _e983 = d_8;
                            d_8 = !(_e983);
                        }
                        let _e985 = P;
                        let _e989 = P;
                        let _e994 = P;
                        let _e998 = P;
                        if (((_e985.y < 276.8f) != (_e989.y < 272.4f)) && (_e994.x < (-164.7f + ((_e998.y - 276.8f) * 1.386364f)))) {
                            let _e1007 = d_8;
                            d_8 = !(_e1007);
                        }
                        let _e1009 = P;
                        let _e1013 = P;
                        let _e1018 = P;
                        let _e1022 = P;
                        if (((_e1009.y < 270.4f) != (_e1013.y < 276.8f)) && (_e1018.x < (-159.9f + ((_e1022.y - 270.4f) * -0.75f)))) {
                            let _e1032 = d_8;
                            d_8 = !(_e1032);
                        }
                        let _e1034 = P;
                        let _e1038 = P;
                        let _e1043 = P;
                        let _e1047 = P;
                        if (((_e1034.y < 274.3f) != (_e1038.y < 270.4f)) && (_e1043.x < (-154.4f + ((_e1047.y - 274.3f) * 1.410256f)))) {
                            let _e1056 = d_8;
                            d_8 = !(_e1056);
                        }
                        let _e1058 = P;
                        let _e1062 = P;
                        let _e1067 = P;
                        let _e1071 = P;
                        if (((_e1058.y < 275.8f) != (_e1062.y < 274.3f)) && (_e1067.x < (-155.5f + ((_e1071.y - 275.8f) * -0.733333f)))) {
                            let _e1081 = d_8;
                            d_8 = !(_e1081);
                        }
                        let _e1083 = P;
                        let _e1087 = P;
                        let _e1092 = P;
                        let _e1096 = P;
                        if (((_e1083.y < 278.6f) != (_e1087.y < 275.8f)) && (_e1092.x < (-151.6f + ((_e1096.y - 278.6f) * 1.392857f)))) {
                            let _e1105 = d_8;
                            d_8 = !(_e1105);
                        }
                        let _e1107 = P;
                        let _e1111 = P;
                        let _e1116 = P;
                        let _e1120 = P;
                        if (((_e1107.y < 283.7f) != (_e1111.y < 278.6f)) && (_e1116.x < (-155.4f + ((_e1120.y - 283.7f) * -0.745098f)))) {
                            let _e1130 = d_8;
                            d_8 = !(_e1130);
                        }
                        let _e1132 = P;
                        let _e1136 = P;
                        let _e1141 = P;
                        let _e1145 = P;
                        if (((_e1132.y < 282.7f) != (_e1136.y < 283.7f)) && (_e1141.x < (-156.8f + ((_e1145.y - 282.7f) * 1.4f)))) {
                            let _e1154 = d_8;
                            d_8 = !(_e1154);
                        }
                        let _e1156 = P;
                        let _e1160 = P;
                        let _e1165 = P;
                        let _e1169 = P;
                        if (((_e1156.y < 292.2f) != (_e1160.y < 282.7f)) && (_e1165.x < (-164f + ((_e1169.y - 292.2f) * -0.757895f)))) {
                            let _e1179 = d_8;
                            d_8 = !(_e1179);
                        }
                        let _e1181 = P;
                        let _e1185 = P;
                        let _e1190 = P;
                        let _e1194 = P;
                        if (((_e1181.y < 289.9f) != (_e1185.y < 292.2f)) && (_e1190.x < (-167.1f + ((_e1194.y - 289.9f) * 1.347826f)))) {
                            let _e1203 = d_8;
                            d_8 = !(_e1203);
                        }
                        let _e1205 = P;
                        let _e1209 = P;
                        let _e1214 = P;
                        let _e1218 = P;
                        if (((_e1205.y < 283f) != (_e1209.y < 289.9f)) && (_e1214.x < (-176.6f + ((_e1218.y - 283f) * 1.376812f)))) {
                            let _e1227 = d_8;
                            d_8 = !(_e1227);
                        }
                        let _e1229 = P;
                        let _e1233 = P;
                        let _e1238 = P;
                        let _e1242 = P;
                        if (((_e1229.y < 288f) != (_e1233.y < 283f)) && (_e1238.x < (-180.2f + ((_e1242.y - 288f) * -0.72f)))) {
                            let _e1252 = d_8;
                            d_8 = !(_e1252);
                        }
                        let _e1254 = d_8;
                        if _e1254 {
                            discard;
                        }
                    }
                }
                let _e1255 = P;
                let _e1260 = P;
                let _e1266 = P;
                let _e1271 = P;
                if ((((_e1255.x > -200.4f) && (_e1260.x < -195.7f)) && (_e1266.y > 290.5f)) && (_e1271.y < 294.2f)) {
                    {
                        let _e1278 = P;
                        let _e1282 = P;
                        let _e1287 = P;
                        let _e1291 = P;
                        if (((_e1278.y < 294.2f) != (_e1282.y < 293.4f)) && (_e1287.x < (-196.3f + ((_e1291.y - 294.2f) * -0.75f)))) {
                            let _e1301 = d_9;
                            d_9 = !(_e1301);
                        }
                        let _e1303 = P;
                        let _e1307 = P;
                        let _e1312 = P;
                        let _e1316 = P;
                        if (((_e1303.y < 291.3f) != (_e1307.y < 294.2f)) && (_e1312.x < (-200.4f + ((_e1316.y - 291.3f) * 1.413793f)))) {
                            let _e1325 = d_9;
                            d_9 = !(_e1325);
                        }
                        let _e1327 = P;
                        let _e1331 = P;
                        let _e1336 = P;
                        let _e1340 = P;
                        if (((_e1327.y < 290.5f) != (_e1331.y < 291.3f)) && (_e1336.x < (-199.8f + ((_e1340.y - 290.5f) * -0.75f)))) {
                            let _e1350 = d_9;
                            d_9 = !(_e1350);
                        }
                        let _e1352 = P;
                        let _e1356 = P;
                        let _e1361 = P;
                        let _e1365 = P;
                        if (((_e1352.y < 293.4f) != (_e1356.y < 290.5f)) && (_e1361.x < (-195.7f + ((_e1365.y - 293.4f) * 1.413793f)))) {
                            let _e1374 = d_9;
                            d_9 = !(_e1374);
                        }
                        let _e1376 = d_9;
                        if _e1376 {
                            discard;
                        }
                    }
                }
                let _e1377 = P;
                let _e1382 = P;
                let _e1388 = P;
                let _e1393 = P;
                if ((((_e1377.x > -199.8f) && (_e1382.x < -174.8f)) && (_e1388.y > 282.6f)) && (_e1393.y < 308.4f)) {
                    {
                        let _e1400 = P;
                        let _e1404 = P;
                        let _e1409 = P;
                        let _e1413 = P;
                        if (((_e1400.y < 290.5f) != (_e1404.y < 293.4f)) && (_e1409.x < (-199.8f + ((_e1413.y - 290.5f) * 1.413793f)))) {
                            let _e1422 = d_10;
                            d_10 = !(_e1422);
                        }
                        let _e1424 = P;
                        let _e1428 = P;
                        let _e1433 = P;
                        let _e1437 = P;
                        if (((_e1424.y < 284.4f) != (_e1428.y < 290.5f)) && (_e1433.x < (-195.4f + ((_e1437.y - 284.4f) * -0.721311f)))) {
                            let _e1447 = d_10;
                            d_10 = !(_e1447);
                        }
                        let _e1449 = P;
                        let _e1453 = P;
                        let _e1458 = P;
                        let _e1462 = P;
                        if (((_e1449.y < 286.7f) != (_e1453.y < 284.4f)) && (_e1458.x < (-192.2f + ((_e1462.y - 286.7f) * 1.391304f)))) {
                            let _e1471 = d_10;
                            d_10 = !(_e1471);
                        }
                        let _e1473 = P;
                        let _e1477 = P;
                        let _e1482 = P;
                        let _e1486 = P;
                        if (((_e1473.y < 282.6f) != (_e1477.y < 286.7f)) && (_e1482.x < (-189.2f + ((_e1486.y - 282.6f) * -0.731707f)))) {
                            let _e1496 = d_10;
                            d_10 = !(_e1496);
                        }
                        let _e1498 = P;
                        let _e1502 = P;
                        let _e1507 = P;
                        let _e1511 = P;
                        if (((_e1498.y < 285.7f) != (_e1502.y < 282.6f)) && (_e1507.x < (-185f + ((_e1511.y - 285.7f) * 1.354839f)))) {
                            let _e1520 = d_10;
                            d_10 = !(_e1520);
                        }
                        let _e1522 = P;
                        let _e1526 = P;
                        let _e1531 = P;
                        let _e1535 = P;
                        if (((_e1522.y < 284.9f) != (_e1526.y < 285.7f)) && (_e1531.x < (-184.4f + ((_e1535.y - 284.9f) * -0.75f)))) {
                            let _e1545 = d_10;
                            d_10 = !(_e1545);
                        }
                        let _e1547 = P;
                        let _e1551 = P;
                        let _e1556 = P;
                        let _e1560 = P;
                        if (((_e1547.y < 288f) != (_e1551.y < 284.9f)) && (_e1556.x < (-180.2f + ((_e1560.y - 288f) * 1.354839f)))) {
                            let _e1569 = d_10;
                            d_10 = !(_e1569);
                        }
                        let _e1571 = P;
                        let _e1575 = P;
                        let _e1580 = P;
                        let _e1584 = P;
                        if (((_e1571.y < 293.6f) != (_e1575.y < 288f)) && (_e1580.x < (-184.3f + ((_e1584.y - 293.6f) * -0.732143f)))) {
                            let _e1594 = d_10;
                            d_10 = !(_e1594);
                        }
                        let _e1596 = P;
                        let _e1600 = P;
                        let _e1605 = P;
                        let _e1609 = P;
                        if (((_e1596.y < 298.2f) != (_e1600.y < 293.6f)) && (_e1605.x < (-178.3f + ((_e1609.y - 298.2f) * 1.304348f)))) {
                            let _e1618 = d_10;
                            d_10 = !(_e1618);
                        }
                        let _e1620 = P;
                        let _e1624 = P;
                        let _e1629 = P;
                        let _e1633 = P;
                        if (((_e1620.y < 297.6f) != (_e1624.y < 298.2f)) && (_e1629.x < (-178f + ((_e1633.y - 297.6f) * -0.5f)))) {
                            let _e1643 = d_10;
                            d_10 = !(_e1643);
                        }
                        let _e1645 = P;
                        let _e1649 = P;
                        let _e1654 = P;
                        let _e1658 = P;
                        if (((_e1645.y < 300f) != (_e1649.y < 297.6f)) && (_e1654.x < (-174.8f + ((_e1658.y - 300f) * 1.333333f)))) {
                            let _e1667 = d_10;
                            d_10 = !(_e1667);
                        }
                        let _e1669 = P;
                        let _e1673 = P;
                        let _e1678 = P;
                        let _e1682 = P;
                        if (((_e1669.y < 305f) != (_e1673.y < 300f)) && (_e1678.x < (-178.5f + ((_e1682.y - 305f) * -0.74f)))) {
                            let _e1692 = d_10;
                            d_10 = !(_e1692);
                        }
                        let _e1694 = P;
                        let _e1698 = P;
                        let _e1703 = P;
                        let _e1707 = P;
                        if (((_e1694.y < 303.3f) != (_e1698.y < 305f)) && (_e1703.x < (-181.2f + ((_e1707.y - 303.3f) * 1.588235f)))) {
                            let _e1716 = d_10;
                            d_10 = !(_e1716);
                        }
                        let _e1718 = P;
                        let _e1722 = P;
                        let _e1727 = P;
                        let _e1731 = P;
                        if (((_e1718.y < 308.4f) != (_e1722.y < 303.3f)) && (_e1727.x < (-184.9f + ((_e1731.y - 308.4f) * -0.72549f)))) {
                            let _e1741 = d_10;
                            d_10 = !(_e1741);
                        }
                        let _e1743 = P;
                        let _e1747 = P;
                        let _e1752 = P;
                        let _e1756 = P;
                        if (((_e1743.y < 304.9f) != (_e1747.y < 308.4f)) && (_e1752.x < (-189.7f + ((_e1756.y - 304.9f) * 1.371429f)))) {
                            let _e1765 = d_10;
                            d_10 = !(_e1765);
                        }
                        let _e1767 = P;
                        let _e1771 = P;
                        let _e1776 = P;
                        let _e1780 = P;
                        if (((_e1767.y < 304.3f) != (_e1771.y < 304.9f)) && (_e1776.x < (-189.3f + ((_e1780.y - 304.3f) * -0.666667f)))) {
                            let _e1790 = d_10;
                            d_10 = !(_e1790);
                        }
                        let _e1792 = P;
                        let _e1796 = P;
                        let _e1801 = P;
                        let _e1805 = P;
                        if (((_e1792.y < 300.9f) != (_e1796.y < 304.3f)) && (_e1801.x < (-194f + ((_e1805.y - 300.9f) * 1.382353f)))) {
                            let _e1814 = d_10;
                            d_10 = !(_e1814);
                        }
                        let _e1816 = P;
                        let _e1820 = P;
                        let _e1825 = P;
                        let _e1829 = P;
                        if (((_e1816.y < 296.9f) != (_e1820.y < 300.9f)) && (_e1825.x < (-190.9f + ((_e1829.y - 296.9f) * -0.775f)))) {
                            let _e1839 = d_10;
                            d_10 = !(_e1839);
                        }
                        let _e1841 = P;
                        let _e1845 = P;
                        let _e1850 = P;
                        let _e1854 = P;
                        if (((_e1841.y < 293.4f) != (_e1845.y < 296.9f)) && (_e1850.x < (-195.7f + ((_e1854.y - 293.4f) * 1.371429f)))) {
                            let _e1863 = d_10;
                            d_10 = !(_e1863);
                        }
                        let _e1865 = d_10;
                        if _e1865 {
                            discard;
                        }
                    }
                }
                let _e1866 = P;
                let _e1871 = P;
                let _e1877 = P;
                let _e1882 = P;
                if ((((_e1866.x > -223.5f) && (_e1871.x < -184.9f)) && (_e1877.y > 297.4f)) && (_e1882.y < 323.1f)) {
                    {
                        let _e1889 = P;
                        let _e1893 = P;
                        let _e1898 = P;
                        let _e1902 = P;
                        if (((_e1889.y < 314f) != (_e1893.y < 323.1f)) && (_e1898.x < (-210.5f + ((_e1902.y - 314f) * 1.384615f)))) {
                            let _e1911 = d_11;
                            d_11 = !(_e1911);
                        }
                        let _e1913 = P;
                        let _e1917 = P;
                        let _e1922 = P;
                        let _e1926 = P;
                        if (((_e1913.y < 318.9f) != (_e1917.y < 314f)) && (_e1922.x < (-214.2f + ((_e1926.y - 318.9f) * -0.755102f)))) {
                            let _e1936 = d_11;
                            d_11 = !(_e1936);
                        }
                        let _e1938 = P;
                        let _e1942 = P;
                        let _e1947 = P;
                        let _e1951 = P;
                        if (((_e1938.y < 315.7f) != (_e1942.y < 318.9f)) && (_e1947.x < (-218.7f + ((_e1951.y - 315.7f) * 1.40625f)))) {
                            let _e1960 = d_11;
                            d_11 = !(_e1960);
                        }
                        let _e1962 = P;
                        let _e1966 = P;
                        let _e1971 = P;
                        let _e1975 = P;
                        if (((_e1962.y < 316.6f) != (_e1966.y < 315.7f)) && (_e1971.x < (-219.3f + ((_e1975.y - 316.6f) * -0.666667f)))) {
                            let _e1985 = d_11;
                            d_11 = !(_e1985);
                        }
                        let _e1987 = P;
                        let _e1991 = P;
                        let _e1996 = P;
                        let _e2000 = P;
                        if (((_e1987.y < 313.5f) != (_e1991.y < 316.6f)) && (_e1996.x < (-223.5f + ((_e2000.y - 313.5f) * 1.354839f)))) {
                            let _e2009 = d_11;
                            d_11 = !(_e2009);
                        }
                        let _e2011 = P;
                        let _e2015 = P;
                        let _e2020 = P;
                        let _e2024 = P;
                        if (((_e2011.y < 307.1f) != (_e2015.y < 313.5f)) && (_e2020.x < (-218.9f + ((_e2024.y - 307.1f) * -0.71875f)))) {
                            let _e2034 = d_11;
                            d_11 = !(_e2034);
                        }
                        let _e2036 = P;
                        let _e2040 = P;
                        let _e2045 = P;
                        let _e2049 = P;
                        if (((_e2036.y < 307.4f) != (_e2040.y < 307.1f)) && (_e2045.x < (-218.5f + ((_e2049.y - 307.4f) * 1.333333f)))) {
                            let _e2058 = d_11;
                            d_11 = !(_e2058);
                        }
                        let _e2060 = P;
                        let _e2064 = P;
                        let _e2069 = P;
                        let _e2073 = P;
                        if (((_e2060.y < 302.9f) != (_e2064.y < 307.4f)) && (_e2069.x < (-214.9f + ((_e2073.y - 302.9f) * -0.8f)))) {
                            let _e2083 = d_11;
                            d_11 = !(_e2083);
                        }
                        let _e2085 = P;
                        let _e2089 = P;
                        let _e2094 = P;
                        let _e2098 = P;
                        if (((_e2085.y < 303f) != (_e2089.y < 302.9f)) && (_e2094.x < (-214.6f + ((_e2098.y - 303f) * 3f)))) {
                            let _e2107 = d_11;
                            d_11 = !(_e2107);
                        }
                        let _e2109 = P;
                        let _e2113 = P;
                        let _e2118 = P;
                        let _e2122 = P;
                        if (((_e2109.y < 297.4f) != (_e2113.y < 303f)) && (_e2118.x < (-210.4f + ((_e2122.y - 297.4f) * -0.75f)))) {
                            let _e2132 = d_11;
                            d_11 = !(_e2132);
                        }
                        let _e2134 = P;
                        let _e2138 = P;
                        let _e2143 = P;
                        let _e2147 = P;
                        if (((_e2134.y < 302.3f) != (_e2138.y < 297.4f)) && (_e2143.x < (-204f + ((_e2147.y - 302.3f) * 1.306122f)))) {
                            let _e2156 = d_11;
                            d_11 = !(_e2156);
                        }
                        let _e2158 = P;
                        let _e2162 = P;
                        let _e2167 = P;
                        let _e2171 = P;
                        if (((_e2158.y < 303.4f) != (_e2162.y < 302.3f)) && (_e2167.x < (-204.7f + ((_e2171.y - 303.4f) * -0.636364f)))) {
                            let _e2181 = d_11;
                            d_11 = !(_e2181);
                        }
                        let _e2183 = P;
                        let _e2187 = P;
                        let _e2192 = P;
                        let _e2196 = P;
                        if (((_e2183.y < 307.2f) != (_e2187.y < 303.4f)) && (_e2192.x < (-198.8f + ((_e2196.y - 307.2f) * 1.552632f)))) {
                            let _e2205 = d_11;
                            d_11 = !(_e2205);
                        }
                        let _e2207 = P;
                        let _e2211 = P;
                        let _e2216 = P;
                        let _e2220 = P;
                        if (((_e2207.y < 300.9f) != (_e2211.y < 307.2f)) && (_e2216.x < (-194f + ((_e2220.y - 300.9f) * -0.761905f)))) {
                            let _e2230 = d_11;
                            d_11 = !(_e2230);
                        }
                        let _e2232 = P;
                        let _e2236 = P;
                        let _e2241 = P;
                        let _e2245 = P;
                        if (((_e2232.y < 304.3f) != (_e2236.y < 300.9f)) && (_e2241.x < (-189.3f + ((_e2245.y - 304.3f) * 1.382353f)))) {
                            let _e2254 = d_11;
                            d_11 = !(_e2254);
                        }
                        let _e2256 = P;
                        let _e2260 = P;
                        let _e2265 = P;
                        let _e2269 = P;
                        if (((_e2256.y < 304.9f) != (_e2260.y < 304.3f)) && (_e2265.x < (-189.7f + ((_e2269.y - 304.9f) * -0.666667f)))) {
                            let _e2279 = d_11;
                            d_11 = !(_e2279);
                        }
                        let _e2281 = P;
                        let _e2285 = P;
                        let _e2290 = P;
                        let _e2294 = P;
                        if (((_e2281.y < 308.4f) != (_e2285.y < 304.9f)) && (_e2290.x < (-184.9f + ((_e2294.y - 308.4f) * 1.371429f)))) {
                            let _e2303 = d_11;
                            d_11 = !(_e2303);
                        }
                        let _e2305 = P;
                        let _e2309 = P;
                        let _e2314 = P;
                        let _e2318 = P;
                        if (((_e2305.y < 314.8f) != (_e2309.y < 308.4f)) && (_e2314.x < (-189.5f + ((_e2318.y - 314.8f) * -0.71875f)))) {
                            let _e2328 = d_11;
                            d_11 = !(_e2328);
                        }
                        let _e2330 = P;
                        let _e2334 = P;
                        let _e2339 = P;
                        let _e2343 = P;
                        if (((_e2330.y < 313.6f) != (_e2334.y < 314.8f)) && (_e2339.x < (-191f + ((_e2343.y - 313.6f) * 1.25f)))) {
                            let _e2352 = d_11;
                            d_11 = !(_e2352);
                        }
                        let _e2354 = P;
                        let _e2358 = P;
                        let _e2363 = P;
                        let _e2367 = P;
                        if (((_e2354.y < 323.1f) != (_e2358.y < 313.6f)) && (_e2363.x < (-197.9f + ((_e2367.y - 323.1f) * -0.726316f)))) {
                            let _e2377 = d_11;
                            d_11 = !(_e2377);
                        }
                        let _e2379 = d_11;
                        if _e2379 {
                            discard;
                        }
                    }
                }
                let _e2380 = P;
                let _e2385 = P;
                let _e2391 = P;
                let _e2396 = P;
                if ((((_e2380.x > -234.6f) && (_e2385.x < -209.1f)) && (_e2391.y > 313.5f)) && (_e2396.y < 345.2f)) {
                    {
                        let _e2403 = P;
                        let _e2407 = P;
                        let _e2412 = P;
                        let _e2416 = P;
                        if (((_e2403.y < 336.7f) != (_e2407.y < 340.1f)) && (_e2412.x < (-234.6f + ((_e2416.y - 336.7f) * 1.323529f)))) {
                            let _e2425 = d_12;
                            d_12 = !(_e2425);
                        }
                        let _e2427 = P;
                        let _e2431 = P;
                        let _e2436 = P;
                        let _e2440 = P;
                        if (((_e2427.y < 332.2f) != (_e2431.y < 336.7f)) && (_e2436.x < (-231.4f + ((_e2440.y - 332.2f) * -0.711111f)))) {
                            let _e2450 = d_12;
                            d_12 = !(_e2450);
                        }
                        let _e2452 = P;
                        let _e2456 = P;
                        let _e2461 = P;
                        let _e2465 = P;
                        if (((_e2452.y < 333.4f) != (_e2456.y < 332.2f)) && (_e2461.x < (-229.8f + ((_e2465.y - 333.4f) * 1.333333f)))) {
                            let _e2474 = d_12;
                            d_12 = !(_e2474);
                        }
                        let _e2476 = P;
                        let _e2480 = P;
                        let _e2485 = P;
                        let _e2489 = P;
                        if (((_e2476.y < 327.4f) != (_e2480.y < 333.4f)) && (_e2485.x < (-225.2f + ((_e2489.y - 327.4f) * -0.766667f)))) {
                            let _e2499 = d_12;
                            d_12 = !(_e2499);
                        }
                        let _e2501 = P;
                        let _e2505 = P;
                        let _e2510 = P;
                        let _e2514 = P;
                        if (((_e2501.y < 324.1f) != (_e2505.y < 327.4f)) && (_e2510.x < (-229.7f + ((_e2514.y - 324.1f) * 1.363636f)))) {
                            let _e2523 = d_12;
                            d_12 = !(_e2523);
                        }
                        let _e2525 = P;
                        let _e2529 = P;
                        let _e2534 = P;
                        let _e2538 = P;
                        if (((_e2525.y < 321f) != (_e2529.y < 324.1f)) && (_e2534.x < (-233.8f + ((_e2538.y - 321f) * 1.322581f)))) {
                            let _e2547 = d_12;
                            d_12 = !(_e2547);
                        }
                        let _e2549 = P;
                        let _e2553 = P;
                        let _e2558 = P;
                        let _e2562 = P;
                        if (((_e2549.y < 315f) != (_e2553.y < 321f)) && (_e2558.x < (-229.5f + ((_e2562.y - 315f) * -0.716667f)))) {
                            let _e2572 = d_12;
                            d_12 = !(_e2572);
                        }
                        let _e2574 = P;
                        let _e2578 = P;
                        let _e2583 = P;
                        let _e2587 = P;
                        if (((_e2574.y < 317.4f) != (_e2578.y < 315f)) && (_e2583.x < (-226.3f + ((_e2587.y - 317.4f) * 1.333333f)))) {
                            let _e2596 = d_12;
                            d_12 = !(_e2596);
                        }
                        let _e2598 = P;
                        let _e2602 = P;
                        let _e2607 = P;
                        let _e2611 = P;
                        if (((_e2598.y < 313.5f) != (_e2602.y < 317.4f)) && (_e2607.x < (-223.5f + ((_e2611.y - 313.5f) * -0.717949f)))) {
                            let _e2621 = d_12;
                            d_12 = !(_e2621);
                        }
                        let _e2623 = P;
                        let _e2627 = P;
                        let _e2632 = P;
                        let _e2636 = P;
                        if (((_e2623.y < 316.6f) != (_e2627.y < 313.5f)) && (_e2632.x < (-219.3f + ((_e2636.y - 316.6f) * 1.354839f)))) {
                            let _e2645 = d_12;
                            d_12 = !(_e2645);
                        }
                        let _e2647 = P;
                        let _e2651 = P;
                        let _e2656 = P;
                        let _e2660 = P;
                        if (((_e2647.y < 315.7f) != (_e2651.y < 316.6f)) && (_e2656.x < (-218.7f + ((_e2660.y - 315.7f) * -0.666667f)))) {
                            let _e2670 = d_12;
                            d_12 = !(_e2670);
                        }
                        let _e2672 = P;
                        let _e2676 = P;
                        let _e2681 = P;
                        let _e2685 = P;
                        if (((_e2672.y < 318.9f) != (_e2676.y < 315.7f)) && (_e2681.x < (-214.2f + ((_e2685.y - 318.9f) * 1.40625f)))) {
                            let _e2694 = d_12;
                            d_12 = !(_e2694);
                        }
                        let _e2696 = P;
                        let _e2700 = P;
                        let _e2705 = P;
                        let _e2709 = P;
                        if (((_e2696.y < 324.6f) != (_e2700.y < 318.9f)) && (_e2705.x < (-218.5f + ((_e2709.y - 324.6f) * -0.754386f)))) {
                            let _e2719 = d_12;
                            d_12 = !(_e2719);
                        }
                        let _e2721 = P;
                        let _e2725 = P;
                        let _e2730 = P;
                        let _e2734 = P;
                        if (((_e2721.y < 328.9f) != (_e2725.y < 324.6f)) && (_e2730.x < (-212.5f + ((_e2734.y - 328.9f) * 1.395349f)))) {
                            let _e2743 = d_12;
                            d_12 = !(_e2743);
                        }
                        let _e2745 = P;
                        let _e2749 = P;
                        let _e2754 = P;
                        let _e2758 = P;
                        if (((_e2745.y < 328.4f) != (_e2749.y < 328.9f)) && (_e2754.x < (-212.2f + ((_e2758.y - 328.4f) * -0.6f)))) {
                            let _e2768 = d_12;
                            d_12 = !(_e2768);
                        }
                        let _e2770 = P;
                        let _e2774 = P;
                        let _e2779 = P;
                        let _e2783 = P;
                        if (((_e2770.y < 330.8f) != (_e2774.y < 328.4f)) && (_e2779.x < (-209.1f + ((_e2783.y - 330.8f) * 1.291667f)))) {
                            let _e2792 = d_12;
                            d_12 = !(_e2792);
                        }
                        let _e2794 = P;
                        let _e2798 = P;
                        let _e2803 = P;
                        let _e2807 = P;
                        if (((_e2794.y < 335.9f) != (_e2798.y < 330.8f)) && (_e2803.x < (-212.8f + ((_e2807.y - 335.9f) * -0.72549f)))) {
                            let _e2817 = d_12;
                            d_12 = !(_e2817);
                        }
                        let _e2819 = P;
                        let _e2823 = P;
                        let _e2828 = P;
                        let _e2832 = P;
                        if (((_e2819.y < 334f) != (_e2823.y < 335.9f)) && (_e2828.x < (-215.5f + ((_e2832.y - 334f) * 1.421053f)))) {
                            let _e2841 = d_12;
                            d_12 = !(_e2841);
                        }
                        let _e2843 = P;
                        let _e2847 = P;
                        let _e2852 = P;
                        let _e2856 = P;
                        if (((_e2843.y < 345.2f) != (_e2847.y < 334f)) && (_e2852.x < (-223.3f + ((_e2856.y - 345.2f) * -0.696429f)))) {
                            let _e2866 = d_12;
                            d_12 = !(_e2866);
                        }
                        let _e2868 = P;
                        let _e2872 = P;
                        let _e2877 = P;
                        let _e2881 = P;
                        if (((_e2868.y < 340.1f) != (_e2872.y < 345.2f)) && (_e2877.x < (-230.1f + ((_e2881.y - 340.1f) * 1.333333f)))) {
                            let _e2890 = d_12;
                            d_12 = !(_e2890);
                        }
                        let _e2892 = d_12;
                        if _e2892 {
                            discard;
                        }
                    }
                }
                let _e2893 = P;
                let _e2898 = P;
                let _e2904 = P;
                let _e2909 = P;
                if ((((_e2893.x > -235.3f) && (_e2898.x < -230.1f)) && (_e2904.y > 336.7f)) && (_e2909.y < 341.1f)) {
                    {
                        let _e2916 = P;
                        let _e2920 = P;
                        let _e2925 = P;
                        let _e2929 = P;
                        if (((_e2916.y < 341.1f) != (_e2920.y < 340.1f)) && (_e2925.x < (-231f + ((_e2929.y - 341.1f) * -0.9f)))) {
                            let _e2939 = d_13;
                            d_13 = !(_e2939);
                        }
                        let _e2941 = P;
                        let _e2945 = P;
                        let _e2950 = P;
                        let _e2954 = P;
                        if (((_e2941.y < 337.8f) != (_e2945.y < 341.1f)) && (_e2950.x < (-235.3f + ((_e2954.y - 337.8f) * 1.30303f)))) {
                            let _e2963 = d_13;
                            d_13 = !(_e2963);
                        }
                        let _e2965 = P;
                        let _e2969 = P;
                        let _e2974 = P;
                        let _e2978 = P;
                        if (((_e2965.y < 336.7f) != (_e2969.y < 337.8f)) && (_e2974.x < (-234.6f + ((_e2978.y - 336.7f) * -0.636364f)))) {
                            let _e2988 = d_13;
                            d_13 = !(_e2988);
                        }
                        let _e2990 = P;
                        let _e2994 = P;
                        let _e2999 = P;
                        let _e3003 = P;
                        if (((_e2990.y < 340.1f) != (_e2994.y < 336.7f)) && (_e2999.x < (-230.1f + ((_e3003.y - 340.1f) * 1.323529f)))) {
                            let _e3012 = d_13;
                            d_13 = !(_e3012);
                        }
                        let _e3014 = d_13;
                        if _e3014 {
                            discard;
                        }
                    }
                }
                let _e3015 = P;
                let _e3020 = P;
                let _e3026 = P;
                let _e3031 = P;
                if ((((_e3015.x > -234.7f) && (_e3020.x < -229.7f)) && (_e3026.y > 321f)) && (_e3031.y < 325.2f)) {
                    {
                        let _e3038 = P;
                        let _e3042 = P;
                        let _e3047 = P;
                        let _e3051 = P;
                        if (((_e3038.y < 325.2f) != (_e3042.y < 324.1f)) && (_e3047.x < (-230.7f + ((_e3051.y - 325.2f) * -0.909091f)))) {
                            let _e3061 = d_14;
                            d_14 = !(_e3061);
                        }
                        let _e3063 = P;
                        let _e3067 = P;
                        let _e3072 = P;
                        let _e3076 = P;
                        if (((_e3063.y < 322.3f) != (_e3067.y < 325.2f)) && (_e3072.x < (-234.7f + ((_e3076.y - 322.3f) * 1.37931f)))) {
                            let _e3085 = d_14;
                            d_14 = !(_e3085);
                        }
                        let _e3087 = P;
                        let _e3091 = P;
                        let _e3096 = P;
                        let _e3100 = P;
                        if (((_e3087.y < 321f) != (_e3091.y < 322.3f)) && (_e3096.x < (-233.8f + ((_e3100.y - 321f) * -0.692308f)))) {
                            let _e3110 = d_14;
                            d_14 = !(_e3110);
                        }
                        let _e3112 = P;
                        let _e3116 = P;
                        let _e3121 = P;
                        let _e3125 = P;
                        if (((_e3112.y < 324.1f) != (_e3116.y < 321f)) && (_e3121.x < (-229.7f + ((_e3125.y - 324.1f) * 1.322581f)))) {
                            let _e3134 = d_14;
                            d_14 = !(_e3134);
                        }
                        let _e3136 = d_14;
                        if _e3136 {
                            discard;
                        }
                    }
                }
            }
        }
    }
    let _e3137 = vMapUv;
    let _e3138 = textureSample(tx_map, SC, _e3137);
    kr = _e3138.xyz;
    let _e3141 = kr;
    let _e3143 = kr;
    let _e3145 = kr;
    if (max(_e3141.x, (_e3143.y - _e3145.z)) < 0.5f) {
        {
            let _e3151 = vW;
            let _e3155 = textureSample(tx_tNoise, SR, (_e3151.xz * 0.11f));
            let _e3162 = vW;
            let _e3166 = textureSample(tx_tNoise, SR, (_e3162.xz * 0.9f));
            let _e3174 = vW;
            let _e3178 = textureSample(tx_tNoise, SR, (_e3174.xz * 5.7f));
            du = ((((_e3155.xy - vec2(0.5f)) * 1.5f) + ((_e3166.xy - vec2(0.5f)) * 0.7f)) + ((_e3178.xy - vec2(0.5f)) * 0.75f));
            let _e3187 = vMapUv;
            let _e3188 = du;
            let _e3193 = textureSample(tx_map, SC, (_e3187 + (_e3188 / vec2(200f))));
            ks = _e3193.xyz;
            let _e3196 = ks;
            let _e3198 = ks;
            let _e3200 = ks;
            if (max(_e3196.x, (_e3198.y - _e3200.z)) < 0.35f) {
                let _e3206 = ks;
                kr = _e3206;
            }
        }
    }
    let _e3207 = vMapUv;
    let _e3209 = fwidth(_e3207.x);
    e_1 = clamp((_e3209 * 300f), 0.02f, 0.4f);
    let _e3219 = e_1;
    let _e3226 = e_1;
    let _e3230 = kr;
    k_6 = smoothstep(vec3((0.4f - (_e3219 * 0.4f))), vec3((0.6f + (_e3226 * 0.4f))), _e3230);
    let _e3236 = k_6;
    i_8 = (vec3(1f) - _e3236);
    let _e3240 = vW;
    p_17 = _e3240.xz;
    let _e3243 = p_17;
    let _e3246 = textureSample(tx_tNoise, SR, (_e3243 * 0.0125f));
    a_5 = _e3246;
    let _e3248 = p_17;
    let _e3251 = textureSample(tx_tNoise, SR, (_e3248 * 0.11f));
    b_3 = _e3251;
    let _e3253 = p_17;
    let _e3256 = textureSample(tx_tNoise, SR, (_e3253 * 0.9f));
    c_4 = _e3256;
    let _e3260 = b_3;
    let _e3264 = a_5;
    mx = smoothstep(0.4f, 0.62f, ((_e3260.y * 0.6f) + (_e3264.x * 0.4f)));
    let _e3271 = i_8;
    let _e3273 = i_8;
    let _e3276 = i_8;
    wSoil = ((_e3271.x * _e3273.y) * _e3276.z);
    let _e3280 = k_6;
    let _e3282 = i_8;
    let _e3285 = i_8;
    wRoad = ((_e3280.x * _e3282.y) * _e3285.z);
    let _e3289 = i_8;
    let _e3291 = k_6;
    let _e3294 = i_8;
    wPave = ((_e3289.x * _e3291.y) * _e3294.z);
    let _e3298 = i_8;
    let _e3300 = i_8;
    let _e3303 = k_6;
    wGrass = ((_e3298.x * _e3300.y) * _e3303.z);
    let _e3307 = k_6;
    let _e3309 = k_6;
    let _e3312 = i_8;
    wLine = ((_e3307.x * _e3309.y) * _e3312.z);
    let _e3316 = k_6;
    let _e3318 = i_8;
    let _e3321 = k_6;
    wBike = ((_e3316.x * _e3318.y) * _e3321.z);
    let _e3325 = i_8;
    let _e3327 = k_6;
    let _e3330 = k_6;
    wSand = ((_e3325.x * _e3327.y) * _e3330.z);
    let _e3334 = k_6;
    let _e3336 = k_6;
    let _e3339 = k_6;
    wStone = ((_e3334.x * _e3336.y) * _e3339.z);
    let _e3343 = p_17;
    let _e3354 = textureSample(tx_tCamC, SC, ((_e3343 - vec2<f32>(-3600f, -2400f)) / vec2<f32>(6400f, 5200f)));
    cc_2 = _e3354;
    let _e3358 = cc_2;
    kc = smoothstep(0.15f, 0.85f, _e3358.w);
    let _e3362 = wSoil;
    let _e3363 = wGrass;
    let _e3365 = kc;
    wCam = ((_e3362 + _e3363) * _e3365);
    let _e3368 = wSoil;
    let _e3370 = kc;
    wSoil = (_e3368 * (1f - _e3370));
    let _e3373 = wGrass;
    let _e3375 = kc;
    wGrass = (_e3373 * (1f - _e3375));
    let _e3380 = a_5;
    let _e3384 = b_3;
    dry = smoothstep(0.36f, 0.7f, ((_e3380.x * 0.7f) + (_e3384.y * 0.3f)));
    {
        let _e3393 = p_17;
        cq = ((_e3393 - vec2<f32>(-1440f, -492f)) / vec2<f32>(2012f, 1352f));
        let _e3405 = cq;
        let _e3409 = cq;
        let _e3414 = cq;
        let _e3419 = cq;
        if ((((_e3405.x > 0f) && (_e3409.y > 0f)) && (_e3414.x < 1f)) && (_e3419.y < 1f)) {
            {
                let _e3424 = cq;
                let _e3431 = textureLoad(tx_tCaI, vec2<i32>((_e3424 * vec2<f32>(2012f, 1352f))), 0i);
                ci = floor(((_e3431 * 255f) + vec4(0.5f)));
                let _e3439 = ci;
                let _e3441 = ci;
                let _e3446 = p_17;
                let _e3447 = caS_s1_((_e3439.x + (_e3441.y * 256f)), _e3446);
                A_2 = _e3447;
                let _e3449 = ci;
                let _e3451 = ci;
                let _e3456 = p_17;
                let _e3457 = caS_s2_((_e3449.z + (_e3451.w * 256f)), _e3456);
                B_2 = _e3457;
                let _e3459 = w2_;
                let _e3460 = w1_;
                if (_e3459 < _e3460) {
                    {
                        let _e3462 = A_2;
                        t_2 = _e3462;
                        let _e3464 = B_2;
                        A_2 = _e3464;
                        let _e3465 = t_2;
                        B_2 = _e3465;
                        let _e3466 = s1_;
                        e_2 = _e3466;
                        let _e3468 = s2_;
                        s1_ = _e3468;
                        let _e3469 = e_2;
                        s2_ = _e3469;
                        let _e3470 = o1_;
                        e_2 = _e3470;
                        let _e3471 = o2_;
                        o1_ = _e3471;
                        let _e3472 = e_2;
                        o2_ = _e3472;
                        let _e3473 = w1_;
                        e_2 = _e3473;
                        let _e3474 = w2_;
                        w1_ = _e3474;
                        let _e3475 = e_2;
                        w2_ = _e3475;
                    }
                }
                let _e3476 = A_2;
                let _e3481 = w1_;
                let _e3485 = B_2;
                let _e3490 = w2_;
                if (((_e3476.z < -0.5f) && (_e3481 < 0f)) || ((_e3485.z < -0.5f) && (_e3490 < 0f))) {
                    B_2.z = 0f;
                    A_2.z = 0f;
                }
                let _e3498 = A_2;
                let _e3502 = A_2;
                let _e3507 = w1_;
                if (((_e3498.z > 0.2f) && (_e3502.z < 0.5f)) && (_e3507 < 14f)) {
                    {
                        let _e3511 = wPave;
                        let _e3512 = wRoad;
                        let _e3517 = w1_;
                        e_3 = (((_e3511 + _e3512) * (1f - smoothstep(11f, 13.9f, _e3517))) * 1f);
                        let _e3524 = e_3;
                        let _e3525 = wPave;
                        let _e3526 = wRoad;
                        e_3 = min(_e3524, (_e3525 + _e3526));
                        let _e3529 = wStone;
                        let _e3530 = e_3;
                        wStone = (_e3529 + _e3530);
                        let _e3533 = e_3;
                        let _e3534 = e_3;
                        let _e3535 = wPave;
                        let _e3536 = wRoad;
                        k_7 = (1f - (_e3533 / max(_e3534, ((_e3535 + _e3536) + 0.0001f))));
                        let _e3544 = wPave;
                        let _e3545 = k_7;
                        wPave = (_e3544 * _e3545);
                        let _e3547 = wRoad;
                        let _e3548 = k_7;
                        wRoad = (_e3547 * _e3548);
                    }
                }
                let _e3550 = A_2;
                let _e3554 = A_2;
                let _e3558 = A_2;
                let _e3564 = B_2;
                let _e3569 = B_2;
                let _e3574 = wRoad;
                if (((((_e3550.z < 0.5f) && ((_e3554.z < 0.05f) || (_e3558.z > 0.15f))) && (_e3564.z > 7.5f)) && (_e3569.z < 8.5f)) && (_e3574 > 0.4f)) {
                    {
                        let _e3578 = B_2;
                        A_2 = _e3578;
                        let _e3579 = s2_;
                        s1_ = _e3579;
                        let _e3580 = o2_;
                        o1_ = _e3580;
                        let _e3581 = w2_;
                        w1_ = _e3581;
                    }
                }
                let _e3582 = A_2;
                let _e3586 = A_2;
                let _e3591 = w1_;
                if (((_e3582.z > 7.5f) && (_e3586.z < 8.5f)) && (_e3591 < 5f)) {
                    {
                        let _e3595 = p_17;
                        let _e3597 = fwidth(_e3595.x);
                        let _e3598 = p_17;
                        let _e3600 = fwidth(_e3598.y);
                        fw_2 = max(_e3597, _e3600);
                        let _e3605 = fw_2;
                        lej = smoothstep(0.1f, 0.45f, _e3605);
                        let _e3611 = fw_2;
                        cer_1 = (1f - smoothstep(0.03f, 0.14f, _e3611));
                        let _e3618 = w1_;
                        fu = (1f - smoothstep(4.2f, 5f, _e3618));
                        let _e3622 = wRoad;
                        let _e3623 = fu;
                        Wr = (_e3622 * _e3623);
                        let _e3626 = wPave;
                        let _e3627 = fu;
                        Wp = (_e3626 * _e3627);
                        let _e3630 = s1_;
                        s_2 = _e3630;
                        let _e3632 = o1_;
                        o = _e3632;
                        let _e3634 = o;
                        let _e3636 = A_2;
                        let _e3644 = s_2;
                        k_8 = min((abs(((abs(_e3634) - _e3636.w) + 0.55f)) - 0.2f), ((abs((fract((_e3644 / 13f)) - 0.5f)) * 13f) - 0.26f));
                        let _e3657 = p_17;
                        let _e3660 = textureSample(tx_tNoise, SR, (_e3657 * 3.1f));
                        g3_ = _e3660;
                        let _e3664 = k_8;
                        if (_e3664 < 0f) {
                            {
                                let _e3667 = o;
                                let _e3669 = A_2;
                                if (abs(((abs(_e3667) - _e3669.w) + 0.55f)) < 0.2f) {
                                    let _e3677 = s_2;
                                    local_10 = _e3677;
                                } else {
                                    let _e3678 = o;
                                    local_10 = _e3678;
                                }
                                let _e3680 = local_10;
                                let _e3684 = caL(_e3680, 0.26f, 0.6f, 2f);
                                L_3 = _e3684;
                                let _e3686 = L_3;
                                let _e3688 = k_8;
                                L_3.x = min(_e3686.x, -(_e3688));
                                let _e3697 = L_3;
                                c1_ = (vec3<f32>(0.235f, 0.24f, 0.245f) * (0.86f + (0.26f * _e3697.y)));
                            }
                        } else {
                            {
                                let _e3702 = s_2;
                                f_7 = floor((_e3702 / 0.105f));
                                let _e3707 = o;
                                let _e3711 = f_7;
                                u_6 = ((_e3707 / 0.21f) + (0.5f * (_e3711 - (floor((_e3711 / 2f)) * 2f))));
                                let _e3720 = u_6;
                                i_9 = floor(_e3720);
                                let _e3723 = s_2;
                                let _e3724 = f_7;
                                y_3 = (_e3723 - (_e3724 * 0.105f));
                                let _e3729 = i_9;
                                let _e3730 = f_7;
                                let _e3732 = caH(vec2<f32>(_e3729, _e3730));
                                z = _e3732;
                                let _e3734 = u_6;
                                let _e3735 = i_9;
                                let _e3737 = i_9;
                                let _e3740 = u_6;
                                let _e3745 = y_3;
                                let _e3747 = y_3;
                                let _e3751 = z;
                                L_3 = vec2<f32>(min((min((_e3734 - _e3735), ((_e3737 + 1f) - _e3740)) * 0.21f), min(_e3745, (0.105f - _e3747))), _e3751);
                                let _e3759 = z;
                                c1_ = (vec3<f32>(0.3f, 0.284f, 0.258f) * (0.84f + (0.32f * _e3759)));
                            }
                        }
                        let _e3763 = L_3;
                        let _e3766 = fw_2;
                        let _e3767 = caJ(_e3763.x, 0.003f, _e3766);
                        j1_ = (_e3767 * 0.8f);
                        let _e3771 = c1_;
                        let _e3774 = g3_;
                        let _e3780 = b_3;
                        let _e3789 = a_5;
                        let _e3793 = b_3;
                        let _e3804 = j1_;
                        let _e3807 = lej;
                        c1_ = (_e3771 * ((((0.8f + (0.4f * _e3774.w)) * (0.88f + (0.24f * _e3780.x))) * (1f - (0.18f * smoothstep(0.42f, 0.66f, ((_e3789.y * 0.55f) + (_e3793.x * 0.5f)))))) * (1f - ((0.5f * _e3804) * (1f - _e3807)))));
                        let _e3813 = s_2;
                        let _e3814 = o;
                        let _e3817 = caL(_e3813, _e3814, 0.4f, 3f);
                        M = _e3817;
                        let _e3819 = M;
                        let _e3822 = fw_2;
                        let _e3823 = caJ(_e3819.x, 0.0035f, _e3822);
                        j2_2 = _e3823;
                        let _e3831 = M;
                        let _e3838 = g3_;
                        let _e3845 = b_3;
                        let _e3854 = a_5;
                        let _e3858 = b_3;
                        let _e3869 = j2_2;
                        let _e3872 = lej;
                        c2_ = (((((vec3<f32>(0.425f, 0.418f, 0.4f) * (0.88f + (0.22f * _e3831.y))) * (0.84f + (0.32f * _e3838.w))) * (0.9f + (0.2f * _e3845.x))) * (1f - (0.14f * smoothstep(0.42f, 0.66f, ((_e3854.y * 0.55f) + (_e3858.x * 0.5f)))))) * (1f - ((0.5f * _e3869) * (1f - _e3872))));
                        let _e3878 = gA;
                        let _e3879 = c1_;
                        let _e3880 = Wr;
                        let _e3882 = c2_;
                        let _e3883 = Wp;
                        gA = (_e3878 + ((_e3879 * _e3880) + (_e3882 * _e3883)));
                        let _e3887 = gB;
                        let _e3888 = g3_;
                        let _e3896 = cer_1;
                        let _e3897 = ((-((_e3888.xy - vec2(0.5f))) * 0.1f) * _e3896);
                        let _e3900 = j1_;
                        let _e3906 = Wr;
                        let _e3908 = g3_;
                        let _e3916 = cer_1;
                        let _e3917 = ((-((_e3908.xy - vec2(0.5f))) * 0.08f) * _e3916);
                        let _e3920 = j2_2;
                        let _e3926 = Wp;
                        gB = (_e3887 + ((vec3<f32>(_e3897.x, _e3897.y, (0.72f + (0.1f * _e3900))) * _e3906) + (vec3<f32>(_e3917.x, _e3917.y, (0.66f + (0.1f * _e3920))) * _e3926)));
                        let _e3930 = Wr;
                        let _e3931 = Wp;
                        cascoR = (_e3930 + _e3931);
                        let _e3933 = wRoad;
                        let _e3934 = Wr;
                        wRoad = (_e3933 - _e3934);
                        let _e3936 = wPave;
                        let _e3937 = Wp;
                        wPave = (_e3936 - _e3937);
                    }
                }
                let _e3939 = A_2;
                let _e3943 = w1_;
                if ((_e3939.z > 8.5f) && (_e3943 < 4.5f)) {
                    {
                        let _e3947 = p_17;
                        let _e3949 = fwidth(_e3947.x);
                        let _e3950 = p_17;
                        let _e3952 = fwidth(_e3950.y);
                        fw_3 = max(_e3949, _e3952);
                        let _e3957 = fw_3;
                        lej_1 = smoothstep(0.1f, 0.45f, _e3957);
                        let _e3963 = fw_3;
                        cer_2 = (1f - smoothstep(0.03f, 0.14f, _e3963));
                        let _e3969 = kr;
                        let _e3971 = kr;
                        a2_ = smoothstep(0.45f, 0.85f, (_e3969.x + _e3971.y));
                        let _e3979 = w1_;
                        let _e3980 = b_3;
                        fu_1 = (1f - smoothstep(3.2f, 4.4f, (_e3979 + ((_e3980.y - 0.5f) * 1.6f))));
                        let _e3990 = wRoad;
                        let _e3991 = wPave;
                        let _e3993 = wBike;
                        let _e3995 = wSoil;
                        let _e3996 = wLine;
                        let _e3998 = wGrass;
                        let _e4000 = wCam;
                        let _e4002 = a2_;
                        let _e4005 = fu_1;
                        W = ((((_e3990 + _e3991) + _e3993) + ((((_e3995 + _e3996) + _e3998) + _e4000) * _e4002)) * _e4005);
                        let _e4010 = s1_;
                        let _e4011 = P_1;
                        f_8 = floor((_e4010 / _e4011));
                        let _e4015 = f_8;
                        let _e4016 = A_2;
                        let _e4022 = caH(vec2<f32>(_e4015, floor((_e4016.x * 57f))));
                        h_4 = _e4022;
                        let _e4024 = h_4;
                        if (_e4024 > 0.35f) {
                            let _e4028 = o1_;
                            let _e4029 = h_4;
                            local_11 = step(0f, (_e4028 + ((_e4029 - 0.5f) * 1.2f)));
                        } else {
                            local_11 = 0f;
                        }
                        let _e4038 = local_11;
                        lado = _e4038;
                        let _e4040 = p_17;
                        let _e4043 = textureSample(tx_tNoise, SR, (_e4040 * 3.1f));
                        g3_1 = _e4043;
                        let _e4045 = p_17;
                        let _e4048 = h_4;
                        let _e4051 = textureSample(tx_tNoise, SR, ((_e4045 * 0.31f) + vec2(_e4048)));
                        g4_ = _e4051;
                        let _e4053 = s1_;
                        let _e4054 = P_1;
                        let _e4060 = P_1;
                        js = (abs((fract((_e4053 / _e4054)) - 0.5f)) * _e4060);
                        let _e4063 = P_1;
                        let _e4066 = js;
                        k_9 = ((_e4063 * 0.5f) - _e4066);
                        let _e4069 = h_4;
                        if (_e4069 > 0.35f) {
                            let _e4072 = k_9;
                            let _e4073 = o1_;
                            let _e4074 = h_4;
                            k_9 = min(_e4072, abs((_e4073 + ((_e4074 - 0.5f) * 1.2f))));
                        }
                        let _e4085 = fw_3;
                        let _e4087 = k_9;
                        let _e4088 = c_4;
                        let _e4098 = lej_1;
                        j_5 = ((1f - smoothstep(0.003f, (0.007f + _e4085), (_e4087 + ((_e4088.x - 0.5f) * 0.012f)))) * (1f - _e4098));
                        let _e4102 = f_8;
                        let _e4105 = lado;
                        let _e4109 = caH(vec2<f32>((_e4102 + 7f), (_e4105 + 3f)));
                        z_1 = _e4109;
                        let _e4111 = g4_;
                        let _e4118 = c_4;
                        let _e4126 = b_3;
                        gr = (((abs((_e4111.x - 0.5f)) * 2f) + (abs((_e4118.z - 0.5f)) * 0.3f)) + (abs((_e4126.w - 0.5f)) * 0.5f));
                        let _e4138 = fw_3;
                        let _e4142 = gr;
                        let _e4145 = cer_2;
                        let _e4148 = z_1;
                        gri_1 = (((1f - smoothstep(0.008f, (0.022f + (_e4138 * 0.5f)), _e4142)) * _e4145) * step(0.3f, _e4148));
                        let _e4160 = z_1;
                        let _e4165 = g3_1;
                        let _e4172 = b_3;
                        col_1 = ((mix(vec3<f32>(0.375f, 0.352f, 0.3f), vec3<f32>(0.475f, 0.44f, 0.365f), vec3(_e4160)) * (0.8f + (0.3f * _e4165.w))) * (0.86f + (0.28f * _e4172.x)));
                        let _e4178 = col_1;
                        let _e4185 = g3_1;
                        let _e4192 = p_17;
                        let _e4198 = textureSample(tx_tNoise, SR, ((_e4192 * 0.043f) + vec2(0.21f)));
                        col_1 = mix(_e4178, (vec3<f32>(0.3f, 0.292f, 0.268f) * (0.8f + (0.35f * _e4185.w))), vec3((smoothstep(0.6f, 0.64f, _e4198.y) * 0.75f)));
                        let _e4205 = col_1;
                        let _e4210 = a_5;
                        let _e4214 = b_3;
                        col_1 = (_e4205 * (1f - (0.26f * smoothstep(0.42f, 0.7f, ((_e4210.y * 0.5f) + (_e4214.x * 0.5f))))));
                        let _e4223 = col_1;
                        let _e4229 = o1_;
                        let _e4237 = b_3;
                        col_1 = (_e4223 * (1f - ((0.17f * (1f - smoothstep(0f, 0.55f, abs((abs(_e4229) - 1.05f))))) * _e4237.y)));
                        let _e4245 = w1_;
                        let _e4246 = b_3;
                        ori = smoothstep(-0.6f, 2.6f, (_e4245 + ((_e4246.z - 0.5f) * 2f)));
                        let _e4255 = col_1;
                        let _e4262 = g3_1;
                        let _e4267 = ori;
                        let _e4270 = c_4;
                        let _e4274 = b_3;
                        col_1 = mix(_e4255, (vec3<f32>(0.205f, 0.176f, 0.13f) * (0.7f + (0.6f * _e4262.w))), vec3(((_e4267 * smoothstep(0.4f, 0.62f, ((_e4270.y * 0.5f) + (_e4274.y * 0.5f)))) * 0.65f)));
                        let _e4285 = col_1;
                        let _e4288 = j_5;
                        col_1 = (_e4285 * (1f - (0.42f * _e4288)));
                        let _e4292 = col_1;
                        let _e4295 = gri_1;
                        col_1 = (_e4292 * (1f - (0.55f * _e4295)));
                        let _e4299 = gA;
                        let _e4300 = col_1;
                        let _e4301 = W;
                        gA = (_e4299 + (_e4300 * _e4301));
                        let _e4304 = gB;
                        let _e4305 = g3_1;
                        let _e4313 = cer_2;
                        let _e4314 = ((-((_e4305.xy - vec2(0.5f))) * 0.14f) * _e4313);
                        let _e4317 = j_5;
                        let _e4323 = W;
                        gB = (_e4304 + (vec3<f32>(_e4314.x, _e4314.y, (0.8f + (0.08f * _e4317))) * _e4323));
                        let _e4326 = W;
                        cascoH = _e4326;
                        let _e4327 = wRoad;
                        let _e4329 = fu_1;
                        wRoad = (_e4327 * (1f - _e4329));
                        let _e4332 = wPave;
                        let _e4334 = fu_1;
                        wPave = (_e4332 * (1f - _e4334));
                        let _e4337 = wBike;
                        let _e4339 = fu_1;
                        wBike = (_e4337 * (1f - _e4339));
                        let _e4343 = a2_;
                        let _e4344 = fu_1;
                        a2_ = (1f - (_e4343 * _e4344));
                        let _e4347 = wSoil;
                        let _e4348 = a2_;
                        wSoil = (_e4347 * _e4348);
                        let _e4350 = wLine;
                        let _e4351 = a2_;
                        wLine = (_e4350 * _e4351);
                        let _e4353 = wGrass;
                        let _e4354 = a2_;
                        wGrass = (_e4353 * _e4354);
                        let _e4356 = wCam;
                        let _e4357 = a2_;
                        wCam = (_e4356 * _e4357);
                    }
                }
                let _e4359 = wPave;
                let _e4360 = wStone;
                let _e4362 = wRoad;
                let _e4364 = wSoil;
                let _e4366 = wLine;
                let _e4369 = A_2;
                let _e4373 = A_2;
                let _e4381 = w1_;
                let _e4385 = A_2;
                if (_e4385.z > 6.5f) {
                    local_12 = 1f;
                } else {
                    local_12 = 1f;
                }
                let _e4392 = local_12;
                W_1 = ((((((((_e4359 + _e4360) + _e4362) + _e4364) + _e4366) * step(0.5f, _e4369.z)) * step(_e4373.z, 7.5f)) * (1f - smoothstep(3.6f, 3.9f, _e4381))) * _e4392);
                let _e4395 = W_1;
                if (_e4395 > 0.01f) {
                    {
                        let _e4398 = p_17;
                        let _e4400 = fwidth(_e4398.x);
                        let _e4401 = p_17;
                        let _e4403 = fwidth(_e4401.y);
                        fw_4 = max(_e4400, _e4403);
                        let _e4408 = fw_4;
                        lej_2 = smoothstep(0.1f, 0.45f, _e4408);
                        let _e4414 = fw_4;
                        cer_3 = (1f - smoothstep(0.03f, 0.14f, _e4414));
                        let _e4420 = b_3;
                        jt = (0.0032f + (0.0035f * _e4420.y));
                        let _e4425 = s1_;
                        let _e4426 = c_4;
                        s_3 = (_e4425 + ((_e4426.x - 0.5f) * 0.015f));
                        let _e4434 = o1_;
                        let _e4435 = c_4;
                        o_1 = (_e4434 + ((_e4435.y - 0.5f) * 0.015f));
                        let _e4443 = A_2;
                        h_5 = _e4443.w;
                        let _e4452 = p_17;
                        let _e4455 = textureSample(tx_tNoise, SR, (_e4452 * 3.1f));
                        g3_2 = _e4455;
                        let _e4475 = A_2;
                        let _e4479 = A_2;
                        let _e4484 = A_2;
                        let _e4488 = o_1;
                        canto = (((_e4475.z > 2.5f) && (_e4479.z < 4.5f)) && ((_e4484.z < 3.5f) || (abs(_e4488) > 0.45f)));
                        let _e4495 = canto;
                        if _e4495 {
                            {
                                let _e4498 = s_3;
                                let _e4499 = P_2;
                                let _e4505 = P_2;
                                f_9 = (abs((fract((_e4498 / _e4499)) - 0.5f)) * _e4505);
                                let _e4508 = A_2;
                                if (_e4508.z < 3.5f) {
                                    let _e4512 = P_2;
                                    let _e4515 = f_9;
                                    let _e4520 = o_1;
                                    local_13 = min((((_e4512 * 0.5f) - _e4515) - 0.16f), (1.12f - abs(_e4520)));
                                } else {
                                    local_13 = 9f;
                                }
                                let _e4526 = local_13;
                                cin = _e4526;
                                let _e4528 = cin;
                                if (_e4528 < 0f) {
                                    {
                                        let _e4531 = cin;
                                        let _e4532 = P_2;
                                        let _e4535 = f_9;
                                        if (_e4531 < (((_e4532 * 0.5f) - _e4535) - 0.161f)) {
                                            let _e4540 = s_3;
                                            local_14 = _e4540;
                                        } else {
                                            let _e4541 = o_1;
                                            local_14 = _e4541;
                                        }
                                        let _e4543 = local_14;
                                        let _e4546 = s_3;
                                        let _e4547 = P_2;
                                        let _e4550 = caL(_e4543, 0.16f, 0.4f, floor((_e4546 / _e4547)));
                                        L_4 = _e4550;
                                        let _e4552 = L_4;
                                        let _e4554 = cin;
                                        L_4.x = min(_e4552.x, abs(_e4554));
                                        let _e4563 = L_4;
                                        col_2 = (vec3<f32>(0.265f, 0.255f, 0.24f) * (0.84f + (0.3f * _e4563.y)));
                                        let _e4568 = L_4;
                                        let _e4570 = jt;
                                        let _e4571 = fw_4;
                                        let _e4572 = caJ(_e4568.x, _e4570, _e4571);
                                        j_6 = _e4572;
                                    }
                                } else {
                                    {
                                        let _e4573 = p_17;
                                        r_4 = (floor((_e4573 * 2f)) * 0f);
                                        let _e4580 = s_3;
                                        let _e4583 = o_1;
                                        let _e4587 = c_4;
                                        let _e4595 = caG((vec2<f32>((_e4580 * 13f), (_e4583 * 17f)) + ((_e4587.xy - vec2(0.5f)) * 0.6f)));
                                        g_6 = _e4595;
                                        let _e4599 = g_6;
                                        bo = smoothstep(0.02f, 0.28f, _e4599.x);
                                        let _e4619 = g_6;
                                        let _e4626 = g_6;
                                        let _e4632 = g_6;
                                        let _e4642 = g_6;
                                        let _e4645 = g_6;
                                        let _e4651 = bo;
                                        let _e4652 = cer_3;
                                        col_2 = mix(vec3<f32>(0.105f, 0.092f, 0.074f), ((mix(vec3<f32>(0.3f, 0.265f, 0.215f), mix(vec3<f32>(0.225f, 0.215f, 0.2f), vec3<f32>(0.33f, 0.25f, 0.19f), vec3(fract((_e4619.y * 7.3f)))), vec3(_e4626.y)) * (0.7f + (0.6f * fract((_e4632.y * 13.7f))))) * (1.08f - ((0.5f * _e4642.z) * _e4645.z))), vec3(mix(0.62f, _e4651, _e4652)));
                                        j_6 = 0f;
                                        let _e4659 = bo;
                                        let _e4660 = cer_3;
                                        ru = mix(0.8f, 0.52f, (_e4659 * _e4660));
                                        let _e4663 = p_17;
                                        let _e4667 = caH(floor((_e4663 * 9f)));
                                        let _e4668 = p_17;
                                        let _e4675 = caH((floor((_e4668 * 9f)) + vec2(5f)));
                                        let _e4682 = cer_3;
                                        dn = (((vec2<f32>(_e4667, _e4675) - vec2(0.5f)) * 0.5f) * _e4682);
                                    }
                                }
                            }
                        } else {
                            let _e4684 = A_2;
                            if (_e4684.z > 4.5f) {
                                {
                                    let _e4688 = A_2;
                                    if (_e4688.z > 6.5f) {
                                        local_16 = 9f;
                                    } else {
                                        let _e4693 = A_2;
                                        if (_e4693.z > 5.5f) {
                                            let _e4697 = o_1;
                                            let _e4700 = h_5;
                                            local_15 = abs((abs(_e4697) - max(1.6f, (_e4700 - 1.1f))));
                                        } else {
                                            local_15 = 9f;
                                        }
                                        let _e4708 = local_15;
                                        local_16 = _e4708;
                                    }
                                    let _e4710 = local_16;
                                    k_10 = _e4710;
                                    let _e4712 = A_2;
                                    let _e4716 = o_1;
                                    if ((_e4712.z > 6.5f) && (abs(_e4716) < 0.2f)) {
                                        {
                                            let _e4721 = s_3;
                                            let _e4722 = o_1;
                                            let _e4727 = caL(_e4721, (_e4722 + 0.2f), 0.4f, 4f);
                                            L_4 = _e4727;
                                            let _e4734 = L_4;
                                            col_2 = (vec3<f32>(0.425f, 0.418f, 0.4f) * (0.88f + (0.2f * _e4734.y)));
                                        }
                                    } else {
                                        let _e4739 = k_10;
                                        if (_e4739 < 0.07f) {
                                            {
                                                let _e4742 = s_3;
                                                let _e4745 = o_1;
                                                let _e4747 = caL(_e4742, 0.05f, 0.6f, sign(_e4745));
                                                L_4 = _e4747;
                                                let _e4754 = L_4;
                                                col_2 = (vec3<f32>(0.3f, 0.295f, 0.28f) * (0.85f + (0.25f * _e4754.y)));
                                                let _e4760 = L_4;
                                                let _e4763 = k_10;
                                                L_4.x = min(_e4760.x, (0.07f - _e4763));
                                            }
                                        } else {
                                            {
                                                let _e4766 = s_3;
                                                f_10 = floor((_e4766 / 0.105f));
                                                let _e4771 = o_1;
                                                let _e4775 = f_10;
                                                u_7 = ((_e4771 / 0.21f) + (0.5f * (_e4775 - (floor((_e4775 / 2f)) * 2f))));
                                                let _e4784 = u_7;
                                                i_10 = floor(_e4784);
                                                let _e4787 = s_3;
                                                let _e4788 = f_10;
                                                y_4 = (_e4787 - (_e4788 * 0.105f));
                                                let _e4793 = i_10;
                                                let _e4794 = f_10;
                                                let _e4796 = caH(vec2<f32>(_e4793, _e4794));
                                                z_2 = _e4796;
                                                let _e4798 = u_7;
                                                let _e4799 = i_10;
                                                let _e4801 = i_10;
                                                let _e4804 = u_7;
                                                let _e4809 = y_4;
                                                let _e4811 = y_4;
                                                let _e4815 = z_2;
                                                L_4 = vec2<f32>(min((min((_e4798 - _e4799), ((_e4801 + 1f) - _e4804)) * 0.21f), min(_e4809, (0.105f - _e4811))), _e4815);
                                                let _e4823 = z_2;
                                                let _e4830 = z_2;
                                                col_2 = ((vec3<f32>(0.288f, 0.27f, 0.244f) * (0.8f + (0.4f * _e4823))) * mix(1f, 1.12f, step(0.86f, _e4830)));
                                            }
                                        }
                                    }
                                    let _e4834 = A_2;
                                    let _e4838 = A_2;
                                    if ((_e4834.z > 5.2f) && (_e4838.z < 5.5f)) {
                                        {
                                            let _e4844 = s_3;
                                            t_3 = (0.22f - (abs((fract((_e4844 / 6.8f)) - 0.5f)) * 6.8f));
                                            let _e4856 = o_1;
                                            q_8 = (0.2f - abs((abs(_e4856) - 1.75f)));
                                            let _e4863 = t_3;
                                            let _e4864 = q_8;
                                            if (max(_e4863, _e4864) > 0f) {
                                                {
                                                    let _e4868 = q_8;
                                                    if (_e4868 > 0f) {
                                                        let _e4871 = s_3;
                                                        local_17 = _e4871;
                                                    } else {
                                                        let _e4872 = o_1;
                                                        local_17 = _e4872;
                                                    }
                                                    let _e4874 = local_17;
                                                    let _e4877 = o_1;
                                                    let _e4879 = caL(_e4874, 0.1f, 0.44f, sign(_e4877));
                                                    L_4 = _e4879;
                                                    let _e4881 = L_4;
                                                    let _e4883 = q_8;
                                                    if (_e4883 > 0f) {
                                                        let _e4886 = q_8;
                                                        local_18 = _e4886;
                                                    } else {
                                                        let _e4887 = t_3;
                                                        local_18 = _e4887;
                                                    }
                                                    let _e4889 = local_18;
                                                    L_4.x = min(_e4881.x, _e4889);
                                                    let _e4897 = L_4;
                                                    col_2 = (vec3<f32>(0.4f, 0.375f, 0.33f) * (0.86f + (0.22f * _e4897.y)));
                                                }
                                            }
                                        }
                                    }
                                    let _e4902 = L_4;
                                    let _e4904 = jt;
                                    let _e4907 = fw_4;
                                    let _e4908 = caJ(_e4902.x, (_e4904 * 0.75f), _e4907);
                                    j_6 = (_e4908 * 0.8f);
                                    ru = 0.72f;
                                }
                            } else {
                                let _e4912 = A_2;
                                if (_e4912.z < 1.5f) {
                                    {
                                        let _e4916 = o_1;
                                        k_11 = (abs(_e4916) - 1.75f);
                                        let _e4921 = s_3;
                                        tr = ((fract((_e4921 / 7.2f)) - 0.5f) * 7.2f);
                                        let _e4930 = k_11;
                                        let _e4934 = tr;
                                        let _e4938 = k_11;
                                        if ((abs(_e4930) < 0.24f) || ((abs(_e4934) < 0.24f) && (_e4938 < 0f))) {
                                            {
                                                let _e4943 = k_11;
                                                lo = (abs(_e4943) < 0.24f);
                                                let _e4948 = lo;
                                                if _e4948 {
                                                    let _e4949 = s_3;
                                                    local_19 = _e4949;
                                                } else {
                                                    let _e4950 = o_1;
                                                    local_19 = _e4950;
                                                }
                                                let _e4952 = local_19;
                                                let _e4955 = o_1;
                                                let _e4959 = caL(_e4952, 0.05f, 0.48f, (sign(_e4955) * 3f));
                                                L_4 = _e4959;
                                                let _e4961 = L_4;
                                                let _e4964 = lo;
                                                if _e4964 {
                                                    let _e4965 = k_11;
                                                    local_20 = _e4965;
                                                } else {
                                                    let _e4966 = tr;
                                                    local_20 = _e4966;
                                                }
                                                let _e4968 = local_20;
                                                L_4.x = min(_e4961.x, (0.24f - abs(_e4968)));
                                                let _e4972 = pard;
                                                let _e4975 = L_4;
                                                col_2 = (_e4972 * (0.9f + (0.2f * _e4975.y)));
                                            }
                                        } else {
                                            let _e4980 = k_11;
                                            if (_e4980 < 0f) {
                                                {
                                                    let _e4983 = s_3;
                                                    let _e4984 = o_1;
                                                    let _e4988 = losas(vec2<f32>(_e4983, (_e4984 + 1.4f)));
                                                    L_4 = _e4988.xy;
                                                    let _e4990 = gris;
                                                    let _e4993 = L_4;
                                                    col_2 = (_e4990 * (0.84f + (0.3f * _e4993.y)));
                                                }
                                            } else {
                                                {
                                                    let _e4998 = o_1;
                                                    let _e4999 = s_3;
                                                    let _e5001 = losas(vec2<f32>(_e4998, _e4999));
                                                    L_4 = _e5001.xy;
                                                    let _e5003 = gris;
                                                    let _e5008 = L_4;
                                                    col_2 = ((_e5003 * 1.1f) * (0.82f + (0.34f * _e5008.y)));
                                                }
                                            }
                                        }
                                        let _e5013 = L_4;
                                        let _e5015 = jt;
                                        let _e5016 = fw_4;
                                        let _e5017 = caJ(_e5013.x, _e5015, _e5016);
                                        j_6 = _e5017;
                                        let _e5018 = o_1;
                                        let _e5022 = s_3;
                                        if ((abs(_e5018) < 0.24f) && ((abs((fract((_e5022 / 21f)) - 0.5f)) * 21f) > 10.26f)) {
                                            {
                                                let _e5034 = s_3;
                                                let _e5035 = o_1;
                                                g_7 = fract((vec2<f32>(_e5034, _e5035) * vec2<f32>(21f, 4.2f)));
                                                let _e5048 = g_7;
                                                let _e5052 = g_7;
                                                col_2 = mix(vec3(0.055f), vec3(0.012f), vec3((step(0.42f, _e5048.x) * step(0.12f, _e5052.y))));
                                                j_6 = 0f;
                                                ru = 0.5f;
                                            }
                                        }
                                    }
                                } else {
                                    {
                                        let _e5062 = s_3;
                                        let _e5063 = P_3;
                                        f_11 = (_e5062 - (floor((_e5062 / _e5063)) * _e5063));
                                        let _e5069 = A_2;
                                        if (_e5069.z > 3.5f) {
                                            local_21 = 0.45f;
                                        } else {
                                            local_21 = 0.27f;
                                        }
                                        let _e5076 = local_21;
                                        ca_1 = _e5076;
                                        let _e5078 = o_1;
                                        let _e5080 = ca_1;
                                        if (abs(_e5078) < _e5080) {
                                            {
                                                let _e5082 = s_3;
                                                let _e5086 = caL(_e5082, 0.05f, 2f, 2f);
                                                L_4 = _e5086;
                                                let _e5088 = L_4;
                                                let _e5090 = ca_1;
                                                let _e5091 = o_1;
                                                L_4.x = min(_e5088.x, (_e5090 - abs(_e5091)));
                                                let _e5095 = crema;
                                                let _e5103 = L_4;
                                                col_2 = ((_e5095 * vec3<f32>(1.05f, 1.05f, 1.06f)) * (0.88f + (0.22f * _e5103.y)));
                                                let _e5108 = L_4;
                                                let _e5110 = jt;
                                                let _e5111 = fw_4;
                                                let _e5112 = caJ(_e5108.x, _e5110, _e5111);
                                                j_6 = _e5112;
                                                let _e5113 = A_2;
                                                let _e5117 = s_3;
                                                if ((_e5113.z < 2.5f) && ((abs((fract((_e5117 / 17f)) - 0.5f)) * 17f) > 8.22f)) {
                                                    {
                                                        let _e5129 = s_3;
                                                        let _e5130 = o_1;
                                                        g_8 = fract((vec2<f32>(_e5129, _e5130) * vec2<f32>(16f, 3.8f)));
                                                        let _e5145 = g_8;
                                                        let _e5149 = g_8;
                                                        col_2 = mix(vec3<f32>(0.06f, 0.058f, 0.055f), vec3(0.012f), vec3((step(0.4f, _e5145.x) * step(0.13f, _e5149.y))));
                                                        j_6 = 0f;
                                                        ru = 0.5f;
                                                    }
                                                }
                                            }
                                        } else {
                                            let _e5157 = f_11;
                                            let _e5160 = o_1;
                                            let _e5162 = h_5;
                                            if ((_e5157 < 0.1f) && (abs(_e5160) < (_e5162 + 2.4f))) {
                                                {
                                                    let _e5167 = o_1;
                                                    let _e5168 = f_11;
                                                    let _e5170 = s_3;
                                                    let _e5171 = P_3;
                                                    let _e5174 = caL(_e5167, _e5168, 0.1f, floor((_e5170 / _e5171)));
                                                    L_4 = _e5174;
                                                    let _e5175 = o_1;
                                                    let _e5179 = s_3;
                                                    let _e5180 = P_3;
                                                    let _e5184 = caH(vec2<f32>(floor((_e5175 * 17f)), floor((_e5179 / _e5180))));
                                                    z_3 = _e5184;
                                                    let _e5192 = z_3;
                                                    col_2 = (vec3<f32>(0.12f, 0.118f, 0.112f) * (0.55f + (0.9f * _e5192)));
                                                    let _e5200 = o_1;
                                                    let _e5210 = cer_3;
                                                    j_6 = ((0.7f * (1f - smoothstep(0f, 0.35f, abs((fract((_e5200 * 17f)) - 0f))))) * _e5210);
                                                }
                                            } else {
                                                {
                                                    let _e5212 = o_1;
                                                    let _e5213 = f_11;
                                                    let _e5221 = s_3;
                                                    let _e5222 = P_3;
                                                    let _e5228 = losas(vec2<f32>(_e5212, ((((_e5213 - 0.1f) / 2.84f) * 2.15f) + (2.15f * floor((_e5221 / _e5222))))));
                                                    L_4 = _e5228.xy;
                                                    let _e5230 = crema;
                                                    let _e5233 = L_4;
                                                    let _e5244 = L_4;
                                                    let _e5261 = L_4;
                                                    col_2 = (((_e5230 * (0.8f + (0.32f * _e5233.y))) * mix(vec3(1f), vec3<f32>(1.09f, 0.95f, 0.8f), vec3((fract((_e5244.y * 17.3f)) * 0.75f)))) * mix(vec3(1f), vec3<f32>(0.88f, 0.92f, 0.98f), vec3(step(0.72f, fract((_e5261.y * 7.7f))))));
                                                    let _e5270 = L_4;
                                                    let _e5272 = jt;
                                                    let _e5273 = fw_4;
                                                    let _e5274 = caJ(_e5270.x, _e5272, _e5273);
                                                    j_6 = _e5274;
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        let _e5278 = fw_4;
                        let _e5280 = w1_;
                        let _e5281 = w2_;
                        jm = (1f - smoothstep(0.008f, (0.012f + _e5278), (abs((_e5280 - _e5281)) * 0.7f)));
                        let _e5289 = B_2;
                        let _e5293 = w2_;
                        if ((_e5289.z > 0.5f) || (_e5293 > 8f)) {
                            let _e5297 = j_6;
                            let _e5298 = jm;
                            let _e5299 = w2_;
                            j_6 = max(_e5297, (_e5298 * step(_e5299, 3f)));
                        }
                        let _e5304 = col_2;
                        let _e5307 = g3_2;
                        let _e5313 = b_3;
                        let _e5322 = a_5;
                        let _e5326 = b_3;
                        col_2 = (_e5304 * (((0.8f + (0.4f * _e5307.w)) * (0.9f + (0.2f * _e5313.x))) * (1f - (0.16f * smoothstep(0.42f, 0.66f, ((_e5322.y * 0.55f) + (_e5326.x * 0.5f)))))));
                        let _e5336 = col_2;
                        let _e5341 = o_1;
                        let _e5346 = b_3;
                        col_2 = (_e5336 * (1f - ((0.1f * smoothstep(0.9f, 0f, abs(_e5341))) * (0.5f + _e5346.y))));
                        let _e5352 = col_2;
                        let _e5355 = j_6;
                        let _e5361 = c_4;
                        let _e5368 = lej_2;
                        col_2 = (_e5352 * (1f - (((0.58f * _e5355) * (0.55f + (0.45f * smoothstep(0.3f, 0.6f, _e5361.z)))) * (1f - _e5368))));
                        let _e5373 = gA;
                        let _e5374 = col_2;
                        let _e5375 = W_1;
                        gA = (_e5373 + (_e5374 * _e5375));
                        let _e5378 = gB;
                        let _e5379 = dn;
                        let _e5380 = g3_2;
                        let _e5387 = cer_3;
                        let _e5389 = (_e5379 - (((_e5380.xy - vec2(0.5f)) * 0.1f) * _e5387));
                        let _e5390 = ru;
                        let _e5392 = j_6;
                        let _e5398 = W_1;
                        gB = (_e5378 + (vec3<f32>(_e5389.x, _e5389.y, (_e5390 + (0.12f * _e5392))) * _e5398));
                        let _e5402 = W_1;
                        let _e5403 = W_1;
                        let _e5404 = wPave;
                        let _e5405 = wStone;
                        let _e5407 = wRoad;
                        let _e5409 = wSoil;
                        let _e5411 = wLine;
                        re = (1f - (_e5402 / max(_e5403, (((((_e5404 + _e5405) + _e5407) + _e5409) + _e5411) + 0.0001f))));
                        let _e5419 = W_1;
                        cascoH = _e5419;
                        let _e5420 = wPave;
                        let _e5421 = re;
                        wPave = (_e5420 * _e5421);
                        let _e5423 = wStone;
                        let _e5424 = re;
                        wStone = (_e5423 * _e5424);
                        let _e5426 = wRoad;
                        let _e5427 = re;
                        wRoad = (_e5426 * _e5427);
                        let _e5429 = wSoil;
                        let _e5430 = re;
                        wSoil = (_e5429 * _e5430);
                        let _e5432 = wLine;
                        let _e5433 = re;
                        wLine = (_e5432 * _e5433);
                    }
                }
            }
        }
    }
    let _e5438 = p_17;
    let _e5442 = p_17;
    let _e5447 = p_17;
    let _e5453 = p_17;
    if ((((_e5438.x > 398f) && (_e5442.x < 745.2f)) && (_e5447.y > -757.4f)) && (_e5453.y < -364f)) {
        {
            {
                let _e5470 = a_6;
                e_4 = (vec2<f32>(411.3f, -388.1f) - _e5470);
                let _e5473 = dc_1;
                let _e5474 = p_17;
                let _e5475 = a_6;
                let _e5477 = e_4;
                let _e5478 = p_17;
                let _e5479 = a_6;
                let _e5481 = e_4;
                let _e5483 = e_4;
                let _e5484 = e_4;
                dc_1 = min(_e5473, length(((_e5474 - _e5475) - (_e5477 * clamp((dot((_e5478 - _e5479), _e5481) / dot(_e5483, _e5484)), 0f, 1f)))));
            }
            {
                let _e5503 = a_7;
                e_5 = (vec2<f32>(430.2f, -424.5f) - _e5503);
                let _e5506 = dc_1;
                let _e5507 = p_17;
                let _e5508 = a_7;
                let _e5510 = e_5;
                let _e5511 = p_17;
                let _e5512 = a_7;
                let _e5514 = e_5;
                let _e5516 = e_5;
                let _e5517 = e_5;
                dc_1 = min(_e5506, length(((_e5507 - _e5508) - (_e5510 * clamp((dot((_e5511 - _e5512), _e5514) / dot(_e5516, _e5517)), 0f, 1f)))));
            }
            {
                let _e5536 = a_8;
                e_6 = (vec2<f32>(436.8f, -439.6f) - _e5536);
                let _e5539 = dc_1;
                let _e5540 = p_17;
                let _e5541 = a_8;
                let _e5543 = e_6;
                let _e5544 = p_17;
                let _e5545 = a_8;
                let _e5547 = e_6;
                let _e5549 = e_6;
                let _e5550 = e_6;
                dc_1 = min(_e5539, length(((_e5540 - _e5541) - (_e5543 * clamp((dot((_e5544 - _e5545), _e5547) / dot(_e5549, _e5550)), 0f, 1f)))));
            }
            {
                let _e5569 = a_9;
                e_7 = (vec2<f32>(453.3f, -528f) - _e5569);
                let _e5572 = dc_1;
                let _e5573 = p_17;
                let _e5574 = a_9;
                let _e5576 = e_7;
                let _e5577 = p_17;
                let _e5578 = a_9;
                let _e5580 = e_7;
                let _e5582 = e_7;
                let _e5583 = e_7;
                dc_1 = min(_e5572, length(((_e5573 - _e5574) - (_e5576 * clamp((dot((_e5577 - _e5578), _e5580) / dot(_e5582, _e5583)), 0f, 1f)))));
            }
            {
                let _e5602 = a_10;
                e_8 = (vec2<f32>(518.7f, -678.5f) - _e5602);
                let _e5605 = dc_1;
                let _e5606 = p_17;
                let _e5607 = a_10;
                let _e5609 = e_8;
                let _e5610 = p_17;
                let _e5611 = a_10;
                let _e5613 = e_8;
                let _e5615 = e_8;
                let _e5616 = e_8;
                dc_1 = min(_e5605, length(((_e5606 - _e5607) - (_e5609 * clamp((dot((_e5610 - _e5611), _e5613) / dot(_e5615, _e5616)), 0f, 1f)))));
            }
            {
                let _e5635 = a_11;
                e_9 = (vec2<f32>(524.3f, -723.9f) - _e5635);
                let _e5638 = dc_1;
                let _e5639 = p_17;
                let _e5640 = a_11;
                let _e5642 = e_9;
                let _e5643 = p_17;
                let _e5644 = a_11;
                let _e5646 = e_9;
                let _e5648 = e_9;
                let _e5649 = e_9;
                dc_1 = min(_e5638, length(((_e5639 - _e5640) - (_e5642 * clamp((dot((_e5643 - _e5644), _e5646) / dot(_e5648, _e5649)), 0f, 1f)))));
            }
            {
                let _e5668 = a_12;
                e_10 = (vec2<f32>(530.2f, -741.3f) - _e5668);
                let _e5671 = dc_1;
                let _e5672 = p_17;
                let _e5673 = a_12;
                let _e5675 = e_10;
                let _e5676 = p_17;
                let _e5677 = a_12;
                let _e5679 = e_10;
                let _e5681 = e_10;
                let _e5682 = e_10;
                dc_1 = min(_e5671, length(((_e5672 - _e5673) - (_e5675 * clamp((dot((_e5676 - _e5677), _e5679) / dot(_e5681, _e5682)), 0f, 1f)))));
            }
            {
                let _e5701 = a_13;
                e_11 = (vec2<f32>(540.5f, -750.8f) - _e5701);
                let _e5704 = dc_1;
                let _e5705 = p_17;
                let _e5706 = a_13;
                let _e5708 = e_11;
                let _e5709 = p_17;
                let _e5710 = a_13;
                let _e5712 = e_11;
                let _e5714 = e_11;
                let _e5715 = e_11;
                dc_1 = min(_e5704, length(((_e5705 - _e5706) - (_e5708 * clamp((dot((_e5709 - _e5710), _e5712) / dot(_e5714, _e5715)), 0f, 1f)))));
            }
            {
                let _e5734 = a_14;
                e_12 = (vec2<f32>(555f, -752.4f) - _e5734);
                let _e5737 = dc_1;
                let _e5738 = p_17;
                let _e5739 = a_14;
                let _e5741 = e_12;
                let _e5742 = p_17;
                let _e5743 = a_14;
                let _e5745 = e_12;
                let _e5747 = e_12;
                let _e5748 = e_12;
                dc_1 = min(_e5737, length(((_e5738 - _e5739) - (_e5741 * clamp((dot((_e5742 - _e5743), _e5745) / dot(_e5747, _e5748)), 0f, 1f)))));
            }
            {
                let _e5767 = a_15;
                e_13 = (vec2<f32>(740.2f, -696.2f) - _e5767);
                let _e5770 = dc_1;
                let _e5771 = p_17;
                let _e5772 = a_15;
                let _e5774 = e_13;
                let _e5775 = p_17;
                let _e5776 = a_15;
                let _e5778 = e_13;
                let _e5780 = e_13;
                let _e5781 = e_13;
                dc_1 = min(_e5770, length(((_e5771 - _e5772) - (_e5774 * clamp((dot((_e5775 - _e5776), _e5778) / dot(_e5780, _e5781)), 0f, 1f)))));
            }
            let _e5791 = cla_1;
            let _e5799 = dc_1;
            cla_1 = mix(_e5791, vec3<f32>(1.58f, 1.53f, 1.42f), vec3((1f - smoothstep(2.5f, 3.3f, _e5799))));
        }
    }
    let _e5804 = p_17;
    let _e5809 = p_17;
    let _e5815 = p_17;
    let _e5820 = p_17;
    if ((((_e5804.x > -864.6f) && (_e5809.x < -626.4f)) && (_e5815.y > 255.7f)) && (_e5820.y < 528.1f)) {
        {
            {
                let _e5836 = a_16;
                e_14 = (vec2<f32>(-662.3f, 282.8f) - _e5836);
                let _e5839 = dc_2;
                let _e5840 = p_17;
                let _e5841 = a_16;
                let _e5843 = e_14;
                let _e5844 = p_17;
                let _e5845 = a_16;
                let _e5847 = e_14;
                let _e5849 = e_14;
                let _e5850 = e_14;
                dc_2 = min(_e5839, length(((_e5840 - _e5841) - (_e5843 * clamp((dot((_e5844 - _e5845), _e5847) / dot(_e5849, _e5850)), 0f, 1f)))));
            }
            {
                let _e5869 = a_17;
                e_15 = (vec2<f32>(-747.5f, 365.3f) - _e5869);
                let _e5872 = dc_2;
                let _e5873 = p_17;
                let _e5874 = a_17;
                let _e5876 = e_15;
                let _e5877 = p_17;
                let _e5878 = a_17;
                let _e5880 = e_15;
                let _e5882 = e_15;
                let _e5883 = e_15;
                dc_2 = min(_e5872, length(((_e5873 - _e5874) - (_e5876 * clamp((dot((_e5877 - _e5878), _e5880) / dot(_e5882, _e5883)), 0f, 1f)))));
            }
            {
                let _e5902 = a_18;
                e_16 = (vec2<f32>(-770.8f, 386.6f) - _e5902);
                let _e5905 = dc_2;
                let _e5906 = p_17;
                let _e5907 = a_18;
                let _e5909 = e_16;
                let _e5910 = p_17;
                let _e5911 = a_18;
                let _e5913 = e_16;
                let _e5915 = e_16;
                let _e5916 = e_16;
                dc_2 = min(_e5905, length(((_e5906 - _e5907) - (_e5909 * clamp((dot((_e5910 - _e5911), _e5913) / dot(_e5915, _e5916)), 0f, 1f)))));
            }
            {
                let _e5935 = a_19;
                e_17 = (vec2<f32>(-810.9f, 431.8f) - _e5935);
                let _e5938 = dc_2;
                let _e5939 = p_17;
                let _e5940 = a_19;
                let _e5942 = e_17;
                let _e5943 = p_17;
                let _e5944 = a_19;
                let _e5946 = e_17;
                let _e5948 = e_17;
                let _e5949 = e_17;
                dc_2 = min(_e5938, length(((_e5939 - _e5940) - (_e5942 * clamp((dot((_e5943 - _e5944), _e5946) / dot(_e5948, _e5949)), 0f, 1f)))));
            }
            {
                let _e5968 = a_20;
                e_18 = (vec2<f32>(-831.8f, 460.4f) - _e5968);
                let _e5971 = dc_2;
                let _e5972 = p_17;
                let _e5973 = a_20;
                let _e5975 = e_18;
                let _e5976 = p_17;
                let _e5977 = a_20;
                let _e5979 = e_18;
                let _e5981 = e_18;
                let _e5982 = e_18;
                dc_2 = min(_e5971, length(((_e5972 - _e5973) - (_e5975 * clamp((dot((_e5976 - _e5977), _e5979) / dot(_e5981, _e5982)), 0f, 1f)))));
            }
            {
                let _e6001 = a_21;
                e_19 = (vec2<f32>(-844.1f, 490.7f) - _e6001);
                let _e6004 = dc_2;
                let _e6005 = p_17;
                let _e6006 = a_21;
                let _e6008 = e_19;
                let _e6009 = p_17;
                let _e6010 = a_21;
                let _e6012 = e_19;
                let _e6014 = e_19;
                let _e6015 = e_19;
                dc_2 = min(_e6004, length(((_e6005 - _e6006) - (_e6008 * clamp((dot((_e6009 - _e6010), _e6012) / dot(_e6014, _e6015)), 0f, 1f)))));
            }
            {
                let _e6034 = a_22;
                e_20 = (vec2<f32>(-853.3f, 513.4f) - _e6034);
                let _e6037 = dc_2;
                let _e6038 = p_17;
                let _e6039 = a_22;
                let _e6041 = e_20;
                let _e6042 = p_17;
                let _e6043 = a_22;
                let _e6045 = e_20;
                let _e6047 = e_20;
                let _e6048 = e_20;
                dc_2 = min(_e6037, length(((_e6038 - _e6039) - (_e6041 * clamp((dot((_e6042 - _e6043), _e6045) / dot(_e6047, _e6048)), 0f, 1f)))));
            }
            {
                let _e6067 = a_23;
                e_21 = (vec2<f32>(-860.1f, 523.6f) - _e6067);
                let _e6070 = dc_2;
                let _e6071 = p_17;
                let _e6072 = a_23;
                let _e6074 = e_21;
                let _e6075 = p_17;
                let _e6076 = a_23;
                let _e6078 = e_21;
                let _e6080 = e_21;
                let _e6081 = e_21;
                dc_2 = min(_e6070, length(((_e6071 - _e6072) - (_e6074 * clamp((dot((_e6075 - _e6076), _e6078) / dot(_e6080, _e6081)), 0f, 1f)))));
            }
            let _e6091 = cla_1;
            let _e6099 = dc_2;
            cla_1 = mix(_e6091, vec3<f32>(1.58f, 1.53f, 1.42f), vec3((1f - smoothstep(2.3f, 3f, _e6099))));
        }
    }
    let _e6104 = cla_1;
    let _e6105 = cla_1;
    let _e6111 = vTo;
    let _e6119 = vTo;
    cla_1 = max((_e6104 - vec3(step(_e6105.x, 1.01f))), (vec3(_e6111) * mix(vec3(1f), vec3<f32>(1.05f, 1f, 0.92f), vec3(clamp(((_e6119 * 1.6f) - 1.2f), 0f, 1f)))));
    let _e6132 = wRoad;
    let _e6138 = cla_1;
    let _e6142 = b_3;
    let _e6151 = a_5;
    let _e6158 = mx;
    lay(0i, _e6132, 2.6f, (((vec3<f32>(0.078f, 0.078f, 0.08f) * _e6138) * (0.82f + (0.4f * _e6142.x))) * (1f - (0.22f * smoothstep(0.55f, 0.63f, _e6151.y)))), 1f, _e6158);
    let _e6160 = wLine;
    let _e6170 = c_4;
    lay(0i, _e6160, 2.6f, (vec3<f32>(0.52f, 0.52f, 0.5f) * (0.7f + (0.5f * smoothstep(0.25f, 0.55f, _e6170.y)))), 0f, 0f);
    let _e6178 = p_17;
    if (distance(_e6178, vec2<f32>(728f, -134f)) < 67f) {
        {
            let _e6186 = wStone;
            let _e6187 = wPave;
            wStone = (_e6186 + _e6187);
            wPave = 0f;
        }
    }
    let _e6190 = p_17;
    if (distance(_e6190, vec2<f32>(-1024f, 535f)) < 30f) {
        {
            let _e6198 = wStone;
            let _e6199 = wPave;
            wStone = (_e6198 + _e6199);
            wPave = 0f;
        }
    }
    let _e6202 = p_17;
    if (distance(_e6202, vec2<f32>(219.1f, -38.6f)) < 42f) {
        {
            let _e6210 = wStone;
            let _e6211 = wPave;
            wStone = (_e6210 + _e6211);
            wPave = 0f;
        }
    }
    let _e6214 = p_17;
    if (distance(_e6214, vec2<f32>(-60f, 112f)) < 110f) {
        {
            let _e6222 = wStone;
            let _e6223 = wPave;
            wStone = (_e6222 + _e6223);
            wPave = 0f;
        }
    }
    let _e6226 = p_17;
    if (distance(_e6226, vec2<f32>(175f, 37.9f)) < 24f) {
        {
            let _e6233 = wStone;
            let _e6234 = wPave;
            wStone = (_e6233 + _e6234);
            wPave = 0f;
        }
    }
    let _e6238 = wPave;
    let _e6246 = b_3;
    lay(1i, _e6238, 2.4f, (vec3<f32>(0.235f, 0.22f, 0.2f) * (0.8f + (0.4f * _e6246.x))), 0f, 0f);
    {
        let _e6260 = p_17;
        q_9 = _e6260;
        let _e6262 = pt;
        col_3 = _e6262;
        let _e6274 = p_17;
        if (distance(_e6274, vec2<f32>(728f, -134f)) < 67f) {
            {
                let _e6282 = p_17;
                d_15 = (_e6282 - vec2<f32>(728f, -134f));
                let _e6289 = d_15;
                let _e6293 = d_15;
                let _e6298 = d_15;
                let _e6303 = d_15;
                q_9 = vec2<f32>(((_e6289.x * 0.99f) + (_e6293.y * 0.14f)), ((-(_e6298.x) * 0.14f) + (_e6303.y * 0.99f)));
                let _e6311 = den;
                if _e6311 {
                    local_22 = vec3<f32>(0.345f, 0.255f, 0.215f);
                } else {
                    local_22 = vec3<f32>(0.345f, 0.255f, 0.215f);
                }
                let _e6321 = local_22;
                col_3 = _e6321;
                let _e6322 = den;
                if _e6322 {
                    local_23 = 1.3f;
                } else {
                    local_23 = 1f;
                }
                let _e6326 = local_23;
                esc = _e6326;
            }
        }
        let _e6327 = p_17;
        if (distance(_e6327, vec2<f32>(-1024f, 535f)) < 30f) {
            {
                let _e6335 = p_17;
                d_16 = (_e6335 - vec2<f32>(-1024f, 535f));
                let _e6342 = d_16;
                let _e6346 = d_16;
                let _e6351 = d_16;
                let _e6356 = d_16;
                q_9 = vec2<f32>(((_e6342.x * 0.95f) + (_e6346.y * 0.31f)), ((-(_e6351.x) * 0.31f) + (_e6356.y * 0.95f)));
                let _e6364 = den_1;
                if _e6364 {
                    local_24 = vec3<f32>(0.4f, 0.375f, 0.335f);
                } else {
                    local_24 = vec3<f32>(0.4f, 0.375f, 0.335f);
                }
                let _e6374 = local_24;
                col_3 = _e6374;
                let _e6375 = den_1;
                if _e6375 {
                    local_25 = 0.5f;
                } else {
                    local_25 = 1f;
                }
                let _e6379 = local_25;
                esc = _e6379;
            }
        }
        let _e6380 = p_17;
        if (distance(_e6380, vec2<f32>(219.1f, -38.6f)) < 42f) {
            {
                let _e6388 = p_17;
                d_17 = (_e6388 - vec2<f32>(219.1f, -38.6f));
                let _e6395 = d_17;
                let _e6399 = d_17;
                let _e6405 = d_17;
                let _e6411 = d_17;
                q_9 = vec2<f32>(((_e6395.x * 0.8325f) + (_e6399.y * -0.5541f)), ((-(_e6405.x) * -0.5541f) + (_e6411.y * 0.8325f)));
                let _e6417 = q_9;
                let _e6422 = q_9;
                let _e6428 = q_9;
                let _e6433 = q_9;
                den_2 = ((((_e6417.x > -17.7f) && (_e6422.y > -13.4f)) && (_e6428.x < 17.5f)) && (_e6433.y < 11.3f));
                let _e6439 = den_2;
                if _e6439 {
                    local_26 = vec3<f32>(0.4f, 0.35f, 0.27f);
                } else {
                    local_26 = vec3<f32>(0.42f, 0.42f, 0.405f);
                }
                let _e6449 = local_26;
                col_3 = _e6449;
                let _e6450 = den_2;
                if _e6450 {
                    local_27 = 1f;
                } else {
                    local_27 = 1f;
                }
                let _e6454 = local_27;
                esc = _e6454;
                gr_1 = 1f;
                {
                    let _e6456 = q_9;
                    l_9 = length(_e6456);
                    let _e6459 = l_9;
                    an_1 = abs((_e6459 - 9.77f));
                    let _e6464 = an_1;
                    if (_e6464 < 0.25f) {
                        gr_1 = 2f;
                    } else {
                        let _e6468 = l_9;
                        if (_e6468 < 1.53f) {
                            gr_1 = 3f;
                        } else {
                            let _e6472 = den_2;
                            if !(_e6472) {
                                gr_1 = 4f;
                            }
                        }
                    }
                    {
                        let _e6479 = q_9;
                        let _e6480 = e_22;
                        t_4 = dot(_e6479, _e6480);
                        let _e6483 = ran;
                        let _e6484 = q_9;
                        let _e6486 = e_22;
                        let _e6489 = q_9;
                        let _e6491 = e_22;
                        let _e6497 = t_4;
                        let _e6499 = t_4;
                        ran = min(_e6483, max(abs(((_e6484.x * _e6486.y) - (_e6489.y * _e6491.x))), max((4.5f - _e6497), (_e6499 - 7.5f))));
                    }
                    {
                        let _e6509 = q_9;
                        let _e6510 = e_23;
                        t_5 = dot(_e6509, _e6510);
                        let _e6513 = ran;
                        let _e6514 = q_9;
                        let _e6516 = e_23;
                        let _e6519 = q_9;
                        let _e6521 = e_23;
                        let _e6527 = t_5;
                        let _e6529 = t_5;
                        ran = min(_e6513, max(abs(((_e6514.x * _e6516.y) - (_e6519.y * _e6521.x))), max((4.5f - _e6527), (_e6529 - 7.5f))));
                    }
                    {
                        let _e6541 = q_9;
                        let _e6542 = e_24;
                        t_6 = dot(_e6541, _e6542);
                        let _e6545 = ran;
                        let _e6546 = q_9;
                        let _e6548 = e_24;
                        let _e6551 = q_9;
                        let _e6553 = e_24;
                        let _e6559 = t_6;
                        let _e6561 = t_6;
                        ran = min(_e6545, max(abs(((_e6546.x * _e6548.y) - (_e6551.y * _e6553.x))), max((4.5f - _e6559), (_e6561 - 7.5f))));
                    }
                    {
                        let _e6573 = q_9;
                        let _e6574 = e_25;
                        t_7 = dot(_e6573, _e6574);
                        let _e6577 = ran;
                        let _e6578 = q_9;
                        let _e6580 = e_25;
                        let _e6583 = q_9;
                        let _e6585 = e_25;
                        let _e6591 = t_7;
                        let _e6593 = t_7;
                        ran = min(_e6577, max(abs(((_e6578.x * _e6580.y) - (_e6583.y * _e6585.x))), max((4.5f - _e6591), (_e6593 - 7.5f))));
                    }
                    {
                        let _e6609 = a_24;
                        e_26 = (vec2<f32>(-17.7f, 11.3f) - _e6609);
                        let _e6612 = ran;
                        let _e6613 = q_9;
                        let _e6614 = a_24;
                        let _e6616 = e_26;
                        let _e6617 = q_9;
                        let _e6618 = a_24;
                        let _e6620 = e_26;
                        let _e6622 = e_26;
                        let _e6623 = e_26;
                        ran = min(_e6612, length(((_e6613 - _e6614) - (_e6616 * clamp((dot((_e6617 - _e6618), _e6620) / dot(_e6622, _e6623)), 0f, 1f)))));
                    }
                    {
                        let _e6642 = a_25;
                        e_27 = (vec2<f32>(21.5f, -22.7f) - _e6642);
                        let _e6645 = ran;
                        let _e6646 = q_9;
                        let _e6647 = a_25;
                        let _e6649 = e_27;
                        let _e6650 = q_9;
                        let _e6651 = a_25;
                        let _e6653 = e_27;
                        let _e6655 = e_27;
                        let _e6656 = e_27;
                        ran = min(_e6645, length(((_e6646 - _e6647) - (_e6649 * clamp((dot((_e6650 - _e6651), _e6653) / dot(_e6655, _e6656)), 0f, 1f)))));
                    }
                    {
                        let _e6677 = a_26;
                        e_28 = (vec2<f32>(-18f, -21.6f) - _e6677);
                        let _e6680 = ran;
                        let _e6681 = q_9;
                        let _e6682 = a_26;
                        let _e6684 = e_28;
                        let _e6685 = q_9;
                        let _e6686 = a_26;
                        let _e6688 = e_28;
                        let _e6690 = e_28;
                        let _e6691 = e_28;
                        ran = min(_e6680, length(((_e6681 - _e6682) - (_e6684 * clamp((dot((_e6685 - _e6686), _e6688) / dot(_e6690, _e6691)), 0f, 1f)))));
                    }
                }
            }
        }
        let _e6701 = p_17;
        if (distance(_e6701, vec2<f32>(-60f, 112f)) < 110f) {
            {
                let _e6709 = p_17;
                d_18 = (_e6709 - vec2<f32>(-60f, 112f));
                let _e6716 = d_18;
                let _e6720 = d_18;
                let _e6725 = d_18;
                let _e6730 = d_18;
                q_9 = vec2<f32>(((_e6716.x * 0.985f) + (_e6720.y * 0.17f)), ((-(_e6725.x) * 0.17f) + (_e6730.y * 0.985f)));
                let _e6738 = den_3;
                if _e6738 {
                    local_28 = vec3<f32>(0.385f, 0.35f, 0.292f);
                } else {
                    local_28 = vec3<f32>(0.385f, 0.35f, 0.292f);
                }
                let _e6748 = local_28;
                col_3 = _e6748;
                let _e6749 = den_3;
                if _e6749 {
                    local_29 = 1.25f;
                } else {
                    local_29 = 1f;
                }
                let _e6753 = local_29;
                esc = _e6753;
            }
        }
        let _e6754 = p_17;
        if (distance(_e6754, vec2<f32>(175f, 37.9f)) < 24f) {
            {
                let _e6761 = p_17;
                d_19 = (_e6761 - vec2<f32>(175f, 37.9f));
                let _e6767 = d_19;
                let _e6771 = d_19;
                let _e6776 = d_19;
                let _e6781 = d_19;
                q_9 = vec2<f32>(((_e6767.x * 0.707f) + (_e6771.y * 0.707f)), ((-(_e6776.x) * 0.707f) + (_e6781.y * 0.707f)));
                let _e6787 = q_9;
                let _e6792 = q_9;
                let _e6798 = q_9;
                let _e6803 = q_9;
                den_4 = ((((_e6787.x > -9.2f) && (_e6792.y > -5.5f)) && (_e6798.x < 12.7f)) && (_e6803.y < 9f));
                let _e6809 = den_4;
                if _e6809 {
                    local_30 = vec3<f32>(0.36f, 0.285f, 0.235f);
                } else {
                    local_30 = vec3<f32>(0.262f, 0.25f, 0.232f);
                }
                let _e6819 = local_30;
                col_3 = _e6819;
                let _e6820 = den_4;
                if _e6820 {
                    {
                        let _e6821 = q_9;
                        rl = length(_e6821);
                        let _e6824 = q_9;
                        let _e6826 = q_9;
                        let _e6837 = rl;
                        ra = ((abs((fract((atan2(_e6824.y, _e6826.x) * 1.27324f)) - 0.5f)) * 0.7854f) * _e6837);
                        let _e6840 = rl;
                        let _e6843 = ra;
                        if ((_e6840 > 2.4f) && (_e6843 < 0.15f)) {
                            col_3 = vec3<f32>(0.262f, 0.25f, 0.232f);
                        }
                    }
                }
                let _e6851 = den_4;
                if _e6851 {
                    local_31 = 0.5f;
                } else {
                    local_31 = 1f;
                }
                let _e6855 = local_31;
                esc = _e6855;
            }
        }
        let _e6856 = gr_1;
        if (_e6856 > 0.5f) {
            let _e6859 = q_9;
            let _e6860 = gr_1;
            let _e6861 = hiladas(_e6859, _e6860);
            local_32 = _e6861;
        } else {
            let _e6862 = q_9;
            let _e6863 = esc;
            let _e6866 = c_4;
            let _e6874 = losas(((_e6862 / vec2(_e6863)) + ((_e6866.xy - vec2(0.5f)) * 0.012f)));
            local_32 = _e6874;
        }
        let _e6876 = local_32;
        lz = _e6876;
        let _e6879 = lz;
        let _e6881 = esc;
        lz.x = (_e6879.x * _e6881);
        let _e6883 = p_17;
        let _e6885 = fwidth(_e6883.x);
        let _e6886 = p_17;
        let _e6888 = fwidth(_e6886.y);
        fw_5 = max(_e6885, _e6888);
        let _e6893 = b_3;
        let _e6899 = esc;
        jz = ((0.004f + (0.007f * _e6893.y)) * mix(1f, 0.8f, step(_e6899, 0.9f)));
        let _e6906 = jz;
        let _e6907 = jz;
        let _e6910 = fw_5;
        let _e6912 = lz;
        let _e6919 = fw_5;
        let _e6927 = c_4;
        j_7 = (((1f - smoothstep(_e6906, ((_e6907 + 0.003f) + _e6910), _e6912.x)) * (1f - smoothstep(0.04f, 0.18f, _e6919))) * (0.5f + (0.5f * smoothstep(0.3f, 0.6f, _e6927.z))));
        let _e6934 = p_17;
        let _e6937 = textureSample(tx_tNoise, SR, (_e6934 * 3.1f));
        g3_3 = _e6937;
        let _e6939 = col_3;
        let _e6942 = lz;
        let _e6953 = lz;
        let _e6965 = g3_3;
        let _e6974 = a_5;
        let _e6982 = j_7;
        pt = (((((_e6939 * (0.8f + (0.36f * _e6942.y))) * mix(vec3(1f), vec3<f32>(1.1f, 0.97f, 0.86f), vec3((fract((_e6953.y * 17.3f)) * 0.7f)))) * (0.84f + (0.32f * _e6965.w))) * (1f - (0.12f * smoothstep(0.5f, 0.7f, _e6974.y)))) * (1f - (0.52f * _e6982)));
        let _e6986 = gr_1;
        if (_e6986 > 0.5f) {
            {
                let _e6989 = lz;
                h_6 = _e6989.y;
                let _e6992 = h_6;
                h2_ = fract((_e6992 * 17.3f));
                let _e7000 = fw_5;
                lj = (1f - smoothstep(0.05f, 0.3f, _e7000));
                let _e7006 = b_3;
                jz = (0.0022f + (0.0022f * _e7006.y));
                let _e7011 = jz;
                let _e7012 = jz;
                let _e7015 = fw_5;
                let _e7017 = lz;
                let _e7024 = fw_5;
                j_7 = ((1f - smoothstep(_e7011, ((_e7012 + 0.002f) + _e7015), _e7017.x)) * (1f - smoothstep(0.03f, 0.14f, _e7024)));
                let _e7028 = gr_1;
                if (_e7028 < 1.5f) {
                    let _e7031 = h_6;
                    if (_e7031 < 0.52f) {
                        local_35 = vec3<f32>(0.405f, 0.36f, 0.278f);
                    } else {
                        let _e7038 = h_6;
                        if (_e7038 < 0.7f) {
                            local_34 = vec3<f32>(0.455f, 0.375f, 0.245f);
                        } else {
                            let _e7045 = h_6;
                            if (_e7045 < 0.86f) {
                                local_33 = vec3<f32>(0.415f, 0.395f, 0.345f);
                            } else {
                                local_33 = vec3<f32>(0.315f, 0.262f, 0.185f);
                            }
                            let _e7057 = local_33;
                            local_34 = _e7057;
                        }
                        let _e7059 = local_34;
                        local_35 = _e7059;
                    }
                    let _e7061 = local_35;
                    local_38 = _e7061;
                } else {
                    let _e7062 = gr_1;
                    if (_e7062 < 2.5f) {
                        local_37 = vec3<f32>(0.5f, 0.495f, 0.47f);
                    } else {
                        let _e7069 = gr_1;
                        if (_e7069 < 3.5f) {
                            local_36 = vec3<f32>(0.17f, 0.17f, 0.165f);
                        } else {
                            local_36 = vec3<f32>(0.425f, 0.425f, 0.41f);
                        }
                        let _e7081 = local_36;
                        local_37 = _e7081;
                    }
                    let _e7083 = local_37;
                    local_38 = _e7083;
                }
                let _e7085 = local_38;
                g_9 = _e7085;
                grn = 1f;
                let _e7088 = gr_1;
                if (_e7088 < 1.5f) {
                    local_39 = vec3<f32>(0.402f, 0.354f, 0.271f);
                } else {
                    let _e7095 = g_9;
                    local_39 = _e7095;
                }
                let _e7097 = local_39;
                let _e7098 = g_9;
                let _e7099 = lj;
                let _e7103 = h2_;
                let _e7108 = lj;
                let _e7114 = g3_3;
                let _e7123 = a_5;
                let _e7131 = j_7;
                pt = ((((mix(_e7097, _e7098, vec3(_e7099)) * (1f + (((_e7103 - 0.5f) * 0.2f) * _e7108))) * (0.88f + (0.24f * _e7114.w))) * (1f - (0.1f * smoothstep(0.5f, 0.7f, _e7123.y)))) * (1f - (0.5f * _e7131)));
                let _e7138 = fw_5;
                let _e7140 = ran;
                rn = (1f - smoothstep(0.028f, (0.034f + _e7138), _e7140));
                let _e7144 = pt;
                let _e7147 = rn;
                let _e7149 = fw_5;
                pt = mix(_e7144, vec3(0.018f), vec3((_e7147 * clamp((0.06f / (_e7149 + 0.03f)), 0f, 1f))));
            }
        }
    }
    let _e7160 = wStone;
    let _e7162 = grn;
    let _e7166 = pt;
    let _e7169 = b_3;
    lay(14i, (_e7160 * (1f - _e7162)), 3.2f, (_e7166 * (0.82f + (0.36f * _e7169.x))), 0f, 0f);
    let _e7176 = grn;
    if (_e7176 > 0.5f) {
        {
            let _e7179 = p_17;
            let _e7182 = textureSample(tx_tNoise, SR, (_e7179 * 7.3f));
            q3_ = _e7182;
            let _e7184 = gA;
            let _e7185 = pt;
            let _e7188 = q3_;
            let _e7193 = wStone;
            gA = (_e7184 + ((_e7185 * (0.9f + (0.2f * _e7188.z))) * _e7193));
            let _e7196 = gB;
            let _e7197 = q3_;
            let _e7208 = p_17;
            let _e7210 = fwidth(_e7208.x);
            let _e7211 = p_17;
            let _e7213 = fwidth(_e7211.y);
            let _e7217 = ((-((_e7197.xy - vec2(0.5f))) * 0.07f) * (1f - smoothstep(0.02f, 0.1f, (_e7210 + _e7213))));
            let _e7222 = wStone;
            gB = (_e7196 + (vec3<f32>(_e7217.x, _e7217.y, 0.7f) * _e7222));
        }
    }
    let _e7226 = wGrass;
    let _e7228 = dry;
    let _e7240 = b_3;
    let _e7246 = a_5;
    let _e7252 = mx;
    lay(2i, (_e7226 * (1f - _e7228)), 2.3f, (mix(vec3<f32>(0.054f, 0.08f, 0.026f), vec3<f32>(0.084f, 0.106f, 0.038f), vec3(_e7240.x)) * (0.8f + (0.4f * _e7246.y))), 1f, _e7252);
    let _e7254 = wGrass;
    let _e7255 = dry;
    let _e7264 = a_5;
    let _e7270 = mx;
    lay(3i, (_e7254 * _e7255), 1.9f, (vec3<f32>(0.128f, 0.118f, 0.066f) * (0.8f + (0.4f * _e7264.y))), 1f, _e7270);
    let _e7272 = wBike;
    lay(4i, _e7272, 2f, vec3<f32>(0.245f, 0.08f, 0.058f), 0f, 0f);
    let _e7281 = wSand;
    let _e7289 = b_3;
    let _e7295 = mx;
    lay(4i, _e7281, 2.4f, (vec3<f32>(0.345f, 0.262f, 0.165f) * (0.82f + (0.36f * _e7289.y))), 1f, _e7295);
    let _e7298 = a_5;
    let _e7302 = b_3;
    sg = smoothstep(0.44f, 0.6f, ((_e7298.x * 0.6f) + (_e7302.y * 0.4f)));
    let _e7310 = wSoil;
    let _e7312 = sg;
    let _e7321 = mx;
    lay(6i, (_e7310 * (1f - _e7312)), 2.6f, vec3<f32>(0.185f, 0.142f, 0.092f), 1f, _e7321);
    let _e7323 = wSoil;
    let _e7324 = sg;
    let _e7332 = mx;
    lay(3i, (_e7323 * _e7324), 2.1f, vec3<f32>(0.135f, 0.128f, 0.058f), 1f, _e7332);
    let _e7333 = wCam;
    if (_e7333 > 0.004f) {
        {
            let _e7337 = gA;
            let _e7338 = p_17;
            let _e7339 = a_5;
            let _e7340 = b_3;
            let _e7341 = c_4;
            let _e7342 = cc_2;
            let _e7344 = vN;
            let _e7350 = campo(_e7338, _e7339, _e7340, _e7341, _e7342, (1f - normalize(_e7344).y), (&cn));
            let _e7351 = wCam;
            gA = (_e7337 + (_e7350 * _e7351));
            let _e7354 = gB;
            let _e7355 = cn;
            let _e7356 = wCam;
            gB = (_e7354 + (_e7355 * _e7356));
        }
    }
    let _e7359 = kr;
    let _e7362 = kr;
    let _e7368 = cascoH;
    ed = ((_e7359.x * (1f - _e7362.z)) * (1f - min(1f, _e7368)));
    let _e7375 = ed;
    let _e7380 = ed;
    let _e7385 = e_1;
    let _e7391 = kr;
    let _e7393 = kr;
    cu = (((smoothstep(0.16f, 0.26f, _e7375) * (1f - smoothstep(0.4f, 0.5f, _e7380))) * (1f - (_e7385 * 2f))) * step(0.35f, (_e7391.y + _e7393.x)));
    let _e7401 = ed;
    let _e7406 = ed;
    let _e7411 = k_6;
    gu = ((smoothstep(0.46f, 0.58f, _e7401) * (1f - smoothstep(0.72f, 0.95f, _e7406))) * (1f - _e7411.y));
    let _e7416 = gA;
    let _e7423 = c_4;
    let _e7428 = cu;
    gA = mix(_e7416, (vec3<f32>(0.31f, 0.3f, 0.28f) * (0.75f + (0.5f * _e7423.x))), vec3((clamp(_e7428, 0f, 1f) * 0.75f)));
    let _e7436 = gA;
    let _e7439 = gu;
    gA = (_e7436 * (1f - (0.38f * _e7439)));
    let _e7445 = p_17;
    let _e7451 = textureSample(tx_tNoise, SR, ((_e7445 * 0.37f) + vec2(0.3f)));
    let _e7454 = wPave;
    let _e7455 = wStone;
    sp = (smoothstep(0.8f, 0.84f, _e7451.w) * (_e7454 + _e7455));
    let _e7459 = gA;
    let _e7462 = sp;
    gA = (_e7459 * (1f - (0.3f * _e7462)));
    let _e7466 = diffuseColor;
    let _e7468 = gA;
    diffuseColor.x = _e7468.x;
    diffuseColor.y = _e7468.y;
    diffuseColor.z = _e7468.z;
    let _e7475 = gB;
    gRough = clamp(_e7475.z, 0.35f, 1f);
    let _e7480 = gRough;
    let _e7482 = gRough;
    let _e7486 = wRoad;
    let _e7487 = wStone;
    gRough = mix(_e7480, max(0.42f, (_e7482 - 0.12f)), (_e7486 + (_e7487 * 0.5f)));
    let _e7492 = gB;
    gN = _e7492.xy;
    {
        let _e7494 = cascoR;
        let _e7495 = cascoH;
        let _e7497 = wRoad;
        let _e7499 = wPave;
        let _e7501 = wStone;
        let _e7503 = wLine;
        let _e7505 = wBike;
        hard = ((((((_e7494 + _e7495) + _e7497) + _e7499) + _e7501) + _e7503) + (_e7505 * 0.6f));
        let _e7512 = vN;
        up = smoothstep(0.965f, 0.995f, normalize(_e7512).y);
        let _e7517 = a_5;
        let _e7521 = b_3;
        let _e7526 = c_4;
        pz = (((_e7517.y * 0.5f) + (_e7521.y * 0.34f)) + (_e7526.x * 0.16f));
        let _e7533 = pz;
        let _e7534 = fwidth(_e7533);
        pw = (0.018f + min((_e7534 * 1.5f), 0.06f));
        let _e7543 = wRoad;
        let _e7546 = pw;
        let _e7550 = wRoad;
        let _e7553 = pw;
        let _e7555 = pz;
        let _e7556 = gu;
        let _e7561 = c_4;
        let _e7568 = hard;
        let _e7570 = up;
        let _e7576 = global.U_DE[6];
        pud = (((smoothstep(((0.583f - (0.045f * _e7543)) - _e7546), ((0.583f - (0.045f * _e7550)) + _e7553), ((_e7555 + (_e7556 * 0.1f)) + (0.018f * (_e7561.z - 0.5f)))) * _e7568) * _e7570) * smoothstep(0.25f, 0.8f, _e7576.x));
        let _e7581 = diffuseColor;
        let _e7583 = diffuseColor;
        let _e7588 = hard;
        let _e7592 = global.U_DE[6];
        let _e7597 = pud;
        let _e7601 = (_e7583.xyz * (mix(1f, mix(0.72f, 0.56f, _e7588), _e7592.x) * (1f - (0.35f * _e7597))));
        diffuseColor.x = _e7601.x;
        diffuseColor.y = _e7601.y;
        diffuseColor.z = _e7601.z;
        let _e7608 = gRough;
        let _e7611 = hard;
        let _e7615 = global.U_DE[6];
        gRough = mix(_e7608, mix(0.62f, 0.34f, _e7611), _e7615.x);
        let _e7618 = gRough;
        let _e7620 = pud;
        gRough = mix(_e7618, 0.06f, _e7620);
        let _e7622 = gN;
        let _e7625 = pud;
        gN = (_e7622 * (1f - (0.96f * _e7625)));
        let _e7629 = gN;
        let _e7634 = global.U_DE[6];
        gN = (_e7629 * (1f - (0.35f * _e7634.x)));
        let _e7639 = pud;
        let _e7642 = hard;
        let _e7645 = global.U_DE[6];
        let _e7654 = vViewPosition;
        gRef = (max((_e7639 * 0.82f), ((_e7642 * _e7645.x) * 0.17f)) * (1f - smoothstep(260f, 420f, length(_e7654))));
    }
    let _e7659 = gRough;
    roughnessFactor = _e7659;
    let _e7663 = global.U_DE[2];
    metalnessFactor = _e7663.x;
    let _e7666 = FrontFaP;
    if _e7666 {
        local_40 = 1f;
    } else {
        local_40 = -1f;
    }
    let _e7671 = local_40;
    faceDirection = _e7671;
    let _e7673 = vNormal;
    normal = normalize(_e7673);
    let _e7676 = normal;
    nonPerturbedNormal = _e7676;
    {
        let _e7680 = vViewPosition;
        nf = (1f / (1f + (length(_e7680) * 0.012f)));
        let _e7687 = vN;
        let _e7689 = gN;
        let _e7692 = gN;
        let _e7698 = nf;
        wn = normalize((normalize(_e7687) + ((vec3<f32>(_e7689.x, 0f, -(_e7692.y)) * 0.95f) * _e7698)));
        let _e7703 = viewMatrix;
        let _e7704 = wn;
        normal = normalize((_e7703 * vec4<f32>(_e7704.x, _e7704.y, _e7704.z, 0f)).xyz);
    }
    material.specularColor = vec3(0.04f);
    let _e7719 = diffuseColor;
    let _e7721 = metalnessFactor;
    material.specularColorBlended = mix(vec3(0.04f), _e7719.xyz, vec3(_e7721));
    let _e7725 = diffuseColor;
    material.diffuseColor = _e7725.xyz;
    let _e7728 = roughnessFactor;
    material.roughness = _e7728;
    directLight.color = vec3(1f);
    let _e7732 = diffuseColor;
    oBase = _e7732;
    let _e7733 = totalEmissiveRadiance;
    oEmi = _e7733;
    let _e7734 = roughnessFactor;
    let _e7735 = metalnessFactor;
    let _e7736 = material;
    oRM = vec4<f32>(_e7734, _e7735, _e7736.specularColor.x, 1f);
    let _e7741 = normal;
    let _e7747 = viewMatrix;
    oNor = normalize((vec4<f32>(_e7741.x, _e7741.y, _e7741.z, 0f) * _e7747).xyz);
    let _e7751 = directLight;
    oSun = _e7751.color;
    let _e7753 = reflectedLight;
    oDif = _e7753.indirectDiffuse;
    let _e7755 = reflectedLight;
    oSpe = _e7755.indirectSpecular;
    let _e7759 = gRef;
    FragColP.w = (1f - _e7759);
    return;
}

fn main_1() {
    frag_main();
    let _e53 = oBase;
    salP = _e53;
    return;
}


struct Sal {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec4<f32>,
  @location(1) wn: vec3<f32>,
  @location(2) vTo: f32,
  @location(3) vW: vec3<f32>,
  @location(4) vN: vec3<f32>,
  @location(5) vMapUv: vec2<f32>,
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
