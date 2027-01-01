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
var tx_tRo: texture_2d<f32>;
@group(3) @binding(18) 
var tx_tInt: texture_2d_array<f32>;
@group(3) @binding(19) 
var tx_tCol: texture_2d_array<f32>;
@group(3) @binding(20) 
var tx_tNrm: texture_2d_array<f32>;
@group(3) @binding(21) 
var tx_bCol: texture_2d_array<f32>;
@group(3) @binding(22) 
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
var<private> vM: f32;
var<private> vU: vec2<f32>;
var<private> vP: vec3<f32>;
var<private> vT: vec3<f32>;
var<private> vB: vec3<f32>;
var<private> vH: f32;
var<private> vColor: vec3<f32>;
var<private> oBase: vec4<f32>;
var<private> oEmi: vec3<f32>;
var<private> oNor: vec3<f32>;
var<private> oSun: vec3<f32>;
var<private> oDif: vec3<f32>;
var<private> oSpe: vec3<f32>;
var<private> oRM: vec4<f32>;
var<private> gE: vec3<f32> = vec3(0f);
var<private> gN: vec3<f32> = vec3<f32>(0f, 0f, 1f);
var<private> gR: f32 = 0.86f;
var<private> salP: vec4<f32>;

fn pow2_(x: f32) -> f32 {
    var x_1: f32;

    x_1 = x;
    let _e13 = x_1;
    let _e14 = x_1;
    return (_e13 * _e14);
}

fn dYn(v: f32) -> f32 {
    var v_1: f32;

    v_1 = v;
    let _e13 = v_1;
    let _e14 = dpdy(_e13);
    return -(_e14);
}

fn dYn_1(v_2: vec2<f32>) -> vec2<f32> {
    var v_3: vec2<f32>;

    v_3 = v_2;
    let _e13 = v_3;
    let _e14 = dpdy(_e13);
    return -(_e14);
}

fn dYn_2(v_4: vec3<f32>) -> vec3<f32> {
    var v_5: vec3<f32>;

    v_5 = v_4;
    let _e13 = v_5;
    let _e14 = dpdy(_e13);
    return -(_e14);
}

fn inverseTransformDirection(dir: vec3<f32>, m: mat4x4<f32>) -> vec3<f32> {
    var dir_1: vec3<f32>;
    var m_1: mat4x4<f32>;

    dir_1 = dir;
    m_1 = m;
    let _e15 = dir_1;
    let _e21 = m_1;
    return normalize((vec4<f32>(_e15.x, _e15.y, _e15.z, 0f) * _e21).xyz);
}

fn rel(l: i32, p: vec2<f32>) -> vec3<f32> {
    var l_1: i32;
    var p_1: vec2<f32>;
    var local: array<vec3<f32>, 23> = MED;

    l_1 = l;
    p_1 = p;
    let _e42 = p_1;
    let _e43 = l_1;
    let _e47 = vec3<f32>(_e42.x, _e42.y, f32(_e43));
    let _e51 = textureSample(tx_tCol, SR, _e47.xy, i32(floor(_e47.z + 0.5)));
    let _e53 = l_1;
    let _e57 = local[_e53];
    return (_e51.xyz / _e57);
}

fn nrm(l_2: i32, p_2: vec2<f32>) -> vec3<f32> {
    var l_3: i32;
    var p_3: vec2<f32>;
    var v_6: vec3<f32>;

    l_3 = l_2;
    p_3 = p_2;
    let _e42 = p_3;
    let _e43 = l_3;
    let _e47 = vec3<f32>(_e42.x, _e42.y, f32(_e43));
    let _e51 = textureSample(tx_tNrm, SR, _e47.xy, i32(floor(_e47.z + 0.5)));
    v_6 = _e51.xyz;
    let _e54 = v_6;
    let _e60 = ((_e54.xy * 2f) - vec2(1f));
    let _e61 = v_6;
    return vec3<f32>(_e60.x, _e60.y, _e61.z);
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
    let _e44 = p_5;
    x0_ = ((floor((_e44.x / 9f)) + 0.5f) * 9f);
    loop {
        let _e57 = k;
        if !((_e57 < 2i)) {
            break;
        }
        {
            let _e64 = x0_;
            let _e65 = k;
            let _e70 = p_5;
            let _e74 = p_5;
            let _e78 = p_5;
            l_4 = vec3<f32>(((_e64 + (f32(_e65) * 9f)) - _e70.x), (0.15f - _e74.y), (2.8f - _e78.z));
            let _e83 = l_4;
            r = length(_e83);
            let _e86 = e;
            let _e87 = n_1;
            let _e88 = l_4;
            let _e90 = r;
            let _e94 = r;
            e = (_e86 + (max((dot(_e87, _e88) / _e90), 0f) * pow(_e94, -1.35f)));
        }
        continuing {
            let _e61 = k;
            k = (_e61 + 1i);
        }
    }
    let _e100 = e;
    return _e100;
}

fn h2_(p_6: vec2<f32>) -> f32 {
    var p_7: vec2<f32>;

    p_7 = p_6;
    let _e43 = p_7;
    p_7 = fract((_e43 * vec2<f32>(0.1031f, 0.103f)));
    let _e49 = p_7;
    let _e50 = p_7;
    let _e51 = p_7;
    p_7 = (_e49 + vec2(dot(_e50, (_e51.yx + vec2(33.33f)))));
    let _e59 = p_7;
    let _e61 = p_7;
    let _e64 = p_7;
    return fract(((_e59.x + _e61.y) * _e64.y));
}

fn vn(p_8: vec2<f32>) -> f32 {
    var p_9: vec2<f32>;
    var i: vec2<f32>;
    var f: vec2<f32>;

    p_9 = p_8;
    let _e43 = p_9;
    i = floor(_e43);
    let _e46 = p_9;
    f = fract(_e46);
    let _e49 = f;
    let _e50 = f;
    let _e54 = f;
    f = ((_e49 * _e50) * (vec2(3f) - (2f * _e54)));
    let _e59 = i;
    let _e60 = h2_(_e59);
    let _e61 = i;
    let _e68 = h2_((_e61 + vec2<f32>(1f, 0f)));
    let _e69 = f;
    let _e72 = i;
    let _e79 = h2_((_e72 + vec2<f32>(0f, 1f)));
    let _e80 = i;
    let _e87 = h2_((_e80 + vec2<f32>(1f, 1f)));
    let _e88 = f;
    let _e91 = f;
    return mix(mix(_e60, _e68, _e69.x), mix(_e79, _e87, _e88.x), _e91.y);
}

fn fb(p_10: vec2<f32>) -> f32 {
    var p_11: vec2<f32>;

    p_11 = p_10;
    let _e43 = p_11;
    let _e44 = vn(_e43);
    let _e47 = p_11;
    let _e53 = vn(((_e47 * 2.13f) + vec2(7f)));
    let _e57 = p_11;
    let _e63 = vn(((_e57 * 4.7f) + vec2(3f)));
    return (((_e44 * 0.55f) + (_e53 * 0.29f)) + (_e63 * 0.16f));
}

fn br(l_5: i32, p_12: vec2<f32>) -> vec3<f32> {
    var l_6: i32;
    var p_13: vec2<f32>;
    var local_1: array<vec3<f32>, 6> = BM;

    l_6 = l_5;
    p_13 = p_12;
    let _e45 = p_13;
    let _e46 = l_6;
    let _e50 = vec3<f32>(_e45.x, _e45.y, f32(_e46));
    let _e54 = textureSample(tx_bCol, SR, _e50.xy, i32(floor(_e50.z + 0.5)));
    let _e56 = l_6;
    let _e60 = local_1[_e56];
    return (_e54.xyz / _e60);
}

fn bn(l_7: i32, p_14: vec2<f32>, k_1: f32) {
    var l_8: i32;
    var p_15: vec2<f32>;
    var k_2: f32;
    var n_2: vec3<f32>;

    l_8 = l_7;
    p_15 = p_14;
    k_2 = k_1;
    let _e47 = p_15;
    let _e48 = l_8;
    let _e52 = vec3<f32>(_e47.x, _e47.y, f32(_e48));
    let _e56 = textureSample(tx_bNrm, SR, _e52.xy, i32(floor(_e52.z + 0.5)));
    n_2 = _e56.xyz;
    let _e59 = gN;
    let _e61 = gN;
    let _e63 = n_2;
    let _e70 = k_2;
    let _e72 = (_e61.xy + (((_e63.xy * 2f) - vec2(1f)) * _e70));
    gN.x = _e72.x;
    gN.y = _e72.y;
    let _e77 = n_2;
    gR = _e77.z;
    return;
}

fn edad(q: vec2<f32>, y: f32) -> f32 {
    var q_1: vec2<f32>;
    var y_1: f32;
    var c: f32;
    var m_2: f32;

    q_1 = q;
    y_1 = y;
    let _e45 = q_1;
    let _e49 = q_1;
    let _e54 = fb(vec2<f32>((_e45.x * 1.7f), (_e49.y * 0.1f)));
    c = _e54;
    let _e56 = q_1;
    let _e62 = fb(((_e56 * 0.23f) + vec2(11f)));
    m_2 = _e62;
    let _e68 = c;
    let _e73 = m_2;
    let _e79 = m_2;
    let _e88 = y_1;
    let _e89 = m_2;
    return (((1f - ((0.34f * smoothstep(0.56f, 0.8f, _e68)) * smoothstep(0.35f, 0.6f, _e73))) * (0.8f + (0.4f * _e79))) * (0.74f + (0.26f * smoothstep(-0.2f, 2.2f, ((_e88 + (_e89 * 1.5f)) - 0.6f)))));
}

fn forja(m_3: vec2<f32>, H: f32, t: f32, px: f32) -> f32 {
    var m_4: vec2<f32>;
    var H_1: f32;
    var t_1: f32;
    var px_1: f32;
    var w: f32;
    var b: f32;
    var on: f32;
    var nu: f32;
    var local_2: f32;
    var local_3: f32;
    var ce: f32;
    var c_1: vec2<f32>;
    var r_1: f32;
    var r_2: f32;
    var a: f32;
    var d: vec2<f32>;
    var local_4: f32;

    m_4 = m_3;
    H_1 = H;
    t_1 = t;
    px_1 = px;
    let _e50 = px_1;
    w = max(0.0068f, (_e50 * 0.32f));
    let _e55 = m_4;
    b = (abs((fract((_e55.x / 0.118f)) - 0.5f)) * 0.118f);
    let _e66 = b;
    let _e67 = w;
    on = step(_e66, _e67);
    let _e70 = m_4;
    let _e72 = H_1;
    nu = abs((_e70.y - (_e72 * 0.62f)));
    let _e78 = on;
    let _e79 = b;
    let _e80 = w;
    let _e83 = nu;
    let _e88 = nu;
    on = max(_e78, (step(_e79, ((_e80 + 0.01f) - (_e83 * 0.8f))) * step(_e88, 0.013f)));
    let _e93 = on;
    let _e94 = H_1;
    let _e97 = m_4;
    on = max(_e93, step((_e94 - 0.028f), _e97.y));
    let _e101 = on;
    let _e102 = m_4;
    on = max(_e101, step(_e102.y, 0.018f));
    let _e107 = t_1;
    if (_e107 < 1.5f) {
        local_3 = 0.2f;
    } else {
        let _e111 = t_1;
        if (_e111 < 2.5f) {
            local_2 = 0.26f;
        } else {
            let _e115 = H_1;
            local_2 = (_e115 * 0.92f);
        }
        let _e119 = local_2;
        local_3 = _e119;
    }
    let _e121 = local_3;
    ce = _e121;
    let _e123 = on;
    let _e124 = m_4;
    let _e126 = ce;
    on = max(_e123, step(abs((_e124.y - _e126)), 0.0075f));
    let _e132 = m_4;
    let _e134 = ce;
    let _e136 = t_1;
    if ((_e132.y < _e134) && (_e136 > 0.5f)) {
        {
            let _e140 = m_4;
            let _e149 = m_4;
            let _e151 = ce;
            c_1 = vec2<f32>(((fract((_e140.x / 0.236f)) - 0.5f) * 0.236f), (_e149.y - (_e151 * 0.5f)));
            let _e157 = t_1;
            if (_e157 < 1.5f) {
                {
                    let _e160 = c_1;
                    let _e165 = c_1;
                    r_1 = length(vec2<f32>((abs(_e160.x) - 0.058f), (_e165.y * 0.72f)));
                    let _e172 = on;
                    let _e173 = r_1;
                    let _e177 = w;
                    on = max(_e172, step(abs((_e173 - 0.048f)), (_e177 * 0.9f)));
                    let _e182 = on;
                    let _e183 = c_1;
                    on = max(_e182, step(length(_e183), 0.014f));
                }
            } else {
                let _e188 = t_1;
                if (_e188 < 2.5f) {
                    {
                        let _e191 = c_1;
                        r_2 = length((_e191 * vec2<f32>(1f, 0.92f)));
                        let _e198 = on;
                        let _e199 = r_2;
                        let _e203 = w;
                        on = max(_e198, step(abs((_e199 - 0.106f)), _e203));
                        let _e206 = on;
                        let _e207 = c_1;
                        let _e212 = c_1;
                        let _e219 = w;
                        on = max(_e206, step(abs((length(vec2<f32>((abs(_e207.x) - 0.05f), _e212.y)) - 0.045f)), (_e219 * 0.8f)));
                    }
                } else {
                    {
                        let _e224 = c_1;
                        let _e226 = m_4;
                        a = (_e224.x + (sin((_e226.y * 13f)) * 0.05f));
                        let _e235 = on;
                        let _e236 = a;
                        let _e238 = w;
                        on = max(_e235, step(abs(_e236), (_e238 * 1.1f)));
                        let _e243 = c_1;
                        let _e248 = m_4;
                        d = vec2<f32>((abs(_e243.x) - 0.065f), ((fract((_e248.y / 0.21f)) - 0.5f) * 0.21f));
                        let _e259 = on;
                        let _e260 = d;
                        let _e265 = w;
                        on = max(_e259, step(abs((length(_e260) - 0.042f)), (_e265 * 0.9f)));
                    }
                }
            }
        }
    }
    let _e270 = px_1;
    if (_e270 > 0.05f) {
        let _e273 = m_4;
        let _e275 = H_1;
        let _e276 = px_1;
        let _e281 = FragCoP;
        let _e285 = FragCoP;
        let _e289 = (floor(_e281.x) + (2f * floor(_e285.y)));
        if ((_e273.y > (_e275 - (_e276 * 1.2f))) || ((_e289 - (floor((_e289 / 4f)) * 4f)) < 1f)) {
            local_4 = 1f;
        } else {
            local_4 = 0f;
        }
        let _e301 = local_4;
        on = _e301;
    }
    let _e302 = on;
    return _e302;
}

fn chor(q_2: vec2<f32>, W: f32) -> f32 {
    var q_3: vec2<f32>;
    var W_1: f32;

    q_3 = q_2;
    W_1 = W;
    let _e45 = W_1;
    let _e48 = q_3;
    let _e52 = q_3;
    let _e56 = W_1;
    let _e61 = fb(vec2<f32>((_e48.x * 4.6f), ((_e52.y * 0.2f) + (_e56 * 9f))));
    let _e66 = q_3;
    let _e69 = W_1;
    let _e74 = vn(((_e66 * 0.4f) + vec2((_e69 * 5f))));
    return ((_e45 * smoothstep(0.56f, 0.8f, _e61)) * smoothstep(0.38f, 0.62f, _e74));
}

fn gasta(c_2: ptr<function, vec3<f32>>, q_4: vec2<f32>, W_2: f32) {
    var q_5: vec2<f32>;
    var W_3: f32;
    var pie: f32;
    var n_3: f32;
    var th: f32;
    var w_1: f32;
    var f_1: f32;
    var b_1: f32;
    var r_3: f32;
    var m_5: f32;
    var u: vec3<f32>;

    q_5 = q_4;
    W_3 = W_2;
    let _e49 = vP;
    let _e52 = q_5;
    let _e55 = vn((_e52 * 1.3f));
    pie = smoothstep(1.5f, -0.1f, (_e49.y - (0.7f * _e55)));
    let _e60 = q_5;
    let _e63 = W_3;
    let _e68 = fb(((_e60 * 1.05f) + vec2((_e63 * 37f))));
    let _e70 = q_5;
    let _e73 = vn((_e70 * 8f));
    let _e77 = q_5;
    let _e80 = vn((_e77 * 31f));
    n_3 = ((_e68 + (0.2f * _e73)) + (0.09f * _e80));
    let _e86 = W_3;
    let _e89 = pie;
    let _e91 = W_3;
    th = (mix(1.2f, 0.965f, _e86) - ((0.1f * _e89) * _e91));
    let _e95 = n_3;
    let _e96 = fwidth(_e95);
    w_1 = (_e96 + 0.004f);
    let _e100 = th;
    let _e101 = w_1;
    let _e103 = th;
    let _e104 = w_1;
    let _e106 = n_3;
    f_1 = smoothstep((_e100 - _e101), (_e103 + _e104), _e106);
    let _e109 = th;
    let _e112 = th;
    let _e113 = n_3;
    let _e116 = f_1;
    b_1 = (smoothstep((_e109 - 0.045f), _e112, _e113) * (1f - _e116));
    let _e120 = q_5;
    r_3 = floor((_e120.y / 0.085f));
    let _e128 = q_5;
    let _e145 = q_5;
    let _e150 = r_3;
    m_5 = (smoothstep(0.012f, 0.022f, ((abs((fract((_e128.y / 0.085f)) - 0.5f)) * -0.085f) + 0.0425f)) * smoothstep(0.01f, 0.02f, ((0.5f - abs((fract(((_e145.x / 0.27f) + (0.5f * (_e150 - (floor((_e150 / 2f)) * 2f))))) - 0.5f))) * 0.27f)));
    let _e178 = q_5;
    let _e183 = r_3;
    let _e192 = r_3;
    let _e194 = h2_(vec2<f32>(floor(((_e178.x / 0.27f) + (0.5f * (_e183 - (floor((_e183 / 2f)) * 2f))))), _e192));
    let _e198 = m_5;
    let _e205 = q_5;
    let _e208 = vn((_e205 * 23f));
    u = (mix(vec3<f32>(0.33f, 0.26f, 0.18f), (vec3<f32>(0.36f, 0.19f, 0.11f) * (0.7f + (0.6f * _e194))), vec3((_e198 * 0.8f))) * (0.75f + (0.4f * _e208)));
    let _e213 = (*c_2);
    let _e214 = (*c_2);
    let _e225 = pie;
    let _e227 = W_3;
    (*c_2) = mix(_e213, (vec3(dot(_e214, vec3(0.33f))) * vec3<f32>(0.98f, 0.9f, 0.78f)), vec3(((0.35f * _e225) * _e227)));
    let _e231 = (*c_2);
    let _e234 = pie;
    let _e236 = W_3;
    let _e240 = q_5;
    let _e243 = vn((_e240 * 2.1f));
    (*c_2) = (_e231 * (1f - (((0.24f * _e234) * _e236) * smoothstep(0.35f, 0.65f, _e243))));
    let _e248 = (*c_2);
    let _e249 = u;
    let _e250 = f_1;
    (*c_2) = mix(_e248, _e249, vec3((_e250 * 0.92f)));
    let _e255 = (*c_2);
    let _e258 = b_1;
    (*c_2) = (_e255 * mix(1f, 1.12f, _e258));
    let _e261 = (*c_2);
    let _e264 = q_5;
    let _e265 = W_3;
    let _e266 = chor(_e264, _e265);
    (*c_2) = (_e261 * (1f - (0.36f * _e266)));
    let _e270 = gN;
    let _e272 = gN;
    let _e274 = n_3;
    let _e275 = dpdx(_e274);
    let _e276 = n_3;
    let _e277 = dYn(_e276);
    let _e280 = b_1;
    let _e281 = f_1;
    let _e283 = f_1;
    let _e291 = (_e272.xy + ((vec2<f32>(_e275, _e277) * step(0.001f, (_e280 + (_e281 * (1f - _e283))))) * 1.5f));
    gN.x = _e291.x;
    gN.y = _e291.y;
    return;
}

fn frag_main() {
    var diffuseColor: vec4<f32>;
    var totalEmissiveRadiance: vec3<f32>;
    var q_6: vec2<f32>;
    var c_3: vec3<f32>;
    var id: i32;
    var W_4: f32;
    var H_2: f32 = 0.082f;
    var yy: f32;
    var r_4: f32;
    var o: f32;
    var L: f32;
    var x_2: f32;
    var i_1: f32;
    var w_2: f32;
    var k_3: f32;
    var f_2: f32;
    var u_1: f32;
    var t_2: f32;
    var z: f32;
    var e_1: f32;
    var d_1: f32;
    var la: f32;
    var lad: vec3<f32>;
    var lla: vec3<f32>;
    var m_6: vec3<f32>;
    var n_4: vec3<f32>;
    var t_3: vec3<f32>;
    var l_9: f32;
    var s: vec2<f32>;
    var t_4: vec3<f32>;
    var l_10: f32;
    var H_3: f32 = 0.385f;
    var yy_1: f32;
    var r_5: f32;
    var o_1: f32;
    var A: f32;
    var bx: f32;
    var b_2: vec2<f32>;
    var id_1: vec2<f32>;
    var f_3: vec2<f32>;
    var w_3: f32;
    var k_4: f32;
    var e_2: vec2<f32>;
    var d_2: f32;
    var j: f32;
    var t_5: f32;
    var u_2: f32;
    var z_1: f32;
    var local_5: vec3<f32>;
    var local_6: vec3<f32>;
    var local_7: vec3<f32>;
    var g: vec2<f32>;
    var p_16: vec2<f32>;
    var t_6: vec3<f32>;
    var l_11: f32;
    var n_5: vec3<f32>;
    var ti: vec2<f32>;
    var u_3: f32;
    var w_4: f32;
    var k_5: f32;
    var f_4: f32;
    var b_3: vec2<f32>;
    var t_7: vec3<f32>;
    var g_1: vec2<f32>;
    var w_5: f32;
    var h: f32;
    var id_2: vec2<f32>;
    var H_4: f32 = 0.42f;
    var r_6: f32;
    var L_1: f32 = 0.9f;
    var x_3: f32;
    var i_2: f32;
    var e_3: vec2<f32>;
    var w_6: f32;
    var l_12: f32;
    var s_1: vec2<f32>;
    var n_6: vec2<f32>;
    var f_5: vec2<f32>;
    var rr: vec2<f32>;
    var a_1: f32 = 9f;
    var b_4: f32 = 9f;
    var h_1: f32 = 0f;
    var j_1: i32 = -1i;
    var i_3: i32;
    var g_2: vec2<f32>;
    var p_17: vec2<f32>;
    var d_3: f32;
    var k_6: f32;
    var H_5: f32 = 0.074f;
    var r_7: f32;
    var L_2: f32 = 0.26f;
    var x_4: f32;
    var i_4: f32;
    var w_7: f32;
    var k_7: f32;
    var f_6: f32;
    var u_4: f32;
    var d_4: f32;
    var la_1: f32;
    var t_8: f32;
    var lad_1: vec3<f32>;
    var lla_1: vec3<f32>;
    var g_3: vec2<f32>;
    var H_6: f32 = 0.075f;
    var r_8: f32;
    var x_5: f32;
    var i_5: f32;
    var w_8: f32;
    var f_7: f32;
    var u_5: f32;
    var la_2: f32;
    var lad_2: vec3<f32>;
    var z_2: f32;
    var g_4: vec2<f32>;
    var fw: vec2<f32>;
    var t_9: vec3<f32>;
    var x_6: f32;
    var f_8: f32;
    var e_4: f32;
    var l_13: f32;
    var n_7: vec2<f32>;
    var b_5: f32;
    var local_8: vec2<f32>;
    var N: vec2<f32>;
    var f_9: vec2<f32>;
    var e_5: vec2<f32>;
    var w_9: vec2<f32>;
    var d_5: f32;
    var a_2: f32;
    var l_14: f32;
    var b_6: f32;
    var local_9: f32;
    var o_2: f32;
    var local_10: f32;
    var v_7: f32;
    var H_7: f32 = 0.56f;
    var r_9: f32;
    var f_10: f32;
    var w_10: f32;
    var l_15: f32;
    var p_18: f32;
    var f_11: f32;
    var w_11: f32;
    var l_16: f32;
    var n_8: vec3<f32>;
    var yy_2: f32;
    var H_8: f32 = 0.34f;
    var r_10: f32;
    var L_3: f32;
    var x_7: f32;
    var i_6: f32;
    var e_6: vec2<f32>;
    var w_12: f32;
    var d_6: f32;
    var l_17: f32;
    var t_10: f32;
    var s_2: f32;
    var k_8: f32;
    var w_13: f32;
    var z_3: f32;
    var b_7: vec2<f32>;
    var local_11: f32;
    var z_4: f32;
    var t_11: f32;
    var H_9: f32;
    var cz: f32;
    var ca: f32;
    var es: f32;
    var w_14: f32;
    var V: vec3<f32>;
    var T: vec3<f32>;
    var B: vec3<f32>;
    var N_1: vec3<f32>;
    var d_7: vec3<f32>;
    var lo: vec2<f32> = vec2<f32>(-2.6f, -0.55f);
    var hi: vec2<f32> = vec2<f32>(2.6f, 2.35f);
    var iv: vec3<f32>;
    var local_12: f32;
    var local_13: f32;
    var a_3: f32;
    var k_9: vec3<f32>;
    var l_18: f32;
    var s_3: vec3<f32>;
    var j_2: i32 = 1i;
    var z_5: f32;
    var p_19: vec2<f32>;
    var x_8: f32;
    var i_7: f32;
    var r_11: f32;
    var al: f32;
    var an: f32;
    var local_14: f32;
    var e_7: vec2<f32>;
    var m_7: f32;
    var g_5: vec3<f32>;
    var b_8: f32;
    var y_2: f32;
    var f_12: f32;
    var local_15: f32;
    var z_6: f32;
    var s_4: vec2<f32>;
    var n_9: vec2<f32>;
    var on_1: f32 = 0f;
    var k_10: vec3<f32>;
    var j_3: i32 = -1i;
    var i_8: i32;
    var g_6: vec2<f32>;
    var a_4: f32;
    var p_20: vec2<f32>;
    var f_13: f32;
    var local_16: vec3<f32>;
    var o_3: vec2<f32>;
    var w_15: f32;
    var k_11: f32;
    var H_10: f32 = 1.13f;
    var r_12: f32;
    var f_14: f32;
    var l_19: f32;
    var p_21: f32;
    var p_22: f32;
    var m_8: f32;
    var a_5: vec3<f32>;
    var b_9: vec3<f32>;
    var m_9: f32;
    var l_20: f32;
    var H_11: f32 = 0.235f;
    var yy_3: f32;
    var r_13: f32;
    var o_4: f32;
    var A_1: f32;
    var bx_1: f32;
    var b_10: vec2<f32>;
    var id_3: vec2<f32>;
    var f_15: vec2<f32>;
    var w_16: f32;
    var k_12: f32;
    var e_8: vec2<f32>;
    var d_8: f32;
    var j_4: f32;
    var t_12: f32;
    var u_6: f32;
    var z_7: f32;
    var local_17: vec3<f32>;
    var local_18: vec3<f32>;
    var local_19: vec3<f32>;
    var g_7: vec2<f32>;
    var roughnessFactor: f32;
    var metalnessFactor: f32;
    var local_20: f32;
    var faceDirection: f32;
    var normal: vec3<f32>;
    var nonPerturbedNormal: vec3<f32>;
    var id_4: i32;

    reflectedLight.indirectDiffuse = vec3(1f);
    reflectedLight.indirectSpecular = vec3(1f);
    let _e49 = global.U_DE[0];
    let _e53 = global.U_DE[61];
    let _e57 = global.U_DE[61];
    let _e61 = global.U_DE[2];
    let _e65 = mix(_e49.xyz, _e53.xyz, vec3((_e57.w * _e61.w)));
    let _e68 = global.U_DE[0];
    diffuseColor = vec4<f32>(_e65.x, _e65.y, _e65.z, _e68.w);
    let _e77 = global.U_DE[1];
    let _e81 = global.U_DE[62];
    let _e85 = global.U_DE[61];
    let _e89 = global.U_DE[2];
    totalEmissiveRadiance = mix(_e77.xyz, _e81.xyz, vec3((_e85.w * _e89.w)));
    let _e95 = diffuseColor;
    let _e97 = diffuseColor;
    let _e99 = vColor;
    let _e100 = (_e97.xyz * _e99);
    diffuseColor.x = _e100.x;
    diffuseColor.y = _e100.y;
    diffuseColor.z = _e100.z;
    {
        let _e107 = vU;
        q_6 = _e107;
        let _e109 = diffuseColor;
        c_3 = _e109.xyz;
        let _e112 = vM;
        id = i32((_e112 + 0.5f));
        let _e117 = vM;
        let _e118 = id;
        W_4 = clamp(((_e117 - f32(_e118)) / 0.4f), 0f, 1f);
        let _e127 = id;
        if (_e127 == 0i) {
            {
                let _e130 = c_3;
                let _e137 = c_3;
                c_3 = (mix(vec3(dot(_e130, vec3<f32>(0.36f, 0.42f, 0.22f))), _e137, vec3(0.74f)) * 1.1f);
                let _e145 = q_6;
                let _e148 = q_6;
                let _e152 = q_6;
                let _e158 = vn(vec2<f32>((_e148.x * 1.3f), floor((_e152.y * 3f))));
                yy = (_e145.y + (0.012f * (_e158 - 0.5f)));
                let _e164 = yy;
                let _e165 = H_2;
                r_4 = floor((_e164 / _e165));
                let _e169 = r_4;
                let _e172 = h2_(vec2<f32>(_e169, 5.3f));
                o = _e172;
                let _e176 = o;
                L = (0.25f + (0.05f * _e176));
                let _e180 = q_6;
                let _e182 = L;
                let _e184 = o;
                x_2 = ((_e180.x / _e182) + (_e184 * 9f));
                let _e189 = x_2;
                i_1 = floor(_e189);
                let _e192 = q_6;
                let _e194 = fwidth(_e192.y);
                w_2 = ((_e194 * 1.2f) + 0.0015f);
                let _e203 = w_2;
                k_3 = (1f - smoothstep(0.03f, 0.075f, _e203));
                let _e207 = yy;
                let _e208 = H_2;
                let _e210 = r_4;
                let _e212 = H_2;
                f_2 = (((_e207 / _e208) - _e210) * _e212);
                let _e215 = x_2;
                let _e216 = i_1;
                let _e218 = L;
                u_1 = ((_e215 - _e216) * _e218);
                let _e221 = i_1;
                let _e222 = r_4;
                let _e224 = h2_(vec2<f32>(_e221, _e222));
                t_2 = _e224;
                let _e226 = i_1;
                let _e229 = r_4;
                let _e231 = h2_(vec2<f32>((_e226 + 31f), _e229));
                z = _e231;
                let _e234 = q_6;
                let _e237 = vn((_e234 * 31f));
                let _e242 = q_6;
                let _e245 = vn((_e242 * 83f));
                e_1 = ((0.006f * (_e237 - 0.5f)) + (0.004f * (_e245 - 0.5f)));
                let _e251 = f_2;
                let _e255 = f_2;
                let _e258 = u_1;
                let _e261 = L;
                let _e264 = u_1;
                let _e268 = e_1;
                d_1 = (min(min((_e251 - 0.004f), (0.056f - _e255)), min((_e258 - 0.003f), ((_e261 - 0.012f) - _e264))) + _e268);
                let _e271 = w_2;
                let _e273 = w_2;
                let _e274 = d_1;
                la = smoothstep(-(_e271), _e273, _e274);
                let _e277 = c_3;
                let _e288 = z;
                let _e297 = t_2;
                lad = ((_e277 * mix(vec3(1f), mix(vec3<f32>(1.06f, 0.9f, 0.8f), vec3<f32>(1.05f, 1.04f, 0.98f), vec3(_e288)), vec3(0.8f))) * (0.84f + (0.26f * _e297)));
                let _e302 = lad;
                let _e310 = i_1;
                let _e313 = r_4;
                let _e315 = h2_(vec2<f32>((_e310 - 7f), _e313));
                lad = (_e302 * mix(vec3(1f), vec3<f32>(0.8f, 0.7f, 0.66f), vec3(step(0.93f, _e315))));
                let _e320 = lad;
                let _e323 = k_3;
                let _e327 = f_2;
                lad = (_e320 * (1f - ((0.34f * _e323) * smoothstep(0.016f, 0.002f, _e327))));
                let _e332 = c_3;
                let _e344 = q_6;
                let _e347 = vn((_e344 * 9f));
                let _e353 = k_3;
                let _e357 = f_2;
                lla = ((mix((_e332 * 1.18f), vec3<f32>(0.56f, 0.455f, 0.345f), vec3(0.62f)) * (0.8f + (0.34f * _e347))) * (1f - ((0.42f * _e353) * smoothstep(0.06f, 0.081f, _e357))));
                let _e363 = lla;
                let _e364 = lad;
                m_6 = (mix(_e363, _e364, vec3(0.62f)) * 0.95f);
                let _e371 = m_6;
                let _e372 = lla;
                let _e373 = lad;
                let _e374 = la;
                let _e377 = k_3;
                let _e382 = q_6;
                let _e385 = fb((_e382 * 0.6f));
                c_3 = (mix(_e371, mix(_e372, _e373, vec3(_e374)), vec3(_e377)) * (0.9f + (0.18f * _e385)));
                let _e389 = c_3;
                let _e393 = q_6;
                let _e397 = rel(10i, (_e393 / vec2(1.3f)));
                c_3 = (_e389 * mix(vec3(1f), _e397, vec3(0.35f)));
                let _e403 = gN;
                let _e407 = f_2;
                let _e414 = f_2;
                let _e422 = k_3;
                gN.y = (_e403.y + (((smoothstep(0.01f, 0f, abs((_e407 - 0.056f))) - smoothstep(0.01f, 0f, abs((_e414 - 0.004f)))) * 0.85f) * _e422));
                let _e425 = gN;
                let _e427 = gN;
                let _e429 = q_6;
                let _e432 = vn((_e429 * 47f));
                let _e433 = q_6;
                let _e439 = vn(((_e433 * 47f) + vec2(9f)));
                let _e446 = k_3;
                let _e448 = (_e427.xy + (((vec2<f32>(_e432, _e439) - vec2(0.5f)) * 0.5f) * _e446));
                gN.x = _e448.x;
                gN.y = _e448.y;
                gR = 0.93f;
                let _e454 = c_3;
                let _e459 = vP;
                c_3 = (_e454 * (0.86f + (0.14f * smoothstep(0f, 1.6f, _e459.y))));
                let _e465 = c_3;
                let _e468 = q_6;
                let _e469 = W_4;
                let _e470 = chor(_e468, _e469);
                c_3 = (_e465 * (1f - (0.34f * _e470)));
            }
        } else {
            let _e474 = id;
            if (_e474 == 1i) {
                {
                    let _e477 = c_3;
                    let _e481 = q_6;
                    let _e485 = rel(10i, (_e481 / vec2(2.2f)));
                    c_3 = (_e477 * mix(vec3(1f), _e485, vec3(0.65f)));
                    let _e491 = q_6;
                    let _e495 = nrm(10i, (_e491 / vec2(2.2f)));
                    n_4 = _e495;
                    let _e497 = gN;
                    let _e499 = gN;
                    let _e501 = n_4;
                    let _e505 = (_e499.xy + (_e501.xy * 0.45f));
                    gN.x = _e505.x;
                    gN.y = _e505.y;
                    gR = 0.93f;
                    let _e511 = c_3;
                    let _e513 = q_6;
                    let _e514 = vP;
                    let _e516 = edad(_e513, _e514.y);
                    c_3 = (_e511 * mix(1f, _e516, 0.42f));
                    let _e520 = c_3;
                    let _e523 = q_6;
                    let _e526 = fb((_e523 * 0.5f));
                    c_3 = (_e520 * (0.93f + (0.12f * _e526)));
                    let _e531 = q_6;
                    let _e532 = W_4;
                    gasta((&c_3), _e531, _e532);
                }
            } else {
                let _e534 = id;
                if (_e534 == 2i) {
                    {
                        {
                            let _e538 = q_6;
                            let _e546 = rel(18i, ((_e538.yx / vec2<f32>(1.3f, 1f)) * 0.9f));
                            t_3 = _e546;
                            let _e548 = t_3;
                            l_9 = dot(_e548, vec3<f32>(0.4f, 0.4f, 0.2f));
                            let _e555 = c_3;
                            let _e558 = l_9;
                            let _e562 = q_6;
                            let _e567 = fb((_e562 * vec2<f32>(11f, 1.2f)));
                            c_3 = (_e555 * (0.4f + ((0.8f * _e558) * (0.55f + (0.85f * _e567)))));
                            let _e573 = c_3;
                            let _e578 = q_6;
                            let _e583 = vn((_e578 * vec2<f32>(34f, 1.1f)));
                            c_3 = (_e573 * (1f - (0.32f * smoothstep(0.6f, 0.74f, _e583))));
                            let _e589 = gN;
                            let _e591 = q_6;
                            let _e596 = vn((_e591 * vec2<f32>(40f, 1.5f)));
                            gN.x = (_e589.x + ((_e596 - 0.5f) * 0.9f));
                            gR = 0.86f;
                        }
                    }
                } else {
                    let _e603 = id;
                    if (_e603 == 3i) {
                        {
                            {
                                let _e606 = q_6;
                                let _e608 = q_6;
                                s = vec2<f32>(_e606.y, _e608.x);
                                let _e613 = s;
                                let _e621 = rel(18i, ((_e613.yx / vec2<f32>(1.3f, 1f)) * 0.9f));
                                t_4 = _e621;
                                let _e623 = t_4;
                                l_10 = dot(_e623, vec3<f32>(0.4f, 0.4f, 0.2f));
                                let _e630 = c_3;
                                let _e633 = l_10;
                                let _e637 = q_6;
                                let _e642 = fb((_e637 * vec2<f32>(1.2f, 11f)));
                                c_3 = (_e630 * (0.4f + ((0.8f * _e633) * (0.55f + (0.85f * _e642)))));
                                let _e648 = c_3;
                                let _e653 = q_6;
                                let _e658 = vn((_e653 * vec2<f32>(0.9f, 26f)));
                                c_3 = (_e648 * (1f - (0.55f * smoothstep(0.62f, 0.7f, _e658))));
                                let _e664 = gN;
                                let _e666 = q_6;
                                let _e671 = vn((_e666 * vec2<f32>(1.5f, 40f)));
                                gN.y = (_e664.y + ((_e671 - 0.5f) * 0.9f));
                                gR = 0.86f;
                            }
                        }
                    } else {
                        let _e678 = id;
                        if (_e678 == 4i) {
                            {
                                let _e681 = c_3;
                                let _e685 = q_6;
                                let _e689 = br(1i, (_e685 / vec2(2.5f)));
                                let _e695 = q_6;
                                let _e698 = fb((_e695 * 3f));
                                c_3 = (_e681 * (mix(vec3(1f), _e689, vec3(0.9f)) * (0.93f + (0.14f * _e698))));
                                let _e704 = q_6;
                                bn(1i, (_e704 / vec2(2.5f)), 0.8f);
                                let _e709 = c_3;
                                let _e711 = q_6;
                                let _e712 = vP;
                                let _e714 = edad(_e711, _e712.y);
                                c_3 = (_e709 * mix(1f, _e714, 0.75f));
                                gR = 0.82f;
                            }
                        } else {
                            let _e719 = id;
                            if (_e719 == 5i) {
                                {
                                    let _e724 = q_6;
                                    let _e727 = q_6;
                                    yy_1 = (_e724.y + (0.05f * sin((_e727.y * 2.1f))));
                                    let _e735 = yy_1;
                                    let _e736 = H_3;
                                    r_5 = floor((_e735 / _e736));
                                    let _e740 = r_5;
                                    let _e743 = h2_(vec2<f32>(_e740, 3.7f));
                                    o_1 = _e743;
                                    let _e747 = r_5;
                                    let _e750 = h2_(vec2<f32>(_e747, 9.1f));
                                    A = (0.46f + (0.4f * _e750));
                                    let _e754 = q_6;
                                    let _e756 = A;
                                    let _e758 = o_1;
                                    bx = ((_e754.x / _e756) + (_e758 * 7f));
                                    let _e763 = bx;
                                    let _e765 = bx;
                                    let _e768 = o_1;
                                    bx = (_e763 + (0.22f * sin(((_e765 * 2.7f) + (_e768 * 9f)))));
                                    let _e775 = bx;
                                    let _e776 = yy_1;
                                    let _e777 = H_3;
                                    b_2 = vec2<f32>(_e775, (_e776 / _e777));
                                    let _e781 = b_2;
                                    let _e784 = r_5;
                                    id_1 = vec2<f32>(floor(_e781.x), _e784);
                                    let _e787 = b_2;
                                    f_3 = fract(_e787);
                                    let _e790 = q_6;
                                    let _e792 = fwidth(_e790.y);
                                    w_3 = (_e792 + 0.002f);
                                    let _e799 = w_3;
                                    k_4 = (1f - smoothstep(0.02f, 0.16f, _e799));
                                    let _e803 = f_3;
                                    let _e805 = f_3;
                                    let _e809 = A;
                                    let _e810 = H_3;
                                    e_2 = (min(_e803, (vec2(1f) - _e805)) * vec2<f32>(_e809, _e810));
                                    let _e814 = e_2;
                                    let _e816 = e_2;
                                    let _e820 = q_6;
                                    let _e823 = vn((_e820 * 9f));
                                    d_2 = (min(_e814.x, _e816.y) + (0.006f * (_e823 - 0.5f)));
                                    let _e832 = w_3;
                                    let _e834 = d_2;
                                    j = (1f - smoothstep(0.001f, (0.009f + _e832), _e834));
                                    let _e838 = id_1;
                                    let _e842 = h2_((_e838 + vec2(0.5f)));
                                    t_5 = _e842;
                                    let _e844 = id_1;
                                    let _e848 = h2_((_e844 + vec2(17f)));
                                    u_2 = _e848;
                                    let _e850 = id_1;
                                    let _e854 = h2_((_e850 + vec2(41f)));
                                    z_1 = _e854;
                                    let _e856 = c_3;
                                    let _e860 = q_6;
                                    let _e864 = t_5;
                                    let _e865 = u_2;
                                    let _e869 = k_4;
                                    let _e872 = br(0i, ((_e860 / vec2(2.9f)) + ((vec2<f32>(_e864, _e865) * 0.37f) * _e869)));
                                    c_3 = (_e856 * mix(vec3(1f), _e872, vec3(1f)));
                                    let _e877 = c_3;
                                    let _e881 = t_5;
                                    let _e884 = k_4;
                                    c_3 = (_e877 * mix(1f, (0.74f + (0.42f * _e881)), _e884));
                                    let _e887 = c_3;
                                    let _e890 = u_2;
                                    if (_e890 < 0.22f) {
                                        local_7 = vec3<f32>(1.03f, 0.89f, 0.74f);
                                    } else {
                                        let _e897 = u_2;
                                        if (_e897 < 0.42f) {
                                            local_6 = vec3<f32>(1.03f, 0.97f, 0.88f);
                                        } else {
                                            let _e904 = u_2;
                                            if (_e904 > 0.88f) {
                                                local_5 = vec3<f32>(0.84f, 0.87f, 0.92f);
                                            } else {
                                                local_5 = vec3(1f);
                                            }
                                            let _e914 = local_5;
                                            local_6 = _e914;
                                        }
                                        let _e916 = local_6;
                                        local_7 = _e916;
                                    }
                                    let _e918 = local_7;
                                    let _e920 = k_4;
                                    c_3 = (_e887 * mix(vec3(1f), _e918, vec3((0.85f * _e920))));
                                    let _e925 = c_3;
                                    let _e928 = j;
                                    let _e930 = k_4;
                                    let _e934 = z_1;
                                    c_3 = (_e925 * (1f - (((0.34f * _e928) * _e930) * (0.4f + (0.6f * _e934)))));
                                    let _e941 = q_6;
                                    let _e945 = t_5;
                                    let _e946 = u_2;
                                    let _e950 = k_4;
                                    bn(0i, ((_e941 / vec2(2.9f)) + ((vec2<f32>(_e945, _e946) * 0.37f) * _e950)), 0.95f);
                                    let _e956 = e_2;
                                    let _e960 = f_3;
                                    let _e966 = k_4;
                                    g = ((smoothstep(vec2(0.016f), vec2(0f), _e956) * sign((_e960 - vec2(0.5f)))) * _e966);
                                    let _e969 = gN;
                                    let _e971 = gN;
                                    let _e973 = g;
                                    let _e976 = (_e971.xy + (_e973 * 0.4f));
                                    gN.x = _e976.x;
                                    gN.y = _e976.y;
                                    let _e981 = gN;
                                    let _e983 = gN;
                                    let _e985 = t_5;
                                    let _e986 = z_1;
                                    let _e993 = k_4;
                                    let _e995 = (_e983.xy + (((vec2<f32>(_e985, _e986) - vec2(0.5f)) * 0.1f) * _e993));
                                    gN.x = _e995.x;
                                    gN.y = _e995.y;
                                    let _e1000 = gN;
                                    let _e1002 = gN;
                                    let _e1004 = q_6;
                                    let _e1007 = vn((_e1004 * 13f));
                                    let _e1008 = q_6;
                                    let _e1014 = vn(((_e1008 * 13f) + vec2(40f)));
                                    let _e1021 = k_4;
                                    let _e1024 = z_1;
                                    let _e1027 = (_e1002.xy + ((((vec2<f32>(_e1007, _e1014) - vec2(0.5f)) * 0.35f) * _e1021) * step(0.6f, _e1024)));
                                    gN.x = _e1027.x;
                                    gN.y = _e1027.y;
                                    let _e1032 = c_3;
                                    let _e1033 = q_6;
                                    let _e1034 = vP;
                                    let _e1036 = edad(_e1033, _e1034.y);
                                    c_3 = (_e1032 * _e1036);
                                    let _e1038 = c_3;
                                    let _e1039 = c_3;
                                    let _e1048 = q_6;
                                    let _e1054 = fb(((_e1048 * 0.16f) + vec2(30f)));
                                    c_3 = mix(_e1038, (_e1039 * vec3<f32>(1.1f, 0.8f, 0.52f)), vec3((0.62f * smoothstep(0.42f, 0.72f, _e1054))));
                                    let _e1059 = c_3;
                                    let _e1060 = c_3;
                                    let _e1069 = q_6;
                                    let _e1077 = fb(((_e1069 * vec2<f32>(0.5f, 0.22f)) + vec2(60f)));
                                    c_3 = mix(_e1059, (_e1060 * vec3<f32>(0.6f, 0.58f, 0.56f)), vec3((0.55f * smoothstep(0.55f, 0.78f, _e1077))));
                                    let _e1082 = gR;
                                    gR = mix(_e1082, 0.95f, 0.4f);
                                }
                            } else {
                                let _e1086 = id;
                                if (_e1086 == 6i) {
                                    {
                                        let _e1089 = c_3;
                                        let _e1091 = q_6;
                                        let _e1095 = br(2i, (_e1091 / vec2(2.1f)));
                                        let _e1097 = q_6;
                                        let _e1105 = br(2i, ((_e1097.yx / vec2(2.45f)) + vec2(0.4f)));
                                        let _e1109 = q_6;
                                        let _e1115 = fb(((_e1109 * 0.4f) + vec2(7f)));
                                        let _e1123 = q_6;
                                        let _e1130 = br(2i, ((_e1123 / vec2(5.3f)) + vec2(0.37f)));
                                        c_3 = (_e1089 * (mix(_e1095, _e1105, vec3((0.75f * smoothstep(0.46f, 0.56f, _e1115)))) * mix(vec3(1f), _e1130, vec3(0.35f))));
                                        let _e1137 = q_6;
                                        bn(2i, (_e1137 / vec2(2.1f)), 1.1f);
                                        let _e1142 = c_3;
                                        let _e1143 = q_6;
                                        let _e1144 = vP;
                                        let _e1146 = edad(_e1143, _e1144.y);
                                        c_3 = (_e1142 * _e1146);
                                        let _e1148 = c_3;
                                        let _e1149 = c_3;
                                        let _e1158 = q_6;
                                        let _e1162 = q_6;
                                        let _e1170 = fb((vec2<f32>((_e1158.x * 0.35f), (_e1162.y * 0.5f)) + vec2(3f)));
                                        let _e1174 = vP;
                                        c_3 = mix(_e1148, (_e1149 * vec3<f32>(0.6f, 0.62f, 0.6f)), vec3((0.75f * smoothstep(0.42f, 0.7f, ((_e1170 * 0.7f) + (0.09f * clamp((_e1174.y - 4f), 0f, 4f)))))));
                                        gR = 0.95f;
                                    }
                                } else {
                                    let _e1188 = id;
                                    if (_e1188 == 7i) {
                                        {
                                            let _e1191 = q_6;
                                            p_16 = (_e1191 / vec2<f32>(2.35f, 2.5f));
                                            let _e1198 = p_16;
                                            let _e1199 = rel(13i, _e1198);
                                            t_6 = _e1199;
                                            let _e1201 = t_6;
                                            l_11 = dot(_e1201, vec3<f32>(0.3f, 0.6f, 0.1f));
                                            let _e1208 = c_3;
                                            let _e1209 = l_11;
                                            let _e1211 = t_6;
                                            c_3 = (_e1208 * mix(vec3(_e1209), _e1211, vec3(0.42f)));
                                            let _e1217 = p_16;
                                            let _e1218 = nrm(13i, _e1217);
                                            n_5 = _e1218;
                                            let _e1220 = gN;
                                            let _e1222 = gN;
                                            let _e1224 = n_5;
                                            let _e1230 = (_e1222.xy + (_e1224.xy * vec2<f32>(1.1f, 1f)));
                                            gN.x = _e1230.x;
                                            gN.y = _e1230.y;
                                            gR = 0.9f;
                                            let _e1236 = c_3;
                                            let _e1239 = q_6;
                                            let _e1242 = fb((_e1239 * 0.35f));
                                            c_3 = (_e1236 * (0.66f + (0.7f * _e1242)));
                                            {
                                                let _e1246 = q_6;
                                                ti = floor((_e1246 / vec2<f32>(0.215f, 0.42f)));
                                                let _e1253 = ti;
                                                let _e1254 = h2_(_e1253);
                                                u_3 = _e1254;
                                                let _e1256 = c_3;
                                                let _e1259 = u_3;
                                                c_3 = (_e1256 * (0.72f + (0.56f * _e1259)));
                                                let _e1263 = c_3;
                                                let _e1264 = c_3;
                                                let _e1273 = ti;
                                                let _e1277 = h2_((_e1273 + vec2(9f)));
                                                c_3 = mix(_e1263, (_e1264.yyy * vec3<f32>(1.35f, 1.12f, 0.86f)), vec3((0.55f * step(0.55f, _e1277))));
                                            }
                                            let _e1282 = c_3;
                                            let _e1289 = l_11;
                                            let _e1296 = q_6;
                                            let _e1302 = fb(((_e1296 * 0.55f) + vec2(9f)));
                                            c_3 = mix(_e1282, (vec3<f32>(0.15f, 0.135f, 0.11f) * (0.6f + (0.6f * _e1289))), vec3((0.62f * smoothstep(0.5f, 0.74f, _e1302))));
                                        }
                                    } else {
                                        let _e1307 = id;
                                        if (_e1307 == 8i) {
                                            {
                                                gR = 0.55f;
                                            }
                                        } else {
                                            let _e1311 = id;
                                            if (_e1311 == 9i) {
                                                {
                                                    {
                                                        let _e1314 = q_6;
                                                        let _e1316 = fwidth(_e1314.y);
                                                        w_4 = _e1316;
                                                        let _e1321 = w_4;
                                                        k_5 = (1f - smoothstep(0.012f, 0.04f, _e1321));
                                                        let _e1325 = q_6;
                                                        f_4 = fract((_e1325.y / 0.035f));
                                                        let _e1331 = c_3;
                                                        let _e1337 = f_4;
                                                        let _e1342 = f_4;
                                                        let _e1346 = k_5;
                                                        let _e1350 = q_6;
                                                        let _e1355 = fb((_e1350 * vec2<f32>(1f, 5f)));
                                                        c_3 = (_e1331 * (mix(1f, (0.62f + ((0.5f * smoothstep(0f, 0.35f, _e1337)) * smoothstep(1f, 0.8f, _e1342))), _e1346) * (0.92f + (0.16f * _e1355))));
                                                        let _e1361 = gN;
                                                        let _e1363 = f_4;
                                                        let _e1368 = k_5;
                                                        gN.y = (_e1361.y + (((_e1363 - 0.45f) * 0.7f) * _e1368));
                                                        gR = 0.62f;
                                                        let _e1374 = global.U_DE[4];
                                                        if (_e1374.x > 0.01f) {
                                                            {
                                                                let _e1378 = vP;
                                                                let _e1380 = vP;
                                                                let _e1385 = vP;
                                                                b_3 = vec2<f32>(((_e1378.x + _e1380.z) * 0.21f), (_e1385.y * 0.33f));
                                                                let _e1397 = global.U_DE[4];
                                                                let _e1402 = b_3;
                                                                let _e1406 = vn((_e1402 + vec2(7f)));
                                                                let _e1413 = f_4;
                                                                let _e1416 = k_5;
                                                                let _e1421 = k_5;
                                                                gE = (((vec3<f32>(1f, 0.66f, 0.34f) * _e1397.x) * smoothstep(0.45f, 0.62f, _e1406)) * ((0.035f + ((0.42f * smoothstep(0.3f, 0f, _e1413)) * _e1416)) + (0.05f * (1f - _e1421))));
                                                            }
                                                        }
                                                    }
                                                }
                                            } else {
                                                let _e1426 = id;
                                                if (_e1426 == 10i) {
                                                    {
                                                        {
                                                            let _e1430 = q_6;
                                                            let _e1436 = rel(18i, (_e1430.yx / vec2<f32>(1.3f, 1f)));
                                                            t_7 = _e1436;
                                                            let _e1438 = c_3;
                                                            let _e1441 = t_7;
                                                            let _e1447 = q_6;
                                                            let _e1450 = fb((_e1447 * 3f));
                                                            c_3 = (_e1438 * (mix(vec3(1f), _e1441, vec3(0.35f)) * (0.88f + (0.2f * _e1450))));
                                                            gR = 0.55f;
                                                        }
                                                    }
                                                } else {
                                                    let _e1456 = id;
                                                    if (_e1456 == 11i) {
                                                        {
                                                            {
                                                                let _e1459 = q_6;
                                                                let _e1466 = q_6;
                                                                g_1 = vec2<f32>((fract((_e1459.x / 0.3f)) * 0.3f), _e1466.y);
                                                                let _e1470 = q_6;
                                                                let _e1472 = fwidth(_e1470.x);
                                                                let _e1473 = q_6;
                                                                let _e1475 = fwidth(_e1473.y);
                                                                w_5 = ((_e1472 + _e1475) + 0.001f);
                                                                let _e1483 = w_5;
                                                                let _e1485 = g_1;
                                                                let _e1488 = g_1;
                                                                h = (1f - smoothstep(0.016f, (0.017f + _e1483), min(_e1485.x, (0.3f - _e1488.x))));
                                                                let _e1495 = h;
                                                                let _e1499 = w_5;
                                                                let _e1501 = g_1;
                                                                h = max(_e1495, (1f - smoothstep(0.014f, (0.015f + _e1499), abs((_e1501.y - 0.24f)))));
                                                                let _e1509 = q_6;
                                                                let _e1515 = g_1;
                                                                id_2 = vec2<f32>(floor((_e1509.x / 0.3f)), step(0.24f, _e1515.y));
                                                                let _e1520 = c_3;
                                                                let _e1523 = id_2;
                                                                let _e1527 = h2_((_e1523 + vec2(7f)));
                                                                let _e1532 = q_6;
                                                                let _e1535 = fb((_e1532 * 5f));
                                                                c_3 = (_e1520 * ((0.72f + (0.42f * _e1527)) * (0.7f + (0.45f * _e1535))));
                                                                let _e1540 = c_3;
                                                                let _e1548 = q_6;
                                                                let _e1554 = fb(((_e1548 * 3.1f) + vec2(4f)));
                                                                c_3 = mix(_e1540, vec3<f32>(0.34f, 0.31f, 0.26f), vec3((0.55f * smoothstep(0.5f, 0.72f, _e1554))));
                                                                let _e1559 = c_3;
                                                                let _e1564 = q_6;
                                                                let _e1570 = fb(((_e1564 * 1.7f) + vec2(9f)));
                                                                c_3 = (_e1559 * (1f - (0.45f * smoothstep(0.55f, 0.75f, _e1570))));
                                                                let _e1575 = c_3;
                                                                let _e1582 = q_6;
                                                                let _e1585 = vn((_e1582 * 31f));
                                                                let _e1589 = h;
                                                                c_3 = mix(_e1575, (vec3<f32>(0.04f, 0.026f, 0.019f) * (0.7f + (0.8f * _e1585))), vec3(_e1589));
                                                                gR = 0.9f;
                                                            }
                                                        }
                                                    } else {
                                                        let _e1593 = id;
                                                        if (_e1593 == 12i) {
                                                            {
                                                                {
                                                                    let _e1598 = q_6;
                                                                    let _e1600 = H_4;
                                                                    r_6 = floor((_e1598.y / _e1600));
                                                                    let _e1606 = q_6;
                                                                    let _e1608 = L_1;
                                                                    let _e1610 = r_6;
                                                                    let _e1613 = h2_(vec2<f32>(_e1610, 1f));
                                                                    x_3 = ((_e1606.x / _e1608) + _e1613);
                                                                    let _e1616 = x_3;
                                                                    i_2 = floor(_e1616);
                                                                    let _e1619 = x_3;
                                                                    let _e1621 = L_1;
                                                                    let _e1623 = q_6;
                                                                    let _e1625 = r_6;
                                                                    let _e1626 = H_4;
                                                                    let _e1630 = L_1;
                                                                    let _e1631 = x_3;
                                                                    let _e1633 = L_1;
                                                                    let _e1636 = H_4;
                                                                    let _e1637 = q_6;
                                                                    let _e1640 = r_6;
                                                                    let _e1641 = H_4;
                                                                    e_3 = min(vec2<f32>((fract(_e1619) * _e1621), (_e1623.y - (_e1625 * _e1626))), vec2<f32>((_e1630 - (fract(_e1631) * _e1633)), ((_e1636 - _e1637.y) + (_e1640 * _e1641))));
                                                                    let _e1647 = q_6;
                                                                    let _e1649 = fwidth(_e1647.x);
                                                                    let _e1650 = q_6;
                                                                    let _e1652 = fwidth(_e1650.y);
                                                                    w_6 = ((_e1649 + _e1652) + 0.001f);
                                                                    let _e1660 = w_6;
                                                                    let _e1662 = e_3;
                                                                    let _e1664 = e_3;
                                                                    l_12 = (1f - smoothstep(0.003f, (0.004f + _e1660), min(_e1662.x, _e1664.y)));
                                                                    let _e1670 = c_3;
                                                                    let _e1673 = i_2;
                                                                    let _e1674 = r_6;
                                                                    let _e1676 = h2_(vec2<f32>(_e1673, _e1674));
                                                                    let _e1681 = q_6;
                                                                    let _e1684 = vn((_e1681 * 170f));
                                                                    let _e1690 = q_6;
                                                                    let _e1693 = fb((_e1690 * 0.9f));
                                                                    c_3 = (_e1670 * (((0.86f + (0.26f * _e1676)) * (0.8f + (0.4f * _e1684))) * (0.88f + (0.2f * _e1693))));
                                                                    let _e1698 = c_3;
                                                                    let _e1701 = l_12;
                                                                    let _e1705 = w_6;
                                                                    c_3 = (_e1698 * (1f - ((0.5f * _e1701) * min(1f, (0.012f / _e1705)))));
                                                                    gR = 0.72f;
                                                                }
                                                            }
                                                        } else {
                                                            let _e1712 = id;
                                                            if (_e1712 == 13i) {
                                                                {
                                                                    {
                                                                        let _e1715 = q_6;
                                                                        s_1 = (_e1715 * vec2<f32>(13f, 17f));
                                                                        let _e1721 = s_1;
                                                                        n_6 = floor(_e1721);
                                                                        let _e1724 = s_1;
                                                                        let _e1725 = n_6;
                                                                        f_5 = (_e1724 - _e1725);
                                                                        loop {
                                                                            let _e1738 = j_1;
                                                                            if !((_e1738 <= 1i)) {
                                                                                break;
                                                                            }
                                                                            i_3 = -1i;
                                                                            loop {
                                                                                let _e1748 = i_3;
                                                                                if !((_e1748 <= 1i)) {
                                                                                    break;
                                                                                }
                                                                                {
                                                                                    let _e1755 = i_3;
                                                                                    let _e1757 = j_1;
                                                                                    g_2 = vec2<f32>(f32(_e1755), f32(_e1757));
                                                                                    let _e1761 = g_2;
                                                                                    let _e1766 = n_6;
                                                                                    let _e1767 = g_2;
                                                                                    let _e1769 = h2_((_e1766 + _e1767));
                                                                                    let _e1770 = n_6;
                                                                                    let _e1771 = g_2;
                                                                                    let _e1776 = h2_(((_e1770 + _e1771) + vec2(37f)));
                                                                                    let _e1780 = f_5;
                                                                                    p_17 = (((_e1761 + vec2(0.15f)) + (0.7f * vec2<f32>(_e1769, _e1776))) - _e1780);
                                                                                    let _e1783 = p_17;
                                                                                    let _e1784 = p_17;
                                                                                    d_3 = dot(_e1783, _e1784);
                                                                                    let _e1787 = d_3;
                                                                                    let _e1788 = a_1;
                                                                                    if (_e1787 < _e1788) {
                                                                                        {
                                                                                            let _e1790 = a_1;
                                                                                            b_4 = _e1790;
                                                                                            let _e1791 = d_3;
                                                                                            a_1 = _e1791;
                                                                                            let _e1792 = n_6;
                                                                                            let _e1793 = g_2;
                                                                                            let _e1798 = h2_(((_e1792 + _e1793) + vec2(11f)));
                                                                                            h_1 = _e1798;
                                                                                        }
                                                                                    } else {
                                                                                        let _e1799 = b_4;
                                                                                        let _e1800 = d_3;
                                                                                        b_4 = min(_e1799, _e1800);
                                                                                    }
                                                                                }
                                                                                continuing {
                                                                                    let _e1752 = i_3;
                                                                                    i_3 = (_e1752 + 1i);
                                                                                }
                                                                            }
                                                                            continuing {
                                                                                let _e1742 = j_1;
                                                                                j_1 = (_e1742 + 1i);
                                                                            }
                                                                        }
                                                                        let _e1804 = b_4;
                                                                        let _e1806 = a_1;
                                                                        k_6 = smoothstep(0.02f, 0.3f, (sqrt(_e1804) - sqrt(_e1806)));
                                                                        let _e1815 = c_3;
                                                                        let _e1818 = h_1;
                                                                        let _e1822 = k_6;
                                                                        let _e1826 = q_6;
                                                                        let _e1828 = fwidth(_e1826.x);
                                                                        c_3 = mix(vec3<f32>(0.1f, 0.09f, 0.07f), (_e1815 * (0.65f + (0.7f * _e1818))), vec3(mix(_e1822, 0.6f, smoothstep(0.02f, 0.1f, _e1828))));
                                                                        gR = 0.7f;
                                                                    }
                                                                }
                                                            } else {
                                                                let _e1834 = id;
                                                                if (_e1834 == 14i) {
                                                                    {
                                                                        let _e1837 = c_3;
                                                                        let _e1844 = c_3;
                                                                        c_3 = (mix(vec3(dot(_e1837, vec3<f32>(0.36f, 0.42f, 0.22f))), _e1844, vec3(0.82f)) * 1.04f);
                                                                        let _e1852 = q_6;
                                                                        let _e1855 = q_6;
                                                                        let _e1859 = q_6;
                                                                        let _e1865 = vn(vec2<f32>((_e1855.x * 1.7f), floor((_e1859.y * 4f))));
                                                                        let _e1868 = H_5;
                                                                        r_7 = floor(((_e1852.y + (0.006f * _e1865)) / _e1868));
                                                                        let _e1874 = q_6;
                                                                        let _e1876 = L_2;
                                                                        let _e1879 = r_7;
                                                                        let _e1888 = r_7;
                                                                        let _e1891 = h2_(vec2<f32>(_e1888, 3f));
                                                                        x_4 = (((_e1874.x / _e1876) + (0.5f * (_e1879 - (floor((_e1879 / 2f)) * 2f)))) + (0.16f * _e1891));
                                                                        let _e1895 = x_4;
                                                                        i_4 = floor(_e1895);
                                                                        let _e1898 = q_6;
                                                                        let _e1900 = fwidth(_e1898.y);
                                                                        w_7 = ((_e1900 * 1.2f) + 0.001f);
                                                                        let _e1909 = w_7;
                                                                        k_7 = (1f - smoothstep(0.022f, 0.055f, _e1909));
                                                                        let _e1913 = q_6;
                                                                        let _e1915 = r_7;
                                                                        let _e1916 = H_5;
                                                                        f_6 = (_e1913.y - (_e1915 * _e1916));
                                                                        let _e1920 = x_4;
                                                                        let _e1921 = i_4;
                                                                        let _e1923 = L_2;
                                                                        u_4 = ((_e1920 - _e1921) * _e1923);
                                                                        let _e1926 = f_6;
                                                                        let _e1928 = f_6;
                                                                        let _e1931 = u_4;
                                                                        let _e1932 = L_2;
                                                                        let _e1935 = u_4;
                                                                        let _e1940 = q_6;
                                                                        let _e1943 = vn((_e1940 * 47f));
                                                                        d_4 = (min(min(_e1926, (0.049f - _e1928)), min(_e1931, ((_e1932 - 0.013f) - _e1935))) + (0.004f * (_e1943 - 0.5f)));
                                                                        let _e1949 = w_7;
                                                                        let _e1951 = w_7;
                                                                        let _e1952 = d_4;
                                                                        la_1 = smoothstep(-(_e1949), _e1951, _e1952);
                                                                        let _e1955 = i_4;
                                                                        let _e1956 = r_7;
                                                                        let _e1958 = h2_(vec2<f32>(_e1955, _e1956));
                                                                        t_8 = _e1958;
                                                                        let _e1960 = c_3;
                                                                        let _e1963 = t_8;
                                                                        let _e1973 = i_4;
                                                                        let _e1976 = r_7;
                                                                        let _e1978 = h2_(vec2<f32>((_e1973 + 9f), _e1976));
                                                                        let _e1984 = k_7;
                                                                        let _e1988 = f_6;
                                                                        lad_1 = (((_e1960 * (0.76f + (0.38f * _e1963))) * mix(vec3(1f), vec3<f32>(1.06f, 0.88f, 0.78f), vec3(_e1978))) * (1f - ((0.3f * _e1984) * smoothstep(0.014f, 0f, _e1988))));
                                                                        let _e1994 = c_3;
                                                                        let _e2006 = k_7;
                                                                        let _e2010 = f_6;
                                                                        lla_1 = (mix((_e1994 * 1.15f), vec3<f32>(0.54f, 0.46f, 0.36f), vec3(0.66f)) * (1f - ((0.45f * _e2006) * smoothstep(0.052f, 0.073f, _e2010))));
                                                                        let _e2016 = lla_1;
                                                                        let _e2017 = lad_1;
                                                                        let _e2023 = lla_1;
                                                                        let _e2024 = lad_1;
                                                                        let _e2025 = la_1;
                                                                        let _e2028 = k_7;
                                                                        let _e2033 = q_6;
                                                                        let _e2036 = fb((_e2033 * 0.5f));
                                                                        c_3 = (mix((mix(_e2016, _e2017, vec3(0.68f)) * 0.95f), mix(_e2023, _e2024, vec3(_e2025)), vec3(_e2028)) * (0.92f + (0.16f * _e2036)));
                                                                        let _e2041 = gN;
                                                                        let _e2045 = f_6;
                                                                        let _e2052 = f_6;
                                                                        let _e2057 = k_7;
                                                                        gN.y = (_e2041.y + (((smoothstep(0.008f, 0f, abs((_e2045 - 0.05f))) - smoothstep(0.008f, 0f, _e2052)) * 0.7f) * _e2057));
                                                                        gR = 0.9f;
                                                                        let _e2061 = c_3;
                                                                        let _e2064 = q_6;
                                                                        let _e2065 = W_4;
                                                                        let _e2066 = chor(_e2064, _e2065);
                                                                        c_3 = (_e2061 * (1f - (0.32f * _e2066)));
                                                                    }
                                                                } else {
                                                                    let _e2070 = id;
                                                                    if (_e2070 == 15i) {
                                                                        {
                                                                            let _e2073 = q_6;
                                                                            let _e2075 = q_6;
                                                                            let _e2078 = q_6;
                                                                            let _e2080 = q_6;
                                                                            g_3 = (vec2<f32>((_e2073.x + _e2075.y), (_e2078.y - _e2080.x)) * 0.7071f);
                                                                            let _e2087 = q_6;
                                                                            if (fract((_e2087.x / 0.62f)) > 0.5f) {
                                                                                let _e2094 = g_3;
                                                                                g_3 = (_e2094.yx * vec2<f32>(1f, -1f));
                                                                            }
                                                                            let _e2103 = g_3;
                                                                            let _e2105 = H_6;
                                                                            r_8 = floor((_e2103.y / _e2105));
                                                                            let _e2109 = g_3;
                                                                            let _e2113 = r_8;
                                                                            let _e2116 = h2_(vec2<f32>(_e2113, 2f));
                                                                            x_5 = ((_e2109.x / 0.26f) + _e2116);
                                                                            let _e2119 = x_5;
                                                                            i_5 = floor(_e2119);
                                                                            let _e2122 = q_6;
                                                                            let _e2124 = fwidth(_e2122.y);
                                                                            w_8 = ((_e2124 * 1.4f) + 0.001f);
                                                                            let _e2130 = g_3;
                                                                            let _e2132 = r_8;
                                                                            let _e2133 = H_6;
                                                                            f_7 = (_e2130.y - (_e2132 * _e2133));
                                                                            let _e2137 = x_5;
                                                                            let _e2138 = i_5;
                                                                            u_5 = ((_e2137 - _e2138) * 0.26f);
                                                                            let _e2143 = w_8;
                                                                            let _e2145 = w_8;
                                                                            let _e2146 = f_7;
                                                                            let _e2148 = f_7;
                                                                            let _e2151 = u_5;
                                                                            let _e2153 = u_5;
                                                                            la_2 = smoothstep(-(_e2143), _e2145, min(min(_e2146, (0.06f - _e2148)), min(_e2151, (0.248f - _e2153))));
                                                                            let _e2159 = c_3;
                                                                            let _e2162 = i_5;
                                                                            let _e2163 = r_8;
                                                                            let _e2165 = h2_(vec2<f32>(_e2162, _e2163));
                                                                            lad_2 = (_e2159 * (0.76f + (0.42f * _e2165)));
                                                                            let _e2170 = c_3;
                                                                            let _e2178 = lad_2;
                                                                            let _e2179 = la_2;
                                                                            c_3 = mix(mix(_e2170, vec3<f32>(0.5f, 0.42f, 0.32f), vec3(0.6f)), _e2178, vec3(_e2179));
                                                                            gR = 0.9f;
                                                                        }
                                                                    } else {
                                                                        let _e2183 = id;
                                                                        if (_e2183 == 16i) {
                                                                            {
                                                                                {
                                                                                    let _e2186 = vM;
                                                                                    let _e2187 = vM;
                                                                                    z_2 = (_e2186 - floor((_e2187 + 0.5f)));
                                                                                    let _e2193 = q_6;
                                                                                    let _e2200 = q_6;
                                                                                    g_4 = vec2<f32>((abs((_e2193.x - 0.5f)) * 2f), _e2200.y);
                                                                                    let _e2204 = q_6;
                                                                                    let _e2205 = fwidth(_e2204);
                                                                                    fw = ((_e2205 * 1.5f) + vec2(0.0005f));
                                                                                    let _e2213 = q_6;
                                                                                    let _e2217 = q_6;
                                                                                    let _e2222 = z_2;
                                                                                    let _e2227 = rel(18i, (vec2<f32>((_e2213.y * 1.7f), (_e2217.x * 0.9f)) + vec2((_e2222 * 7f))));
                                                                                    t_9 = _e2227;
                                                                                    let _e2229 = c_3;
                                                                                    let _e2232 = t_9;
                                                                                    let _e2242 = q_6;
                                                                                    let _e2247 = z_2;
                                                                                    let _e2252 = fb(((_e2242 * vec2<f32>(14f, 1.6f)) + vec2((_e2247 * 30f))));
                                                                                    c_3 = (_e2229 * ((0.5f + (0.5f * dot(_e2232, vec3<f32>(0.4f, 0.4f, 0.2f)))) * (0.8f + (0.4f * _e2252))));
                                                                                    let _e2257 = z_2;
                                                                                    if (_e2257 < 0.13f) {
                                                                                        {
                                                                                            let _e2260 = q_6;
                                                                                            x_6 = (_e2260.x * 7f);
                                                                                            let _e2265 = x_6;
                                                                                            f_8 = fract(_e2265);
                                                                                            let _e2268 = f_8;
                                                                                            let _e2270 = f_8;
                                                                                            e_4 = (min(_e2268, (1f - _e2270)) / 7f);
                                                                                            let _e2279 = fw;
                                                                                            let _e2282 = e_4;
                                                                                            l_13 = (1f - smoothstep(0.004f, (0.006f + _e2279.x), _e2282));
                                                                                            let _e2286 = c_3;
                                                                                            let _e2289 = x_6;
                                                                                            let _e2291 = z_2;
                                                                                            let _e2295 = h2_(vec2<f32>(floor(_e2289), (_e2291 * 90f)));
                                                                                            let _e2300 = l_13;
                                                                                            c_3 = (_e2286 * ((0.82f + (0.36f * _e2295)) * (1f - (0.75f * _e2300))));
                                                                                            let _e2306 = gN;
                                                                                            let _e2310 = f_8;
                                                                                            let _e2317 = f_8;
                                                                                            gN.x = (_e2306.x + ((smoothstep(0.012f, 0f, (_e2310 / 7f)) - smoothstep(0.012f, 0f, ((1f - _e2317) / 7f))) * 0.5f));
                                                                                            let _e2326 = f_8;
                                                                                            let _e2333 = q_6;
                                                                                            n_7 = vec2<f32>((((_e2326 - 0.5f) / 7f) * 1.1f), ((abs((fract(((_e2333.y * 3f) + 0.5f)) - 0.5f)) / 3f) * 2.2f));
                                                                                            let _e2352 = fw;
                                                                                            let _e2357 = n_7;
                                                                                            b_5 = (1f - smoothstep(0.011f, (0.013f + (_e2352.x * 2f)), length(_e2357)));
                                                                                            let _e2362 = c_3;
                                                                                            let _e2367 = b_5;
                                                                                            c_3 = mix(_e2362, vec3<f32>(0.03f, 0.027f, 0.025f), vec3((_e2367 * 0.85f)));
                                                                                        }
                                                                                    } else {
                                                                                        {
                                                                                            let _e2372 = z_2;
                                                                                            if (_e2372 < 0.29f) {
                                                                                                local_8 = vec2<f32>(2f, 5f);
                                                                                            } else {
                                                                                                local_8 = vec2<f32>(1f, 3f);
                                                                                            }
                                                                                            let _e2382 = local_8;
                                                                                            N = _e2382;
                                                                                            let _e2384 = g_4;
                                                                                            let _e2385 = N;
                                                                                            f_9 = fract((_e2384 * _e2385));
                                                                                            let _e2389 = f_9;
                                                                                            let _e2391 = f_9;
                                                                                            let _e2395 = N;
                                                                                            e_5 = ((min(_e2389, (vec2(1f) - _e2391)) / _e2395) * vec2<f32>(0.5f, 2.15f));
                                                                                            let _e2402 = fw;
                                                                                            w_9 = (_e2402 * vec2<f32>(1f, 2.15f));
                                                                                            let _e2408 = e_5;
                                                                                            let _e2410 = e_5;
                                                                                            d_5 = min(_e2408.x, _e2410.y);
                                                                                            let _e2414 = w_9;
                                                                                            let _e2416 = w_9;
                                                                                            a_2 = max(_e2414.x, _e2416.y);
                                                                                            let _e2421 = a_2;
                                                                                            let _e2424 = a_2;
                                                                                            let _e2426 = d_5;
                                                                                            l_14 = smoothstep((0.034f - _e2421), (0.036f + _e2424), _e2426);
                                                                                            let _e2429 = l_14;
                                                                                            let _e2433 = a_2;
                                                                                            let _e2435 = d_5;
                                                                                            b_6 = (_e2429 * (1f - smoothstep(0.06f, (0.064f + _e2433), _e2435)));
                                                                                            let _e2440 = e_5;
                                                                                            let _e2442 = e_5;
                                                                                            if (_e2440.x < _e2442.y) {
                                                                                                let _e2445 = f_9;
                                                                                                let _e2450 = q_6;
                                                                                                local_9 = (sign((_e2445.x - 0.5f)) * sign((_e2450.x - 0.5f)));
                                                                                            } else {
                                                                                                local_9 = 0f;
                                                                                            }
                                                                                            let _e2458 = local_9;
                                                                                            o_2 = _e2458;
                                                                                            let _e2460 = e_5;
                                                                                            let _e2462 = e_5;
                                                                                            if (_e2460.y <= _e2462.x) {
                                                                                                let _e2465 = f_9;
                                                                                                local_10 = sign((_e2465.y - 0.5f));
                                                                                            } else {
                                                                                                local_10 = 0f;
                                                                                            }
                                                                                            let _e2472 = local_10;
                                                                                            v_7 = _e2472;
                                                                                            let _e2474 = c_3;
                                                                                            let _e2479 = d_5;
                                                                                            let _e2483 = a_2;
                                                                                            let _e2485 = d_5;
                                                                                            c_3 = (_e2474 * (1f - (0.55f * (smoothstep(0.028f, 0.034f, _e2479) - smoothstep(0.034f, (0.042f + _e2483), _e2485)))));
                                                                                            let _e2491 = c_3;
                                                                                            let _e2494 = b_6;
                                                                                            let _e2496 = v_7;
                                                                                            let _e2502 = b_6;
                                                                                            let _e2504 = v_7;
                                                                                            c_3 = (_e2491 * ((1f - ((0.22f * _e2494) * max(_e2496, 0f))) + ((0.3f * _e2502) * max(-(_e2504), 0f))));
                                                                                            let _e2511 = gN;
                                                                                            let _e2513 = gN;
                                                                                            let _e2515 = o_2;
                                                                                            let _e2516 = v_7;
                                                                                            let _e2518 = b_6;
                                                                                            let _e2522 = (_e2513.xy + ((vec2<f32>(_e2515, _e2516) * _e2518) * 0.55f));
                                                                                            gN.x = _e2522.x;
                                                                                            gN.y = _e2522.y;
                                                                                            let _e2527 = c_3;
                                                                                            let _e2533 = fw;
                                                                                            let _e2536 = g_4;
                                                                                            c_3 = (_e2527 * (1f - (0.8f * (1f - smoothstep(0f, (0.01f + _e2533.x), _e2536.x)))));
                                                                                        }
                                                                                    }
                                                                                    let _e2543 = c_3;
                                                                                    let _e2548 = q_6;
                                                                                    let _e2552 = q_6;
                                                                                    let _e2557 = vn((_e2552 * vec2<f32>(9f, 4f)));
                                                                                    c_3 = (_e2543 * (1f - ((0.45f * smoothstep(0.16f, 0f, _e2548.y)) * _e2557)));
                                                                                    gR = 0.72f;
                                                                                }
                                                                            }
                                                                        } else {
                                                                            let _e2562 = id;
                                                                            if (_e2562 == 17i) {
                                                                                {
                                                                                    {
                                                                                        let _e2567 = q_6;
                                                                                        let _e2571 = H_7;
                                                                                        r_9 = floor(((_e2567.y + 0.1f) / _e2571));
                                                                                        let _e2575 = q_6;
                                                                                        let _e2579 = r_9;
                                                                                        let _e2580 = H_7;
                                                                                        f_10 = ((_e2575.y + 0.1f) - (_e2579 * _e2580));
                                                                                        let _e2584 = q_6;
                                                                                        let _e2586 = fwidth(_e2584.y);
                                                                                        w_10 = (_e2586 + 0.001f);
                                                                                        let _e2593 = w_10;
                                                                                        let _e2595 = f_10;
                                                                                        let _e2596 = H_7;
                                                                                        let _e2597 = f_10;
                                                                                        l_15 = (1f - smoothstep(0.004f, (0.006f + _e2593), min(_e2595, (_e2596 - _e2597))));
                                                                                        let _e2603 = c_3;
                                                                                        let _e2607 = q_6;
                                                                                        let _e2611 = br(1i, (_e2607 / vec2(1.4f)));
                                                                                        let _e2617 = r_9;
                                                                                        let _e2618 = vP;
                                                                                        let _e2623 = vP;
                                                                                        let _e2630 = h2_(vec2<f32>(_e2617, (floor((_e2618.x * 0.7f)) + floor((_e2623.z * 0.7f)))));
                                                                                        c_3 = (_e2603 * (mix(vec3(1f), _e2611, vec3(0.9f)) * (0.82f + (0.3f * _e2630))));
                                                                                        let _e2636 = q_6;
                                                                                        bn(1i, (_e2636 / vec2(1.4f)), 0.9f);
                                                                                        let _e2641 = q_6;
                                                                                        let _e2644 = vn((_e2641 * 62f));
                                                                                        let _e2645 = q_6;
                                                                                        let _e2651 = vn(((_e2645 * 33f) + vec2(4f)));
                                                                                        p_18 = (_e2644 * _e2651);
                                                                                        let _e2654 = c_3;
                                                                                        let _e2659 = p_18;
                                                                                        let _e2665 = w_10;
                                                                                        c_3 = (_e2654 * (1f - ((0.3f * smoothstep(0.36f, 0.72f, _e2659)) * (1f - smoothstep(0.004f, 0.02f, _e2665)))));
                                                                                        let _e2671 = c_3;
                                                                                        let _e2674 = l_15;
                                                                                        let _e2678 = w_10;
                                                                                        c_3 = (_e2671 * (1f - ((0.4f * _e2674) * min(1f, (0.01f / _e2678)))));
                                                                                        let _e2684 = c_3;
                                                                                        let _e2689 = q_6;
                                                                                        let _e2692 = q_6;
                                                                                        let _e2695 = fb((_e2692 * 2f));
                                                                                        c_3 = (_e2684 * mix(1f, 0.66f, (smoothstep(0.55f, 0.1f, (_e2689.y + (0.3f * _e2695))) * 0.6f)));
                                                                                        gR = 0.9f;
                                                                                    }
                                                                                }
                                                                            } else {
                                                                                let _e2704 = id;
                                                                                if (_e2704 == 18i) {
                                                                                    {
                                                                                        {
                                                                                            let _e2707 = q_6;
                                                                                            f_11 = (abs((fract((_e2707.y / 0.62f)) - 0.5f)) * 0.62f);
                                                                                            let _e2718 = q_6;
                                                                                            let _e2720 = fwidth(_e2718.y);
                                                                                            w_11 = (_e2720 + 0.002f);
                                                                                            let _e2727 = w_11;
                                                                                            let _e2729 = f_11;
                                                                                            l_16 = (1f - smoothstep(0.009f, (0.009f + _e2727), _e2729));
                                                                                            let _e2733 = c_3;
                                                                                            let _e2737 = q_6;
                                                                                            let _e2741 = rel(10i, (_e2737 / vec2(2.2f)));
                                                                                            let _e2747 = q_6;
                                                                                            let _e2750 = fb((_e2747 * 0.5f));
                                                                                            c_3 = (_e2733 * (mix(vec3(1f), _e2741, vec3(0.6f)) * (0.93f + (0.12f * _e2750))));
                                                                                            let _e2755 = c_3;
                                                                                            let _e2756 = c_3;
                                                                                            let _e2763 = c_3;
                                                                                            let _e2767 = c_3;
                                                                                            let _e2772 = l_16;
                                                                                            let _e2775 = w_11;
                                                                                            c_3 = mix(_e2755, mix((_e2756 * 0.55f), vec3<f32>(0.8f, 0.66f, 0.46f), vec3(step((_e2763.z * 2.6f), _e2767.x))), vec3((_e2772 * min(1f, (0.03f / _e2775)))));
                                                                                            let _e2782 = q_6;
                                                                                            let _e2786 = nrm(10i, (_e2782 / vec2(2.2f)));
                                                                                            n_8 = _e2786;
                                                                                            let _e2788 = gN;
                                                                                            let _e2790 = gN;
                                                                                            let _e2792 = n_8;
                                                                                            let _e2796 = (_e2790.xy + (_e2792.xy * 0.5f));
                                                                                            gN.x = _e2796.x;
                                                                                            gN.y = _e2796.y;
                                                                                            gR = 0.93f;
                                                                                            let _e2803 = q_6;
                                                                                            let _e2804 = W_4;
                                                                                            gasta((&c_3), _e2803, _e2804);
                                                                                        }
                                                                                    }
                                                                                } else {
                                                                                    let _e2806 = id;
                                                                                    if (_e2806 == 19i) {
                                                                                        {
                                                                                            {
                                                                                                let _e2809 = q_6;
                                                                                                let _e2812 = q_6;
                                                                                                yy_2 = (_e2809.y + (0.03f * sin((_e2812.y * 1.3f))));
                                                                                                let _e2822 = yy_2;
                                                                                                let _e2823 = H_8;
                                                                                                r_10 = floor((_e2822 / _e2823));
                                                                                                let _e2829 = r_10;
                                                                                                let _e2832 = h2_(vec2<f32>(_e2829, 6f));
                                                                                                L_3 = (0.62f + (0.34f * _e2832));
                                                                                                let _e2836 = q_6;
                                                                                                let _e2838 = L_3;
                                                                                                let _e2840 = r_10;
                                                                                                let _e2843 = h2_(vec2<f32>(_e2840, 2f));
                                                                                                x_7 = ((_e2836.x / _e2838) + (_e2843 * 3f));
                                                                                                let _e2848 = x_7;
                                                                                                i_6 = floor(_e2848);
                                                                                                let _e2851 = x_7;
                                                                                                let _e2853 = L_3;
                                                                                                let _e2855 = yy_2;
                                                                                                let _e2856 = r_10;
                                                                                                let _e2857 = H_8;
                                                                                                let _e2861 = L_3;
                                                                                                let _e2862 = x_7;
                                                                                                let _e2864 = L_3;
                                                                                                let _e2867 = H_8;
                                                                                                let _e2868 = yy_2;
                                                                                                let _e2870 = r_10;
                                                                                                let _e2871 = H_8;
                                                                                                e_6 = min(vec2<f32>((fract(_e2851) * _e2853), (_e2855 - (_e2856 * _e2857))), vec2<f32>((_e2861 - (fract(_e2862) * _e2864)), ((_e2867 - _e2868) + (_e2870 * _e2871))));
                                                                                                let _e2877 = q_6;
                                                                                                let _e2879 = fwidth(_e2877.y);
                                                                                                w_12 = (_e2879 + 0.002f);
                                                                                                let _e2883 = e_6;
                                                                                                let _e2885 = e_6;
                                                                                                let _e2889 = q_6;
                                                                                                let _e2892 = vn((_e2889 * 11f));
                                                                                                d_6 = (min(_e2883.x, _e2885.y) + (0.006f * (_e2892 - 0.5f)));
                                                                                                let _e2901 = w_12;
                                                                                                let _e2903 = d_6;
                                                                                                l_17 = (1f - smoothstep(0.004f, (0.006f + _e2901), _e2903));
                                                                                                let _e2907 = i_6;
                                                                                                let _e2908 = r_10;
                                                                                                let _e2910 = h2_(vec2<f32>(_e2907, _e2908));
                                                                                                t_10 = _e2910;
                                                                                                let _e2912 = c_3;
                                                                                                let _e2915 = t_10;
                                                                                                let _e2921 = q_6;
                                                                                                let _e2925 = t_10;
                                                                                                let _e2928 = br(0i, ((_e2921 / vec2(2.6f)) + vec2(_e2925)));
                                                                                                let _e2935 = q_6;
                                                                                                let _e2938 = fb((_e2935 * 0.8f));
                                                                                                c_3 = (_e2912 * (((0.9f + (0.17f * _e2915)) * mix(vec3(1f), _e2928, vec3(0.55f))) * (0.9f + (0.18f * _e2938))));
                                                                                                let _e2944 = q_6;
                                                                                                let _e2948 = t_10;
                                                                                                bn(0i, ((_e2944 / vec2(2.6f)) + vec2(_e2948)), 0.5f);
                                                                                                let _e2952 = q_6;
                                                                                                let _e2960 = fb(((_e2952 * vec2<f32>(2.1f, 3.4f)) + vec2(40f)));
                                                                                                let _e2962 = q_6;
                                                                                                let _e2965 = vn((_e2962 * 19f));
                                                                                                s_2 = (_e2960 + (0.12f * _e2965));
                                                                                                let _e2969 = c_3;
                                                                                                let _e2976 = q_6;
                                                                                                let _e2979 = vn((_e2976 * 13f));
                                                                                                let _e2986 = s_2;
                                                                                                let _e2991 = q_6;
                                                                                                let _e2997 = vn(((_e2991 * 0.31f) + vec2(8f)));
                                                                                                c_3 = mix(_e2969, (vec3<f32>(0.66f, 0.59f, 0.48f) * (0.85f + (0.3f * _e2979))), vec3(((0.62f * smoothstep(0.66f, 0.7f, _e2986)) * smoothstep(0.45f, 0.6f, _e2997))));
                                                                                                let _e3002 = c_3;
                                                                                                let _e3003 = c_3;
                                                                                                let _e3009 = l_17;
                                                                                                let _e3012 = w_12;
                                                                                                c_3 = mix(_e3002, (_e3003 * vec3<f32>(0.62f, 0.57f, 0.5f)), vec3((_e3009 * min(1f, (0.016f / _e3012)))));
                                                                                                let _e3019 = gN;
                                                                                                let _e3021 = yy_2;
                                                                                                let _e3022 = r_10;
                                                                                                let _e3023 = H_8;
                                                                                                let _e3028 = H_8;
                                                                                                let _e3029 = yy_2;
                                                                                                let _e3031 = r_10;
                                                                                                let _e3032 = H_8;
                                                                                                gN.y = (_e3019.y + ((step((_e3021 - (_e3022 * _e3023)), 0.02f) - step(((_e3028 - _e3029) + (_e3031 * _e3032)), 0.02f)) * 0.35f));
                                                                                                gR = 0.93f;
                                                                                                let _e3043 = q_6;
                                                                                                let _e3044 = W_4;
                                                                                                gasta((&c_3), _e3043, (_e3044 * 0.6f));
                                                                                            }
                                                                                        }
                                                                                    } else {
                                                                                        let _e3048 = id;
                                                                                        if (_e3048 == 20i) {
                                                                                            {
                                                                                                {
                                                                                                    let _e3053 = q_6;
                                                                                                    let _e3059 = fb(((_e3053 * 0.55f) + vec2(3f)));
                                                                                                    k_8 = smoothstep(0.44f, 0.56f, _e3059);
                                                                                                    let _e3062 = c_3;
                                                                                                    let _e3064 = q_6;
                                                                                                    let _e3068 = br(3i, (_e3064 / vec2(1.75f)));
                                                                                                    let _e3070 = q_6;
                                                                                                    let _e3073 = q_6;
                                                                                                    let _e3083 = br(3i, ((vec2<f32>(-(_e3070.x), _e3073.y) / vec2(1.95f)) + vec2<f32>(0.37f, 0.61f)));
                                                                                                    let _e3084 = k_8;
                                                                                                    let _e3089 = q_6;
                                                                                                    let _e3095 = fb(((_e3089 * 0.22f) + vec2(11f)));
                                                                                                    c_3 = (_e3062 * (mix(_e3068, _e3083, vec3(_e3084)) * (0.78f + (0.44f * _e3095))));
                                                                                                }
                                                                                                let _e3101 = q_6;
                                                                                                bn(3i, (_e3101 / vec2(1.75f)), 0.9f);
                                                                                                let _e3106 = c_3;
                                                                                                let _e3107 = q_6;
                                                                                                let _e3108 = vP;
                                                                                                let _e3110 = edad(_e3107, _e3108.y);
                                                                                                c_3 = (_e3106 * _e3110);
                                                                                                gR = 0.94f;
                                                                                            }
                                                                                        } else {
                                                                                            let _e3113 = id;
                                                                                            if (_e3113 == 21i) {
                                                                                                {
                                                                                                    {
                                                                                                        let _e3116 = q_6;
                                                                                                        let _e3118 = fwidth(_e3116.x);
                                                                                                        w_13 = _e3118;
                                                                                                        let _e3120 = c_3;
                                                                                                        let _e3123 = q_6;
                                                                                                        let _e3126 = vn((_e3123 * 90f));
                                                                                                        let _e3131 = w_13;
                                                                                                        let _e3139 = w_13;
                                                                                                        c_3 = (_e3120 * ((0.72f + ((0.55f * _e3126) * (1f - smoothstep(0.004f, 0.02f, _e3131)))) + (0.27f * smoothstep(0.004f, 0.02f, _e3139))));
                                                                                                        gR = 0.35f;
                                                                                                    }
                                                                                                }
                                                                                            } else {
                                                                                                let _e3145 = id;
                                                                                                if (_e3145 == 22i) {
                                                                                                    {
                                                                                                        {
                                                                                                            let _e3148 = vM;
                                                                                                            z_3 = (fract((_e3148 + 0.5f)) - 0.5f);
                                                                                                            gR = 0.07f;
                                                                                                            let _e3156 = vP;
                                                                                                            let _e3158 = vP;
                                                                                                            let _e3161 = vP;
                                                                                                            b_7 = vec2<f32>((_e3156.x + _e3158.z), _e3161.y);
                                                                                                            let _e3165 = z_3;
                                                                                                            if (_e3165 > 0.26f) {
                                                                                                                {
                                                                                                                    let _e3174 = b_7;
                                                                                                                    let _e3179 = b_7;
                                                                                                                    let _e3182 = vn((_e3179 * 3f));
                                                                                                                    c_3 = (vec3<f32>(0.4f, 0.385f, 0.35f) * (0.72f + (0.28f * sin(((_e3174.x * 42f) + (2f * _e3182))))));
                                                                                                                    gR = 0.35f;
                                                                                                                }
                                                                                                            } else {
                                                                                                                let _e3190 = c_3;
                                                                                                                let _e3193 = b_7;
                                                                                                                let _e3196 = vn((_e3193 * 1.7f));
                                                                                                                c_3 = (_e3190 * (0.7f + (0.9f * _e3196)));
                                                                                                            }
                                                                                                            let _e3206 = global.U_DE[4];
                                                                                                            let _e3210 = z_3;
                                                                                                            let _e3215 = b_7;
                                                                                                            let _e3218 = vn((_e3215 * 2.3f));
                                                                                                            let _e3222 = z_3;
                                                                                                            if (_e3222 > 0.26f) {
                                                                                                                local_11 = 1f;
                                                                                                            } else {
                                                                                                                local_11 = 0.8f;
                                                                                                            }
                                                                                                            let _e3228 = local_11;
                                                                                                            gE = ((((vec3<f32>(1f, 0.66f, 0.34f) * _e3206.x) * step(0.12f, _e3210)) * (0.62f + (0.45f * _e3218))) * _e3228);
                                                                                                        }
                                                                                                    }
                                                                                                } else {
                                                                                                    let _e3230 = id;
                                                                                                    if (_e3230 == 23i) {
                                                                                                        {
                                                                                                            gR = 0.2f;
                                                                                                            let _e3240 = global.U_DE[4];
                                                                                                            gE = ((vec3<f32>(1f, 0.7f, 0.4f) * _e3240.x) * 2.2f);
                                                                                                        }
                                                                                                    } else {
                                                                                                        let _e3245 = id;
                                                                                                        if (_e3245 == 24i) {
                                                                                                            {
                                                                                                                {
                                                                                                                    let _e3248 = vM;
                                                                                                                    z_4 = (fract((_e3248 + 0.02f)) - 0.02f);
                                                                                                                    let _e3255 = z_4;
                                                                                                                    z_4 = (_e3255 * 9f);
                                                                                                                    let _e3258 = z_4;
                                                                                                                    t_11 = floor((_e3258 + 0.001f));
                                                                                                                    let _e3263 = z_4;
                                                                                                                    let _e3264 = t_11;
                                                                                                                    H_9 = ((_e3263 - _e3264) * 4.04f);
                                                                                                                    let _e3269 = q_6;
                                                                                                                    let _e3270 = H_9;
                                                                                                                    let _e3271 = t_11;
                                                                                                                    let _e3272 = q_6;
                                                                                                                    let _e3274 = fwidth(_e3272.x);
                                                                                                                    let _e3275 = q_6;
                                                                                                                    let _e3277 = fwidth(_e3275.y);
                                                                                                                    let _e3279 = forja(_e3269, _e3270, _e3271, (_e3274 + _e3277));
                                                                                                                    if (_e3279 < 0.5f) {
                                                                                                                        discard;
                                                                                                                    }
                                                                                                                    gR = 0.55f;
                                                                                                                }
                                                                                                            }
                                                                                                        } else {
                                                                                                            let _e3283 = id;
                                                                                                            if (_e3283 == 25i) {
                                                                                                                {
                                                                                                                    let _e3286 = c_3;
                                                                                                                    let _e3287 = q_6;
                                                                                                                    let _e3288 = textureSample(tx_tRo, SC, _e3287);
                                                                                                                    c_3 = (_e3286 * _e3288.xyz);
                                                                                                                    gR = 0.55f;
                                                                                                                }
                                                                                                            } else {
                                                                                                                let _e3292 = id;
                                                                                                                if (_e3292 == 26i) {
                                                                                                                    {
                                                                                                                        {
                                                                                                                            let _e3295 = vM;
                                                                                                                            cz = ((fract((_e3295 + 0.25f)) * 100f) - 25f);
                                                                                                                            let _e3304 = cz;
                                                                                                                            ca = floor((_e3304 + 0.5f));
                                                                                                                            let _e3310 = cz;
                                                                                                                            let _e3311 = ca;
                                                                                                                            es = step(0.15f, (_e3310 - _e3311));
                                                                                                                            let _e3315 = q_6;
                                                                                                                            let _e3317 = fwidth(_e3315.x);
                                                                                                                            let _e3318 = q_6;
                                                                                                                            let _e3320 = fwidth(_e3318.y);
                                                                                                                            w_14 = (_e3317 + _e3320);
                                                                                                                            let _e3323 = vViewPosition;
                                                                                                                            V = normalize(-(_e3323));
                                                                                                                            let _e3327 = vT;
                                                                                                                            T = normalize(_e3327);
                                                                                                                            let _e3330 = vB;
                                                                                                                            B = normalize(_e3330);
                                                                                                                            let _e3333 = vT;
                                                                                                                            let _e3334 = vB;
                                                                                                                            N_1 = normalize(cross(_e3333, _e3334));
                                                                                                                            let _e3338 = V;
                                                                                                                            let _e3339 = T;
                                                                                                                            let _e3341 = V;
                                                                                                                            let _e3342 = B;
                                                                                                                            let _e3345 = V;
                                                                                                                            let _e3346 = N_1;
                                                                                                                            d_7 = vec3<f32>(dot(_e3338, _e3339), dot(_e3341, _e3342), max(0.05f, -(dot(_e3345, _e3346))));
                                                                                                                            let _e3363 = d_7;
                                                                                                                            iv = (vec3(1f) / max(abs(_e3363), vec3(0.001f)));
                                                                                                                            let _e3372 = d_7;
                                                                                                                            if (_e3372.x > 0f) {
                                                                                                                                let _e3376 = hi;
                                                                                                                                let _e3378 = q_6;
                                                                                                                                local_12 = (_e3376.x - _e3378.x);
                                                                                                                            } else {
                                                                                                                                let _e3381 = q_6;
                                                                                                                                let _e3383 = lo;
                                                                                                                                local_12 = (_e3381.x - _e3383.x);
                                                                                                                            }
                                                                                                                            let _e3387 = local_12;
                                                                                                                            let _e3388 = iv;
                                                                                                                            let _e3391 = d_7;
                                                                                                                            if (_e3391.y > 0f) {
                                                                                                                                let _e3395 = hi;
                                                                                                                                let _e3397 = q_6;
                                                                                                                                local_13 = (_e3395.y - _e3397.y);
                                                                                                                            } else {
                                                                                                                                let _e3400 = q_6;
                                                                                                                                let _e3402 = lo;
                                                                                                                                local_13 = (_e3400.y - _e3402.y);
                                                                                                                            }
                                                                                                                            let _e3406 = local_13;
                                                                                                                            let _e3407 = iv;
                                                                                                                            let _e3412 = iv;
                                                                                                                            a_3 = max(0f, min(min((_e3387 * _e3388.x), (_e3406 * _e3407.y)), (4.2f * _e3412.z)));
                                                                                                                            let _e3418 = q_6;
                                                                                                                            let _e3423 = d_7;
                                                                                                                            let _e3424 = a_3;
                                                                                                                            k_9 = ((vec3<f32>(_e3418.x, _e3418.y, 0f) + (_e3423 * _e3424)) - vec3<f32>(0f, 1f, 1.5f));
                                                                                                                            let _e3433 = k_9;
                                                                                                                            l_18 = length(_e3433);
                                                                                                                            let _e3437 = k_9;
                                                                                                                            let _e3439 = k_9;
                                                                                                                            let _e3446 = k_9;
                                                                                                                            let _e3448 = l_18;
                                                                                                                            let _e3458 = ca;
                                                                                                                            let _e3459 = vec3<f32>((0.5f + (atan2(_e3437.x, _e3439.z) / 6.28318f)), (0.5f - (asin(clamp((_e3446.y / _e3448), -1f, 1f)) / 2.0944f)), _e3458);
                                                                                                                            let _e3461 = w_14;
                                                                                                                            let _e3464 = l_18;
                                                                                                                            let _e3473 = textureSampleLevel(tx_tInt, SR, _e3459.xy, i32(floor(_e3459.z + 0.5)), max(0f, log2(((_e3461 * 122f) / max(_e3464, 1f)))));
                                                                                                                            s_3 = (_e3473.xyz * 0.62f);
                                                                                                                            loop {
                                                                                                                                let _e3480 = j_2;
                                                                                                                                if !((_e3480 >= 0i)) {
                                                                                                                                    break;
                                                                                                                                }
                                                                                                                                {
                                                                                                                                    let _e3489 = j_2;
                                                                                                                                    z_5 = (0.16f + (0.26f * f32(_e3489)));
                                                                                                                                    let _e3494 = q_6;
                                                                                                                                    let _e3495 = d_7;
                                                                                                                                    let _e3497 = d_7;
                                                                                                                                    let _e3501 = z_5;
                                                                                                                                    p_19 = (_e3494 + ((_e3495.xy / vec2(_e3497.z)) * _e3501));
                                                                                                                                    let _e3505 = p_19;
                                                                                                                                    let _e3509 = j_2;
                                                                                                                                    x_8 = ((_e3505.x / 0.15f) + (f32(_e3509) * 0.5f));
                                                                                                                                    let _e3515 = x_8;
                                                                                                                                    i_7 = floor(_e3515);
                                                                                                                                    let _e3518 = i_7;
                                                                                                                                    let _e3519 = ca;
                                                                                                                                    let _e3520 = j_2;
                                                                                                                                    let _e3526 = h2_(vec2<f32>(_e3518, (_e3519 + (f32(_e3520) * 7f))));
                                                                                                                                    r_11 = _e3526;
                                                                                                                                    let _e3530 = r_11;
                                                                                                                                    let _e3532 = r_11;
                                                                                                                                    let _e3536 = j_2;
                                                                                                                                    al = ((0.05f + ((0.2f * _e3530) * _e3532)) + (0.06f * f32(_e3536)));
                                                                                                                                    let _e3543 = i_7;
                                                                                                                                    let _e3546 = h2_(vec2<f32>(_e3543, 3f));
                                                                                                                                    an = (0.36f + (0.1f * _e3546));
                                                                                                                                    let _e3550 = x_8;
                                                                                                                                    let _e3555 = an;
                                                                                                                                    let _e3556 = p_19;
                                                                                                                                    let _e3558 = al;
                                                                                                                                    let _e3562 = r_11;
                                                                                                                                    if ((_e3556.y > (_e3558 * 0.72f)) && (_e3562 > 0.45f)) {
                                                                                                                                        local_14 = 0.55f;
                                                                                                                                    } else {
                                                                                                                                        local_14 = 1f;
                                                                                                                                    }
                                                                                                                                    let _e3569 = local_14;
                                                                                                                                    let _e3572 = p_19;
                                                                                                                                    let _e3574 = al;
                                                                                                                                    let _e3576 = p_19;
                                                                                                                                    e_7 = vec2<f32>((abs((fract(_e3550) - 0.5f)) - (_e3555 * _e3569)), max((_e3572.y - _e3574), -(_e3576.y)));
                                                                                                                                    let _e3583 = w_14;
                                                                                                                                    let _e3587 = w_14;
                                                                                                                                    let _e3590 = e_7;
                                                                                                                                    m_7 = (1f - smoothstep((-(_e3583) * 3f), (_e3587 * 3f), _e3590.x));
                                                                                                                                    let _e3595 = m_7;
                                                                                                                                    let _e3597 = w_14;
                                                                                                                                    let _e3599 = w_14;
                                                                                                                                    let _e3600 = e_7;
                                                                                                                                    m_7 = (_e3595 * (1f - smoothstep(-(_e3597), _e3599, _e3600.y)));
                                                                                                                                    let _e3605 = r_11;
                                                                                                                                    if (_e3605 < 0.38f) {
                                                                                                                                        m_7 = 0f;
                                                                                                                                    }
                                                                                                                                    let _e3622 = i_7;
                                                                                                                                    let _e3625 = ca;
                                                                                                                                    let _e3627 = h2_(vec2<f32>((_e3622 + 5f), _e3625));
                                                                                                                                    g_5 = (vec3(0.5f) + ((0.5f * cos((6.283f * (vec3<f32>(0f, 0.1386f, 0.2814f) + vec3(_e3627))))) * vec3<f32>(1f, 0.85f, 0.75f)));
                                                                                                                                    let _e3641 = g_5;
                                                                                                                                    let _e3646 = g_5;
                                                                                                                                    let _e3661 = p_19;
                                                                                                                                    let _e3670 = p_19;
                                                                                                                                    let _e3674 = r_11;
                                                                                                                                    g_5 = ((((mix(vec3(dot(_e3641, vec3(0.33f))), _e3646, vec3(0.32f)) * vec3<f32>(1.05f, 0.98f, 0.86f)) * 0.62f) * (0.55f + (0.45f * smoothstep(0f, 0.3f, _e3661.y)))) * (0.85f + (0.3f * step(0.5f, fract(((_e3670.y / 0.09f) + _e3674))))));
                                                                                                                                    let _e3681 = s_3;
                                                                                                                                    let _e3682 = g_5;
                                                                                                                                    let _e3685 = m_7;
                                                                                                                                    s_3 = mix(_e3681, (_e3682 * 0.5f), vec3(_e3685));
                                                                                                                                    let _e3688 = p_19;
                                                                                                                                    let _e3692 = j_2;
                                                                                                                                    if ((_e3688.y < 0f) && (_e3692 == 0i)) {
                                                                                                                                        let _e3702 = p_19;
                                                                                                                                        let _e3707 = vn((_e3702 * vec2<f32>(9f, 30f)));
                                                                                                                                        s_3 = (vec3<f32>(0.3f, 0.26f, 0.2f) * (0.55f + (0.4f * _e3707)));
                                                                                                                                    }
                                                                                                                                }
                                                                                                                                continuing {
                                                                                                                                    let _e3484 = j_2;
                                                                                                                                    j_2 = (_e3484 - 1i);
                                                                                                                                }
                                                                                                                            }
                                                                                                                            let _e3711 = es;
                                                                                                                            if (_e3711 > 0.5f) {
                                                                                                                                {
                                                                                                                                    let _e3716 = ca;
                                                                                                                                    let _e3719 = h2_(vec2<f32>(_e3716, 9f));
                                                                                                                                    b_8 = (0.3f + (0.55f * _e3719));
                                                                                                                                    let _e3723 = b_8;
                                                                                                                                    let _e3724 = w_14;
                                                                                                                                    let _e3726 = b_8;
                                                                                                                                    let _e3727 = w_14;
                                                                                                                                    let _e3729 = q_6;
                                                                                                                                    y_2 = smoothstep((_e3723 - _e3724), (_e3726 + _e3727), _e3729.y);
                                                                                                                                    let _e3733 = q_6;
                                                                                                                                    f_12 = fract((_e3733.y / 0.045f));
                                                                                                                                    let _e3739 = s_3;
                                                                                                                                    let _e3748 = f_12;
                                                                                                                                    let _e3752 = w_14;
                                                                                                                                    let _e3762 = q_6;
                                                                                                                                    let _e3765 = fb((_e3762 * 2f));
                                                                                                                                    let _e3769 = y_2;
                                                                                                                                    s_3 = mix(_e3739, ((vec3<f32>(0.7f, 0.66f, 0.55f) * (0.86f + (0.14f * mix(smoothstep(0f, 0.5f, _e3748), 1f, min(1f, (_e3752 * 18f)))))) * (0.9f + (0.2f * _e3765))), vec3(_e3769));
                                                                                                                                }
                                                                                                                            }
                                                                                                                            c_3 = vec3(0.012f);
                                                                                                                            gR = 0.05f;
                                                                                                                            let _e3775 = s_3;
                                                                                                                            let _e3776 = s_3;
                                                                                                                            let _e3782 = global.U_DE[4];
                                                                                                                            let _e3786 = es;
                                                                                                                            if (_e3786 > 0.5f) {
                                                                                                                                local_15 = 0.55f;
                                                                                                                            } else {
                                                                                                                                local_15 = 1f;
                                                                                                                            }
                                                                                                                            let _e3792 = local_15;
                                                                                                                            gE = (((_e3775 * _e3776) * mix(0.4f, 0.62f, _e3782.x)) * _e3792);
                                                                                                                        }
                                                                                                                    }
                                                                                                                } else {
                                                                                                                    let _e3794 = id;
                                                                                                                    if (_e3794 == 27i) {
                                                                                                                        {
                                                                                                                            {
                                                                                                                                let _e3797 = vM;
                                                                                                                                let _e3798 = vM;
                                                                                                                                z_6 = (_e3797 - floor((_e3798 + 0.5f)));
                                                                                                                                let _e3804 = q_6;
                                                                                                                                let _e3807 = z_6;
                                                                                                                                s_4 = ((_e3804 * 7f) + vec2((_e3807 * 50f)));
                                                                                                                                let _e3813 = s_4;
                                                                                                                                n_9 = floor(_e3813);
                                                                                                                                let _e3818 = c_3;
                                                                                                                                k_10 = _e3818;
                                                                                                                                loop {
                                                                                                                                    let _e3823 = j_3;
                                                                                                                                    if !((_e3823 <= 1i)) {
                                                                                                                                        break;
                                                                                                                                    }
                                                                                                                                    i_8 = -1i;
                                                                                                                                    loop {
                                                                                                                                        let _e3833 = i_8;
                                                                                                                                        if !((_e3833 <= 1i)) {
                                                                                                                                            break;
                                                                                                                                        }
                                                                                                                                        {
                                                                                                                                            let _e3840 = n_9;
                                                                                                                                            let _e3841 = i_8;
                                                                                                                                            let _e3843 = j_3;
                                                                                                                                            g_6 = (_e3840 + vec2<f32>(f32(_e3841), f32(_e3843)));
                                                                                                                                            let _e3848 = g_6;
                                                                                                                                            let _e3849 = h2_(_e3848);
                                                                                                                                            a_4 = (_e3849 * 6.28f);
                                                                                                                                            let _e3853 = s_4;
                                                                                                                                            let _e3854 = g_6;
                                                                                                                                            let _e3860 = a_4;
                                                                                                                                            let _e3864 = a_4;
                                                                                                                                            p_20 = (((_e3853 - _e3854) - vec2(0.5f)) - (0.35f * vec2<f32>(sin((_e3860 * 3f)), cos((_e3864 * 5f)))));
                                                                                                                                            let _e3872 = a_4;
                                                                                                                                            let _e3874 = a_4;
                                                                                                                                            let _e3877 = a_4;
                                                                                                                                            let _e3879 = a_4;
                                                                                                                                            let _e3884 = p_20;
                                                                                                                                            p_20 = (mat2x2<f32>(vec2<f32>(cos(_e3872), -(sin(_e3874))), vec2<f32>(sin(_e3877), cos(_e3879))) * _e3884);
                                                                                                                                            let _e3886 = p_20;
                                                                                                                                            if (length((_e3886 * vec2<f32>(1f, 2.1f))) < 0.62f) {
                                                                                                                                                {
                                                                                                                                                    on_1 = 1f;
                                                                                                                                                    let _e3896 = g_6;
                                                                                                                                                    let _e3900 = h2_((_e3896 + vec2(5f)));
                                                                                                                                                    let _e3903 = z_6;
                                                                                                                                                    f_13 = (step(0.8f, _e3900) * step(0.02f, _e3903));
                                                                                                                                                    let _e3907 = c_3;
                                                                                                                                                    let _e3910 = g_6;
                                                                                                                                                    let _e3914 = h2_((_e3910 + vec2(9f)));
                                                                                                                                                    let _e3918 = z_6;
                                                                                                                                                    if (_e3918 > 0.2f) {
                                                                                                                                                        local_16 = vec3<f32>(0.55f, 0.03f, 0.05f);
                                                                                                                                                    } else {
                                                                                                                                                        local_16 = vec3<f32>(0.62f, 0.2f, 0.33f);
                                                                                                                                                    }
                                                                                                                                                    let _e3930 = local_16;
                                                                                                                                                    let _e3931 = f_13;
                                                                                                                                                    k_10 = mix((_e3907 * (0.6f + (0.8f * _e3914))), _e3930, vec3(_e3931));
                                                                                                                                                }
                                                                                                                                            }
                                                                                                                                        }
                                                                                                                                        continuing {
                                                                                                                                            let _e3837 = i_8;
                                                                                                                                            i_8 = (_e3837 + 1i);
                                                                                                                                        }
                                                                                                                                    }
                                                                                                                                    continuing {
                                                                                                                                        let _e3827 = j_3;
                                                                                                                                        j_3 = (_e3827 + 1i);
                                                                                                                                    }
                                                                                                                                }
                                                                                                                                let _e3934 = q_6;
                                                                                                                                o_3 = (_e3934 - vec2<f32>(0.5f, 0.42f));
                                                                                                                                let _e3940 = on_1;
                                                                                                                                let _e3943 = o_3;
                                                                                                                                let _e3951 = q_6;
                                                                                                                                let _e3954 = z_6;
                                                                                                                                let _e3959 = vn(((_e3951 * 9f) + vec2((_e3954 * 70f))));
                                                                                                                                if ((_e3940 < 0.5f) || (length((_e3943 * vec2<f32>(1f, 1.1f))) > (0.4f + (0.12f * _e3959)))) {
                                                                                                                                    discard;
                                                                                                                                }
                                                                                                                                let _e3964 = k_10;
                                                                                                                                c_3 = _e3964;
                                                                                                                                gR = 0.8f;
                                                                                                                            }
                                                                                                                        }
                                                                                                                    } else {
                                                                                                                        let _e3966 = id;
                                                                                                                        if (_e3966 == 28i) {
                                                                                                                            {
                                                                                                                                {
                                                                                                                                    let _e3969 = q_6;
                                                                                                                                    let _e3971 = fwidth(_e3969.y);
                                                                                                                                    let _e3972 = q_6;
                                                                                                                                    let _e3974 = fwidth(_e3972.x);
                                                                                                                                    w_15 = (_e3971 + _e3974);
                                                                                                                                    let _e3980 = w_15;
                                                                                                                                    k_11 = (1f - smoothstep(0.006f, 0.03f, _e3980));
                                                                                                                                    let _e3986 = q_6;
                                                                                                                                    let _e3990 = H_10;
                                                                                                                                    r_12 = floor(((_e3986.y + 0.31f) / _e3990));
                                                                                                                                    let _e3994 = q_6;
                                                                                                                                    let _e3998 = r_12;
                                                                                                                                    let _e3999 = H_10;
                                                                                                                                    f_14 = ((_e3994.y + 0.31f) - (_e3998 * _e3999));
                                                                                                                                    let _e4006 = w_15;
                                                                                                                                    let _e4008 = f_14;
                                                                                                                                    let _e4009 = H_10;
                                                                                                                                    let _e4010 = f_14;
                                                                                                                                    l_19 = (1f - smoothstep(0.004f, (0.007f + _e4006), min(_e4008, (_e4009 - _e4010))));
                                                                                                                                    let _e4016 = c_3;
                                                                                                                                    let _e4020 = q_6;
                                                                                                                                    let _e4024 = br(1i, (_e4020 / vec2(1.3f)));
                                                                                                                                    let _e4030 = r_12;
                                                                                                                                    let _e4031 = vP;
                                                                                                                                    let _e4036 = vP;
                                                                                                                                    let _e4043 = h2_(vec2<f32>(_e4030, (floor((_e4031.x * 0.7f)) + floor((_e4036.z * 0.7f)))));
                                                                                                                                    let _e4049 = q_6;
                                                                                                                                    let _e4055 = fb(((_e4049 * 1.4f) + vec2(3f)));
                                                                                                                                    c_3 = (_e4016 * ((mix(vec3(1f), _e4024, vec3(0.55f)) * (0.9f + (0.18f * _e4043))) * (0.84f + (0.28f * _e4055))));
                                                                                                                                    let _e4061 = q_6;
                                                                                                                                    bn(1i, (_e4061 / vec2(1.3f)), 0.9f);
                                                                                                                                    let _e4066 = q_6;
                                                                                                                                    let _e4071 = vn((_e4066 * vec2<f32>(88f, 117f)));
                                                                                                                                    let _e4072 = q_6;
                                                                                                                                    let _e4080 = vn(((_e4072 * vec2<f32>(41f, 57f)) + vec2(4f)));
                                                                                                                                    p_21 = (_e4071 * _e4080);
                                                                                                                                    let _e4083 = c_3;
                                                                                                                                    let _e4088 = p_21;
                                                                                                                                    let _e4093 = q_6;
                                                                                                                                    let _e4099 = vn(((_e4093 * 2.7f) + vec2(11f)));
                                                                                                                                    let _e4102 = k_11;
                                                                                                                                    c_3 = (_e4083 * (1f - (((0.42f * smoothstep(0.4f, 0.6f, _e4088)) * smoothstep(0.35f, 0.65f, _e4099)) * _e4102)));
                                                                                                                                    let _e4106 = c_3;
                                                                                                                                    let _e4107 = c_3;
                                                                                                                                    let _e4116 = q_6;
                                                                                                                                    let _e4124 = fb(((_e4116 * vec2<f32>(3.1f, 0.7f)) + vec2(20f)));
                                                                                                                                    c_3 = mix(_e4106, (_e4107 * vec3<f32>(0.7f, 0.66f, 0.6f)), vec3((0.7f * smoothstep(0.55f, 0.78f, _e4124))));
                                                                                                                                    let _e4129 = c_3;
                                                                                                                                    let _e4132 = l_19;
                                                                                                                                    let _e4136 = w_15;
                                                                                                                                    c_3 = (_e4129 * (1f - ((0.35f * _e4132) * min(1f, (0.012f / _e4136)))));
                                                                                                                                    gR = 0.9f;
                                                                                                                                }
                                                                                                                            }
                                                                                                                        } else {
                                                                                                                            let _e4143 = id;
                                                                                                                            if (_e4143 == 29i) {
                                                                                                                                {
                                                                                                                                    {
                                                                                                                                        let _e4146 = c_3;
                                                                                                                                        let _e4150 = q_6;
                                                                                                                                        let _e4154 = br(1i, (_e4150 / vec2(1.1f)));
                                                                                                                                        let _e4160 = q_6;
                                                                                                                                        let _e4163 = fb((_e4160 * 2.3f));
                                                                                                                                        c_3 = (_e4146 * (mix(vec3(1f), _e4154, vec3(0.8f)) * (0.8f + (0.34f * _e4163))));
                                                                                                                                        let _e4169 = q_6;
                                                                                                                                        bn(1i, (_e4169 / vec2(1.1f)), 1f);
                                                                                                                                        let _e4174 = q_6;
                                                                                                                                        let _e4177 = vn((_e4174 * 39f));
                                                                                                                                        let _e4178 = q_6;
                                                                                                                                        let _e4184 = vn(((_e4178 * 19f) + vec2(4f)));
                                                                                                                                        p_22 = (_e4177 * _e4184);
                                                                                                                                        let _e4187 = c_3;
                                                                                                                                        let _e4192 = p_22;
                                                                                                                                        c_3 = (_e4187 * (1f - (0.45f * smoothstep(0.4f, 0.62f, _e4192))));
                                                                                                                                        let _e4199 = q_6;
                                                                                                                                        let _e4202 = vP;
                                                                                                                                        let _e4207 = fb(((_e4199 * 2.9f) + (_e4202.xz * 0.6f)));
                                                                                                                                        m_8 = smoothstep(0.5f, 0.72f, _e4207);
                                                                                                                                        let _e4210 = c_3;
                                                                                                                                        let _e4217 = q_6;
                                                                                                                                        let _e4220 = vn((_e4217 * 27f));
                                                                                                                                        let _e4225 = m_8;
                                                                                                                                        c_3 = mix(_e4210, (vec3<f32>(0.2f, 0.21f, 0.11f) * (0.7f + (0.6f * _e4220))), vec3((0.45f * _e4225)));
                                                                                                                                        gR = 0.93f;
                                                                                                                                    }
                                                                                                                                }
                                                                                                                            } else {
                                                                                                                                let _e4230 = id;
                                                                                                                                if (_e4230 == 30i) {
                                                                                                                                    {
                                                                                                                                        {
                                                                                                                                            let _e4234 = q_6;
                                                                                                                                            let _e4238 = br(3i, (_e4234 / vec2(2.05f)));
                                                                                                                                            a_5 = _e4238;
                                                                                                                                            let _e4241 = q_6;
                                                                                                                                            let _e4249 = br(2i, ((_e4241.yx / vec2(2.6f)) + vec2(0.4f)));
                                                                                                                                            b_9 = _e4249;
                                                                                                                                            let _e4253 = q_6;
                                                                                                                                            let _e4259 = fb(((_e4253 * 0.9f) + vec2(5f)));
                                                                                                                                            m_9 = smoothstep(0.4f, 0.6f, _e4259);
                                                                                                                                            let _e4262 = a_5;
                                                                                                                                            l_20 = dot(_e4262, vec3(0.33f));
                                                                                                                                            let _e4267 = c_3;
                                                                                                                                            let _e4272 = q_6;
                                                                                                                                            let _e4275 = fb((_e4272 * 3f));
                                                                                                                                            let _e4279 = a_5;
                                                                                                                                            let _e4284 = a_5;
                                                                                                                                            let _e4290 = m_9;
                                                                                                                                            let _e4297 = b_9;
                                                                                                                                            let _e4299 = m_9;
                                                                                                                                            let _e4307 = q_6;
                                                                                                                                            let _e4311 = rel(10i, (_e4307 / vec2(2.2f)));
                                                                                                                                            let _e4314 = m_9;
                                                                                                                                            c_3 = (_e4267 * ((mix((vec3(0.96f) * (0.9f + (0.18f * _e4275))), mix(vec3(dot(_e4279, vec3(0.33f))), _e4284, vec3(0.55f)), vec3((0.22f + (0.42f * _e4290)))) * mix(vec3(1f), _e4297, vec3((0.18f * _e4299)))) * mix(vec3(1f), _e4311, vec3((0.35f * (1f - _e4314))))));
                                                                                                                                            let _e4322 = q_6;
                                                                                                                                            let _e4328 = m_9;
                                                                                                                                            bn(3i, (_e4322 / vec2(2.05f)), (0.25f + (0.45f * _e4328)));
                                                                                                                                            let _e4331 = c_3;
                                                                                                                                            let _e4333 = q_6;
                                                                                                                                            let _e4334 = vP;
                                                                                                                                            let _e4336 = edad(_e4333, _e4334.y);
                                                                                                                                            c_3 = (_e4331 * mix(1f, _e4336, 0.5f));
                                                                                                                                            gR = 0.95f;
                                                                                                                                            let _e4342 = q_6;
                                                                                                                                            let _e4343 = W_4;
                                                                                                                                            gasta((&c_3), _e4342, (_e4343 * 0.4f));
                                                                                                                                        }
                                                                                                                                    }
                                                                                                                                } else {
                                                                                                                                    let _e4347 = id;
                                                                                                                                    if (_e4347 == 31i) {
                                                                                                                                        {
                                                                                                                                            let _e4352 = q_6;
                                                                                                                                            let _e4355 = q_6;
                                                                                                                                            yy_3 = (_e4352.y + (0.05f * sin((_e4355.y * 2.1f))));
                                                                                                                                            let _e4363 = yy_3;
                                                                                                                                            let _e4364 = H_11;
                                                                                                                                            r_13 = floor((_e4363 / _e4364));
                                                                                                                                            let _e4368 = r_13;
                                                                                                                                            let _e4371 = h2_(vec2<f32>(_e4368, 3.7f));
                                                                                                                                            o_4 = _e4371;
                                                                                                                                            let _e4375 = r_13;
                                                                                                                                            let _e4378 = h2_(vec2<f32>(_e4375, 9.1f));
                                                                                                                                            A_1 = (0.27f + (0.26f * _e4378));
                                                                                                                                            let _e4382 = q_6;
                                                                                                                                            let _e4384 = A_1;
                                                                                                                                            let _e4386 = o_4;
                                                                                                                                            bx_1 = ((_e4382.x / _e4384) + (_e4386 * 7f));
                                                                                                                                            let _e4391 = bx_1;
                                                                                                                                            let _e4393 = bx_1;
                                                                                                                                            let _e4396 = o_4;
                                                                                                                                            bx_1 = (_e4391 + (0.22f * sin(((_e4393 * 2.7f) + (_e4396 * 9f)))));
                                                                                                                                            let _e4403 = bx_1;
                                                                                                                                            let _e4404 = yy_3;
                                                                                                                                            let _e4405 = H_11;
                                                                                                                                            b_10 = vec2<f32>(_e4403, (_e4404 / _e4405));
                                                                                                                                            let _e4409 = b_10;
                                                                                                                                            let _e4412 = r_13;
                                                                                                                                            id_3 = vec2<f32>(floor(_e4409.x), _e4412);
                                                                                                                                            let _e4415 = b_10;
                                                                                                                                            f_15 = fract(_e4415);
                                                                                                                                            let _e4418 = q_6;
                                                                                                                                            let _e4420 = fwidth(_e4418.y);
                                                                                                                                            w_16 = (_e4420 + 0.002f);
                                                                                                                                            let _e4427 = w_16;
                                                                                                                                            k_12 = (1f - smoothstep(0.02f, 0.16f, _e4427));
                                                                                                                                            let _e4431 = f_15;
                                                                                                                                            let _e4433 = f_15;
                                                                                                                                            let _e4437 = A_1;
                                                                                                                                            let _e4438 = H_11;
                                                                                                                                            e_8 = (min(_e4431, (vec2(1f) - _e4433)) * vec2<f32>(_e4437, _e4438));
                                                                                                                                            let _e4442 = e_8;
                                                                                                                                            let _e4444 = e_8;
                                                                                                                                            let _e4448 = q_6;
                                                                                                                                            let _e4451 = vn((_e4448 * 9f));
                                                                                                                                            d_8 = (min(_e4442.x, _e4444.y) + (0.006f * (_e4451 - 0.5f)));
                                                                                                                                            let _e4460 = w_16;
                                                                                                                                            let _e4462 = d_8;
                                                                                                                                            j_4 = (1f - smoothstep(0.001f, (0.009f + _e4460), _e4462));
                                                                                                                                            let _e4466 = id_3;
                                                                                                                                            let _e4470 = h2_((_e4466 + vec2(0.5f)));
                                                                                                                                            t_12 = _e4470;
                                                                                                                                            let _e4472 = id_3;
                                                                                                                                            let _e4476 = h2_((_e4472 + vec2(17f)));
                                                                                                                                            u_6 = _e4476;
                                                                                                                                            let _e4478 = id_3;
                                                                                                                                            let _e4482 = h2_((_e4478 + vec2(41f)));
                                                                                                                                            z_7 = _e4482;
                                                                                                                                            let _e4484 = c_3;
                                                                                                                                            let _e4488 = q_6;
                                                                                                                                            let _e4492 = t_12;
                                                                                                                                            let _e4493 = u_6;
                                                                                                                                            let _e4497 = k_12;
                                                                                                                                            let _e4500 = br(0i, ((_e4488 / vec2(2.9f)) + ((vec2<f32>(_e4492, _e4493) * 0.37f) * _e4497)));
                                                                                                                                            c_3 = (_e4484 * mix(vec3(1f), _e4500, vec3(1f)));
                                                                                                                                            let _e4505 = c_3;
                                                                                                                                            let _e4509 = t_12;
                                                                                                                                            let _e4512 = k_12;
                                                                                                                                            c_3 = (_e4505 * mix(1f, (0.74f + (0.42f * _e4509)), _e4512));
                                                                                                                                            let _e4515 = c_3;
                                                                                                                                            let _e4518 = u_6;
                                                                                                                                            if (_e4518 < 0.22f) {
                                                                                                                                                local_19 = vec3<f32>(1.03f, 0.89f, 0.74f);
                                                                                                                                            } else {
                                                                                                                                                let _e4525 = u_6;
                                                                                                                                                if (_e4525 < 0.42f) {
                                                                                                                                                    local_18 = vec3<f32>(1.03f, 0.97f, 0.88f);
                                                                                                                                                } else {
                                                                                                                                                    let _e4532 = u_6;
                                                                                                                                                    if (_e4532 > 0.88f) {
                                                                                                                                                        local_17 = vec3<f32>(0.84f, 0.87f, 0.92f);
                                                                                                                                                    } else {
                                                                                                                                                        local_17 = vec3(1f);
                                                                                                                                                    }
                                                                                                                                                    let _e4542 = local_17;
                                                                                                                                                    local_18 = _e4542;
                                                                                                                                                }
                                                                                                                                                let _e4544 = local_18;
                                                                                                                                                local_19 = _e4544;
                                                                                                                                            }
                                                                                                                                            let _e4546 = local_19;
                                                                                                                                            let _e4548 = k_12;
                                                                                                                                            c_3 = (_e4515 * mix(vec3(1f), _e4546, vec3((0.85f * _e4548))));
                                                                                                                                            let _e4553 = c_3;
                                                                                                                                            let _e4559 = j_4;
                                                                                                                                            let _e4561 = k_12;
                                                                                                                                            let _e4565 = z_7;
                                                                                                                                            c_3 = mix(_e4553, vec3<f32>(0.36f, 0.26f, 0.165f), vec3((((0.42f * _e4559) * _e4561) * (0.3f + (0.7f * _e4565)))));
                                                                                                                                            let _e4572 = q_6;
                                                                                                                                            let _e4576 = t_12;
                                                                                                                                            let _e4577 = u_6;
                                                                                                                                            let _e4581 = k_12;
                                                                                                                                            bn(0i, ((_e4572 / vec2(2.9f)) + ((vec2<f32>(_e4576, _e4577) * 0.37f) * _e4581)), 0.95f);
                                                                                                                                            let _e4587 = e_8;
                                                                                                                                            let _e4591 = f_15;
                                                                                                                                            let _e4597 = k_12;
                                                                                                                                            g_7 = ((smoothstep(vec2(0.016f), vec2(0f), _e4587) * sign((_e4591 - vec2(0.5f)))) * _e4597);
                                                                                                                                            let _e4600 = gN;
                                                                                                                                            let _e4602 = gN;
                                                                                                                                            let _e4604 = g_7;
                                                                                                                                            let _e4607 = (_e4602.xy + (_e4604 * 0.4f));
                                                                                                                                            gN.x = _e4607.x;
                                                                                                                                            gN.y = _e4607.y;
                                                                                                                                            let _e4612 = gN;
                                                                                                                                            let _e4614 = gN;
                                                                                                                                            let _e4616 = t_12;
                                                                                                                                            let _e4617 = z_7;
                                                                                                                                            let _e4624 = k_12;
                                                                                                                                            let _e4626 = (_e4614.xy + (((vec2<f32>(_e4616, _e4617) - vec2(0.5f)) * 0.1f) * _e4624));
                                                                                                                                            gN.x = _e4626.x;
                                                                                                                                            gN.y = _e4626.y;
                                                                                                                                            let _e4631 = gN;
                                                                                                                                            let _e4633 = gN;
                                                                                                                                            let _e4635 = q_6;
                                                                                                                                            let _e4638 = vn((_e4635 * 13f));
                                                                                                                                            let _e4639 = q_6;
                                                                                                                                            let _e4645 = vn(((_e4639 * 13f) + vec2(40f)));
                                                                                                                                            let _e4652 = k_12;
                                                                                                                                            let _e4655 = z_7;
                                                                                                                                            let _e4658 = (_e4633.xy + ((((vec2<f32>(_e4638, _e4645) - vec2(0.5f)) * 0.35f) * _e4652) * step(0.6f, _e4655)));
                                                                                                                                            gN.x = _e4658.x;
                                                                                                                                            gN.y = _e4658.y;
                                                                                                                                            let _e4663 = c_3;
                                                                                                                                            let _e4664 = q_6;
                                                                                                                                            let _e4665 = vP;
                                                                                                                                            let _e4667 = edad(_e4664, _e4665.y);
                                                                                                                                            c_3 = (_e4663 * _e4667);
                                                                                                                                            let _e4669 = c_3;
                                                                                                                                            let _e4670 = c_3;
                                                                                                                                            let _e4679 = q_6;
                                                                                                                                            let _e4685 = fb(((_e4679 * 0.16f) + vec2(30f)));
                                                                                                                                            c_3 = mix(_e4669, (_e4670 * vec3<f32>(1.1f, 0.8f, 0.52f)), vec3((0.35f * smoothstep(0.42f, 0.72f, _e4685))));
                                                                                                                                            let _e4690 = c_3;
                                                                                                                                            let _e4691 = c_3;
                                                                                                                                            let _e4700 = q_6;
                                                                                                                                            let _e4708 = fb(((_e4700 * vec2<f32>(0.5f, 0.22f)) + vec2(60f)));
                                                                                                                                            c_3 = mix(_e4690, (_e4691 * vec3<f32>(0.6f, 0.58f, 0.56f)), vec3((0.55f * smoothstep(0.55f, 0.78f, _e4708))));
                                                                                                                                            let _e4713 = gR;
                                                                                                                                            gR = mix(_e4713, 0.95f, 0.4f);
                                                                                                                                        }
                                                                                                                                    }
                                                                                                                                }
                                                                                                                            }
                                                                                                                        }
                                                                                                                    }
                                                                                                                }
                                                                                                            }
                                                                                                        }
                                                                                                    }
                                                                                                }
                                                                                            }
                                                                                        }
                                                                                    }
                                                                                }
                                                                            }
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        let _e4717 = diffuseColor;
        let _e4719 = c_3;
        diffuseColor.x = _e4719.x;
        diffuseColor.y = _e4719.y;
        diffuseColor.z = _e4719.z;
    }
    let _e4726 = gR;
    roughnessFactor = clamp(_e4726, 0.05f, 1f);
    let _e4733 = global.U_DE[2];
    metalnessFactor = _e4733.x;
    let _e4736 = FrontFaP;
    if _e4736 {
        local_20 = 1f;
    } else {
        local_20 = -1f;
    }
    let _e4741 = local_20;
    faceDirection = _e4741;
    let _e4743 = vNormal;
    let _e4745 = faceDirection;
    normal = (normalize(_e4743) * _e4745);
    let _e4748 = normal;
    nonPerturbedNormal = _e4748;
    let _e4750 = normal;
    let _e4751 = vT;
    let _e4752 = gN;
    let _e4755 = vB;
    let _e4756 = gN;
    normal = normalize((_e4750 + (((_e4751 * _e4752.x) + (_e4755 * _e4756.y)) * 0.9f)));
    {
        let _e4764 = vM;
        id_4 = i32((_e4764 + 0.5f));
        let _e4769 = gE;
        let _e4771 = gE;
        if ((_e4769.x + _e4771.y) == 0f) {
            let _e4776 = totalEmissiveRadiance;
            let _e4777 = diffuseColor;
            let _e4786 = global.U_DE[4];
            let _e4791 = vP;
            let _e4802 = vH;
            let _e4805 = vP;
            totalEmissiveRadiance = (_e4776 + (((((_e4777.xyz * vec3<f32>(1f, 0.56f, 0.24f)) * _e4786.x) * 0.27f) * exp((-(max(_e4791.y, 0f)) * 0.13f))) * (1f - ((0.8f * _e4802) * step(0f, (_e4805.y - 4.5f))))));
        }
    }
    let _e4814 = totalEmissiveRadiance;
    let _e4815 = gE;
    totalEmissiveRadiance = (_e4814 + _e4815);
    material.specularColor = vec3(0.04f);
    let _e4823 = diffuseColor;
    let _e4825 = metalnessFactor;
    material.specularColorBlended = mix(vec3(0.04f), _e4823.xyz, vec3(_e4825));
    let _e4829 = diffuseColor;
    material.diffuseColor = _e4829.xyz;
    let _e4832 = roughnessFactor;
    material.roughness = _e4832;
    directLight.color = vec3(1f);
    let _e4836 = diffuseColor;
    oBase = _e4836;
    let _e4837 = totalEmissiveRadiance;
    oEmi = _e4837;
    let _e4838 = roughnessFactor;
    let _e4839 = metalnessFactor;
    let _e4840 = material;
    oRM = vec4<f32>(_e4838, _e4839, _e4840.specularColor.x, 1f);
    let _e4845 = normal;
    let _e4851 = viewMatrix;
    oNor = normalize((vec4<f32>(_e4845.x, _e4845.y, _e4845.z, 0f) * _e4851).xyz);
    let _e4855 = directLight;
    oSun = _e4855.color;
    let _e4857 = reflectedLight;
    oDif = _e4857.indirectDiffuse;
    let _e4859 = reflectedLight;
    oSpe = _e4859.indirectSpecular;
    return;
}

fn main_1() {
    frag_main();
    let _e42 = oBase;
    salP = _e42;
    return;
}


struct Sal {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec4<f32>,
  @location(1) wn: vec3<f32>,
  @location(2) @interpolate(flat) vM: f32,
  @location(3) vU: vec2<f32>,
  @location(4) vP: vec3<f32>,
  @location(5) vT: vec3<f32>,
  @location(6) vB: vec3<f32>,
  @location(7) vH: f32,
  @location(8) vColor: vec3<f32>,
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
  vU = i.vU;
  vP = i.vP;
  vT = i.vT;
  vB = i.vB;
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
