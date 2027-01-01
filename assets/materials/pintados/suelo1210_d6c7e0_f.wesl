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
var tx_tCamC: texture_2d<f32>;
@group(3) @binding(9) 
var tx_tCamM: texture_2d<f32>;
@group(3) @binding(10) 
var tx_tRoca: texture_2d<f32>;
@group(3) @binding(11) 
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
var<private> gA: vec3<f32> = vec3(0f);
var<private> gB: vec3<f32> = vec3(0f);
var<private> salP: vec4<f32>;

fn pow2_(x: f32) -> f32 {
    var x_1: f32;

    x_1 = x;
    let _e17 = x_1;
    let _e18 = x_1;
    return (_e17 * _e18);
}

fn dYn(v: f32) -> f32 {
    var v_1: f32;

    v_1 = v;
    let _e17 = v_1;
    let _e18 = dpdy(_e17);
    return -(_e18);
}

fn dYn_1(v_2: vec2<f32>) -> vec2<f32> {
    var v_3: vec2<f32>;

    v_3 = v_2;
    let _e17 = v_3;
    let _e18 = dpdy(_e17);
    return -(_e18);
}

fn dYn_2(v_4: vec3<f32>) -> vec3<f32> {
    var v_5: vec3<f32>;

    v_5 = v_4;
    let _e17 = v_5;
    let _e18 = dpdy(_e17);
    return -(_e18);
}

fn inverseTransformDirection(dir: vec3<f32>, m: mat4x4<f32>) -> vec3<f32> {
    var dir_1: vec3<f32>;
    var m_1: mat4x4<f32>;

    dir_1 = dir;
    m_1 = m;
    let _e19 = dir_1;
    let _e25 = m_1;
    return normalize((vec4<f32>(_e19.x, _e19.y, _e19.z, 0f) * _e25).xyz);
}

fn rel(l: i32, p: vec2<f32>) -> vec3<f32> {
    var l_1: i32;
    var p_1: vec2<f32>;
    var local: array<vec3<f32>, 23> = MED;

    l_1 = l;
    p_1 = p;
    let _e45 = p_1;
    let _e46 = l_1;
    let _e50 = vec3<f32>(_e45.x, _e45.y, f32(_e46));
    let _e54 = textureSample(tx_tCol, SR, _e50.xy, i32(floor(_e50.z + 0.5)));
    let _e56 = l_1;
    let _e60 = local[_e56];
    return (_e54.xyz / _e60);
}

fn nrm(l_2: i32, p_2: vec2<f32>) -> vec3<f32> {
    var l_3: i32;
    var p_3: vec2<f32>;
    var v_6: vec3<f32>;

    l_3 = l_2;
    p_3 = p_2;
    let _e45 = p_3;
    let _e46 = l_3;
    let _e50 = vec3<f32>(_e45.x, _e45.y, f32(_e46));
    let _e54 = textureSample(tx_tNrm, SR, _e50.xy, i32(floor(_e50.z + 0.5)));
    v_6 = _e54.xyz;
    let _e57 = v_6;
    let _e63 = ((_e57.xy * 2f) - vec2(1f));
    let _e64 = v_6;
    return vec3<f32>(_e63.x, _e63.y, _e64.z);
}

fn az(v_7: vec2<f32>) -> f32 {
    var v_8: vec2<f32>;

    v_8 = v_7;
    let _e45 = v_8;
    return fract((sin(dot(_e45, vec2<f32>(41.3f, 17.9f))) * 9137.3f));
}

fn hiladas(q: vec2<f32>, g: f32) -> vec4<f32> {
    var q_1: vec2<f32>;
    var g_1: f32;
    var l_4: f32;
    var u: f32;
    var i: f32;
    var u_1: vec2<f32>;
    var i_1: vec2<f32>;
    var f: vec2<f32>;
    var n: f32;
    var y: f32;
    var local_1: vec3<f32>;
    var local_2: vec3<f32>;
    var local_3: vec3<f32>;
    var local_4: vec3<f32>;
    var r: vec3<f32>;
    var id: f32;
    var h: f32;
    var L: f32;
    var u_2: f32;
    var i_2: f32;
    var j: f32;
    var j2_: f32;

    q_1 = q;
    g_1 = g;
    let _e47 = g_1;
    let _e50 = g_1;
    if ((_e47 > 1.5f) && (_e50 < 2.5f)) {
        {
            let _e54 = q_1;
            l_4 = length(_e54);
            let _e57 = q_1;
            let _e59 = q_1;
            u = (atan2(_e57.y, _e59.x) * 15.756f);
            let _e65 = u;
            i = floor(_e65);
            let _e68 = u;
            let _e69 = i;
            let _e71 = i;
            let _e74 = u;
            let _e80 = l_4;
            let _e86 = i;
            let _e89 = az(vec2<f32>(_e86, 5f));
            let _e90 = i;
            return vec4<f32>(min((min((_e68 - _e69), ((_e71 + 1f) - _e74)) * 0.62f), (0.25f - abs((_e80 - 9.77f)))), _e89, _e90, 0f);
        }
    }
    let _e93 = g_1;
    let _e96 = g_1;
    if ((_e93 > 2.5f) && (_e96 < 3.5f)) {
        {
            let _e100 = q_1;
            u_1 = (_e100 / vec2(0.1f));
            let _e105 = u_1;
            i_1 = floor(_e105);
            let _e108 = u_1;
            let _e109 = i_1;
            let _e111 = i_1;
            let _e115 = u_1;
            f = (min((_e108 - _e109), ((_e111 + vec2(1f)) - _e115)) * 0.1f);
            let _e121 = f;
            let _e123 = f;
            let _e126 = i_1;
            let _e127 = az(_e126);
            let _e128 = i_1;
            return vec4<f32>(min(_e121.x, _e123.y), _e127, _e128.x, _e128.y);
        }
    }
    let _e132 = q_1;
    n = floor((_e132.y / 1.5f));
    let _e138 = q_1;
    let _e140 = n;
    y = (_e138.y - (_e140 * 1.5f));
    let _e145 = y;
    if (_e145 < 0.3f) {
        local_4 = vec3<f32>(0f, 0f, 0.3f);
    } else {
        let _e152 = y;
        if (_e152 < 0.5f) {
            local_3 = vec3<f32>(1f, 0.3f, 0.5f);
        } else {
            let _e159 = y;
            if (_e159 < 0.9f) {
                local_2 = vec3<f32>(2f, 0.5f, 0.9f);
            } else {
                let _e166 = y;
                if (_e166 < 1.1f) {
                    local_1 = vec3<f32>(3f, 0.9f, 1.1f);
                } else {
                    local_1 = vec3<f32>(4f, 1.1f, 1.5f);
                }
                let _e178 = local_1;
                local_2 = _e178;
            }
            let _e180 = local_2;
            local_3 = _e180;
        }
        let _e182 = local_3;
        local_4 = _e182;
    }
    let _e184 = local_4;
    r = _e184;
    let _e186 = n;
    let _e189 = r;
    id = ((_e186 * 5f) + _e189.x);
    let _e193 = id;
    let _e196 = az(vec2<f32>(_e193, 3f));
    h = _e196;
    let _e200 = h;
    L = (0.6f + (0.2f * _e200));
    let _e204 = q_1;
    let _e206 = L;
    let _e208 = h;
    u_2 = ((_e204.x / _e206) + (_e208 * 7f));
    let _e213 = u_2;
    i_2 = floor(_e213);
    let _e217 = i_2;
    let _e218 = id;
    let _e220 = az(vec2<f32>(_e217, _e218));
    j = ((0.62f * (_e220 - 0.5f)) + 0.31f);
    let _e227 = u_2;
    let _e228 = i_2;
    let _e230 = j;
    if ((_e227 - _e228) < _e230) {
        {
            let _e232 = i_2;
            i_2 = (_e232 - 1f);
            let _e236 = i_2;
            let _e237 = id;
            let _e239 = az(vec2<f32>(_e236, _e237));
            j = ((0.62f * (_e239 - 0.5f)) + 0.31f);
        }
    }
    let _e246 = i_2;
    let _e249 = id;
    let _e251 = az(vec2<f32>((_e246 + 1f), _e249));
    j2_ = ((0.62f * (_e251 - 0.5f)) + 0.31f);
    let _e258 = u_2;
    let _e259 = i_2;
    let _e261 = j;
    let _e263 = i_2;
    let _e266 = j2_;
    let _e268 = u_2;
    let _e271 = L;
    let _e273 = y;
    let _e274 = r;
    let _e277 = r;
    let _e279 = y;
    let _e283 = i_2;
    let _e286 = id;
    let _e288 = az(vec2<f32>((_e283 + 9f), _e286));
    let _e289 = i_2;
    let _e290 = id;
    return vec4<f32>(min((min(((_e258 - _e259) - _e261), (((_e263 + 1f) + _e266) - _e268)) * _e271), min((_e273 - _e274.y), (_e277.z - _e279))), _e288, _e289, _e290);
}

fn losas(q_2: vec2<f32>) -> vec4<f32> {
    var q_3: vec2<f32>;
    var n_1: f32;
    var y_1: f32;
    var local_5: vec3<f32>;
    var local_6: vec3<f32>;
    var local_7: vec3<f32>;
    var local_8: vec3<f32>;
    var r_1: vec3<f32>;
    var id_1: f32;
    var h_1: f32;
    var L_1: f32;
    var u_3: f32;
    var i_3: f32;
    var j_1: f32;
    var j2_1: f32;

    q_3 = q_2;
    let _e45 = q_3;
    n_1 = floor((_e45.y / 2.15f));
    let _e51 = q_3;
    let _e53 = n_1;
    y_1 = (_e51.y - (_e53 * 2.15f));
    let _e58 = y_1;
    if (_e58 < 0.35f) {
        local_8 = vec3<f32>(0f, 0f, 0.35f);
    } else {
        let _e65 = y_1;
        if (_e65 < 0.85f) {
            local_7 = vec3<f32>(1f, 0.35f, 0.85f);
        } else {
            let _e72 = y_1;
            if (_e72 < 1.25f) {
                local_6 = vec3<f32>(2f, 0.85f, 1.25f);
            } else {
                let _e79 = y_1;
                if (_e79 < 1.85f) {
                    local_5 = vec3<f32>(3f, 1.25f, 1.85f);
                } else {
                    local_5 = vec3<f32>(4f, 1.85f, 2.15f);
                }
                let _e91 = local_5;
                local_6 = _e91;
            }
            let _e93 = local_6;
            local_7 = _e93;
        }
        let _e95 = local_7;
        local_8 = _e95;
    }
    let _e97 = local_8;
    r_1 = _e97;
    let _e99 = n_1;
    let _e102 = r_1;
    id_1 = ((_e99 * 5f) + _e102.x);
    let _e106 = id_1;
    let _e109 = az(vec2<f32>(_e106, 3f));
    h_1 = _e109;
    let _e113 = h_1;
    L_1 = (0.52f + (0.44f * _e113));
    let _e117 = q_3;
    let _e119 = L_1;
    let _e121 = h_1;
    u_3 = ((_e117.x / _e119) + (_e121 * 7f));
    let _e126 = u_3;
    i_3 = floor(_e126);
    let _e130 = i_3;
    let _e131 = id_1;
    let _e133 = az(vec2<f32>(_e130, _e131));
    j_1 = ((0.34f * (_e133 - 0.5f)) + 0.2f);
    let _e140 = u_3;
    let _e141 = i_3;
    let _e143 = j_1;
    if ((_e140 - _e141) < _e143) {
        {
            let _e145 = i_3;
            i_3 = (_e145 - 1f);
            let _e149 = i_3;
            let _e150 = id_1;
            let _e152 = az(vec2<f32>(_e149, _e150));
            j_1 = ((0.34f * (_e152 - 0.5f)) + 0.2f);
        }
    }
    let _e159 = i_3;
    let _e162 = id_1;
    let _e164 = az(vec2<f32>((_e159 + 1f), _e162));
    j2_1 = ((0.34f * (_e164 - 0.5f)) + 0.2f);
    let _e171 = u_3;
    let _e172 = i_3;
    let _e174 = j_1;
    let _e176 = i_3;
    let _e179 = j2_1;
    let _e181 = u_3;
    let _e184 = L_1;
    let _e186 = y_1;
    let _e187 = r_1;
    let _e190 = r_1;
    let _e192 = y_1;
    let _e196 = i_3;
    let _e199 = id_1;
    let _e201 = az(vec2<f32>((_e196 + 9f), _e199));
    let _e202 = i_3;
    let _e203 = id_1;
    return vec4<f32>(min((min(((_e171 - _e172) - _e174), (((_e176 + 1f) + _e179) - _e181)) * _e184), min((_e186 - _e187.y), (_e190.z - _e192))), _e201, _e202, _e203);
}

fn lay(l_5: i32, w: f32, sc: f32, tint: vec3<f32>, amp: f32, mixer: f32) {
    var l_6: i32;
    var w_1: f32;
    var sc_1: f32;
    var tint_1: vec3<f32>;
    var amp_1: f32;
    var mixer_1: f32;
    var p_4: vec2<f32>;
    var c: vec3<f32>;
    var q_4: vec3<f32>;
    var p2_: vec2<f32>;

    l_6 = l_5;
    w_1 = w;
    sc_1 = sc;
    tint_1 = tint;
    amp_1 = amp;
    mixer_1 = mixer;
    let _e55 = w_1;
    if (_e55 < 0.004f) {
        return;
    }
    let _e58 = vW;
    let _e60 = sc_1;
    p_4 = (_e58.xz / vec2(_e60));
    let _e64 = l_6;
    let _e65 = p_4;
    let _e66 = rel(_e64, _e65);
    c = _e66;
    let _e68 = l_6;
    let _e69 = p_4;
    let _e70 = nrm(_e68, _e69);
    q_4 = _e70;
    let _e72 = amp_1;
    if (_e72 > 0.5f) {
        {
            let _e75 = p_4;
            let _e79 = p_4;
            let _e84 = p_4;
            let _e88 = p_4;
            p2_ = ((vec2<f32>(((_e75.x * 0.73f) - (_e79.y * 0.68f)), ((_e84.x * 0.68f) + (_e88.y * 0.73f))) * 0.61f) + vec2(0.37f));
            let _e100 = c;
            let _e101 = l_6;
            let _e102 = p2_;
            let _e103 = rel(_e101, _e102);
            let _e104 = mixer_1;
            c = mix(_e100, _e103, vec3(_e104));
            let _e107 = q_4;
            let _e108 = l_6;
            let _e109 = p2_;
            let _e110 = nrm(_e108, _e109);
            let _e111 = mixer_1;
            q_4 = mix(_e107, _e110, vec3(_e111));
        }
    }
    let _e114 = gA;
    let _e115 = c;
    let _e116 = tint_1;
    let _e118 = w_1;
    gA = (_e114 + ((_e115 * _e116) * _e118));
    let _e121 = gB;
    let _e122 = q_4;
    let _e123 = _e122.xy;
    let _e124 = q_4;
    let _e129 = w_1;
    gB = (_e121 + (vec3<f32>(_e123.x, _e123.y, _e124.z) * _e129));
    return;
}

fn piedra_tCanto_f(p_5: vec2<f32>) -> vec3<f32> {
    var p_6: vec2<f32>;
    var v_9: vec3<f32>;

    p_6 = p_5;
    let _e45 = p_6;
    let _e46 = textureSample(tx_tCanto, SR, _e45);
    v_9 = _e46.xyz;
    let _e49 = v_9;
    let _e55 = ((_e49.xy * 2f) - vec2(1f));
    let _e56 = v_9;
    return vec3<f32>(_e55.x, _e55.y, (pow(_e56.z, 2.2f) * 2f));
}

fn piedra_tRoca_f(p_7: vec2<f32>) -> vec3<f32> {
    var p_8: vec2<f32>;
    var v_10: vec3<f32>;

    p_8 = p_7;
    let _e45 = p_8;
    let _e46 = textureSample(tx_tRoca, SR, _e45);
    v_10 = _e46.xyz;
    let _e49 = v_10;
    let _e55 = ((_e49.xy * 2f) - vec2(1f));
    let _e56 = v_10;
    return vec3<f32>(_e55.x, _e55.y, (pow(_e56.z, 2.2f) * 2f));
}

fn campo(p_9: vec2<f32>, a: vec4<f32>, b: vec4<f32>, c_1: vec4<f32>, cc: vec4<f32>, pend: f32, nn: ptr<function, vec3<f32>>) -> vec3<f32> {
    var p_10: vec2<f32>;
    var a_1: vec4<f32>;
    var b_1: vec4<f32>;
    var c_2: vec4<f32>;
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
    var f_1: f32;
    var fw: f32;
    var s: f32;
    var k: vec3<f32>;
    var f_2: f32;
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
    var v_11: f32;
    var so: vec3<f32>;
    var ve: vec3<f32>;
    var ce: vec3<f32>;
    var v_12: f32;
    var pj: vec3<f32>;
    var so_1: vec3<f32>;
    var rod: f32;
    var local_9: f32;
    var hb: f32;
    var ve_1: f32;
    var k_1: vec3<f32>;
    var su3_: vec3<f32>;
    var ca: f32;
    var d: f32;
    var mu: f32;
    var pe: f32;
    var ac: vec3<f32>;
    var le: f32;
    var mo: f32;
    var es: f32;
    var ban: f32;
    var r_2: f32;
    var e: vec2<f32>;
    var q_5: vec3<f32>;
    var q2_1: vec3<f32>;
    var g_2: f32;
    var cal: vec3<f32>;
    var gri: f32;

    p_10 = p_9;
    a_1 = a;
    b_1 = b;
    c_2 = c_1;
    cc_1 = cc;
    pend_1 = pend;
    let _e56 = vViewPosition;
    dc = length(_e56);
    let _e62 = dc;
    cer = (1f - smoothstep(60f, 220f, _e62));
    let _e76 = cc_1;
    col = (pow(_e76.xyz, vec3(2.2f)) / vec3(1.9f));
    let _e85 = S;
    let _e86 = p_10;
    let _e87 = O;
    let _e88 = (_e86 - _e87);
    let _e90 = S;
    let _e91 = (2f * _e90);
    let _e96 = S;
    po = (_e85 - abs(((_e88 - (floor((_e88 / _e91)) * _e91)) - _e96)));
    let _e101 = po;
    let _e102 = S;
    let _e104 = textureSample(tx_tCamM, SC, (_e101 / _e102));
    m_2 = _e104.xy;
    let _e107 = po;
    let _e108 = b_1;
    let _e110 = b_1;
    let _e121 = S;
    let _e131 = textureLoad(tx_tCamM, vec2<i32>((clamp((_e107 + ((vec2<f32>(_e108.x, _e110.y) - vec2(0.5f)) * 2.6f)), vec2(0f), (_e121 - vec2(1f))) / vec2(4f))), 0i);
    bb = floor(((_e131.z * 255f) + 0.5f));
    let _e139 = bb;
    tipo = floor((_e139 / 40f));
    let _e144 = bb;
    an = ((_e144 - (floor((_e144 / 40f)) * 40f)) * 0.087266f);
    let _e153 = p_10;
    let _e155 = an;
    let _e158 = p_10;
    let _e160 = an;
    sx = ((_e153.x * sin(_e155)) + (_e158.y * cos(_e160)));
    let _e165 = p_10;
    let _e167 = an;
    let _e170 = p_10;
    let _e172 = an;
    su = ((_e165.x * cos(_e167)) - (_e170.y * sin(_e172)));
    let _e177 = col;
    let _e180 = a_1;
    let _e185 = b_1;
    col = (_e177 * ((0.8f + (0.26f * _e180.y)) + (0.18f * _e185.x)));
    let _e190 = tipo;
    let _e193 = tipo;
    if ((_e190 < 0.5f) || (_e193 > 4.5f)) {
        let _e197 = col;
        let _e210 = a_1;
        let _e216 = m_2;
        col = (_e197 * mix(vec3(1f), mix(vec3<f32>(1.1f, 1.02f, 0.74f), vec3<f32>(0.98f, 1.06f, 0.7f), vec3(smoothstep(0.45f, 0.62f, _e210.z))), vec3(((1f - (_e216.x * 0.6f)) * 0.85f))));
    }
    (*nn) = vec3<f32>(0f, 0f, 0.95f);
    let _e231 = p_10;
    let _e235 = rel(6i, (_e231 / vec2(2.6f)));
    tie = _e235;
    let _e238 = p_10;
    let _e242 = rel(3i, (_e238 / vec2(2.1f)));
    hie = _e242;
    let _e245 = p_10;
    let _e249 = nrm(6i, (_e245 / vec2(2.6f)));
    nt = _e249;
    let _e252 = p_10;
    let _e256 = nrm(3i, (_e252 / vec2(2.1f)));
    nh = _e256;
    let _e258 = tipo;
    let _e261 = tipo;
    if ((_e258 > 0.5f) && (_e261 < 3.5f)) {
        {
            let _e268 = dc;
            cer2_ = (1f - smoothstep(25f, 90f, _e268));
            let _e272 = tipo;
            if (_e272 < 1.5f) {
                {
                    let _e275 = sx;
                    let _e276 = b_1;
                    f_1 = ((_e275 + ((_e276.y - 0.5f) * 0.26f)) / 0.72f);
                    let _e289 = f_1;
                    let _e290 = fwidth(_e289);
                    fw = (1f - smoothstep(0.25f, 0.9f, _e290));
                    let _e294 = f_1;
                    let _e298 = fw;
                    s = (sin((_e294 * 6.2832f)) * _e298);
                    let _e301 = p_10;
                    let _e304 = piedra_tCanto_f((_e301 * 0.9f));
                    k = _e304;
                    let _e306 = col;
                    let _e309 = tie;
                    let _e315 = s;
                    let _e318 = b_1;
                    let _e327 = k;
                    let _e331 = cer2_;
                    col = (_e306 * ((mix(vec3(1f), _e309, vec3(0.75f)) * (1f + ((0.2f * _e315) * (0.5f + _e318.z)))) * mix(1f, (0.55f + (0.45f * _e327.z)), (_e331 * 0.8f))));
                    let _e337 = nt;
                    let _e341 = k;
                    let _e345 = cer2_;
                    let _e348 = an;
                    let _e350 = an;
                    let _e353 = f_1;
                    let _e358 = fw;
                    let _e362 = b_1;
                    let _e367 = (((_e337.xy * 1.3f) + ((_e341.xy * 0.8f) * _e345)) + (((vec2<f32>(sin(_e348), cos(_e350)) * cos((_e353 * 6.2832f))) * _e358) * (0.12f + (0.3f * _e362.z))));
                    (*nn) = vec3<f32>(_e367.x, _e367.y, 0.95f);
                }
            } else {
                {
                    let _e372 = sx;
                    let _e373 = c_2;
                    let _e380 = b_1;
                    f_2 = (((_e372 + ((_e373.x - 0.5f) * 0.035f)) + ((_e380.x - 0.5f) * 0.06f)) / 0.17f);
                    let _e393 = f_2;
                    let _e394 = fwidth(_e393);
                    fw_1 = (1f - smoothstep(0.22f, 0.65f, _e394));
                    let _e401 = f_2;
                    let _e407 = fw_1;
                    s_1 = mix(0.5f, (0.5f + (0.5f * cos((_e401 * 6.2832f)))), _e407);
                    let _e412 = c_2;
                    let _e416 = b_1;
                    cla = smoothstep(0.3f, 0.62f, ((_e412.y * 0.6f) + (_e416.y * 0.4f)));
                    let _e423 = tipo;
                    if (_e423 < 2.5f) {
                        {
                            let _e426 = sx;
                            pas = floor((_e426 / 3.6f));
                            let _e431 = f_2;
                            let _e432 = pas;
                            f2_ = (_e431 + fract((sin((_e432 * 12.99f)) * 437.5f)));
                            let _e441 = f2_;
                            fi = floor((_e441 + 0.5f));
                            let _e446 = su;
                            let _e449 = dpdx(vec2<f32>(_e446, 0f));
                            dx = _e449;
                            let _e451 = su;
                            let _e454 = dYn_1(vec2<f32>(_e451, 0f));
                            dy = _e454;
                            let _e456 = su;
                            let _e459 = fi;
                            let _e463 = dx;
                            let _e466 = dy;
                            let _e469 = textureSampleGrad(tx_tNoise, SR, vec2<f32>((_e456 * 0.75f), (_e459 * 0.371f)), (_e463 * 0.75f), (_e466 * 0.75f));
                            q1_ = _e469;
                            let _e471 = su;
                            let _e474 = fi;
                            let _e478 = dx;
                            let _e481 = dy;
                            let _e484 = textureSampleGrad(tx_tNoise, SR, vec2<f32>((_e471 * 0.11f), (_e474 * 0.173f)), (_e478 * 0.11f), (_e481 * 0.11f));
                            q2_ = _e484;
                            let _e489 = dc;
                            con = (1f - smoothstep(2.5f, 15f, _e489));
                            let _e496 = f2_;
                            let _e502 = fw_1;
                            let _e505 = con;
                            s_1 = mix(0.5f, (0.5f + (0.5f * cos((_e496 * 6.2832f)))), (_e502 * mix(0.12f, 1f, _e505)));
                            let _e511 = q1_;
                            let _e515 = q1_;
                            let _e520 = q2_;
                            let _e530 = a_1;
                            let _e534 = q2_;
                            nace = (smoothstep(0.34f, 0.66f, (((_e511.x * 0.5f) + (_e515.z * 0.25f)) + (_e520.y * 0.35f))) * mix(0.45f, 1f, smoothstep(0.25f, 0.6f, ((_e530.z * 0.5f) + (_e534.x * 0.5f)))));
                            let _e545 = s_1;
                            let _e548 = c_2;
                            let _e555 = nace;
                            let _e556 = con;
                            let _e561 = cla;
                            v_11 = ((smoothstep(0.5f, 0.92f, ((_e545 * 0.62f) + (_e548.z * 0.42f))) * mix(0.42f, _e555, _e556)) * mix(0.5f, 1f, _e561));
                            let _e565 = tie;
                            let _e570 = tie;
                            let _e581 = b_1;
                            so = ((mix(vec3(dot(_e565, vec3(0.33f))), _e570, vec3(0.5f)) * vec3<f32>(0.118f, 0.086f, 0.058f)) * (0.8f + (0.4f * _e581.y)));
                            let _e593 = c_2;
                            ve = (vec3<f32>(0.05f, 0.092f, 0.024f) * (0.65f + (0.7f * _e593.w)));
                            let _e599 = so;
                            let _e600 = ve;
                            let _e601 = v_11;
                            ce = mix(_e599, _e600, vec3(_e601));
                            let _e605 = col;
                            let _e608 = tie;
                            let _e613 = ce;
                            let _e615 = col;
                            let _e624 = cer2_;
                            let _e625 = fw_1;
                            col = mix((_e605 * mix(vec3(1f), _e608, vec3(0.35f))), (_e613 * mix(1f, (dot(_e615, vec3(0.33f)) / 0.062f), 0.6f)), vec3((_e624 * _e625)));
                            let _e629 = nt;
                            let _e634 = v_11;
                            let _e637 = an;
                            let _e639 = an;
                            let _e642 = s_1;
                            let _e648 = fw_1;
                            let _e650 = con;
                            let _e652 = (((_e629.xy * 0.8f) * (1f - _e634)) + ((((vec2<f32>(sin(_e637), cos(_e639)) * (_e642 - 0.5f)) * 0.24f) * _e648) * _e650));
                            (*nn) = vec3<f32>(_e652.x, _e652.y, 0.9f);
                        }
                    } else {
                        {
                            let _e659 = s_1;
                            let _e662 = c_2;
                            v_12 = smoothstep(0.5f, 0.78f, ((_e659 * 0.7f) + (_e662.z * 0.46f)));
                            let _e673 = hie;
                            let _e677 = c_2;
                            pj = ((vec3<f32>(0.3f, 0.235f, 0.125f) * _e673) * (0.7f + (0.5f * _e677.w)));
                            let _e687 = tie;
                            so_1 = (vec3<f32>(0.125f, 0.094f, 0.06f) * _e687);
                            let _e690 = col;
                            let _e693 = hie;
                            let _e698 = so_1;
                            let _e699 = pj;
                            let _e700 = v_12;
                            let _e702 = cla;
                            let _e708 = col;
                            let _e717 = cer2_;
                            let _e718 = fw_1;
                            col = mix((_e690 * mix(vec3(1f), _e693, vec3(0.55f))), (mix(_e698, _e699, vec3(max(_e700, (0.35f * _e702)))) * mix(1f, (dot(_e708, vec3(0.33f)) / 0.155f), 0.6f)), vec3((_e717 * max(_e718, 0.4f))));
                            let _e724 = nt;
                            let _e726 = nh;
                            let _e728 = v_12;
                            let _e732 = (mix(_e724.xy, _e726.xy, vec2(_e728)) * 0.9f);
                            (*nn) = vec3<f32>(_e732.x, _e732.y, 0.92f);
                        }
                    }
                }
            }
            let _e739 = sx;
            rod = smoothstep(0.93f, 0.97f, abs(((fract((_e739 / 18f)) * 2f) - 1f)));
            let _e750 = col;
            let _e753 = rod;
            let _e755 = tipo;
            if (_e755 < 1.5f) {
                local_9 = 0.4f;
            } else {
                local_9 = 1f;
            }
            let _e761 = local_9;
            col = (_e750 * (1f - ((0.22f * _e753) * _e761)));
        }
    } else {
        {
            let _e767 = a_1;
            let _e771 = b_1;
            hb = smoothstep(0.3f, 0.58f, ((_e767.x * 0.45f) + (_e771.y * 0.55f)));
            let _e778 = tipo;
            let _e781 = tipo;
            if ((_e778 < 3.5f) || (_e781 > 4.5f)) {
                {
                    let _e787 = a_1;
                    let _e791 = c_2;
                    ve_1 = smoothstep(0.46f, 0.66f, ((_e787.z * 0.6f) + (_e791.x * 0.4f)));
                    let _e798 = col;
                    let _e807 = ve_1;
                    let _e813 = col;
                    let _e824 = hb;
                    let _e828 = m_2;
                    col = mix(_e798, (mix(vec3<f32>(0.225f, 0.19f, 0.108f), vec3<f32>(0.098f, 0.112f, 0.046f), vec3((_e807 * 0.75f))) * mix(1f, (dot(_e813, vec3(0.33f)) / 0.13f), 0.6f)), vec3(((0.35f + (0.4f * _e824)) * (1f - (_e828.x * 0.8f)))));
                }
            }
            let _e836 = p_10;
            let _e839 = piedra_tCanto_f((_e836 * 0.42f));
            k_1 = _e839;
            let _e841 = tie;
            let _e842 = hie;
            let _e843 = hb;
            su3_ = mix(_e841, _e842, vec3((_e843 * 0.85f)));
            let _e850 = hb;
            let _e854 = cer;
            ca = ((1f - (_e850 * 0.7f)) * _e854);
            let _e857 = su3_;
            let _e858 = k_1;
            let _e863 = tie;
            let _e868 = ca;
            su3_ = mix(_e857, (vec3(_e858.z) * mix(vec3(1f), _e863, vec3(0.3f))), vec3((_e868 * 0.75f)));
            let _e873 = tipo;
            let _e876 = tipo;
            if ((_e873 > 3.5f) && (_e876 < 4.5f)) {
                {
                    let _e883 = dc;
                    d = (1f - smoothstep(500f, 950f, _e883));
                    let _e889 = a_1;
                    let _e893 = b_1;
                    let _e898 = c_2;
                    mu = smoothstep(0.5f, 0.64f, (((_e889.z * 0.55f) + (_e893.y * 0.3f)) + (_e898.x * 0.18f)));
                    let _e907 = a_1;
                    let _e911 = b_1;
                    let _e916 = c_2;
                    pe = smoothstep(0.56f, 0.7f, (((_e907.x * 0.5f) + (_e911.x * 0.35f)) + (_e916.y * 0.18f)));
                    let _e931 = c_2;
                    let _e937 = b_1;
                    ac = (mix(vec3<f32>(0.118f, 0.074f, 0.043f), vec3<f32>(0.15f, 0.108f, 0.066f), vec3(_e931.z)) * (0.62f + (0.62f * _e937.z)));
                    let _e943 = ac;
                    let _e950 = c_2;
                    let _e955 = mu;
                    ac = mix(_e943, (vec3<f32>(0.058f, 0.068f, 0.026f) * (0.7f + (0.6f * _e950.w))), vec3((_e955 * 0.85f)));
                    let _e960 = ac;
                    let _e965 = pe;
                    let _e969 = mu;
                    ac = mix(_e960, vec3<f32>(0.135f, 0.112f, 0.084f), vec3(((_e965 * 0.7f) * (1f - _e969))));
                    let _e974 = col;
                    let _e975 = ac;
                    let _e982 = b_1;
                    let _e989 = dc;
                    let _e993 = d;
                    col = mix(_e974, mix(_e975, (vec3<f32>(0.052f, 0.04f, 0.024f) * (0.7f + (0.6f * _e982.z))), vec3(smoothstep(35f, 160f, _e989))), vec3((_e993 * 0.92f)));
                    let _e998 = hie;
                    let _e999 = tie;
                    su3_ = mix(mix(_e998, _e999, vec3(0.45f)), vec3(1f), vec3(0.1f));
                    let _e1009 = pe;
                    let _e1011 = cer;
                    ca = ((0.18f * _e1009) * _e1011);
                }
            }
            let _e1013 = col;
            let _e1014 = su3_;
            let _e1019 = su3_;
            col = (_e1013 * mix(vec3(dot(_e1014, vec3(0.33f))), _e1019, vec3(0.55f)));
            let _e1024 = nt;
            let _e1026 = nh;
            let _e1028 = hb;
            let _e1032 = ca;
            let _e1035 = k_1;
            let _e1039 = ca;
            let _e1041 = ((mix(_e1024.xy, _e1026.xy, vec2(_e1028)) * (1f - _e1032)) + ((_e1035.xy * 1.1f) * _e1039));
            (*nn) = vec3<f32>(_e1041.x, _e1041.y, 0.95f);
            let _e1046 = tipo;
            let _e1049 = tipo;
            if ((_e1046 < 3.5f) || (_e1049 > 4.5f)) {
                {
                    let _e1055 = dc;
                    le = smoothstep(35f, 110f, _e1055);
                    let _e1060 = p_10;
                    let _e1063 = textureSample(tx_tNoise, SR, (_e1060 * 0.31f));
                    let _e1067 = p_10;
                    let _e1073 = textureSample(tx_tNoise, SR, ((_e1067 * 0.083f) + vec2(0.4f)));
                    mo = smoothstep(0.5f, 0.6f, ((_e1063.z * 0.6f) + (_e1073.x * 0.4f)));
                    let _e1080 = col;
                    let _e1083 = mo;
                    let _e1085 = m_2;
                    let _e1088 = le;
                    let _e1093 = dc;
                    col = (_e1080 * (1f - ((((0.5f * _e1083) * _e1085.y) * _e1088) * (1f - (smoothstep(500f, 1100f, _e1093) * 0.7f)))));
                }
            }
            let _e1101 = vW;
            let _e1103 = a_1;
            let _e1110 = b_1;
            es = ((_e1101.y + ((_e1103.z - 0.5f) * 7f)) + ((_e1110.z - 0.5f) * 1.6f));
            let _e1120 = es;
            let _e1123 = a_1;
            ban = (0.5f + (0.5f * sin(((_e1120 * 1.45f) + (_e1123.x * 5f)))));
            let _e1132 = m_2;
            let _e1136 = ban;
            let _e1142 = m_2;
            let _e1147 = b_1;
            let _e1154 = c_2;
            r_2 = ((((_e1132.x * 0.95f) + (((_e1136 - 0.5f) * 0.55f) * step(0.02f, _e1142.x))) + ((_e1147.w - 0.5f) * 0.45f)) + ((_e1154.x - 0.5f) * 0.16f));
            let _e1164 = r_2;
            let _e1167 = pend_1;
            let _e1172 = m_2;
            r_2 = smoothstep(0.46f, 0.6f, (_e1164 + ((smoothstep(0.55f, 0.95f, _e1167) * 0.35f) * step(0.03f, _e1172.x))));
            let _e1178 = r_2;
            if (_e1178 > 0.003f) {
                {
                    let _e1181 = p_10;
                    let _e1185 = p_10;
                    let _e1190 = p_10;
                    let _e1195 = p_10;
                    e = vec2<f32>(((_e1181.x * 0.8f) + (_e1185.y * 0.6f)), ((-(_e1190.x) * 0.6f) + (_e1195.y * 0.8f)));
                    let _e1202 = e;
                    let _e1204 = e;
                    let _e1206 = vW;
                    let _e1215 = piedra_tRoca_f((vec2<f32>(_e1202.x, (_e1204.y + (_e1206.y * 0.9f))) / vec2(4.3f)));
                    q_5 = _e1215;
                    let _e1217 = e;
                    let _e1219 = e;
                    let _e1221 = vW;
                    let _e1231 = piedra_tRoca_f(((vec2<f32>(_e1217.y, (_e1219.x + _e1221.y)) / vec2(1.3f)) + vec2(0.4f)));
                    q2_1 = _e1231;
                    let _e1233 = col;
                    g_2 = dot(_e1233, vec3(0.33f));
                    let _e1243 = g_2;
                    let _e1251 = q_5;
                    let _e1259 = q2_1;
                    let _e1263 = cer;
                    cal = (((vec3<f32>(0.19f, 0.182f, 0.166f) * mix(1f, (_e1243 / 0.15f), 0.35f)) * (0.35f + (0.65f * _e1251.z))) * mix(1f, (0.55f + (0.45f * _e1259.z)), _e1263));
                    let _e1269 = b_1;
                    gri = smoothstep(0.45f, 0.7f, _e1269.x);
                    let _e1273 = cal;
                    let _e1280 = gri;
                    cal = (_e1273 * mix(vec3(1f), vec3<f32>(0.7f, 0.72f, 0.74f), vec3((_e1280 * 0.8f))));
                    let _e1286 = col;
                    let _e1287 = cal;
                    let _e1288 = r_2;
                    let _e1291 = cer;
                    col = mix(_e1286, _e1287, vec3((_e1288 * mix(0.55f, 1f, _e1291))));
                    let _e1296 = (*nn);
                    let _e1297 = q_5;
                    let _e1301 = q2_1;
                    let _e1305 = cer;
                    let _e1307 = ((_e1297.xy * 1.8f) + ((_e1301.xy * 0.7f) * _e1305));
                    let _e1312 = r_2;
                    (*nn) = mix(_e1296, vec3<f32>(_e1307.x, _e1307.y, 0.8f), vec3(_e1312));
                    let _e1315 = col;
                    let _e1320 = r_2;
                    let _e1326 = r_2;
                    let _e1330 = cer;
                    col = (_e1315 * (1f - (((0.35f * smoothstep(0.05f, 0.5f, _e1320)) * (1f - smoothstep(0.5f, 0.95f, _e1326))) * _e1330)));
                }
            }
        }
    }
    let _e1334 = col;
    return _e1334;
}

fn frag_main() {
    var diffuseColor: vec4<f32>;
    var totalEmissiveRadiance: vec3<f32>;
    var P: vec2<f32>;
    var d_1: bool = false;
    var d_2: bool = false;
    var d_3: bool = false;
    var d_4: bool = false;
    var d_5: bool = false;
    var d_6: bool = false;
    var d_7: bool = false;
    var d_8: bool = false;
    var d_9: bool = false;
    var kr: vec3<f32>;
    var e_1: f32;
    var k_2: vec3<f32>;
    var i_4: vec3<f32>;
    var p_11: vec2<f32>;
    var a_2: vec4<f32>;
    var b_2: vec4<f32>;
    var c_3: vec4<f32>;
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
    var cla_1: vec3<f32> = vec3(1f);
    var dc_1: f32 = 99f;
    var a_3: vec2<f32> = vec2<f32>(403f, -369f);
    var e_2: vec2<f32>;
    var a_4: vec2<f32> = vec2<f32>(411.3f, -388.1f);
    var e_3: vec2<f32>;
    var a_5: vec2<f32> = vec2<f32>(430.2f, -424.5f);
    var e_4: vec2<f32>;
    var a_6: vec2<f32> = vec2<f32>(436.8f, -439.6f);
    var e_5: vec2<f32>;
    var a_7: vec2<f32> = vec2<f32>(453.3f, -528f);
    var e_6: vec2<f32>;
    var a_8: vec2<f32> = vec2<f32>(518.7f, -678.5f);
    var e_7: vec2<f32>;
    var a_9: vec2<f32> = vec2<f32>(524.3f, -723.9f);
    var e_8: vec2<f32>;
    var a_10: vec2<f32> = vec2<f32>(530.2f, -741.3f);
    var e_9: vec2<f32>;
    var a_11: vec2<f32> = vec2<f32>(540.5f, -750.8f);
    var e_10: vec2<f32>;
    var a_12: vec2<f32> = vec2<f32>(555f, -752.4f);
    var e_11: vec2<f32>;
    var dc_2: f32 = 99f;
    var a_13: vec2<f32> = vec2<f32>(-630.9f, 260.2f);
    var e_12: vec2<f32>;
    var a_14: vec2<f32> = vec2<f32>(-662.3f, 282.8f);
    var e_13: vec2<f32>;
    var a_15: vec2<f32> = vec2<f32>(-747.5f, 365.3f);
    var e_14: vec2<f32>;
    var a_16: vec2<f32> = vec2<f32>(-770.8f, 386.6f);
    var e_15: vec2<f32>;
    var a_17: vec2<f32> = vec2<f32>(-810.9f, 431.8f);
    var e_16: vec2<f32>;
    var a_18: vec2<f32> = vec2<f32>(-831.8f, 460.4f);
    var e_17: vec2<f32>;
    var a_19: vec2<f32> = vec2<f32>(-844.1f, 490.7f);
    var e_18: vec2<f32>;
    var a_20: vec2<f32> = vec2<f32>(-853.3f, 513.4f);
    var e_19: vec2<f32>;
    var grn: f32 = 0f;
    var pt: vec3<f32> = vec3<f32>(0.3f, 0.278f, 0.248f);
    var q3_: vec4<f32>;
    var sg: f32;
    var cn: vec3<f32>;
    var ed: f32;
    var cu: f32;
    var gu: f32;
    var hard: f32;
    var up: f32;
    var pz: f32;
    var pw: f32;
    var pud: f32;
    var roughnessFactor: f32;
    var metalnessFactor: f32;
    var local_10: f32;
    var faceDirection: f32;
    var normal: vec3<f32>;
    var nonPerturbedNormal: vec3<f32>;
    var nf: f32;
    var wn: vec3<f32>;

    reflectedLight.indirectDiffuse = vec3(1f);
    reflectedLight.indirectSpecular = vec3(1f);
    let _e51 = global.U_DE[0];
    let _e55 = global.U_DE[61];
    let _e59 = global.U_DE[61];
    let _e63 = global.U_DE[2];
    let _e67 = mix(_e51.xyz, _e55.xyz, vec3((_e59.w * _e63.w)));
    let _e70 = global.U_DE[0];
    diffuseColor = vec4<f32>(_e67.x, _e67.y, _e67.z, _e70.w);
    let _e79 = global.U_DE[1];
    let _e83 = global.U_DE[62];
    let _e87 = global.U_DE[61];
    let _e91 = global.U_DE[2];
    totalEmissiveRadiance = mix(_e79.xyz, _e83.xyz, vec3((_e87.w * _e91.w)));
    {
        let _e97 = vW;
        P = _e97.xz;
        let _e100 = P;
        let _e105 = P;
        let _e111 = P;
        let _e116 = P;
        if ((((_e100.x > -235.3f) && (_e105.x < -141.3f)) && (_e111.y > 251.7f)) && (_e116.y < 345.2f)) {
            {
                let _e121 = P;
                let _e126 = P;
                let _e132 = P;
                let _e137 = P;
                if ((((_e121.x > -165.4f) && (_e126.x < -141.3f)) && (_e132.y > 251.7f)) && (_e137.y < 278.6f)) {
                    {
                        let _e144 = P;
                        let _e148 = P;
                        let _e153 = P;
                        let _e157 = P;
                        if (((_e144.y < 260f) != (_e148.y < 266.2f)) && (_e153.x < (-165.4f + ((_e157.y - 260f) * 1.387097f)))) {
                            let _e166 = d_1;
                            d_1 = !(_e166);
                        }
                        let _e168 = P;
                        let _e172 = P;
                        let _e177 = P;
                        let _e181 = P;
                        if (((_e168.y < 254.4f) != (_e172.y < 260f)) && (_e177.x < (-161.4f + ((_e181.y - 254.4f) * -0.714286f)))) {
                            let _e191 = d_1;
                            d_1 = !(_e191);
                        }
                        let _e193 = P;
                        let _e197 = P;
                        let _e202 = P;
                        let _e206 = P;
                        if (((_e193.y < 256.9f) != (_e197.y < 254.4f)) && (_e202.x < (-158.1f + ((_e206.y - 256.9f) * 1.32f)))) {
                            let _e215 = d_1;
                            d_1 = !(_e215);
                        }
                        let _e217 = P;
                        let _e221 = P;
                        let _e226 = P;
                        let _e230 = P;
                        if (((_e217.y < 251.7f) != (_e221.y < 256.9f)) && (_e226.x < (-154.4f + ((_e230.y - 251.7f) * -0.711538f)))) {
                            let _e240 = d_1;
                            d_1 = !(_e240);
                        }
                        let _e242 = P;
                        let _e246 = P;
                        let _e251 = P;
                        let _e255 = P;
                        if (((_e242.y < 254.1f) != (_e246.y < 251.7f)) && (_e251.x < (-151.1f + ((_e255.y - 254.1f) * 1.375f)))) {
                            let _e264 = d_1;
                            d_1 = !(_e264);
                        }
                        let _e266 = P;
                        let _e270 = P;
                        let _e275 = P;
                        let _e279 = P;
                        if (((_e266.y < 253.4f) != (_e270.y < 254.1f)) && (_e275.x < (-150.6f + ((_e279.y - 253.4f) * -0.714286f)))) {
                            let _e289 = d_1;
                            d_1 = !(_e289);
                        }
                        let _e291 = P;
                        let _e295 = P;
                        let _e300 = P;
                        let _e304 = P;
                        if (((_e291.y < 256.3f) != (_e295.y < 253.4f)) && (_e300.x < (-146.6f + ((_e304.y - 256.3f) * 1.37931f)))) {
                            let _e313 = d_1;
                            d_1 = !(_e313);
                        }
                        let _e315 = P;
                        let _e319 = P;
                        let _e324 = P;
                        let _e328 = P;
                        if (((_e315.y < 262.4f) != (_e319.y < 256.3f)) && (_e324.x < (-151.2f + ((_e328.y - 262.4f) * -0.754098f)))) {
                            let _e338 = d_1;
                            d_1 = !(_e338);
                        }
                        let _e340 = P;
                        let _e344 = P;
                        let _e349 = P;
                        let _e353 = P;
                        if (((_e340.y < 267f) != (_e344.y < 262.4f)) && (_e349.x < (-145.1f + ((_e353.y - 267f) * 1.326087f)))) {
                            let _e362 = d_1;
                            d_1 = !(_e362);
                        }
                        let _e364 = P;
                        let _e368 = P;
                        let _e373 = P;
                        let _e377 = P;
                        if (((_e364.y < 266.6f) != (_e368.y < 267f)) && (_e373.x < (-144.7f + ((_e377.y - 266.6f) * -1f)))) {
                            let _e387 = d_1;
                            d_1 = !(_e387);
                        }
                        let _e389 = P;
                        let _e393 = P;
                        let _e398 = P;
                        let _e402 = P;
                        if (((_e389.y < 269.2f) != (_e393.y < 266.6f)) && (_e398.x < (-141.3f + ((_e402.y - 269.2f) * 1.307692f)))) {
                            let _e411 = d_1;
                            d_1 = !(_e411);
                        }
                        let _e413 = P;
                        let _e417 = P;
                        let _e422 = P;
                        let _e426 = P;
                        if (((_e413.y < 274.2f) != (_e417.y < 269.2f)) && (_e422.x < (-144.7f + ((_e426.y - 274.2f) * -0.68f)))) {
                            let _e436 = d_1;
                            d_1 = !(_e436);
                        }
                        let _e438 = P;
                        let _e442 = P;
                        let _e447 = P;
                        let _e451 = P;
                        if (((_e438.y < 272.6f) != (_e442.y < 274.2f)) && (_e447.x < (-147f + ((_e451.y - 272.6f) * 1.4375f)))) {
                            let _e460 = d_1;
                            d_1 = !(_e460);
                        }
                        let _e462 = P;
                        let _e466 = P;
                        let _e471 = P;
                        let _e475 = P;
                        if (((_e462.y < 278.6f) != (_e466.y < 272.6f)) && (_e471.x < (-151.6f + ((_e475.y - 278.6f) * -0.766667f)))) {
                            let _e485 = d_1;
                            d_1 = !(_e485);
                        }
                        let _e487 = P;
                        let _e491 = P;
                        let _e496 = P;
                        let _e500 = P;
                        if (((_e487.y < 275.8f) != (_e491.y < 278.6f)) && (_e496.x < (-155.5f + ((_e500.y - 275.8f) * 1.392857f)))) {
                            let _e509 = d_1;
                            d_1 = !(_e509);
                        }
                        let _e511 = P;
                        let _e515 = P;
                        let _e520 = P;
                        let _e524 = P;
                        if (((_e511.y < 274.3f) != (_e515.y < 275.8f)) && (_e520.x < (-154.4f + ((_e524.y - 274.3f) * -0.733333f)))) {
                            let _e534 = d_1;
                            d_1 = !(_e534);
                        }
                        let _e536 = P;
                        let _e540 = P;
                        let _e545 = P;
                        let _e549 = P;
                        if (((_e536.y < 270.4f) != (_e540.y < 274.3f)) && (_e545.x < (-159.9f + ((_e549.y - 270.4f) * 1.410256f)))) {
                            let _e558 = d_1;
                            d_1 = !(_e558);
                        }
                        let _e560 = P;
                        let _e564 = P;
                        let _e569 = P;
                        let _e573 = P;
                        if (((_e560.y < 266.2f) != (_e564.y < 270.4f)) && (_e569.x < (-156.8f + ((_e573.y - 266.2f) * -0.738095f)))) {
                            let _e583 = d_1;
                            d_1 = !(_e583);
                        }
                        let _e585 = d_1;
                        if _e585 {
                            discard;
                        }
                    }
                }
                let _e586 = P;
                let _e591 = P;
                let _e597 = P;
                let _e602 = P;
                if ((((_e586.x > -167.9f) && (_e591.x < -164f)) && (_e597.y > 289.9f)) && (_e602.y < 293.3f)) {
                    {
                        let _e609 = P;
                        let _e613 = P;
                        let _e618 = P;
                        let _e622 = P;
                        if (((_e609.y < 293.3f) != (_e613.y < 292.2f)) && (_e618.x < (-164.8f + ((_e622.y - 293.3f) * -0.727273f)))) {
                            let _e632 = d_2;
                            d_2 = !(_e632);
                        }
                        let _e634 = P;
                        let _e638 = P;
                        let _e643 = P;
                        let _e647 = P;
                        if (((_e634.y < 291f) != (_e638.y < 293.3f)) && (_e643.x < (-167.9f + ((_e647.y - 291f) * 1.347826f)))) {
                            let _e656 = d_2;
                            d_2 = !(_e656);
                        }
                        let _e658 = P;
                        let _e662 = P;
                        let _e667 = P;
                        let _e671 = P;
                        if (((_e658.y < 289.9f) != (_e662.y < 291f)) && (_e667.x < (-167.1f + ((_e671.y - 289.9f) * -0.727273f)))) {
                            let _e681 = d_2;
                            d_2 = !(_e681);
                        }
                        let _e683 = P;
                        let _e687 = P;
                        let _e692 = P;
                        let _e696 = P;
                        if (((_e683.y < 292.2f) != (_e687.y < 289.9f)) && (_e692.x < (-164f + ((_e696.y - 292.2f) * 1.347826f)))) {
                            let _e705 = d_2;
                            d_2 = !(_e705);
                        }
                        let _e707 = d_2;
                        if _e707 {
                            discard;
                        }
                    }
                }
                let _e708 = P;
                let _e713 = P;
                let _e719 = P;
                let _e724 = P;
                if ((((_e708.x > -189.2f) && (_e713.x < -151.6f)) && (_e719.y > 266.9f)) && (_e724.y < 292.2f)) {
                    {
                        let _e731 = P;
                        let _e735 = P;
                        let _e740 = P;
                        let _e744 = P;
                        if (((_e731.y < 284.9f) != (_e735.y < 288f)) && (_e740.x < (-184.4f + ((_e744.y - 284.9f) * 1.354839f)))) {
                            let _e753 = d_3;
                            d_3 = !(_e753);
                        }
                        let _e755 = P;
                        let _e759 = P;
                        let _e764 = P;
                        let _e768 = P;
                        if (((_e755.y < 285.7f) != (_e759.y < 284.9f)) && (_e764.x < (-185f + ((_e768.y - 285.7f) * -0.75f)))) {
                            let _e778 = d_3;
                            d_3 = !(_e778);
                        }
                        let _e780 = P;
                        let _e784 = P;
                        let _e789 = P;
                        let _e793 = P;
                        if (((_e780.y < 282.6f) != (_e784.y < 285.7f)) && (_e789.x < (-189.2f + ((_e793.y - 282.6f) * 1.354839f)))) {
                            let _e802 = d_3;
                            d_3 = !(_e802);
                        }
                        let _e804 = P;
                        let _e808 = P;
                        let _e813 = P;
                        let _e817 = P;
                        if (((_e804.y < 276.4f) != (_e808.y < 282.6f)) && (_e813.x < (-184.5f + ((_e817.y - 276.4f) * -0.758065f)))) {
                            let _e827 = d_3;
                            d_3 = !(_e827);
                        }
                        let _e829 = P;
                        let _e833 = P;
                        let _e838 = P;
                        let _e842 = P;
                        if (((_e829.y < 276.8f) != (_e833.y < 276.4f)) && (_e838.x < (-184.2f + ((_e842.y - 276.8f) * 0.75f)))) {
                            let _e851 = d_3;
                            d_3 = !(_e851);
                        }
                        let _e853 = P;
                        let _e857 = P;
                        let _e862 = P;
                        let _e866 = P;
                        if (((_e853.y < 272.4f) != (_e857.y < 276.8f)) && (_e862.x < (-181f + ((_e866.y - 272.4f) * -0.727273f)))) {
                            let _e876 = d_3;
                            d_3 = !(_e876);
                        }
                        let _e878 = P;
                        let _e882 = P;
                        let _e887 = P;
                        let _e891 = P;
                        if (((_e878.y < 272.8f) != (_e882.y < 272.4f)) && (_e887.x < (-180.5f + ((_e891.y - 272.8f) * 1.25f)))) {
                            let _e900 = d_3;
                            d_3 = !(_e900);
                        }
                        let _e902 = P;
                        let _e906 = P;
                        let _e911 = P;
                        let _e915 = P;
                        if (((_e902.y < 266.9f) != (_e906.y < 272.8f)) && (_e911.x < (-176.3f + ((_e915.y - 266.9f) * -0.711864f)))) {
                            let _e925 = d_3;
                            d_3 = !(_e925);
                        }
                        let _e927 = P;
                        let _e931 = P;
                        let _e936 = P;
                        let _e940 = P;
                        if (((_e927.y < 271.5f) != (_e931.y < 266.9f)) && (_e936.x < (-170.1f + ((_e940.y - 271.5f) * 1.347826f)))) {
                            let _e949 = d_3;
                            d_3 = !(_e949);
                        }
                        let _e951 = P;
                        let _e955 = P;
                        let _e960 = P;
                        let _e964 = P;
                        if (((_e951.y < 272.4f) != (_e955.y < 271.5f)) && (_e960.x < (-170.8f + ((_e964.y - 272.4f) * -0.777778f)))) {
                            let _e974 = d_3;
                            d_3 = !(_e974);
                        }
                        let _e976 = P;
                        let _e980 = P;
                        let _e985 = P;
                        let _e989 = P;
                        if (((_e976.y < 276.8f) != (_e980.y < 272.4f)) && (_e985.x < (-164.7f + ((_e989.y - 276.8f) * 1.386364f)))) {
                            let _e998 = d_3;
                            d_3 = !(_e998);
                        }
                        let _e1000 = P;
                        let _e1004 = P;
                        let _e1009 = P;
                        let _e1013 = P;
                        if (((_e1000.y < 270.4f) != (_e1004.y < 276.8f)) && (_e1009.x < (-159.9f + ((_e1013.y - 270.4f) * -0.75f)))) {
                            let _e1023 = d_3;
                            d_3 = !(_e1023);
                        }
                        let _e1025 = P;
                        let _e1029 = P;
                        let _e1034 = P;
                        let _e1038 = P;
                        if (((_e1025.y < 274.3f) != (_e1029.y < 270.4f)) && (_e1034.x < (-154.4f + ((_e1038.y - 274.3f) * 1.410256f)))) {
                            let _e1047 = d_3;
                            d_3 = !(_e1047);
                        }
                        let _e1049 = P;
                        let _e1053 = P;
                        let _e1058 = P;
                        let _e1062 = P;
                        if (((_e1049.y < 275.8f) != (_e1053.y < 274.3f)) && (_e1058.x < (-155.5f + ((_e1062.y - 275.8f) * -0.733333f)))) {
                            let _e1072 = d_3;
                            d_3 = !(_e1072);
                        }
                        let _e1074 = P;
                        let _e1078 = P;
                        let _e1083 = P;
                        let _e1087 = P;
                        if (((_e1074.y < 278.6f) != (_e1078.y < 275.8f)) && (_e1083.x < (-151.6f + ((_e1087.y - 278.6f) * 1.392857f)))) {
                            let _e1096 = d_3;
                            d_3 = !(_e1096);
                        }
                        let _e1098 = P;
                        let _e1102 = P;
                        let _e1107 = P;
                        let _e1111 = P;
                        if (((_e1098.y < 283.7f) != (_e1102.y < 278.6f)) && (_e1107.x < (-155.4f + ((_e1111.y - 283.7f) * -0.745098f)))) {
                            let _e1121 = d_3;
                            d_3 = !(_e1121);
                        }
                        let _e1123 = P;
                        let _e1127 = P;
                        let _e1132 = P;
                        let _e1136 = P;
                        if (((_e1123.y < 282.7f) != (_e1127.y < 283.7f)) && (_e1132.x < (-156.8f + ((_e1136.y - 282.7f) * 1.4f)))) {
                            let _e1145 = d_3;
                            d_3 = !(_e1145);
                        }
                        let _e1147 = P;
                        let _e1151 = P;
                        let _e1156 = P;
                        let _e1160 = P;
                        if (((_e1147.y < 292.2f) != (_e1151.y < 282.7f)) && (_e1156.x < (-164f + ((_e1160.y - 292.2f) * -0.757895f)))) {
                            let _e1170 = d_3;
                            d_3 = !(_e1170);
                        }
                        let _e1172 = P;
                        let _e1176 = P;
                        let _e1181 = P;
                        let _e1185 = P;
                        if (((_e1172.y < 289.9f) != (_e1176.y < 292.2f)) && (_e1181.x < (-167.1f + ((_e1185.y - 289.9f) * 1.347826f)))) {
                            let _e1194 = d_3;
                            d_3 = !(_e1194);
                        }
                        let _e1196 = P;
                        let _e1200 = P;
                        let _e1205 = P;
                        let _e1209 = P;
                        if (((_e1196.y < 283f) != (_e1200.y < 289.9f)) && (_e1205.x < (-176.6f + ((_e1209.y - 283f) * 1.376812f)))) {
                            let _e1218 = d_3;
                            d_3 = !(_e1218);
                        }
                        let _e1220 = P;
                        let _e1224 = P;
                        let _e1229 = P;
                        let _e1233 = P;
                        if (((_e1220.y < 288f) != (_e1224.y < 283f)) && (_e1229.x < (-180.2f + ((_e1233.y - 288f) * -0.72f)))) {
                            let _e1243 = d_3;
                            d_3 = !(_e1243);
                        }
                        let _e1245 = d_3;
                        if _e1245 {
                            discard;
                        }
                    }
                }
                let _e1246 = P;
                let _e1251 = P;
                let _e1257 = P;
                let _e1262 = P;
                if ((((_e1246.x > -200.4f) && (_e1251.x < -195.7f)) && (_e1257.y > 290.5f)) && (_e1262.y < 294.2f)) {
                    {
                        let _e1269 = P;
                        let _e1273 = P;
                        let _e1278 = P;
                        let _e1282 = P;
                        if (((_e1269.y < 294.2f) != (_e1273.y < 293.4f)) && (_e1278.x < (-196.3f + ((_e1282.y - 294.2f) * -0.75f)))) {
                            let _e1292 = d_4;
                            d_4 = !(_e1292);
                        }
                        let _e1294 = P;
                        let _e1298 = P;
                        let _e1303 = P;
                        let _e1307 = P;
                        if (((_e1294.y < 291.3f) != (_e1298.y < 294.2f)) && (_e1303.x < (-200.4f + ((_e1307.y - 291.3f) * 1.413793f)))) {
                            let _e1316 = d_4;
                            d_4 = !(_e1316);
                        }
                        let _e1318 = P;
                        let _e1322 = P;
                        let _e1327 = P;
                        let _e1331 = P;
                        if (((_e1318.y < 290.5f) != (_e1322.y < 291.3f)) && (_e1327.x < (-199.8f + ((_e1331.y - 290.5f) * -0.75f)))) {
                            let _e1341 = d_4;
                            d_4 = !(_e1341);
                        }
                        let _e1343 = P;
                        let _e1347 = P;
                        let _e1352 = P;
                        let _e1356 = P;
                        if (((_e1343.y < 293.4f) != (_e1347.y < 290.5f)) && (_e1352.x < (-195.7f + ((_e1356.y - 293.4f) * 1.413793f)))) {
                            let _e1365 = d_4;
                            d_4 = !(_e1365);
                        }
                        let _e1367 = d_4;
                        if _e1367 {
                            discard;
                        }
                    }
                }
                let _e1368 = P;
                let _e1373 = P;
                let _e1379 = P;
                let _e1384 = P;
                if ((((_e1368.x > -199.8f) && (_e1373.x < -174.8f)) && (_e1379.y > 282.6f)) && (_e1384.y < 308.4f)) {
                    {
                        let _e1391 = P;
                        let _e1395 = P;
                        let _e1400 = P;
                        let _e1404 = P;
                        if (((_e1391.y < 290.5f) != (_e1395.y < 293.4f)) && (_e1400.x < (-199.8f + ((_e1404.y - 290.5f) * 1.413793f)))) {
                            let _e1413 = d_5;
                            d_5 = !(_e1413);
                        }
                        let _e1415 = P;
                        let _e1419 = P;
                        let _e1424 = P;
                        let _e1428 = P;
                        if (((_e1415.y < 284.4f) != (_e1419.y < 290.5f)) && (_e1424.x < (-195.4f + ((_e1428.y - 284.4f) * -0.721311f)))) {
                            let _e1438 = d_5;
                            d_5 = !(_e1438);
                        }
                        let _e1440 = P;
                        let _e1444 = P;
                        let _e1449 = P;
                        let _e1453 = P;
                        if (((_e1440.y < 286.7f) != (_e1444.y < 284.4f)) && (_e1449.x < (-192.2f + ((_e1453.y - 286.7f) * 1.391304f)))) {
                            let _e1462 = d_5;
                            d_5 = !(_e1462);
                        }
                        let _e1464 = P;
                        let _e1468 = P;
                        let _e1473 = P;
                        let _e1477 = P;
                        if (((_e1464.y < 282.6f) != (_e1468.y < 286.7f)) && (_e1473.x < (-189.2f + ((_e1477.y - 282.6f) * -0.731707f)))) {
                            let _e1487 = d_5;
                            d_5 = !(_e1487);
                        }
                        let _e1489 = P;
                        let _e1493 = P;
                        let _e1498 = P;
                        let _e1502 = P;
                        if (((_e1489.y < 285.7f) != (_e1493.y < 282.6f)) && (_e1498.x < (-185f + ((_e1502.y - 285.7f) * 1.354839f)))) {
                            let _e1511 = d_5;
                            d_5 = !(_e1511);
                        }
                        let _e1513 = P;
                        let _e1517 = P;
                        let _e1522 = P;
                        let _e1526 = P;
                        if (((_e1513.y < 284.9f) != (_e1517.y < 285.7f)) && (_e1522.x < (-184.4f + ((_e1526.y - 284.9f) * -0.75f)))) {
                            let _e1536 = d_5;
                            d_5 = !(_e1536);
                        }
                        let _e1538 = P;
                        let _e1542 = P;
                        let _e1547 = P;
                        let _e1551 = P;
                        if (((_e1538.y < 288f) != (_e1542.y < 284.9f)) && (_e1547.x < (-180.2f + ((_e1551.y - 288f) * 1.354839f)))) {
                            let _e1560 = d_5;
                            d_5 = !(_e1560);
                        }
                        let _e1562 = P;
                        let _e1566 = P;
                        let _e1571 = P;
                        let _e1575 = P;
                        if (((_e1562.y < 293.6f) != (_e1566.y < 288f)) && (_e1571.x < (-184.3f + ((_e1575.y - 293.6f) * -0.732143f)))) {
                            let _e1585 = d_5;
                            d_5 = !(_e1585);
                        }
                        let _e1587 = P;
                        let _e1591 = P;
                        let _e1596 = P;
                        let _e1600 = P;
                        if (((_e1587.y < 298.2f) != (_e1591.y < 293.6f)) && (_e1596.x < (-178.3f + ((_e1600.y - 298.2f) * 1.304348f)))) {
                            let _e1609 = d_5;
                            d_5 = !(_e1609);
                        }
                        let _e1611 = P;
                        let _e1615 = P;
                        let _e1620 = P;
                        let _e1624 = P;
                        if (((_e1611.y < 297.6f) != (_e1615.y < 298.2f)) && (_e1620.x < (-178f + ((_e1624.y - 297.6f) * -0.5f)))) {
                            let _e1634 = d_5;
                            d_5 = !(_e1634);
                        }
                        let _e1636 = P;
                        let _e1640 = P;
                        let _e1645 = P;
                        let _e1649 = P;
                        if (((_e1636.y < 300f) != (_e1640.y < 297.6f)) && (_e1645.x < (-174.8f + ((_e1649.y - 300f) * 1.333333f)))) {
                            let _e1658 = d_5;
                            d_5 = !(_e1658);
                        }
                        let _e1660 = P;
                        let _e1664 = P;
                        let _e1669 = P;
                        let _e1673 = P;
                        if (((_e1660.y < 305f) != (_e1664.y < 300f)) && (_e1669.x < (-178.5f + ((_e1673.y - 305f) * -0.74f)))) {
                            let _e1683 = d_5;
                            d_5 = !(_e1683);
                        }
                        let _e1685 = P;
                        let _e1689 = P;
                        let _e1694 = P;
                        let _e1698 = P;
                        if (((_e1685.y < 303.3f) != (_e1689.y < 305f)) && (_e1694.x < (-181.2f + ((_e1698.y - 303.3f) * 1.588235f)))) {
                            let _e1707 = d_5;
                            d_5 = !(_e1707);
                        }
                        let _e1709 = P;
                        let _e1713 = P;
                        let _e1718 = P;
                        let _e1722 = P;
                        if (((_e1709.y < 308.4f) != (_e1713.y < 303.3f)) && (_e1718.x < (-184.9f + ((_e1722.y - 308.4f) * -0.72549f)))) {
                            let _e1732 = d_5;
                            d_5 = !(_e1732);
                        }
                        let _e1734 = P;
                        let _e1738 = P;
                        let _e1743 = P;
                        let _e1747 = P;
                        if (((_e1734.y < 304.9f) != (_e1738.y < 308.4f)) && (_e1743.x < (-189.7f + ((_e1747.y - 304.9f) * 1.371429f)))) {
                            let _e1756 = d_5;
                            d_5 = !(_e1756);
                        }
                        let _e1758 = P;
                        let _e1762 = P;
                        let _e1767 = P;
                        let _e1771 = P;
                        if (((_e1758.y < 304.3f) != (_e1762.y < 304.9f)) && (_e1767.x < (-189.3f + ((_e1771.y - 304.3f) * -0.666667f)))) {
                            let _e1781 = d_5;
                            d_5 = !(_e1781);
                        }
                        let _e1783 = P;
                        let _e1787 = P;
                        let _e1792 = P;
                        let _e1796 = P;
                        if (((_e1783.y < 300.9f) != (_e1787.y < 304.3f)) && (_e1792.x < (-194f + ((_e1796.y - 300.9f) * 1.382353f)))) {
                            let _e1805 = d_5;
                            d_5 = !(_e1805);
                        }
                        let _e1807 = P;
                        let _e1811 = P;
                        let _e1816 = P;
                        let _e1820 = P;
                        if (((_e1807.y < 296.9f) != (_e1811.y < 300.9f)) && (_e1816.x < (-190.9f + ((_e1820.y - 296.9f) * -0.775f)))) {
                            let _e1830 = d_5;
                            d_5 = !(_e1830);
                        }
                        let _e1832 = P;
                        let _e1836 = P;
                        let _e1841 = P;
                        let _e1845 = P;
                        if (((_e1832.y < 293.4f) != (_e1836.y < 296.9f)) && (_e1841.x < (-195.7f + ((_e1845.y - 293.4f) * 1.371429f)))) {
                            let _e1854 = d_5;
                            d_5 = !(_e1854);
                        }
                        let _e1856 = d_5;
                        if _e1856 {
                            discard;
                        }
                    }
                }
                let _e1857 = P;
                let _e1862 = P;
                let _e1868 = P;
                let _e1873 = P;
                if ((((_e1857.x > -223.5f) && (_e1862.x < -184.9f)) && (_e1868.y > 297.4f)) && (_e1873.y < 323.1f)) {
                    {
                        let _e1880 = P;
                        let _e1884 = P;
                        let _e1889 = P;
                        let _e1893 = P;
                        if (((_e1880.y < 314f) != (_e1884.y < 323.1f)) && (_e1889.x < (-210.5f + ((_e1893.y - 314f) * 1.384615f)))) {
                            let _e1902 = d_6;
                            d_6 = !(_e1902);
                        }
                        let _e1904 = P;
                        let _e1908 = P;
                        let _e1913 = P;
                        let _e1917 = P;
                        if (((_e1904.y < 318.9f) != (_e1908.y < 314f)) && (_e1913.x < (-214.2f + ((_e1917.y - 318.9f) * -0.755102f)))) {
                            let _e1927 = d_6;
                            d_6 = !(_e1927);
                        }
                        let _e1929 = P;
                        let _e1933 = P;
                        let _e1938 = P;
                        let _e1942 = P;
                        if (((_e1929.y < 315.7f) != (_e1933.y < 318.9f)) && (_e1938.x < (-218.7f + ((_e1942.y - 315.7f) * 1.40625f)))) {
                            let _e1951 = d_6;
                            d_6 = !(_e1951);
                        }
                        let _e1953 = P;
                        let _e1957 = P;
                        let _e1962 = P;
                        let _e1966 = P;
                        if (((_e1953.y < 316.6f) != (_e1957.y < 315.7f)) && (_e1962.x < (-219.3f + ((_e1966.y - 316.6f) * -0.666667f)))) {
                            let _e1976 = d_6;
                            d_6 = !(_e1976);
                        }
                        let _e1978 = P;
                        let _e1982 = P;
                        let _e1987 = P;
                        let _e1991 = P;
                        if (((_e1978.y < 313.5f) != (_e1982.y < 316.6f)) && (_e1987.x < (-223.5f + ((_e1991.y - 313.5f) * 1.354839f)))) {
                            let _e2000 = d_6;
                            d_6 = !(_e2000);
                        }
                        let _e2002 = P;
                        let _e2006 = P;
                        let _e2011 = P;
                        let _e2015 = P;
                        if (((_e2002.y < 307.1f) != (_e2006.y < 313.5f)) && (_e2011.x < (-218.9f + ((_e2015.y - 307.1f) * -0.71875f)))) {
                            let _e2025 = d_6;
                            d_6 = !(_e2025);
                        }
                        let _e2027 = P;
                        let _e2031 = P;
                        let _e2036 = P;
                        let _e2040 = P;
                        if (((_e2027.y < 307.4f) != (_e2031.y < 307.1f)) && (_e2036.x < (-218.5f + ((_e2040.y - 307.4f) * 1.333333f)))) {
                            let _e2049 = d_6;
                            d_6 = !(_e2049);
                        }
                        let _e2051 = P;
                        let _e2055 = P;
                        let _e2060 = P;
                        let _e2064 = P;
                        if (((_e2051.y < 302.9f) != (_e2055.y < 307.4f)) && (_e2060.x < (-214.9f + ((_e2064.y - 302.9f) * -0.8f)))) {
                            let _e2074 = d_6;
                            d_6 = !(_e2074);
                        }
                        let _e2076 = P;
                        let _e2080 = P;
                        let _e2085 = P;
                        let _e2089 = P;
                        if (((_e2076.y < 303f) != (_e2080.y < 302.9f)) && (_e2085.x < (-214.6f + ((_e2089.y - 303f) * 3f)))) {
                            let _e2098 = d_6;
                            d_6 = !(_e2098);
                        }
                        let _e2100 = P;
                        let _e2104 = P;
                        let _e2109 = P;
                        let _e2113 = P;
                        if (((_e2100.y < 297.4f) != (_e2104.y < 303f)) && (_e2109.x < (-210.4f + ((_e2113.y - 297.4f) * -0.75f)))) {
                            let _e2123 = d_6;
                            d_6 = !(_e2123);
                        }
                        let _e2125 = P;
                        let _e2129 = P;
                        let _e2134 = P;
                        let _e2138 = P;
                        if (((_e2125.y < 302.3f) != (_e2129.y < 297.4f)) && (_e2134.x < (-204f + ((_e2138.y - 302.3f) * 1.306122f)))) {
                            let _e2147 = d_6;
                            d_6 = !(_e2147);
                        }
                        let _e2149 = P;
                        let _e2153 = P;
                        let _e2158 = P;
                        let _e2162 = P;
                        if (((_e2149.y < 303.4f) != (_e2153.y < 302.3f)) && (_e2158.x < (-204.7f + ((_e2162.y - 303.4f) * -0.636364f)))) {
                            let _e2172 = d_6;
                            d_6 = !(_e2172);
                        }
                        let _e2174 = P;
                        let _e2178 = P;
                        let _e2183 = P;
                        let _e2187 = P;
                        if (((_e2174.y < 307.2f) != (_e2178.y < 303.4f)) && (_e2183.x < (-198.8f + ((_e2187.y - 307.2f) * 1.552632f)))) {
                            let _e2196 = d_6;
                            d_6 = !(_e2196);
                        }
                        let _e2198 = P;
                        let _e2202 = P;
                        let _e2207 = P;
                        let _e2211 = P;
                        if (((_e2198.y < 300.9f) != (_e2202.y < 307.2f)) && (_e2207.x < (-194f + ((_e2211.y - 300.9f) * -0.761905f)))) {
                            let _e2221 = d_6;
                            d_6 = !(_e2221);
                        }
                        let _e2223 = P;
                        let _e2227 = P;
                        let _e2232 = P;
                        let _e2236 = P;
                        if (((_e2223.y < 304.3f) != (_e2227.y < 300.9f)) && (_e2232.x < (-189.3f + ((_e2236.y - 304.3f) * 1.382353f)))) {
                            let _e2245 = d_6;
                            d_6 = !(_e2245);
                        }
                        let _e2247 = P;
                        let _e2251 = P;
                        let _e2256 = P;
                        let _e2260 = P;
                        if (((_e2247.y < 304.9f) != (_e2251.y < 304.3f)) && (_e2256.x < (-189.7f + ((_e2260.y - 304.9f) * -0.666667f)))) {
                            let _e2270 = d_6;
                            d_6 = !(_e2270);
                        }
                        let _e2272 = P;
                        let _e2276 = P;
                        let _e2281 = P;
                        let _e2285 = P;
                        if (((_e2272.y < 308.4f) != (_e2276.y < 304.9f)) && (_e2281.x < (-184.9f + ((_e2285.y - 308.4f) * 1.371429f)))) {
                            let _e2294 = d_6;
                            d_6 = !(_e2294);
                        }
                        let _e2296 = P;
                        let _e2300 = P;
                        let _e2305 = P;
                        let _e2309 = P;
                        if (((_e2296.y < 314.8f) != (_e2300.y < 308.4f)) && (_e2305.x < (-189.5f + ((_e2309.y - 314.8f) * -0.71875f)))) {
                            let _e2319 = d_6;
                            d_6 = !(_e2319);
                        }
                        let _e2321 = P;
                        let _e2325 = P;
                        let _e2330 = P;
                        let _e2334 = P;
                        if (((_e2321.y < 313.6f) != (_e2325.y < 314.8f)) && (_e2330.x < (-191f + ((_e2334.y - 313.6f) * 1.25f)))) {
                            let _e2343 = d_6;
                            d_6 = !(_e2343);
                        }
                        let _e2345 = P;
                        let _e2349 = P;
                        let _e2354 = P;
                        let _e2358 = P;
                        if (((_e2345.y < 323.1f) != (_e2349.y < 313.6f)) && (_e2354.x < (-197.9f + ((_e2358.y - 323.1f) * -0.726316f)))) {
                            let _e2368 = d_6;
                            d_6 = !(_e2368);
                        }
                        let _e2370 = d_6;
                        if _e2370 {
                            discard;
                        }
                    }
                }
                let _e2371 = P;
                let _e2376 = P;
                let _e2382 = P;
                let _e2387 = P;
                if ((((_e2371.x > -234.6f) && (_e2376.x < -209.1f)) && (_e2382.y > 313.5f)) && (_e2387.y < 345.2f)) {
                    {
                        let _e2394 = P;
                        let _e2398 = P;
                        let _e2403 = P;
                        let _e2407 = P;
                        if (((_e2394.y < 336.7f) != (_e2398.y < 340.1f)) && (_e2403.x < (-234.6f + ((_e2407.y - 336.7f) * 1.323529f)))) {
                            let _e2416 = d_7;
                            d_7 = !(_e2416);
                        }
                        let _e2418 = P;
                        let _e2422 = P;
                        let _e2427 = P;
                        let _e2431 = P;
                        if (((_e2418.y < 332.2f) != (_e2422.y < 336.7f)) && (_e2427.x < (-231.4f + ((_e2431.y - 332.2f) * -0.711111f)))) {
                            let _e2441 = d_7;
                            d_7 = !(_e2441);
                        }
                        let _e2443 = P;
                        let _e2447 = P;
                        let _e2452 = P;
                        let _e2456 = P;
                        if (((_e2443.y < 333.4f) != (_e2447.y < 332.2f)) && (_e2452.x < (-229.8f + ((_e2456.y - 333.4f) * 1.333333f)))) {
                            let _e2465 = d_7;
                            d_7 = !(_e2465);
                        }
                        let _e2467 = P;
                        let _e2471 = P;
                        let _e2476 = P;
                        let _e2480 = P;
                        if (((_e2467.y < 327.4f) != (_e2471.y < 333.4f)) && (_e2476.x < (-225.2f + ((_e2480.y - 327.4f) * -0.766667f)))) {
                            let _e2490 = d_7;
                            d_7 = !(_e2490);
                        }
                        let _e2492 = P;
                        let _e2496 = P;
                        let _e2501 = P;
                        let _e2505 = P;
                        if (((_e2492.y < 324.1f) != (_e2496.y < 327.4f)) && (_e2501.x < (-229.7f + ((_e2505.y - 324.1f) * 1.363636f)))) {
                            let _e2514 = d_7;
                            d_7 = !(_e2514);
                        }
                        let _e2516 = P;
                        let _e2520 = P;
                        let _e2525 = P;
                        let _e2529 = P;
                        if (((_e2516.y < 321f) != (_e2520.y < 324.1f)) && (_e2525.x < (-233.8f + ((_e2529.y - 321f) * 1.322581f)))) {
                            let _e2538 = d_7;
                            d_7 = !(_e2538);
                        }
                        let _e2540 = P;
                        let _e2544 = P;
                        let _e2549 = P;
                        let _e2553 = P;
                        if (((_e2540.y < 315f) != (_e2544.y < 321f)) && (_e2549.x < (-229.5f + ((_e2553.y - 315f) * -0.716667f)))) {
                            let _e2563 = d_7;
                            d_7 = !(_e2563);
                        }
                        let _e2565 = P;
                        let _e2569 = P;
                        let _e2574 = P;
                        let _e2578 = P;
                        if (((_e2565.y < 317.4f) != (_e2569.y < 315f)) && (_e2574.x < (-226.3f + ((_e2578.y - 317.4f) * 1.333333f)))) {
                            let _e2587 = d_7;
                            d_7 = !(_e2587);
                        }
                        let _e2589 = P;
                        let _e2593 = P;
                        let _e2598 = P;
                        let _e2602 = P;
                        if (((_e2589.y < 313.5f) != (_e2593.y < 317.4f)) && (_e2598.x < (-223.5f + ((_e2602.y - 313.5f) * -0.717949f)))) {
                            let _e2612 = d_7;
                            d_7 = !(_e2612);
                        }
                        let _e2614 = P;
                        let _e2618 = P;
                        let _e2623 = P;
                        let _e2627 = P;
                        if (((_e2614.y < 316.6f) != (_e2618.y < 313.5f)) && (_e2623.x < (-219.3f + ((_e2627.y - 316.6f) * 1.354839f)))) {
                            let _e2636 = d_7;
                            d_7 = !(_e2636);
                        }
                        let _e2638 = P;
                        let _e2642 = P;
                        let _e2647 = P;
                        let _e2651 = P;
                        if (((_e2638.y < 315.7f) != (_e2642.y < 316.6f)) && (_e2647.x < (-218.7f + ((_e2651.y - 315.7f) * -0.666667f)))) {
                            let _e2661 = d_7;
                            d_7 = !(_e2661);
                        }
                        let _e2663 = P;
                        let _e2667 = P;
                        let _e2672 = P;
                        let _e2676 = P;
                        if (((_e2663.y < 318.9f) != (_e2667.y < 315.7f)) && (_e2672.x < (-214.2f + ((_e2676.y - 318.9f) * 1.40625f)))) {
                            let _e2685 = d_7;
                            d_7 = !(_e2685);
                        }
                        let _e2687 = P;
                        let _e2691 = P;
                        let _e2696 = P;
                        let _e2700 = P;
                        if (((_e2687.y < 324.6f) != (_e2691.y < 318.9f)) && (_e2696.x < (-218.5f + ((_e2700.y - 324.6f) * -0.754386f)))) {
                            let _e2710 = d_7;
                            d_7 = !(_e2710);
                        }
                        let _e2712 = P;
                        let _e2716 = P;
                        let _e2721 = P;
                        let _e2725 = P;
                        if (((_e2712.y < 328.9f) != (_e2716.y < 324.6f)) && (_e2721.x < (-212.5f + ((_e2725.y - 328.9f) * 1.395349f)))) {
                            let _e2734 = d_7;
                            d_7 = !(_e2734);
                        }
                        let _e2736 = P;
                        let _e2740 = P;
                        let _e2745 = P;
                        let _e2749 = P;
                        if (((_e2736.y < 328.4f) != (_e2740.y < 328.9f)) && (_e2745.x < (-212.2f + ((_e2749.y - 328.4f) * -0.6f)))) {
                            let _e2759 = d_7;
                            d_7 = !(_e2759);
                        }
                        let _e2761 = P;
                        let _e2765 = P;
                        let _e2770 = P;
                        let _e2774 = P;
                        if (((_e2761.y < 330.8f) != (_e2765.y < 328.4f)) && (_e2770.x < (-209.1f + ((_e2774.y - 330.8f) * 1.291667f)))) {
                            let _e2783 = d_7;
                            d_7 = !(_e2783);
                        }
                        let _e2785 = P;
                        let _e2789 = P;
                        let _e2794 = P;
                        let _e2798 = P;
                        if (((_e2785.y < 335.9f) != (_e2789.y < 330.8f)) && (_e2794.x < (-212.8f + ((_e2798.y - 335.9f) * -0.72549f)))) {
                            let _e2808 = d_7;
                            d_7 = !(_e2808);
                        }
                        let _e2810 = P;
                        let _e2814 = P;
                        let _e2819 = P;
                        let _e2823 = P;
                        if (((_e2810.y < 334f) != (_e2814.y < 335.9f)) && (_e2819.x < (-215.5f + ((_e2823.y - 334f) * 1.421053f)))) {
                            let _e2832 = d_7;
                            d_7 = !(_e2832);
                        }
                        let _e2834 = P;
                        let _e2838 = P;
                        let _e2843 = P;
                        let _e2847 = P;
                        if (((_e2834.y < 345.2f) != (_e2838.y < 334f)) && (_e2843.x < (-223.3f + ((_e2847.y - 345.2f) * -0.696429f)))) {
                            let _e2857 = d_7;
                            d_7 = !(_e2857);
                        }
                        let _e2859 = P;
                        let _e2863 = P;
                        let _e2868 = P;
                        let _e2872 = P;
                        if (((_e2859.y < 340.1f) != (_e2863.y < 345.2f)) && (_e2868.x < (-230.1f + ((_e2872.y - 340.1f) * 1.333333f)))) {
                            let _e2881 = d_7;
                            d_7 = !(_e2881);
                        }
                        let _e2883 = d_7;
                        if _e2883 {
                            discard;
                        }
                    }
                }
                let _e2884 = P;
                let _e2889 = P;
                let _e2895 = P;
                let _e2900 = P;
                if ((((_e2884.x > -235.3f) && (_e2889.x < -230.1f)) && (_e2895.y > 336.7f)) && (_e2900.y < 341.1f)) {
                    {
                        let _e2907 = P;
                        let _e2911 = P;
                        let _e2916 = P;
                        let _e2920 = P;
                        if (((_e2907.y < 341.1f) != (_e2911.y < 340.1f)) && (_e2916.x < (-231f + ((_e2920.y - 341.1f) * -0.9f)))) {
                            let _e2930 = d_8;
                            d_8 = !(_e2930);
                        }
                        let _e2932 = P;
                        let _e2936 = P;
                        let _e2941 = P;
                        let _e2945 = P;
                        if (((_e2932.y < 337.8f) != (_e2936.y < 341.1f)) && (_e2941.x < (-235.3f + ((_e2945.y - 337.8f) * 1.30303f)))) {
                            let _e2954 = d_8;
                            d_8 = !(_e2954);
                        }
                        let _e2956 = P;
                        let _e2960 = P;
                        let _e2965 = P;
                        let _e2969 = P;
                        if (((_e2956.y < 336.7f) != (_e2960.y < 337.8f)) && (_e2965.x < (-234.6f + ((_e2969.y - 336.7f) * -0.636364f)))) {
                            let _e2979 = d_8;
                            d_8 = !(_e2979);
                        }
                        let _e2981 = P;
                        let _e2985 = P;
                        let _e2990 = P;
                        let _e2994 = P;
                        if (((_e2981.y < 340.1f) != (_e2985.y < 336.7f)) && (_e2990.x < (-230.1f + ((_e2994.y - 340.1f) * 1.323529f)))) {
                            let _e3003 = d_8;
                            d_8 = !(_e3003);
                        }
                        let _e3005 = d_8;
                        if _e3005 {
                            discard;
                        }
                    }
                }
                let _e3006 = P;
                let _e3011 = P;
                let _e3017 = P;
                let _e3022 = P;
                if ((((_e3006.x > -234.7f) && (_e3011.x < -229.7f)) && (_e3017.y > 321f)) && (_e3022.y < 325.2f)) {
                    {
                        let _e3029 = P;
                        let _e3033 = P;
                        let _e3038 = P;
                        let _e3042 = P;
                        if (((_e3029.y < 325.2f) != (_e3033.y < 324.1f)) && (_e3038.x < (-230.7f + ((_e3042.y - 325.2f) * -0.909091f)))) {
                            let _e3052 = d_9;
                            d_9 = !(_e3052);
                        }
                        let _e3054 = P;
                        let _e3058 = P;
                        let _e3063 = P;
                        let _e3067 = P;
                        if (((_e3054.y < 322.3f) != (_e3058.y < 325.2f)) && (_e3063.x < (-234.7f + ((_e3067.y - 322.3f) * 1.37931f)))) {
                            let _e3076 = d_9;
                            d_9 = !(_e3076);
                        }
                        let _e3078 = P;
                        let _e3082 = P;
                        let _e3087 = P;
                        let _e3091 = P;
                        if (((_e3078.y < 321f) != (_e3082.y < 322.3f)) && (_e3087.x < (-233.8f + ((_e3091.y - 321f) * -0.692308f)))) {
                            let _e3101 = d_9;
                            d_9 = !(_e3101);
                        }
                        let _e3103 = P;
                        let _e3107 = P;
                        let _e3112 = P;
                        let _e3116 = P;
                        if (((_e3103.y < 324.1f) != (_e3107.y < 321f)) && (_e3112.x < (-229.7f + ((_e3116.y - 324.1f) * 1.322581f)))) {
                            let _e3125 = d_9;
                            d_9 = !(_e3125);
                        }
                        let _e3127 = d_9;
                        if _e3127 {
                            discard;
                        }
                    }
                }
            }
        }
    }
    let _e3128 = vW;
    let _e3140 = textureSample(tx_tHave, SN, ((_e3128.xz - vec2<f32>(-3600f, -2400f)) / vec2<f32>(6400f, 5200f)));
    if (_e3140.x > 0.5f) {
        discard;
    }
    let _e3144 = vMapUv;
    let _e3145 = textureSample(tx_map, SC, _e3144);
    kr = _e3145.xyz;
    let _e3148 = vMapUv;
    let _e3150 = fwidth(_e3148.x);
    e_1 = clamp((_e3150 * 600f), 0.02f, 0.4f);
    let _e3160 = e_1;
    let _e3167 = e_1;
    let _e3171 = kr;
    k_2 = smoothstep(vec3((0.4f - (_e3160 * 0.4f))), vec3((0.6f + (_e3167 * 0.4f))), _e3171);
    let _e3177 = k_2;
    i_4 = (vec3(1f) - _e3177);
    let _e3181 = vW;
    p_11 = _e3181.xz;
    let _e3184 = p_11;
    let _e3187 = textureSample(tx_tNoise, SR, (_e3184 * 0.0125f));
    a_2 = _e3187;
    let _e3189 = p_11;
    let _e3192 = textureSample(tx_tNoise, SR, (_e3189 * 0.11f));
    b_2 = _e3192;
    let _e3194 = p_11;
    let _e3197 = textureSample(tx_tNoise, SR, (_e3194 * 0.9f));
    c_3 = _e3197;
    let _e3201 = b_2;
    let _e3205 = a_2;
    mx = smoothstep(0.4f, 0.62f, ((_e3201.y * 0.6f) + (_e3205.x * 0.4f)));
    let _e3212 = i_4;
    let _e3214 = i_4;
    let _e3217 = i_4;
    wSoil = ((_e3212.x * _e3214.y) * _e3217.z);
    let _e3221 = k_2;
    let _e3223 = i_4;
    let _e3226 = i_4;
    wRoad = ((_e3221.x * _e3223.y) * _e3226.z);
    let _e3230 = i_4;
    let _e3232 = k_2;
    let _e3235 = i_4;
    wPave = ((_e3230.x * _e3232.y) * _e3235.z);
    let _e3239 = i_4;
    let _e3241 = i_4;
    let _e3244 = k_2;
    wGrass = ((_e3239.x * _e3241.y) * _e3244.z);
    let _e3248 = k_2;
    let _e3250 = k_2;
    let _e3253 = i_4;
    wLine = ((_e3248.x * _e3250.y) * _e3253.z);
    let _e3257 = k_2;
    let _e3259 = i_4;
    let _e3262 = k_2;
    wBike = ((_e3257.x * _e3259.y) * _e3262.z);
    let _e3266 = i_4;
    let _e3268 = k_2;
    let _e3271 = k_2;
    wSand = ((_e3266.x * _e3268.y) * _e3271.z);
    let _e3275 = k_2;
    let _e3277 = k_2;
    let _e3280 = k_2;
    wStone = ((_e3275.x * _e3277.y) * _e3280.z);
    let _e3284 = p_11;
    let _e3295 = textureSample(tx_tCamC, SC, ((_e3284 - vec2<f32>(-3600f, -2400f)) / vec2<f32>(6400f, 5200f)));
    cc_2 = _e3295;
    let _e3299 = cc_2;
    kc = smoothstep(0.15f, 0.85f, _e3299.w);
    let _e3303 = wSoil;
    let _e3304 = wGrass;
    let _e3306 = kc;
    wCam = ((_e3303 + _e3304) * _e3306);
    let _e3309 = wSoil;
    let _e3311 = kc;
    wSoil = (_e3309 * (1f - _e3311));
    let _e3314 = wGrass;
    let _e3316 = kc;
    wGrass = (_e3314 * (1f - _e3316));
    let _e3321 = a_2;
    let _e3325 = b_2;
    dry = smoothstep(0.36f, 0.7f, ((_e3321.x * 0.7f) + (_e3325.y * 0.3f)));
    let _e3337 = p_11;
    let _e3341 = p_11;
    let _e3346 = p_11;
    let _e3352 = p_11;
    if ((((_e3337.x > 398f) && (_e3341.x < 745.2f)) && (_e3346.y > -757.4f)) && (_e3352.y < -364f)) {
        {
            {
                let _e3369 = a_3;
                e_2 = (vec2<f32>(411.3f, -388.1f) - _e3369);
                let _e3372 = dc_1;
                let _e3373 = p_11;
                let _e3374 = a_3;
                let _e3376 = e_2;
                let _e3377 = p_11;
                let _e3378 = a_3;
                let _e3380 = e_2;
                let _e3382 = e_2;
                let _e3383 = e_2;
                dc_1 = min(_e3372, length(((_e3373 - _e3374) - (_e3376 * clamp((dot((_e3377 - _e3378), _e3380) / dot(_e3382, _e3383)), 0f, 1f)))));
            }
            {
                let _e3402 = a_4;
                e_3 = (vec2<f32>(430.2f, -424.5f) - _e3402);
                let _e3405 = dc_1;
                let _e3406 = p_11;
                let _e3407 = a_4;
                let _e3409 = e_3;
                let _e3410 = p_11;
                let _e3411 = a_4;
                let _e3413 = e_3;
                let _e3415 = e_3;
                let _e3416 = e_3;
                dc_1 = min(_e3405, length(((_e3406 - _e3407) - (_e3409 * clamp((dot((_e3410 - _e3411), _e3413) / dot(_e3415, _e3416)), 0f, 1f)))));
            }
            {
                let _e3435 = a_5;
                e_4 = (vec2<f32>(436.8f, -439.6f) - _e3435);
                let _e3438 = dc_1;
                let _e3439 = p_11;
                let _e3440 = a_5;
                let _e3442 = e_4;
                let _e3443 = p_11;
                let _e3444 = a_5;
                let _e3446 = e_4;
                let _e3448 = e_4;
                let _e3449 = e_4;
                dc_1 = min(_e3438, length(((_e3439 - _e3440) - (_e3442 * clamp((dot((_e3443 - _e3444), _e3446) / dot(_e3448, _e3449)), 0f, 1f)))));
            }
            {
                let _e3468 = a_6;
                e_5 = (vec2<f32>(453.3f, -528f) - _e3468);
                let _e3471 = dc_1;
                let _e3472 = p_11;
                let _e3473 = a_6;
                let _e3475 = e_5;
                let _e3476 = p_11;
                let _e3477 = a_6;
                let _e3479 = e_5;
                let _e3481 = e_5;
                let _e3482 = e_5;
                dc_1 = min(_e3471, length(((_e3472 - _e3473) - (_e3475 * clamp((dot((_e3476 - _e3477), _e3479) / dot(_e3481, _e3482)), 0f, 1f)))));
            }
            {
                let _e3501 = a_7;
                e_6 = (vec2<f32>(518.7f, -678.5f) - _e3501);
                let _e3504 = dc_1;
                let _e3505 = p_11;
                let _e3506 = a_7;
                let _e3508 = e_6;
                let _e3509 = p_11;
                let _e3510 = a_7;
                let _e3512 = e_6;
                let _e3514 = e_6;
                let _e3515 = e_6;
                dc_1 = min(_e3504, length(((_e3505 - _e3506) - (_e3508 * clamp((dot((_e3509 - _e3510), _e3512) / dot(_e3514, _e3515)), 0f, 1f)))));
            }
            {
                let _e3534 = a_8;
                e_7 = (vec2<f32>(524.3f, -723.9f) - _e3534);
                let _e3537 = dc_1;
                let _e3538 = p_11;
                let _e3539 = a_8;
                let _e3541 = e_7;
                let _e3542 = p_11;
                let _e3543 = a_8;
                let _e3545 = e_7;
                let _e3547 = e_7;
                let _e3548 = e_7;
                dc_1 = min(_e3537, length(((_e3538 - _e3539) - (_e3541 * clamp((dot((_e3542 - _e3543), _e3545) / dot(_e3547, _e3548)), 0f, 1f)))));
            }
            {
                let _e3567 = a_9;
                e_8 = (vec2<f32>(530.2f, -741.3f) - _e3567);
                let _e3570 = dc_1;
                let _e3571 = p_11;
                let _e3572 = a_9;
                let _e3574 = e_8;
                let _e3575 = p_11;
                let _e3576 = a_9;
                let _e3578 = e_8;
                let _e3580 = e_8;
                let _e3581 = e_8;
                dc_1 = min(_e3570, length(((_e3571 - _e3572) - (_e3574 * clamp((dot((_e3575 - _e3576), _e3578) / dot(_e3580, _e3581)), 0f, 1f)))));
            }
            {
                let _e3600 = a_10;
                e_9 = (vec2<f32>(540.5f, -750.8f) - _e3600);
                let _e3603 = dc_1;
                let _e3604 = p_11;
                let _e3605 = a_10;
                let _e3607 = e_9;
                let _e3608 = p_11;
                let _e3609 = a_10;
                let _e3611 = e_9;
                let _e3613 = e_9;
                let _e3614 = e_9;
                dc_1 = min(_e3603, length(((_e3604 - _e3605) - (_e3607 * clamp((dot((_e3608 - _e3609), _e3611) / dot(_e3613, _e3614)), 0f, 1f)))));
            }
            {
                let _e3633 = a_11;
                e_10 = (vec2<f32>(555f, -752.4f) - _e3633);
                let _e3636 = dc_1;
                let _e3637 = p_11;
                let _e3638 = a_11;
                let _e3640 = e_10;
                let _e3641 = p_11;
                let _e3642 = a_11;
                let _e3644 = e_10;
                let _e3646 = e_10;
                let _e3647 = e_10;
                dc_1 = min(_e3636, length(((_e3637 - _e3638) - (_e3640 * clamp((dot((_e3641 - _e3642), _e3644) / dot(_e3646, _e3647)), 0f, 1f)))));
            }
            {
                let _e3666 = a_12;
                e_11 = (vec2<f32>(740.2f, -696.2f) - _e3666);
                let _e3669 = dc_1;
                let _e3670 = p_11;
                let _e3671 = a_12;
                let _e3673 = e_11;
                let _e3674 = p_11;
                let _e3675 = a_12;
                let _e3677 = e_11;
                let _e3679 = e_11;
                let _e3680 = e_11;
                dc_1 = min(_e3669, length(((_e3670 - _e3671) - (_e3673 * clamp((dot((_e3674 - _e3675), _e3677) / dot(_e3679, _e3680)), 0f, 1f)))));
            }
            let _e3690 = cla_1;
            let _e3698 = dc_1;
            cla_1 = mix(_e3690, vec3<f32>(1.58f, 1.53f, 1.42f), vec3((1f - smoothstep(2.5f, 3.3f, _e3698))));
        }
    }
    let _e3703 = p_11;
    let _e3708 = p_11;
    let _e3714 = p_11;
    let _e3719 = p_11;
    if ((((_e3703.x > -864.6f) && (_e3708.x < -626.4f)) && (_e3714.y > 255.7f)) && (_e3719.y < 528.1f)) {
        {
            {
                let _e3735 = a_13;
                e_12 = (vec2<f32>(-662.3f, 282.8f) - _e3735);
                let _e3738 = dc_2;
                let _e3739 = p_11;
                let _e3740 = a_13;
                let _e3742 = e_12;
                let _e3743 = p_11;
                let _e3744 = a_13;
                let _e3746 = e_12;
                let _e3748 = e_12;
                let _e3749 = e_12;
                dc_2 = min(_e3738, length(((_e3739 - _e3740) - (_e3742 * clamp((dot((_e3743 - _e3744), _e3746) / dot(_e3748, _e3749)), 0f, 1f)))));
            }
            {
                let _e3768 = a_14;
                e_13 = (vec2<f32>(-747.5f, 365.3f) - _e3768);
                let _e3771 = dc_2;
                let _e3772 = p_11;
                let _e3773 = a_14;
                let _e3775 = e_13;
                let _e3776 = p_11;
                let _e3777 = a_14;
                let _e3779 = e_13;
                let _e3781 = e_13;
                let _e3782 = e_13;
                dc_2 = min(_e3771, length(((_e3772 - _e3773) - (_e3775 * clamp((dot((_e3776 - _e3777), _e3779) / dot(_e3781, _e3782)), 0f, 1f)))));
            }
            {
                let _e3801 = a_15;
                e_14 = (vec2<f32>(-770.8f, 386.6f) - _e3801);
                let _e3804 = dc_2;
                let _e3805 = p_11;
                let _e3806 = a_15;
                let _e3808 = e_14;
                let _e3809 = p_11;
                let _e3810 = a_15;
                let _e3812 = e_14;
                let _e3814 = e_14;
                let _e3815 = e_14;
                dc_2 = min(_e3804, length(((_e3805 - _e3806) - (_e3808 * clamp((dot((_e3809 - _e3810), _e3812) / dot(_e3814, _e3815)), 0f, 1f)))));
            }
            {
                let _e3834 = a_16;
                e_15 = (vec2<f32>(-810.9f, 431.8f) - _e3834);
                let _e3837 = dc_2;
                let _e3838 = p_11;
                let _e3839 = a_16;
                let _e3841 = e_15;
                let _e3842 = p_11;
                let _e3843 = a_16;
                let _e3845 = e_15;
                let _e3847 = e_15;
                let _e3848 = e_15;
                dc_2 = min(_e3837, length(((_e3838 - _e3839) - (_e3841 * clamp((dot((_e3842 - _e3843), _e3845) / dot(_e3847, _e3848)), 0f, 1f)))));
            }
            {
                let _e3867 = a_17;
                e_16 = (vec2<f32>(-831.8f, 460.4f) - _e3867);
                let _e3870 = dc_2;
                let _e3871 = p_11;
                let _e3872 = a_17;
                let _e3874 = e_16;
                let _e3875 = p_11;
                let _e3876 = a_17;
                let _e3878 = e_16;
                let _e3880 = e_16;
                let _e3881 = e_16;
                dc_2 = min(_e3870, length(((_e3871 - _e3872) - (_e3874 * clamp((dot((_e3875 - _e3876), _e3878) / dot(_e3880, _e3881)), 0f, 1f)))));
            }
            {
                let _e3900 = a_18;
                e_17 = (vec2<f32>(-844.1f, 490.7f) - _e3900);
                let _e3903 = dc_2;
                let _e3904 = p_11;
                let _e3905 = a_18;
                let _e3907 = e_17;
                let _e3908 = p_11;
                let _e3909 = a_18;
                let _e3911 = e_17;
                let _e3913 = e_17;
                let _e3914 = e_17;
                dc_2 = min(_e3903, length(((_e3904 - _e3905) - (_e3907 * clamp((dot((_e3908 - _e3909), _e3911) / dot(_e3913, _e3914)), 0f, 1f)))));
            }
            {
                let _e3933 = a_19;
                e_18 = (vec2<f32>(-853.3f, 513.4f) - _e3933);
                let _e3936 = dc_2;
                let _e3937 = p_11;
                let _e3938 = a_19;
                let _e3940 = e_18;
                let _e3941 = p_11;
                let _e3942 = a_19;
                let _e3944 = e_18;
                let _e3946 = e_18;
                let _e3947 = e_18;
                dc_2 = min(_e3936, length(((_e3937 - _e3938) - (_e3940 * clamp((dot((_e3941 - _e3942), _e3944) / dot(_e3946, _e3947)), 0f, 1f)))));
            }
            {
                let _e3966 = a_20;
                e_19 = (vec2<f32>(-860.1f, 523.6f) - _e3966);
                let _e3969 = dc_2;
                let _e3970 = p_11;
                let _e3971 = a_20;
                let _e3973 = e_19;
                let _e3974 = p_11;
                let _e3975 = a_20;
                let _e3977 = e_19;
                let _e3979 = e_19;
                let _e3980 = e_19;
                dc_2 = min(_e3969, length(((_e3970 - _e3971) - (_e3973 * clamp((dot((_e3974 - _e3975), _e3977) / dot(_e3979, _e3980)), 0f, 1f)))));
            }
            let _e3990 = cla_1;
            let _e3998 = dc_2;
            cla_1 = mix(_e3990, vec3<f32>(1.58f, 1.53f, 1.42f), vec3((1f - smoothstep(2.3f, 3f, _e3998))));
        }
    }
    let _e4003 = cla_1;
    let _e4004 = cla_1;
    let _e4010 = vTo;
    let _e4018 = vTo;
    cla_1 = max((_e4003 - vec3(step(_e4004.x, 1.01f))), (vec3(_e4010) * mix(vec3(1f), vec3<f32>(1.05f, 1f, 0.92f), vec3(clamp(((_e4018 * 1.6f) - 1.2f), 0f, 1f)))));
    let _e4031 = wRoad;
    let _e4037 = cla_1;
    let _e4041 = b_2;
    let _e4050 = a_2;
    let _e4057 = mx;
    lay(0i, _e4031, 2.6f, (((vec3<f32>(0.078f, 0.078f, 0.08f) * _e4037) * (0.82f + (0.4f * _e4041.x))) * (1f - (0.22f * smoothstep(0.55f, 0.63f, _e4050.y)))), 1f, _e4057);
    let _e4059 = wLine;
    let _e4069 = c_3;
    lay(0i, _e4059, 2.6f, (vec3<f32>(0.52f, 0.52f, 0.5f) * (0.7f + (0.5f * smoothstep(0.25f, 0.55f, _e4069.y)))), 0f, 0f);
    let _e4077 = p_11;
    if (distance(_e4077, vec2<f32>(728f, -134f)) < 67f) {
        {
            let _e4085 = wStone;
            let _e4086 = wPave;
            wStone = (_e4085 + _e4086);
            wPave = 0f;
        }
    }
    let _e4089 = p_11;
    if (distance(_e4089, vec2<f32>(-1024f, 535f)) < 30f) {
        {
            let _e4097 = wStone;
            let _e4098 = wPave;
            wStone = (_e4097 + _e4098);
            wPave = 0f;
        }
    }
    let _e4101 = p_11;
    if (distance(_e4101, vec2<f32>(219.1f, -38.6f)) < 42f) {
        {
            let _e4109 = wStone;
            let _e4110 = wPave;
            wStone = (_e4109 + _e4110);
            wPave = 0f;
        }
    }
    let _e4113 = p_11;
    if (distance(_e4113, vec2<f32>(-60f, 112f)) < 110f) {
        {
            let _e4121 = wStone;
            let _e4122 = wPave;
            wStone = (_e4121 + _e4122);
            wPave = 0f;
        }
    }
    let _e4125 = p_11;
    if (distance(_e4125, vec2<f32>(175f, 37.9f)) < 24f) {
        {
            let _e4132 = wStone;
            let _e4133 = wPave;
            wStone = (_e4132 + _e4133);
            wPave = 0f;
        }
    }
    let _e4137 = wPave;
    let _e4145 = b_2;
    lay(1i, _e4137, 2.4f, (vec3<f32>(0.235f, 0.22f, 0.2f) * (0.8f + (0.4f * _e4145.x))), 0f, 0f);
    let _e4160 = wStone;
    let _e4162 = grn;
    let _e4166 = pt;
    let _e4169 = b_2;
    lay(5i, (_e4160 * (1f - _e4162)), 3.2f, (_e4166 * (0.82f + (0.36f * _e4169.x))), 0f, 0f);
    let _e4176 = grn;
    if (_e4176 > 0.5f) {
        {
            let _e4179 = p_11;
            let _e4182 = textureSample(tx_tNoise, SR, (_e4179 * 7.3f));
            q3_ = _e4182;
            let _e4184 = gA;
            let _e4185 = pt;
            let _e4188 = q3_;
            let _e4193 = wStone;
            gA = (_e4184 + ((_e4185 * (0.9f + (0.2f * _e4188.z))) * _e4193));
            let _e4196 = gB;
            let _e4197 = q3_;
            let _e4208 = p_11;
            let _e4210 = fwidth(_e4208.x);
            let _e4211 = p_11;
            let _e4213 = fwidth(_e4211.y);
            let _e4217 = ((-((_e4197.xy - vec2(0.5f))) * 0.07f) * (1f - smoothstep(0.02f, 0.1f, (_e4210 + _e4213))));
            let _e4222 = wStone;
            gB = (_e4196 + (vec3<f32>(_e4217.x, _e4217.y, 0.7f) * _e4222));
        }
    }
    let _e4226 = wGrass;
    let _e4228 = dry;
    let _e4240 = b_2;
    let _e4246 = a_2;
    let _e4252 = mx;
    lay(2i, (_e4226 * (1f - _e4228)), 2.3f, (mix(vec3<f32>(0.054f, 0.08f, 0.026f), vec3<f32>(0.084f, 0.106f, 0.038f), vec3(_e4240.x)) * (0.8f + (0.4f * _e4246.y))), 1f, _e4252);
    let _e4254 = wGrass;
    let _e4255 = dry;
    let _e4264 = a_2;
    let _e4270 = mx;
    lay(3i, (_e4254 * _e4255), 1.9f, (vec3<f32>(0.128f, 0.118f, 0.066f) * (0.8f + (0.4f * _e4264.y))), 1f, _e4270);
    let _e4272 = wBike;
    lay(4i, _e4272, 2f, vec3<f32>(0.245f, 0.08f, 0.058f), 0f, 0f);
    let _e4281 = wSand;
    let _e4289 = b_2;
    let _e4295 = mx;
    lay(4i, _e4281, 2.4f, (vec3<f32>(0.345f, 0.262f, 0.165f) * (0.82f + (0.36f * _e4289.y))), 1f, _e4295);
    let _e4298 = a_2;
    let _e4302 = b_2;
    sg = smoothstep(0.44f, 0.6f, ((_e4298.x * 0.6f) + (_e4302.y * 0.4f)));
    let _e4310 = wSoil;
    let _e4312 = sg;
    let _e4321 = mx;
    lay(6i, (_e4310 * (1f - _e4312)), 2.6f, vec3<f32>(0.185f, 0.142f, 0.092f), 1f, _e4321);
    let _e4323 = wSoil;
    let _e4324 = sg;
    let _e4332 = mx;
    lay(3i, (_e4323 * _e4324), 2.1f, vec3<f32>(0.135f, 0.128f, 0.058f), 1f, _e4332);
    let _e4333 = wCam;
    if (_e4333 > 0.004f) {
        {
            let _e4337 = gA;
            let _e4338 = p_11;
            let _e4339 = a_2;
            let _e4340 = b_2;
            let _e4341 = c_3;
            let _e4342 = cc_2;
            let _e4344 = vN;
            let _e4350 = campo(_e4338, _e4339, _e4340, _e4341, _e4342, (1f - normalize(_e4344).y), (&cn));
            let _e4351 = wCam;
            gA = (_e4337 + (_e4350 * _e4351));
            let _e4354 = gB;
            let _e4355 = cn;
            let _e4356 = wCam;
            gB = (_e4354 + (_e4355 * _e4356));
        }
    }
    let _e4359 = kr;
    let _e4362 = kr;
    let _e4368 = cascoH;
    ed = ((_e4359.x * (1f - _e4362.z)) * (1f - min(1f, _e4368)));
    let _e4375 = ed;
    let _e4380 = ed;
    let _e4385 = e_1;
    let _e4391 = kr;
    let _e4393 = kr;
    cu = (((smoothstep(0.16f, 0.26f, _e4375) * (1f - smoothstep(0.4f, 0.5f, _e4380))) * (1f - (_e4385 * 2f))) * step(0.35f, (_e4391.y + _e4393.x)));
    let _e4401 = ed;
    let _e4406 = ed;
    let _e4411 = k_2;
    gu = ((smoothstep(0.46f, 0.58f, _e4401) * (1f - smoothstep(0.72f, 0.95f, _e4406))) * (1f - _e4411.y));
    let _e4416 = gA;
    let _e4423 = c_3;
    let _e4428 = cu;
    gA = mix(_e4416, (vec3<f32>(0.31f, 0.3f, 0.28f) * (0.75f + (0.5f * _e4423.x))), vec3((clamp(_e4428, 0f, 1f) * 0.75f)));
    let _e4436 = gA;
    let _e4439 = gu;
    gA = (_e4436 * (1f - (0.38f * _e4439)));
    let _e4443 = diffuseColor;
    let _e4445 = gA;
    diffuseColor.x = _e4445.x;
    diffuseColor.y = _e4445.y;
    diffuseColor.z = _e4445.z;
    let _e4452 = gB;
    gRough = clamp(_e4452.z, 0.35f, 1f);
    let _e4457 = gRough;
    let _e4459 = gRough;
    let _e4463 = wRoad;
    let _e4464 = wStone;
    gRough = mix(_e4457, max(0.42f, (_e4459 - 0.12f)), (_e4463 + (_e4464 * 0.5f)));
    let _e4469 = gB;
    gN = _e4469.xy;
    {
        let _e4471 = cascoH;
        let _e4472 = wRoad;
        let _e4474 = wPave;
        let _e4476 = wStone;
        let _e4478 = wLine;
        let _e4480 = wBike;
        hard = (((((_e4471 + _e4472) + _e4474) + _e4476) + _e4478) + (_e4480 * 0.6f));
        let _e4487 = vN;
        up = smoothstep(0.965f, 0.995f, normalize(_e4487).y);
        let _e4492 = a_2;
        let _e4496 = b_2;
        let _e4501 = c_3;
        pz = (((_e4492.y * 0.5f) + (_e4496.y * 0.34f)) + (_e4501.x * 0.16f));
        let _e4508 = pz;
        let _e4509 = fwidth(_e4508);
        pw = (0.018f + min((_e4509 * 1.5f), 0.06f));
        let _e4518 = wRoad;
        let _e4521 = pw;
        let _e4525 = wRoad;
        let _e4528 = pw;
        let _e4530 = pz;
        let _e4531 = gu;
        let _e4536 = c_3;
        let _e4543 = hard;
        let _e4545 = up;
        let _e4551 = global.U_DE[6];
        pud = (((smoothstep(((0.583f - (0.045f * _e4518)) - _e4521), ((0.583f - (0.045f * _e4525)) + _e4528), ((_e4530 + (_e4531 * 0.1f)) + (0.018f * (_e4536.z - 0.5f)))) * _e4543) * _e4545) * smoothstep(0.25f, 0.8f, _e4551.x));
        let _e4556 = diffuseColor;
        let _e4558 = diffuseColor;
        let _e4563 = hard;
        let _e4567 = global.U_DE[6];
        let _e4572 = pud;
        let _e4576 = (_e4558.xyz * (mix(1f, mix(0.72f, 0.56f, _e4563), _e4567.x) * (1f - (0.35f * _e4572))));
        diffuseColor.x = _e4576.x;
        diffuseColor.y = _e4576.y;
        diffuseColor.z = _e4576.z;
        let _e4583 = gRough;
        let _e4586 = hard;
        let _e4590 = global.U_DE[6];
        gRough = mix(_e4583, mix(0.62f, 0.34f, _e4586), _e4590.x);
        let _e4593 = gRough;
        let _e4595 = pud;
        gRough = mix(_e4593, 0.06f, _e4595);
        let _e4597 = gN;
        let _e4600 = pud;
        gN = (_e4597 * (1f - (0.96f * _e4600)));
        let _e4604 = gN;
        let _e4609 = global.U_DE[6];
        gN = (_e4604 * (1f - (0.35f * _e4609.x)));
        let _e4614 = pud;
        let _e4617 = hard;
        let _e4620 = global.U_DE[6];
        let _e4629 = vViewPosition;
        gRef = (max((_e4614 * 0.82f), ((_e4617 * _e4620.x) * 0.17f)) * (1f - smoothstep(260f, 420f, length(_e4629))));
    }
    let _e4634 = gRough;
    roughnessFactor = _e4634;
    let _e4638 = global.U_DE[2];
    metalnessFactor = _e4638.x;
    let _e4641 = FrontFaP;
    if _e4641 {
        local_10 = 1f;
    } else {
        local_10 = -1f;
    }
    let _e4646 = local_10;
    faceDirection = _e4646;
    let _e4648 = vNormal;
    normal = normalize(_e4648);
    let _e4651 = normal;
    nonPerturbedNormal = _e4651;
    {
        let _e4655 = vViewPosition;
        nf = (1f / (1f + (length(_e4655) * 0.012f)));
        let _e4662 = vN;
        let _e4664 = gN;
        let _e4667 = gN;
        let _e4673 = nf;
        wn = normalize((normalize(_e4662) + ((vec3<f32>(_e4664.x, 0f, -(_e4667.y)) * 0.95f) * _e4673)));
        let _e4678 = viewMatrix;
        let _e4679 = wn;
        normal = normalize((_e4678 * vec4<f32>(_e4679.x, _e4679.y, _e4679.z, 0f)).xyz);
    }
    material.specularColor = vec3(0.04f);
    let _e4694 = diffuseColor;
    let _e4696 = metalnessFactor;
    material.specularColorBlended = mix(vec3(0.04f), _e4694.xyz, vec3(_e4696));
    let _e4700 = diffuseColor;
    material.diffuseColor = _e4700.xyz;
    let _e4703 = roughnessFactor;
    material.roughness = _e4703;
    directLight.color = vec3(1f);
    let _e4707 = diffuseColor;
    oBase = _e4707;
    let _e4708 = totalEmissiveRadiance;
    oEmi = _e4708;
    let _e4709 = roughnessFactor;
    let _e4710 = metalnessFactor;
    let _e4711 = material;
    oRM = vec4<f32>(_e4709, _e4710, _e4711.specularColor.x, 1f);
    let _e4716 = normal;
    let _e4722 = viewMatrix;
    oNor = normalize((vec4<f32>(_e4716.x, _e4716.y, _e4716.z, 0f) * _e4722).xyz);
    let _e4726 = directLight;
    oSun = _e4726.color;
    let _e4728 = reflectedLight;
    oDif = _e4728.indirectDiffuse;
    let _e4730 = reflectedLight;
    oSpe = _e4730.indirectSpecular;
    let _e4734 = gRef;
    FragColP.w = (1f - _e4734);
    return;
}

fn main_1() {
    frag_main();
    let _e44 = oBase;
    salP = _e44;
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
