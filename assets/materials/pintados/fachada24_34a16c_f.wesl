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

struct Luz {
    r: f32,
    s: f32,
    k: f32,
    g: f32,
    n: vec3<f32>,
    e: vec3<f32>,
    f: vec2<f32>,
}

struct FragmentOutput {
    @location(0) salP: vec4<f32>,
}

const MED: array<vec3<f32>, 23> = array<vec3<f32>, 23>(vec3<f32>(0.247f, 0.231f, 0.218f), vec3<f32>(0.222f, 0.182f, 0.138f), vec3<f32>(0.162f, 0.12f, 0.047f), vec3<f32>(0.333f, 0.245f, 0.11f), vec3<f32>(0.309f, 0.243f, 0.184f), vec3<f32>(0.211f, 0.139f, 0.084f), vec3<f32>(0.196f, 0.098f, 0.048f), vec3<f32>(0.455f, 0.209f, 0.114f), vec3<f32>(0.266f, 0.17f, 0.109f), vec3<f32>(0.286f, 0.141f, 0.088f), vec3<f32>(0.279f, 0.252f, 0.203f), vec3<f32>(0.416f, 0.374f, 0.359f), vec3<f32>(0.473f, 0.371f, 0.264f), vec3<f32>(0.336f, 0.091f, 0.026f), vec3<f32>(0.108f, 0.082f, 0.06f), vec3<f32>(0.194f, 0.138f, 0.068f), vec3<f32>(0.531f, 0.272f, 0.173f), vec3<f32>(0.137f, 0.11f, 0.089f), vec3<f32>(0.368f, 0.216f, 0.099f), vec3<f32>(0.099f, 0.097f, 0.081f), vec3<f32>(0.282f, 0.238f, 0.202f), vec3<f32>(0.418f, 0.393f, 0.368f), vec3<f32>(0.224f, 0.238f, 0.249f));
const RUMBO: array<vec2<f32>, 36> = array<vec2<f32>, 36>(vec2<f32>(0.62f, 0.75f), vec2<f32>(0.15f, 0.02f), vec2<f32>(0.15f, 0.85f), vec2<f32>(0.5f, 0.5f), vec2<f32>(0.72f, 0.35f), vec2<f32>(0.7f, 0.25f), vec2<f32>(0.68f, 0.35f), vec2<f32>(0.22f, 0.85f), vec2<f32>(0.05f, 0.62f), vec2<f32>(0.85f, 0.05f), vec2<f32>(0.55f, 0.35f), vec2<f32>(0.95f, 0.55f), vec2<f32>(0.05f, 0.75f), vec2<f32>(0.9f, 0.2f), vec2<f32>(0.3f, 0.85f), vec2<f32>(0.8f, 0.05f), vec2<f32>(0.8f, 0.3f), vec2<f32>(0.3f, 0.85f), vec2<f32>(0.3f, 0.8f), vec2<f32>(0.15f, 0.35f), vec2<f32>(0.5f, 0.5f), vec2<f32>(0.5f, 0.5f), vec2<f32>(0.5f, 0.5f), vec2<f32>(0.5f, 0.5f), vec2<f32>(0.5f, 0.5f), vec2<f32>(0.5f, 0.5f), vec2<f32>(0.5f, 0.5f), vec2<f32>(0.5f, 0.5f), vec2<f32>(0.5f, 0.5f), vec2<f32>(0.5f, 0.5f), vec2<f32>(0.5f, 0.5f), vec2<f32>(0.5f, 0.5f), vec2<f32>(0.5f, 0.5f), vec2<f32>(0.5f, 0.5f), vec2<f32>(0.5f, 0.5f), vec2<f32>(0.5f, 0.5f));
const ABRE: array<vec4<f32>, 28> = array<vec4<f32>, 28>(vec4<f32>(8f, 16.5f, 16.5f, 25f), vec4<f32>(7.5f, 15f, 15f, 22.3f), vec4<f32>(11.5f, 17f, 19f, 25.5f), vec4<f32>(9.5f, 14.2f, 16.6f, 21.8f), vec4<f32>(8.5f, 14.3f, 0f, 0f), vec4<f32>(9f, 14.5f, 17f, 21.2f), vec4<f32>(7.8f, 15f, 17.3f, 21f), vec4<f32>(9.5f, 14f, 16f, 20.5f), vec4<f32>(10f, 15.5f, 15.5f, 21.2f), vec4<f32>(9f, 14.4f, 17.3f, 20.6f), vec4<f32>(9f, 14.5f, 17.2f, 21f), vec4<f32>(8.5f, 14.2f, 16.5f, 20.8f), vec4<f32>(10f, 14f, 17f, 20.6f), vec4<f32>(10f, 14f, 17f, 20.6f), vec4<f32>(9.5f, 14.4f, 16.8f, 21f), vec4<f32>(9.3f, 13.8f, 16.5f, 20f), vec4<f32>(10f, 14f, 17f, 20.6f), vec4<f32>(9.5f, 16f, 16f, 21.8f), vec4<f32>(10f, 14f, 17f, 20.6f), vec4<f32>(10f, 14f, 17f, 20.8f), vec4<f32>(9.5f, 14f, 16.5f, 19.6f), vec4<f32>(9f, 14f, 16f, 20f), vec4<f32>(10f, 14f, 17f, 20.6f), vec4<f32>(10f, 14f, 16.8f, 20.5f), vec4<f32>(10f, 14.5f, 16.8f, 21f), vec4<f32>(9f, 13.8f, 16.8f, 20.2f), vec4<f32>(9f, 14f, 16.3f, 19f), vec4<f32>(7f, 15f, 15f, 23f));
const MURO: array<vec4<f32>, 21> = array<vec4<f32>, 21>(vec4<f32>(11f, 3.6f, 0.8f, 0.5f), vec4<f32>(10f, 3.4f, 0.85f, 0.6f), vec4<f32>(7f, 2.5f, 0.8f, 0.9f), vec4<f32>(8f, 1f, 0.8f, 0.9f), vec4<f32>(9f, 0.95f, 0.8f, 0.9f), vec4<f32>(16f, 2f, 1f, 0.8f), vec4<f32>(10f, 2.8f, 0.8f, 0.5f), vec4<f32>(21f, 3f, 0.75f, 0.8f), vec4<f32>(17f, 1.8f, 0.9f, 0.6f), vec4<f32>(19f, 2.7f, 0.8f, 1f), vec4<f32>(14f, 3f, 0.8f, 0.6f), vec4<f32>(20f, 2.7f, 0.5f, 0.8f), vec4<f32>(18f, 1.1f, 0.8f, 0.5f), vec4<f32>(11f, 3f, 0.3f, 0.2f), vec4<f32>(12f, 1.9f, 0.85f, 1f), vec4<f32>(11f, 3.6f, 0.8f, 0.5f), vec4<f32>(11f, 2.2f, 0.9f, 1f), vec4<f32>(10f, 2.6f, 0.5f, 0.4f), vec4<f32>(20f, 2.4f, 0.8f, 0.6f), vec4<f32>(10f, 1.9f, 0.5f, 0.6f), vec4<f32>(20f, 2.2f, 0.7f, 0.4f));
const CARP: array<vec3<f32>, 12> = array<vec3<f32>, 12>(vec3<f32>(0.9f, 0.89f, 0.86f), vec3<f32>(0.33f, 0.2f, 0.13f), vec3<f32>(0.2f, 0.21f, 0.23f), vec3<f32>(0.62f, 0.63f, 0.64f), vec3<f32>(0.1f, 0.2f, 0.15f), vec3<f32>(0.48f, 0.3f, 0.17f), vec3<f32>(0.8f, 0.76f, 0.66f), vec3<f32>(0.09f, 0.09f, 0.1f), vec3<f32>(0.33f, 0.155f, 0.1f), vec3<f32>(0.16f, 0.28f, 0.48f), vec3<f32>(0.66f, 0.44f, 0.24f), vec3<f32>(0.42f, 0.44f, 0.42f));
const PERS: array<vec3<f32>, 12> = array<vec3<f32>, 12>(vec3<f32>(0.86f, 0.84f, 0.78f), vec3<f32>(0.7f, 0.64f, 0.53f), vec3<f32>(0.46f, 0.31f, 0.2f), vec3<f32>(0.62f, 0.63f, 0.63f), vec3<f32>(0.24f, 0.37f, 0.29f), vec3<f32>(0.92f, 0.91f, 0.88f), vec3<f32>(0.36f, 0.37f, 0.38f), vec3<f32>(0.55f, 0.2f, 0.14f), vec3<f32>(0.54f, 0.66f, 0.55f), vec3<f32>(0.22f, 0.36f, 0.58f), vec3<f32>(0.66f, 0.46f, 0.2f), vec3<f32>(0.52f, 0.59f, 0.65f));
const GINT: array<i32, 28> = array<i32, 28>(20i, 2i, 1i, 21i, 8i, 22i, 23i, 24i, 25i, 26i, 27i, 28i, 29i, 30i, 34i, 31i, 32i, 6i, 6i, 33i, 8i, 9i, 4i, 4i, 3i, 35i, 8i, 11i);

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
@group(3) @binding(7) 
var tx_tMur: texture_2d<f32>;
@group(3) @binding(18) 
var tx_tCol: texture_2d_array<f32>;
@group(3) @binding(19) 
var tx_tNrm: texture_2d_array<f32>;
@group(3) @binding(20) 
var tx_tInt: texture_2d_array<f32>;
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
var<private> vA: vec4<f32>;
var<private> vB: vec4<f32>;
var<private> vC: vec4<f32>;
var<private> vD: vec4<f32>;
var<private> vE: vec4<f32>;
var<private> vDim: vec2<f32>;
var<private> oBase: vec4<f32>;
var<private> oEmi: vec3<f32>;
var<private> oNor: vec3<f32>;
var<private> oSun: vec3<f32>;
var<private> oDif: vec3<f32>;
var<private> oSpe: vec3<f32>;
var<private> oRM: vec4<f32>;
var<private> fRough: f32 = 0.9f;
var<private> fMetal: f32 = 0f;
var<private> fLamp: f32 = 0f;
var<private> fSun: f32 = 1f;
var<private> fSky: f32 = 1f;
var<private> fGlass: f32 = 0f;
var<private> fGlow: vec3<f32> = vec3(0f);
var<private> gN: vec3<f32>;
var<private> fN: vec2<f32> = vec2(0f);
var<private> gT: vec3<f32>;
var<private> gDl: vec3<f32>;
var<private> gSl: vec3<f32>;
var<private> gDp: vec2<f32>;
var<private> gPx: f32;
var<private> gNear: f32;
var<private> gS: vec2<i32>;
var<private> salP: vec4<f32>;

fn pow2_(x: f32) -> f32 {
    var x_1: f32;

    x_1 = x;
    let _e14 = x_1;
    let _e15 = x_1;
    return (_e14 * _e15);
}

fn dYn(v: f32) -> f32 {
    var v_1: f32;

    v_1 = v;
    let _e14 = v_1;
    let _e15 = dpdy(_e14);
    return -(_e15);
}

fn dYn_1(v_2: vec2<f32>) -> vec2<f32> {
    var v_3: vec2<f32>;

    v_3 = v_2;
    let _e14 = v_3;
    let _e15 = dpdy(_e14);
    return -(_e15);
}

fn dYn_2(v_4: vec3<f32>) -> vec3<f32> {
    var v_5: vec3<f32>;

    v_5 = v_4;
    let _e14 = v_5;
    let _e15 = dpdy(_e14);
    return -(_e15);
}

fn inverseTransformDirection(dir: vec3<f32>, m: mat4x4<f32>) -> vec3<f32> {
    var dir_1: vec3<f32>;
    var m_1: mat4x4<f32>;

    dir_1 = dir;
    m_1 = m;
    let _e16 = dir_1;
    let _e22 = m_1;
    return normalize((vec4<f32>(_e16.x, _e16.y, _e16.z, 0f) * _e22).xyz);
}

fn rel(l: i32, p: vec2<f32>) -> vec3<f32> {
    var l_1: i32;
    var p_1: vec2<f32>;
    var local: array<vec3<f32>, 23> = MED;

    l_1 = l;
    p_1 = p;
    let _e44 = p_1;
    let _e45 = l_1;
    let _e49 = vec3<f32>(_e44.x, _e44.y, f32(_e45));
    let _e53 = textureSample(tx_tCol, SR, _e49.xy, i32(floor(_e49.z + 0.5)));
    let _e55 = l_1;
    let _e59 = local[_e55];
    return (_e53.xyz / _e59);
}

fn nrm(l_2: i32, p_2: vec2<f32>) -> vec3<f32> {
    var l_3: i32;
    var p_3: vec2<f32>;
    var v_6: vec3<f32>;

    l_3 = l_2;
    p_3 = p_2;
    let _e44 = p_3;
    let _e45 = l_3;
    let _e49 = vec3<f32>(_e44.x, _e44.y, f32(_e45));
    let _e53 = textureSample(tx_tNrm, SR, _e49.xy, i32(floor(_e49.z + 0.5)));
    v_6 = _e53.xyz;
    let _e56 = v_6;
    let _e62 = ((_e56.xy * 2f) - vec2(1f));
    let _e63 = v_6;
    return vec3<f32>(_e62.x, _e62.y, _e63.z);
}

fn hu(a: u32, b: u32, c: u32, d: u32) -> u32 {
    var a_1: u32;
    var b_1: u32;
    var c_1: u32;
    var d_1: u32;
    var h: u32;

    a_1 = a;
    b_1 = b;
    c_1 = c;
    d_1 = d;
    let _e48 = a_1;
    let _e51 = b_1;
    let _e55 = c_1;
    let _e59 = d_1;
    h = ((((_e48 * 2654435761u) ^ (_e51 * 2246822519u)) ^ (_e55 * 3266489917u)) ^ (_e59 * 668265263u));
    let _e64 = h;
    let _e65 = h;
    h = (_e64 ^ (_e65 >> 15u));
    let _e70 = h;
    h = (_e70 * 739982445u);
    let _e73 = h;
    let _e74 = h;
    h = (_e73 ^ (_e74 >> 12u));
    let _e79 = h;
    h = (_e79 * 695872825u);
    let _e82 = h;
    let _e83 = h;
    h = (_e82 ^ (_e83 >> 15u));
    let _e88 = h;
    return _e88;
}

fn hh(a_2: i32, b_2: i32, c_2: i32, d_2: i32) -> f32 {
    var a_3: i32;
    var b_3: i32;
    var c_3: i32;
    var d_3: i32;

    a_3 = a_2;
    b_3 = b_2;
    c_3 = c_2;
    d_3 = d_2;
    let _e48 = a_3;
    let _e50 = b_3;
    let _e52 = c_3;
    let _e54 = d_3;
    let _e56 = hu(u32(_e48), u32(_e50), u32(_e52), u32(_e54));
    return (f32((_e56 >> 8u)) / 16777216f);
}

fn columna(c_4: i32, n: i32, k: i32) -> bool {
    var c_5: i32;
    var n_1: i32;
    var k_1: i32;
    var m_2: i32;
    var local_1: bool;
    var local_2: bool;
    var local_3: bool;
    var local_4: bool;
    var local_5: bool;

    c_5 = c_4;
    n_1 = n;
    k_1 = k;
    let _e46 = c_5;
    let _e47 = n_1;
    let _e50 = c_5;
    m_2 = min(_e46, ((_e47 - 1i) - _e50));
    let _e54 = k_1;
    if (_e54 == 1i) {
        let _e57 = m_2;
        let _e60 = n_1;
        local_5 = ((_e57 == 0i) && (_e60 > 1i));
    } else {
        let _e64 = k_1;
        if (_e64 == 2i) {
            let _e67 = m_2;
            local_4 = ((_e67 % 2i) == 1i);
        } else {
            let _e72 = k_1;
            if (_e72 == 3i) {
                let _e75 = m_2;
                local_3 = ((_e75 % 3i) == 1i);
            } else {
                let _e80 = k_1;
                if (_e80 == 4i) {
                    local_2 = true;
                } else {
                    let _e84 = k_1;
                    if (_e84 == 5i) {
                        let _e87 = m_2;
                        local_1 = ((_e87 % 2i) == 0i);
                    } else {
                        local_1 = false;
                    }
                    let _e94 = local_1;
                    local_2 = _e94;
                }
                let _e96 = local_2;
                local_3 = _e96;
            }
            let _e98 = local_3;
            local_4 = _e98;
        }
        let _e100 = local_4;
        local_5 = _e100;
    }
    let _e102 = local_5;
    return _e102;
}

fn turno(x_2: f32, a_4: vec4<f32>, d_4: f32) -> f32 {
    var x_3: f32;
    var a_5: vec4<f32>;
    var d_5: f32;
    var local_6: f32;

    x_3 = x_2;
    a_5 = a_4;
    d_5 = d_4;
    let _e50 = x_3;
    let _e51 = a_5;
    let _e54 = d_5;
    let _e61 = x_3;
    let _e62 = a_5;
    let _e65 = d_5;
    let _e71 = a_5;
    if (_e71.w > 0f) {
        let _e77 = x_3;
        let _e78 = a_5;
        let _e81 = d_5;
        let _e88 = x_3;
        let _e89 = a_5;
        let _e92 = d_5;
        local_6 = (smoothstep(0f, 1f, (((_e77 - _e78.z) - _e81) / 0.07f)) - smoothstep(0f, 1f, (((_e88 - _e89.w) - _e92) / 0.07f)));
    } else {
        local_6 = 0f;
    }
    let _e100 = local_6;
    return max((smoothstep(0f, 1f, (((_e50 - _e51.x) - _e54) / 0.07f)) - smoothstep(0f, 1f, (((_e61 - _e62.y) - _e65) / 0.07f))), _e100);
}

fn abierto(g: i32, s: f32) -> f32 {
    var g_1: i32;
    var s_1: f32;
    var local_7: array<vec4<f32>, 28> = ABRE;
    var a_6: vec4<f32>;
    var d_6: f32;
    var local_8: f32;

    g_1 = g;
    s_1 = s;
    let _e46 = g_1;
    let _e53 = local_7[clamp(_e46, 0i, 27i)];
    a_6 = _e53;
    let _e55 = s_1;
    d_6 = ((_e55 - 0.5f) * 0.5f);
    let _e64 = global.U_DE[4];
    let _e66 = a_6;
    let _e67 = d_6;
    let _e68 = turno(_e64.x, _e66, _e67);
    let _e71 = global.U_DE[4];
    let _e75 = a_6;
    let _e76 = d_6;
    let _e77 = turno((_e71.x + 24f), _e75, _e76);
    let _e79 = a_6;
    let _e81 = a_6;
    let _e86 = global.U_DE[4];
    let _e88 = a_6;
    if ((_e79.y == _e81.z) && (abs((_e86.x - _e88.y)) < 0.5f)) {
        local_8 = 1f;
    } else {
        local_8 = 0f;
    }
    let _e98 = local_8;
    return min(1f, (max(_e68, _e77) + _e98));
}

fn h11_(n_2: f32) -> f32 {
    var n_3: f32;

    n_3 = n_2;
    let _e48 = n_3;
    return fract((sin(((_e48 * 12.9898f) + 4.1f)) * 43758.547f));
}

fn h22_(a_7: f32, b_4: f32, c_6: f32) -> f32 {
    var a_8: f32;
    var b_5: f32;
    var c_7: f32;

    a_8 = a_7;
    b_5 = b_4;
    c_7 = c_6;
    let _e52 = a_8;
    let _e60 = b_5;
    let _e69 = c_7;
    return fract((sin((((((_e52 - (floor((_e52 / 97f)) * 97f)) * 12.9898f) + ((_e60 - (floor((_e60 / 89f)) * 89f)) * 78.233f)) + (_e69 * 37.719f)) + 1.3f)) * 43758.547f));
}

fn S(r: f32, g_2: f32, b_6: f32) -> vec3<f32> {
    var r_1: f32;
    var g_3: f32;
    var b_7: f32;

    r_1 = r;
    g_3 = g_2;
    b_7 = b_6;
    let _e52 = r_1;
    let _e53 = g_3;
    let _e54 = b_7;
    return pow(vec3<f32>(_e52, _e53, _e54), vec3(2.2f));
}

fn S_1(c_8: vec3<f32>) -> vec3<f32> {
    var c_9: vec3<f32>;

    c_9 = c_8;
    let _e48 = c_9;
    return pow(_e48, vec3(2.2f));
}

fn bx(x_4: f32, a_9: f32, b_8: f32, w: f32) -> f32 {
    var x_5: f32;
    var a_10: f32;
    var b_9: f32;
    var w_1: f32;

    x_5 = x_4;
    a_10 = a_9;
    b_9 = b_8;
    w_1 = w;
    let _e70 = a_10;
    let _e71 = w_1;
    let _e73 = a_10;
    let _e74 = w_1;
    let _e76 = x_5;
    let _e79 = b_9;
    let _e80 = w_1;
    let _e82 = b_9;
    let _e83 = w_1;
    let _e85 = x_5;
    return (smoothstep((_e70 - _e71), (_e73 + _e74), _e76) * (1f - smoothstep((_e79 - _e80), (_e82 + _e83), _e85)));
}

fn caja(p_4: vec2<f32>, r_2: vec4<f32>, w_2: f32) -> f32 {
    var p_5: vec2<f32>;
    var r_3: vec4<f32>;
    var w_3: f32;

    p_5 = p_4;
    r_3 = r_2;
    w_3 = w_2;
    let _e68 = p_5;
    let _e70 = r_3;
    let _e72 = r_3;
    let _e74 = w_3;
    let _e75 = bx(_e68.x, _e70.x, _e72.z, _e74);
    let _e76 = p_5;
    let _e78 = r_3;
    let _e80 = r_3;
    let _e82 = w_3;
    let _e83 = bx(_e76.y, _e78.y, _e80.w, _e82);
    return (_e75 * _e83);
}

fn scan(c_10: vec3<f32>, l_4: i32, p_6: vec2<f32>, k_2: f32, nk: f32) -> vec3<f32> {
    var c_11: vec3<f32>;
    var l_5: i32;
    var p_7: vec2<f32>;
    var k_3: f32;
    var nk_1: f32;
    var q: vec3<f32>;

    c_11 = c_10;
    l_5 = l_4;
    p_7 = p_6;
    k_3 = k_2;
    nk_1 = nk;
    let _e73 = p_7;
    p_7.y = -(_e73.y);
    let _e76 = l_5;
    let _e77 = p_7;
    let _e78 = nrm(_e76, _e77);
    q = _e78;
    let _e80 = q;
    let _e82 = nk_1;
    fN = (_e80.xy * _e82);
    let _e84 = q;
    fRough = clamp(_e84.z, 0.35f, 1f);
    let _e89 = c_11;
    let _e92 = l_5;
    let _e93 = p_7;
    let _e94 = rel(_e92, _e93);
    let _e95 = k_3;
    return (_e89 * mix(vec3(1f), _e94, vec3(_e95)));
}

fn mampuesto(p_8: vec2<f32>, c_12: vec2<f32>, s_2: f32, hil: f32) -> vec4<f32> {
    var p_9: vec2<f32>;
    var c_13: vec2<f32>;
    var s_3: f32;
    var hil_1: f32;
    var q_1: vec2<f32>;
    var g_4: vec2<f32>;
    var f: vec2<f32>;
    var mr: vec2<f32> = vec2(0f);
    var mg: vec2<f32> = vec2(0f);
    var md: f32 = 9f;
    var j: i32 = -1i;
    var i: i32;
    var e: vec2<f32>;
    var k_4: vec2<f32>;
    var o: vec2<f32>;
    var r_4: vec2<f32>;
    var d_7: f32;
    var ed: f32 = 0f;
    var dr: vec2<f32> = vec2(0f);
    var j_1: i32 = -1i;
    var i_1: i32;
    var k_5: vec2<f32>;
    var e_1: vec2<f32>;
    var o_1: vec2<f32>;
    var r_5: vec2<f32>;
    var a_11: vec2<f32>;
    var n_4: vec2<f32>;
    var d_8: f32;

    p_9 = p_8;
    c_13 = c_12;
    s_3 = s_2;
    hil_1 = hil;
    let _e70 = p_9;
    let _e71 = c_13;
    q_1 = (_e70 / _e71);
    let _e74 = q_1;
    g_4 = floor(_e74);
    let _e77 = q_1;
    let _e78 = g_4;
    f = (_e77 - _e78);
    loop {
        let _e92 = j;
        if !((_e92 <= 1i)) {
            break;
        }
        i = -1i;
        loop {
            let _e102 = i;
            if !((_e102 <= 1i)) {
                break;
            }
            {
                let _e109 = i;
                let _e110 = j;
                e = vec2<f32>(f32(_e109), f32(_e110));
                let _e115 = g_4;
                let _e116 = e;
                k_4 = (_e115 + _e116);
                let _e119 = k_4;
                let _e121 = k_4;
                let _e123 = s_3;
                let _e124 = h22_(_e119.x, _e121.y, _e123);
                let _e125 = k_4;
                let _e129 = k_4;
                let _e131 = s_3;
                let _e134 = h22_((_e125.y + 17f), _e129.x, (_e131 + 3f));
                o = vec2<f32>(_e124, _e134);
                let _e137 = e;
                let _e140 = k_4;
                let _e156 = o;
                let _e161 = hil_1;
                let _e165 = f;
                r_4 = (((_e137 + (vec2<f32>((0.5f + (0.5f * (_e140.y - (floor((_e140.y / 2f)) * 2f)))), 0.5f) * vec2<f32>(1f, 1f))) + ((_e156 - vec2(0.5f)) * vec2<f32>(0.74f, _e161))) - _e165);
                let _e169 = r_4;
                r_4.x = (_e169.x - 0.25f);
                let _e173 = r_4;
                let _e174 = c_13;
                let _e176 = r_4;
                let _e177 = c_13;
                d_7 = dot((_e173 * _e174), (_e176 * _e177));
                let _e181 = d_7;
                let _e182 = md;
                if (_e181 < _e182) {
                    {
                        let _e184 = d_7;
                        md = _e184;
                        let _e185 = r_4;
                        mr = _e185;
                        let _e186 = k_4;
                        mg = _e186;
                    }
                }
            }
            continuing {
                let _e106 = i;
                i = (_e106 + 1i);
            }
        }
        continuing {
            let _e96 = j;
            j = (_e96 + 1i);
        }
    }
    loop {
        let _e195 = j_1;
        if !((_e195 <= 1i)) {
            break;
        }
        i_1 = -2i;
        loop {
            let _e205 = i_1;
            if !((_e205 <= 2i)) {
                break;
            }
            {
                let _e212 = mg;
                let _e213 = i_1;
                let _e214 = j_1;
                k_5 = (_e212 + vec2<f32>(f32(_e213), f32(_e214)));
                let _e220 = k_5;
                let _e221 = g_4;
                e_1 = (_e220 - _e221);
                let _e224 = k_5;
                let _e226 = k_5;
                let _e228 = s_3;
                let _e229 = h22_(_e224.x, _e226.y, _e228);
                let _e230 = k_5;
                let _e234 = k_5;
                let _e236 = s_3;
                let _e239 = h22_((_e230.y + 17f), _e234.x, (_e236 + 3f));
                o_1 = vec2<f32>(_e229, _e239);
                let _e242 = e_1;
                let _e245 = k_5;
                let _e257 = o_1;
                let _e262 = hil_1;
                let _e266 = f;
                r_5 = (((_e242 + vec2<f32>((0.5f + (0.5f * (_e245.y - (floor((_e245.y / 2f)) * 2f)))), 0.5f)) + ((_e257 - vec2(0.5f)) * vec2<f32>(0.74f, _e262))) - _e266);
                let _e270 = r_5;
                r_5.x = (_e270.x - 0.25f);
                let _e274 = r_5;
                let _e275 = mr;
                let _e277 = c_13;
                a_11 = ((_e274 - _e275) * _e277);
                let _e280 = a_11;
                let _e281 = a_11;
                if (dot(_e280, _e281) > 0.00001f) {
                    {
                        let _e285 = a_11;
                        n_4 = normalize(_e285);
                        let _e289 = mr;
                        let _e290 = r_5;
                        let _e293 = c_13;
                        let _e295 = n_4;
                        d_8 = exp((-(dot(((0.5f * (_e289 + _e290)) * _e293), _e295)) * 130f));
                        let _e302 = ed;
                        let _e303 = d_8;
                        ed = (_e302 + _e303);
                        let _e305 = dr;
                        let _e306 = n_4;
                        let _e307 = d_8;
                        dr = (_e305 + (_e306 * _e307));
                    }
                }
            }
            continuing {
                let _e209 = i_1;
                i_1 = (_e209 + 1i);
            }
        }
        continuing {
            let _e199 = j_1;
            j_1 = (_e199 + 1i);
        }
    }
    let _e310 = ed;
    let _e317 = dr;
    let _e321 = normalize((_e317 + vec2(0.000000001f)));
    let _e322 = mg;
    let _e326 = mg;
    let _e328 = s_3;
    let _e331 = h22_((_e322.x + 5f), _e326.y, (_e328 + 9f));
    return vec4<f32>((-(log(max(_e310, 0.000000000000000000000000000001f))) / 130f), _e321.x, _e321.y, _e331);
}

fn muro(c_14: vec3<f32>, k_6: i32, p_10: vec2<f32>, s_4: f32) -> vec3<f32> {
    var c_15: vec3<f32>;
    var k_7: i32;
    var p_11: vec2<f32>;
    var s_5: f32;
    var local_9: array<vec4<f32>, 21> = MURO;
    var M: vec4<f32>;
    var cb: vec3<f32>;
    var local_10: vec2<f32>;
    var local_11: f32;
    var h_1: f32 = 0.42f;
    var l_6: f32 = 0.86f;
    var r_6: f32;
    var q_2: vec2<f32>;
    var f_1: vec2<f32>;
    var j_2: vec2<f32>;
    var d_9: f32;
    var jw: f32;
    var m_3: f32;
    var h_2: f32 = 0.4f;
    var l_7: f32 = 0.92f;
    var r_7: f32;
    var q_3: vec2<f32>;
    var f_2: vec2<f32>;
    var j_3: vec2<f32>;
    var d_10: f32;
    var jw_1: f32;
    var t: f32;
    var cer: f32;
    var z: vec4<f32>;
    var y: vec4<f32>;
    var y2_: vec4<f32>;
    var local_12: vec2<f32>;
    var local_13: vec2<f32>;
    var cel: vec2<f32>;
    var local_14: f32;
    var m_4: vec4<f32>;
    var c0_: vec3<f32>;
    var a_12: f32;
    var b_10: f32;
    var e_2: f32;
    var g_5: f32;
    var ta: f32;
    var local_15: f32;
    var u: vec2<f32>;
    var mo: vec3<f32>;
    var nm: vec2<f32>;
    var local_16: i32;
    var local_17: f32;
    var st: vec3<f32>;
    var ns: vec2<f32>;
    var local_18: vec3<f32>;
    var local_19: vec3<f32>;
    var jw_2: f32;
    var d_11: f32;
    var w1_: f32;
    var ju: f32;
    var sl: f32;
    var ba: f32;
    var cal: f32;
    var n0_: vec2<f32>;
    var r_8: vec3<f32>;
    var t_1: vec2<f32> = vec2<f32>(0.34f, 0.125f);
    var z_1: vec4<f32>;
    var y_1: vec4<f32>;
    var r_9: f32;
    var q_4: vec2<f32>;
    var f_3: vec2<f32>;
    var j_4: vec2<f32>;
    var a_13: f32;
    var jw_3: f32;
    var d_12: f32;
    var ju_1: f32;
    var z_2: vec4<f32>;
    var y_2: vec4<f32>;
    var t_2: vec2<f32> = vec2<f32>(0.25f, 0.095f);
    var r_10: f32;
    var q_5: vec2<f32>;
    var f_4: vec2<f32>;
    var j_5: vec2<f32>;
    var a_14: f32;
    var ce: f32;
    var jw_4: f32;
    var d_13: f32;
    var ju_2: f32;
    var st_1: f32;
    var local_20: vec3<f32>;
    var b_11: vec3<f32>;
    var mo_1: vec3<f32>;
    var ch: f32;
    var t_3: vec2<f32> = vec2<f32>(0.41f, 0.21f);
    var r_11: f32;
    var q_6: vec2<f32>;
    var f_5: vec2<f32>;
    var j_6: vec2<f32>;
    var a_15: f32;
    var ju_3: f32;
    var ce_1: f32;
    var z_3: vec4<f32>;
    var y_3: vec4<f32>;
    var h_3: f32;
    var ce_2: f32;
    var o_2: f32;
    var r_12: f32;
    var e_3: f32;
    var z_4: vec4<f32>;
    var y_4: vec4<f32>;
    var t_4: vec2<f32> = vec2<f32>(0.2f, 0.1f);
    var q_7: vec2<f32>;
    var f_6: vec2<f32>;
    var j_7: vec2<f32>;
    var m_5: f32;

    c_15 = c_14;
    k_7 = k_6;
    p_11 = p_10;
    s_5 = s_4;
    let _e70 = k_7;
    let _e74 = local_9[_e70];
    M = _e74;
    let _e76 = c_15;
    cb = _e76;
    let _e78 = c_15;
    let _e79 = M;
    let _e82 = p_11;
    let _e83 = k_7;
    if (_e83 == 4i) {
        local_10 = vec2<f32>(0.633f, 0.79f);
    } else {
        local_10 = vec2(1f);
    }
    let _e92 = local_10;
    let _e94 = M;
    let _e98 = s_5;
    let _e99 = h11_(_e98);
    let _e100 = s_5;
    let _e103 = h11_((_e100 + 1f));
    let _e106 = M;
    let _e108 = k_7;
    let _e111 = k_7;
    if ((_e108 > 1i) && (_e111 < 6i)) {
        let _e119 = gPx;
        local_11 = mix(1f, 0.55f, smoothstep(0.012f, 0.05f, _e119));
    } else {
        local_11 = 1f;
    }
    let _e124 = local_11;
    let _e126 = M;
    let _e128 = scan(_e78, i32(_e79.x), (((_e82 * _e92) / vec2(_e94.y)) + vec2<f32>(_e99, _e103)), (_e106.z * _e124), _e126.w);
    c_15 = _e128;
    let _e129 = k_7;
    if (_e129 == 6i) {
        {
            let _e136 = p_11;
            let _e138 = h_1;
            r_6 = floor((_e136.y / _e138));
            let _e142 = p_11;
            let _e144 = l_6;
            let _e147 = r_6;
            let _e156 = r_6;
            let _e157 = h11_(_e156);
            let _e160 = p_11;
            let _e162 = h_1;
            q_2 = vec2<f32>((((_e142.x / _e144) + (0.5f * (_e147 - (floor((_e147 / 2f)) * 2f)))) + (0.13f * _e157)), (_e160.y / _e162));
            let _e166 = q_2;
            f_1 = fract(_e166);
            let _e169 = f_1;
            let _e171 = f_1;
            let _e175 = l_6;
            let _e176 = h_1;
            j_2 = (min(_e169, (vec2(1f) - _e171)) * vec2<f32>(_e175, _e176));
            let _e180 = j_2;
            let _e182 = j_2;
            d_9 = min(_e180.x, _e182.y);
            let _e186 = gPx;
            jw = (_e186 + 0.005f);
            let _e191 = jw;
            let _e194 = jw;
            let _e195 = d_9;
            let _e201 = gPx;
            m_3 = ((1f - smoothstep((_e191 * 0.4f), _e194, _e195)) * (1f - smoothstep(0.05f, 0.25f, _e201)));
            let _e206 = c_15;
            let _e209 = m_3;
            let _e214 = q_2;
            let _e217 = r_6;
            let _e218 = s_5;
            let _e219 = h22_(floor(_e214.x), _e217, _e218);
            c_15 = (_e206 * ((1f - (0.45f * _e209)) * (0.84f + (0.3f * _e219))));
            let _e224 = fN;
            let _e226 = m_3;
            fN = (_e224 * (1f - _e226));
        }
    }
    let _e229 = k_7;
    if (_e229 == 15i) {
        {
            let _e236 = p_11;
            let _e238 = h_2;
            r_7 = floor((_e236.y / _e238));
            let _e242 = p_11;
            let _e244 = l_7;
            let _e247 = r_7;
            let _e255 = p_11;
            let _e257 = h_2;
            q_3 = vec2<f32>(((_e242.x / _e244) + (0.5f * (_e247 - (floor((_e247 / 2f)) * 2f)))), (_e255.y / _e257));
            let _e261 = q_3;
            f_2 = fract(_e261);
            let _e264 = f_2;
            let _e266 = f_2;
            let _e270 = l_7;
            let _e271 = h_2;
            j_3 = (min(_e264, (vec2(1f) - _e266)) * vec2<f32>(_e270, _e271));
            let _e275 = j_3;
            let _e277 = j_3;
            d_10 = min(_e275.x, _e277.y);
            let _e282 = gPx;
            jw_1 = (0.009f + (_e282 * 0.6f));
            let _e287 = c_15;
            let _e291 = S(0.9f, 0.87f, 0.8f);
            let _e294 = jw_1;
            let _e297 = jw_1;
            let _e300 = d_10;
            let _e307 = gPx;
            c_15 = mix(_e287, _e291, vec3(((0.62f * (1f - smoothstep((_e294 * 0.6f), (_e297 * 1.2f), _e300))) * (1f - smoothstep(0.06f, 0.25f, _e307)))));
        }
    }
    let _e313 = k_7;
    if (_e313 == 14i) {
        {
            let _e316 = s_5;
            let _e319 = h11_((_e316 + 2f));
            t = _e319;
            let _e324 = gPx;
            cer = (1f - smoothstep(0.022f, 0.085f, _e324));
            let _e328 = p_11;
            let _e331 = s_5;
            let _e336 = textureSample(tx_tNoise, SR, ((_e328 * 0.21f) + vec2((_e331 * 0.13f))));
            z = _e336;
            let _e338 = p_11;
            let _e341 = textureSample(tx_tNoise, SR, (_e338 * 1.7f));
            y = _e341;
            let _e343 = p_11;
            let _e346 = s_5;
            let _e351 = textureSample(tx_tNoise, SR, ((_e343 * 4.3f) + vec2((_e346 * 0.07f))));
            y2_ = _e351;
            let _e353 = t;
            if (_e353 < 0.34f) {
                local_13 = vec2<f32>(0.225f, 0.135f);
            } else {
                let _e359 = t;
                if (_e359 < 0.7f) {
                    local_12 = vec2<f32>(0.19f, 0.12f);
                } else {
                    local_12 = vec2<f32>(0.165f, 0.105f);
                }
                let _e369 = local_12;
                local_13 = _e369;
            }
            let _e371 = local_13;
            cel = _e371;
            let _e373 = p_11;
            let _e374 = y;
            let _e382 = y2_;
            let _e390 = z;
            let _e398 = cel;
            let _e399 = s_5;
            let _e401 = t;
            if (_e401 < 0.34f) {
                local_14 = 0.34f;
            } else {
                local_14 = 0.62f;
            }
            let _e407 = local_14;
            let _e408 = mampuesto((((_e373 + ((_e374.xy - vec2(0.5f)) * 0.075f)) + ((_e382.xy - vec2(0.5f)) * 0.022f)) + ((_e390.yz - vec2(0.5f)) * 0.06f)), _e398, floor(_e399), _e407);
            m_4 = _e408;
            let _e410 = c_15;
            c0_ = _e410;
            let _e412 = m_4;
            a_12 = _e412.w;
            let _e415 = a_12;
            b_10 = fract((_e415 * 7.31f));
            let _e420 = a_12;
            e_2 = fract((_e420 * 23.7f));
            let _e425 = a_12;
            g_5 = fract((_e425 * 41.3f));
            let _e432 = s_5;
            let _e435 = h11_((_e432 + 6f));
            ta = (0.35f + (0.9f * _e435));
            let _e439 = p_11;
            let _e441 = e_2;
            let _e445 = b_10;
            if (_e445 < 0.5f) {
                local_15 = 1f;
            } else {
                local_15 = -1f;
            }
            let _e452 = local_15;
            let _e454 = a_12;
            let _e457 = b_10;
            u = (((_e439 / vec2((1.3f + _e441))) * _e452) + vec2<f32>((_e454 * 9.1f), (_e457 * 7.7f)));
            let _e463 = cb;
            let _e467 = S(0.72f, 0.63f, 0.49f);
            let _e472 = p_11;
            let _e478 = scan(mix(_e463, _e467, vec3(0.55f)), 10i, (_e472 / vec2(1.7f)), 0.9f, 0.9f);
            let _e481 = y;
            mo = (_e478 * (0.78f + (0.36f * _e481.x)));
            let _e487 = fN;
            nm = _e487;
            let _e489 = c_15;
            let _e490 = b_10;
            if (_e490 < 0.55f) {
                local_16 = 12i;
            } else {
                local_16 = 6i;
            }
            let _e496 = local_16;
            let _e497 = u;
            let _e498 = b_10;
            if (_e498 < 0.55f) {
                local_17 = 0.55f;
            } else {
                local_17 = 0.45f;
            }
            let _e504 = local_17;
            let _e506 = scan(_e489, _e496, _e497, _e504, 0.75f);
            st = _e506;
            let _e508 = fN;
            ns = (_e508 * 0.8f);
            let _e512 = st;
            let _e521 = a_12;
            let _e526 = e_2;
            if (_e526 < 0.33f) {
                local_19 = vec3<f32>(1.05f, 0.93f, 0.8f);
            } else {
                let _e533 = e_2;
                if (_e533 < 0.6f) {
                    local_18 = vec3<f32>(0.94f, 0.97f, 1f);
                } else {
                    local_18 = vec3(1f);
                }
                let _e543 = local_18;
                local_19 = _e543;
            }
            let _e545 = local_19;
            st = (_e512 * (mix(vec3<f32>(0.7f, 0.69f, 0.68f), vec3<f32>(1.16f, 1.12f, 1.04f), vec3(_e521)) * mix(vec3(1f), _e545, vec3(0.8f))));
            let _e551 = st;
            let _e554 = y;
            st = (_e551 * (0.9f + (0.2f * _e554.z)));
            let _e559 = st;
            let _e560 = st;
            st = mix(_e559, (vec3(dot(_e560, vec3<f32>(0.3f, 0.59f, 0.11f))) * vec3<f32>(1.07f, 1f, 0.88f)), vec3(0.38f));
            let _e577 = z;
            let _e581 = ta;
            let _e584 = g_5;
            let _e586 = g_5;
            jw_2 = ((0.003f + (0.007f * _e577.x)) + (_e581 * (0.002f + ((0.027f * _e584) * _e586))));
            let _e592 = m_4;
            let _e595 = y;
            let _e602 = y2_;
            d_11 = ((_e592.x - (0.016f * (_e595.y - 0.5f))) - (0.01f * (_e602.x - 0.5f)));
            let _e611 = g_5;
            let _e614 = gPx;
            w1_ = ((0.008f + (0.01f * _e611)) + _e614);
            let _e618 = jw_2;
            let _e619 = jw_2;
            let _e620 = w1_;
            let _e622 = d_11;
            ju = (1f - smoothstep(_e618, (_e619 + _e620), _e622));
            let _e626 = g_5;
            if (_e626 > 0.9f) {
                let _e629 = ju;
                ju = max(_e629, 0.8f);
            }
            let _e632 = d_11;
            let _e633 = jw_2;
            let _e642 = ju;
            sl = (exp((-(max((_e632 - _e633), 0f)) / 0.016f)) * (1f - _e642));
            let _e646 = jw_2;
            let _e647 = d_11;
            let _e655 = ju;
            ba = (exp((-(max((_e646 - _e647), 0f)) / 0.013f)) * _e655);
            let _e658 = st;
            let _e659 = mo;
            let _e661 = sl;
            let _e665 = y2_;
            st = mix(_e658, _e659, vec3(((0.42f * _e661) * smoothstep(0.4f, 0.62f, _e665.y))));
            let _e671 = st;
            let _e672 = mo;
            let _e673 = ju;
            c_15 = mix(_e671, _e672, vec3(_e673));
            let _e676 = c_15;
            let _e678 = cer;
            let _e680 = ba;
            let _e683 = m_4;
            let _e689 = ba;
            let _e693 = sl;
            let _e696 = m_4;
            c_15 = (_e676 * (1f - (_e678 * ((((0.38f * _e680) * max(0f, -(_e683.z))) + (0.07f * _e689)) + ((0.22f * _e693) * max(0f, -(_e696.z)))))));
            let _e705 = ns;
            let _e706 = m_4;
            let _e708 = sl;
            let _e712 = g_5;
            let _e714 = y2_;
            let _e719 = cer;
            let _e722 = e_2;
            let _e723 = b_10;
            let _e730 = y;
            let _e738 = y2_;
            let _e746 = cer;
            let _e749 = nm;
            let _e750 = m_4;
            let _e752 = ba;
            let _e756 = cer;
            let _e759 = ju;
            fN = mix(((_e705 + (((_e706.yz * _e708) * (0.18f + ((0.62f * _e712) * _e714.z))) * _e719)) + (((((vec2<f32>(_e722, _e723) - vec2(0.5f)) * 0.42f) + ((_e730.xz - vec2(0.5f)) * 0.75f)) + ((_e738.yx - vec2(0.5f)) * 0.45f)) * _e746)), (_e749 - (((_e750.yz * _e752) * 0.35f) * _e756)), vec2(_e759));
            let _e762 = c0_;
            let _e765 = ju;
            let _e768 = c_15;
            let _e771 = cer;
            c_15 = mix((_e762 * mix(1f, 0.95f, _e765)), _e768, vec3(mix(0.55f, 1f, _e771)));
            let _e777 = z;
            let _e781 = z;
            let _e786 = y;
            let _e795 = s_5;
            let _e798 = h11_((_e795 + 4f));
            cal = smoothstep(0f, 0.05f, ((((_e777.z * 0.6f) + (_e781.x * 0.3f)) + (_e786.y * 0.12f)) - mix(1.1f, 0.5f, smoothstep(0.45f, 1f, _e798))));
            let _e804 = cal;
            if (_e804 > 0f) {
                {
                    let _e807 = fN;
                    n0_ = _e807;
                    let _e812 = S(0.8f, 0.74f, 0.63f);
                    let _e814 = p_11;
                    let _e820 = scan(_e812, 10i, (_e814 / vec2(2.8f)), 0.8f, 0.5f);
                    r_8 = _e820;
                    let _e822 = c_15;
                    let _e823 = r_8;
                    let _e826 = y;
                    let _e831 = cal;
                    c_15 = mix(_e822, (_e823 * (0.86f + (0.2f * _e826.z))), vec3(_e831));
                    let _e834 = n0_;
                    let _e835 = fN;
                    let _e836 = cal;
                    fN = mix(_e834, _e835, vec2(_e836));
                }
            }
        }
    }
    let _e839 = k_7;
    if (_e839 == 16i) {
        {
            let _e846 = p_11;
            let _e849 = s_5;
            let _e854 = textureSample(tx_tNoise, SR, ((_e846 * 0.9f) + vec2((_e849 * 0.1f))));
            z_1 = _e854;
            let _e856 = p_11;
            let _e859 = textureSample(tx_tNoise, SR, (_e856 * 3.7f));
            y_1 = _e859;
            let _e861 = p_11;
            let _e862 = z_1;
            p_11 = (_e861 + ((_e862.xy - vec2(0.5f)) * 0.05f));
            let _e870 = p_11;
            let _e872 = t_1;
            r_9 = floor((_e870.y / _e872.y));
            let _e877 = p_11;
            let _e879 = t_1;
            let _e883 = r_9;
            let _e892 = r_9;
            let _e893 = s_5;
            let _e895 = h11_((_e892 + _e893));
            let _e898 = p_11;
            let _e900 = t_1;
            q_4 = vec2<f32>((((_e877.x / _e879.x) + (0.5f * (_e883 - (floor((_e883 / 2f)) * 2f)))) + (0.21f * _e895)), (_e898.y / _e900.y));
            let _e905 = q_4;
            f_3 = fract(_e905);
            let _e908 = f_3;
            let _e910 = f_3;
            let _e914 = t_1;
            j_4 = (min(_e908, (vec2(1f) - _e910)) * _e914);
            let _e917 = q_4;
            let _e920 = r_9;
            let _e921 = s_5;
            let _e922 = h22_(floor(_e917.x), _e920, _e921);
            a_13 = _e922;
            let _e926 = z_1;
            jw_3 = (0.006f + (0.012f * _e926.z));
            let _e931 = j_4;
            let _e933 = j_4;
            let _e937 = y_1;
            d_12 = (min(_e931.x, _e933.y) - (0.01f * (_e937.y - 0.5f)));
            let _e945 = jw_3;
            let _e946 = jw_3;
            let _e949 = gPx;
            let _e951 = d_12;
            let _e957 = gPx;
            ju_1 = ((1f - smoothstep(_e945, ((_e946 + 0.01f) + _e949), _e951)) * (1f - smoothstep(0.04f, 0.16f, _e957)));
            let _e962 = c_15;
            let _e971 = a_13;
            let _e976 = y_1;
            c_15 = (_e962 * (mix(vec3<f32>(0.78f, 0.76f, 0.74f), vec3<f32>(1.16f, 1.12f, 1.06f), vec3(_e971)) * (0.8f + (0.4f * _e976.z))));
            let _e982 = c_15;
            let _e983 = c_15;
            let _e991 = y_1;
            let _e996 = ju_1;
            c_15 = mix(_e982, ((_e983 * vec3<f32>(1.02f, 1.05f, 1.08f)) * (0.62f + (0.25f * _e991.x))), vec3(_e996));
            let _e999 = fN;
            let _e1000 = f_3;
            let _e1004 = jw_3;
            let _e1007 = jw_3;
            let _e1008 = d_12;
            let _e1012 = ju_1;
            let _e1020 = gPx;
            fN = (_e999 + (((((_e1000 - vec2(0.5f)) * smoothstep((_e1004 + 0.03f), _e1007, _e1008)) * (1f - _e1012)) * 0.9f) * (1f - smoothstep(0.02f, 0.08f, _e1020))));
        }
    }
    let _e1025 = k_7;
    if (_e1025 == 9i) {
        fRough = 0.5f;
    }
    let _e1029 = k_7;
    if (_e1029 == 17i) {
        {
            let _e1032 = p_11;
            let _e1035 = s_5;
            let _e1040 = textureSample(tx_tNoise, SR, ((_e1032 * 1.3f) + vec2((_e1035 * 0.1f))));
            z_2 = _e1040;
            let _e1042 = p_11;
            let _e1045 = s_5;
            let _e1050 = textureSample(tx_tNoise, SR, ((_e1042 * 0.17f) + vec2((_e1045 * 0.23f))));
            y_2 = _e1050;
            let _e1053 = p_11;
            let _e1055 = z_2;
            p_11.y = (_e1053.y + ((_e1055.x - 0.5f) * 0.012f));
            let _e1066 = p_11;
            let _e1068 = t_2;
            r_10 = floor((_e1066.y / _e1068.y));
            let _e1073 = p_11;
            let _e1075 = t_2;
            let _e1079 = r_10;
            let _e1088 = r_10;
            let _e1089 = s_5;
            let _e1091 = h11_((_e1088 + _e1089));
            let _e1094 = p_11;
            let _e1096 = t_2;
            q_5 = vec2<f32>((((_e1073.x / _e1075.x) + (0.5f * (_e1079 - (floor((_e1079 / 2f)) * 2f)))) + (0.12f * _e1091)), (_e1094.y / _e1096.y));
            let _e1101 = q_5;
            f_4 = fract(_e1101);
            let _e1104 = f_4;
            let _e1106 = f_4;
            let _e1110 = t_2;
            j_5 = (min(_e1104, (vec2(1f) - _e1106)) * _e1110);
            let _e1113 = q_5;
            let _e1116 = r_10;
            let _e1117 = s_5;
            let _e1118 = h22_(floor(_e1113.x), _e1116, _e1117);
            a_14 = _e1118;
            let _e1123 = gPx;
            ce = (1f - smoothstep(0.02f, 0.07f, _e1123));
            let _e1129 = z_2;
            jw_4 = (0.0055f + (0.006f * _e1129.y));
            let _e1134 = j_5;
            let _e1136 = j_5;
            d_13 = min(_e1134.x, _e1136.y);
            let _e1141 = jw_4;
            let _e1142 = jw_4;
            let _e1145 = gPx;
            let _e1147 = d_13;
            ju_2 = (1f - smoothstep(_e1141, ((_e1142 + 0.005f) + _e1145), _e1147));
            let _e1153 = f_4;
            st_1 = (0.5f + (0.5f * cos(((_e1153.y * 6.2832f) * 6f))));
            let _e1163 = c_15;
            let _e1172 = a_14;
            let _e1178 = a_14;
            if (_e1178 < 0.12f) {
                local_20 = vec3<f32>(0.8f, 0.7f, 0.66f);
            } else {
                local_20 = vec3(1f);
            }
            let _e1188 = local_20;
            let _e1195 = ce;
            let _e1197 = st_1;
            b_11 = (((_e1163 * mix(vec3<f32>(0.8f, 0.76f, 0.74f), vec3<f32>(1.14f, 1.1f, 1.04f), vec3(_e1172))) * mix(vec3(1f), _e1188, vec3(1f))) * (1f - ((0.2f * _e1195) * _e1197)));
            let _e1205 = S(0.6f, 0.57f, 0.52f);
            let _e1208 = z_2;
            mo_1 = (_e1205 * (0.82f + (0.3f * _e1208.z)));
            let _e1216 = y_2;
            let _e1220 = z_2;
            ch = smoothstep(0.6f, 0.7f, ((_e1216.x * 0.55f) + (_e1220.x * 0.45f)));
            let _e1227 = b_11;
            let _e1228 = mo_1;
            let _e1229 = ch;
            b_11 = mix(_e1227, _e1228, vec3((_e1229 * 0.65f)));
            let _e1234 = b_11;
            let _e1235 = mo_1;
            let _e1239 = b_11;
            let _e1240 = mo_1;
            let _e1241 = ju_2;
            let _e1244 = ce;
            c_15 = mix(mix(_e1234, _e1235, vec3(0.18f)), mix(_e1239, _e1240, vec3(_e1241)), vec3(_e1244));
            let _e1248 = fN;
            let _e1250 = f_4;
            let _e1259 = ce;
            let _e1262 = ju_2;
            let _e1266 = ch;
            fN.y = (_e1248.y + ((((sin(((_e1250.y * 6.2832f) * 6f)) * 0.3f) * _e1259) * (1f - _e1262)) * (1f - _e1266)));
            let _e1270 = fN;
            let _e1271 = f_4;
            let _e1275 = jw_4;
            let _e1278 = jw_4;
            let _e1279 = d_13;
            let _e1283 = ju_2;
            let _e1288 = ce;
            fN = (_e1270 + (((((_e1271 - vec2(0.5f)) * smoothstep((_e1275 + 0.02f), _e1278, _e1279)) * (1f - _e1283)) * 0.6f) * _e1288));
            fRough = 0.93f;
        }
    }
    let _e1292 = k_7;
    if (_e1292 == 18i) {
        {
            let _e1299 = p_11;
            let _e1301 = t_3;
            r_11 = floor((_e1299.y / _e1301.y));
            let _e1306 = p_11;
            let _e1308 = t_3;
            let _e1312 = r_11;
            let _e1320 = p_11;
            let _e1322 = t_3;
            q_6 = vec2<f32>(((_e1306.x / _e1308.x) + (0.5f * (_e1312 - (floor((_e1312 / 2f)) * 2f)))), (_e1320.y / _e1322.y));
            let _e1327 = q_6;
            f_5 = fract(_e1327);
            let _e1330 = f_5;
            let _e1332 = f_5;
            let _e1336 = t_3;
            j_6 = (min(_e1330, (vec2(1f) - _e1332)) * _e1336);
            let _e1339 = q_6;
            let _e1342 = r_11;
            let _e1343 = s_5;
            let _e1344 = h22_(floor(_e1339.x), _e1342, _e1343);
            a_15 = _e1344;
            let _e1349 = gPx;
            let _e1351 = j_6;
            let _e1353 = j_6;
            ju_3 = (1f - smoothstep(0.005f, (0.009f + _e1349), min(_e1351.x, _e1353.y)));
            let _e1362 = gPx;
            ce_1 = (1f - smoothstep(0.03f, 0.11f, _e1362));
            let _e1366 = c_15;
            let _e1370 = a_15;
            let _e1373 = ce_1;
            let _e1377 = p_11;
            let _e1380 = textureSample(tx_tNoise, SR, (_e1377 * 3.1f));
            c_15 = (_e1366 * (mix(1f, (0.86f + (0.26f * _e1370)), _e1373) * (0.9f + (0.2f * _e1380.x))));
            let _e1386 = c_15;
            let _e1387 = c_15;
            let _e1390 = ju_3;
            let _e1391 = ce_1;
            c_15 = mix(_e1386, (_e1387 * 0.72f), vec3((_e1390 * _e1391)));
            fRough = 0.95f;
        }
    }
    let _e1396 = k_7;
    if (_e1396 == 19i) {
        {
            let _e1399 = p_11;
            let _e1404 = s_5;
            let _e1409 = textureSample(tx_tNoise, SR, ((_e1399 * vec2<f32>(0.62f, 0.31f)) + vec2((_e1404 * 0.1f))));
            z_3 = _e1409;
            let _e1411 = p_11;
            let _e1414 = s_5;
            let _e1419 = textureSample(tx_tNoise, SR, ((_e1411 * 2.3f) + vec2((_e1414 * 0.2f))));
            y_3 = _e1419;
            let _e1421 = z_3;
            let _e1425 = y_3;
            h_3 = ((_e1421.x * 0.6f) + (_e1425.y * 0.4f));
            let _e1431 = c_15;
            let _e1434 = h_3;
            c_15 = (_e1431 * (0.62f + (0.72f * _e1434)));
            let _e1438 = c_15;
            let _e1439 = c_15;
            let _e1447 = z_3;
            c_15 = mix(_e1438, (_e1439 * vec3<f32>(0.8f, 0.7f, 0.58f)), vec3(smoothstep(0.5f, 0.7f, _e1447.z)));
            let _e1452 = fN;
            let _e1453 = z_3;
            let _e1455 = y_3;
            let _e1463 = y_3;
            fN = (_e1452 + (((vec2<f32>(_e1453.y, _e1455.x) - vec2(0.5f)) * 2.2f) + ((_e1463.zw - vec2(0.5f)) * 1.6f)));
            fRough = 0.8f;
        }
    }
    let _e1473 = k_7;
    if (_e1473 == 20i) {
        {
            let _e1479 = gPx;
            ce_2 = (1f - smoothstep(0.025f, 0.09f, _e1479));
            let _e1483 = p_11;
            o_2 = fract((_e1483.x / 0.177f));
            let _e1489 = p_11;
            r_12 = floor(((_e1489.y / 1.4f) + 0.3f));
            let _e1497 = p_11;
            let _e1503 = r_12;
            e_3 = ((((_e1497.y / 1.4f) + 0.3f) - _e1503) * 1.4f);
            let _e1508 = p_11;
            let _e1511 = s_5;
            let _e1516 = textureSample(tx_tNoise, SR, ((_e1508 * 0.33f) + vec2((_e1511 * 0.1f))));
            z_4 = _e1516;
            let _e1518 = p_11;
            let _e1523 = s_5;
            let _e1528 = textureSample(tx_tNoise, SR, ((_e1518 * vec2<f32>(1.9f, 0.5f)) + vec2((_e1523 * 0.3f))));
            y_4 = _e1528;
            let _e1530 = c_15;
            let _e1533 = p_11;
            let _e1538 = r_12;
            let _e1539 = s_5;
            let _e1540 = h22_(floor((_e1533.x / 1.06f)), _e1538, _e1539);
            let _e1546 = o_2;
            let _e1552 = ce_2;
            let _e1557 = z_4;
            c_15 = (_e1530 * (((0.9f + (0.12f * _e1540)) * mix(1f, (0.8f + (0.24f * sin((_e1546 * 6.2832f)))), _e1552)) * (0.88f + (0.24f * _e1557.x))));
            let _e1563 = c_15;
            let _e1566 = ce_2;
            let _e1570 = e_3;
            c_15 = (_e1563 * (1f - ((0.45f * _e1566) * smoothstep(0.035f, 0f, _e1570))));
            let _e1575 = c_15;
            let _e1579 = S(0.34f, 0.35f, 0.27f);
            let _e1583 = z_4;
            let _e1587 = y_4;
            c_15 = mix(_e1575, _e1579, vec3((0.55f * smoothstep(0.58f, 0.74f, ((_e1583.y * 0.6f) + (_e1587.x * 0.4f))))));
            let _e1597 = fN;
            let _e1599 = o_2;
            let _e1605 = ce_2;
            fN.x = (_e1597.x + ((cos((_e1599 * 6.2832f)) * 1.1f) * _e1605));
            fRough = 0.95f;
        }
    }
    let _e1609 = k_7;
    if (_e1609 == 13i) {
        {
            let _e1616 = p_11;
            let _e1617 = t_4;
            q_7 = (_e1616 / _e1617);
            let _e1620 = q_7;
            f_6 = fract(_e1620);
            let _e1623 = f_6;
            let _e1625 = f_6;
            let _e1629 = t_4;
            j_7 = (min(_e1623, (vec2(1f) - _e1625)) * _e1629);
            let _e1634 = gPx;
            let _e1637 = j_7;
            let _e1639 = j_7;
            let _e1647 = gPx;
            m_5 = ((1f - smoothstep(0f, (_e1634 + 0.004f), min(_e1637.x, _e1639.y))) * (1f - smoothstep(0.03f, 0.12f, _e1647)));
            let _e1652 = c_15;
            let _e1655 = m_5;
            let _e1660 = q_7;
            let _e1663 = q_7;
            let _e1666 = s_5;
            let _e1667 = h22_(floor(_e1660.x), floor(_e1663.y), _e1666);
            c_15 = (_e1652 * ((1f - (0.4f * _e1655)) * (0.93f + (0.12f * _e1667))));
            let _e1674 = m_5;
            fRough = mix(0.25f, 0.8f, _e1674);
        }
    }
    let _e1676 = c_15;
    return _e1676;
}

fn caido(c_16: vec3<f32>, m_6: i32, p_12: vec2<f32>, y_5: f32, H: f32, s_6: f32) -> vec3<f32> {
    var c_17: vec3<f32>;
    var m_7: i32;
    var p_13: vec2<f32>;
    var y_6: f32;
    var H_1: f32;
    var s_7: f32;
    var local_21: f32;
    var g_6: f32;
    var a_16: vec4<f32>;
    var b_12: vec4<f32>;
    var e_4: vec4<f32>;
    var h_4: f32;
    var t_5: f32;
    var d_14: f32;
    var w_4: f32;
    var e1_: f32;
    var e2_: f32;
    var n0_1: vec2<f32>;
    var r_13: vec3<f32>;
    var q_8: vec3<f32>;
    var local_22: vec3<f32>;
    var bo: f32;
    var b1_: f32;

    c_17 = c_16;
    m_7 = m_6;
    p_13 = p_12;
    y_6 = y_5;
    H_1 = H;
    s_7 = s_6;
    let _e74 = m_7;
    if (_e74 > 4i) {
        let _e77 = m_7;
        local_21 = (f32((_e77 - 4i)) / 3f);
    } else {
        let _e83 = m_7;
        local_21 = (f32(_e83) / 4f);
    }
    let _e88 = local_21;
    g_6 = _e88;
    let _e90 = p_13;
    let _e95 = s_7;
    let _e100 = textureSample(tx_tNoise, SR, ((_e90 * vec2<f32>(0.105f, 0.13f)) + vec2((_e95 * 0.217f))));
    a_16 = _e100;
    let _e102 = p_13;
    let _e105 = s_7;
    let _e110 = textureSample(tx_tNoise, SR, ((_e102 * 0.47f) + vec2((_e105 * 0.31f))));
    b_12 = _e110;
    let _e112 = p_13;
    let _e115 = textureSample(tx_tNoise, SR, (_e112 * 2.1f));
    e_4 = _e115;
    let _e117 = a_16;
    let _e121 = b_12;
    let _e126 = e_4;
    let _e136 = y_6;
    let _e137 = b_12;
    let _e147 = H_1;
    let _e150 = H_1;
    let _e151 = y_6;
    h_4 = (((((_e117.x * 0.48f) + (_e121.y * 0.34f)) + (_e126.z * 0.18f)) + (0.22f * (1f - smoothstep(-0.2f, 1.7f, (_e136 + (_e137.x * 0.9f)))))) + (0.04f * smoothstep((_e147 - 1f), _e150, _e151)));
    let _e158 = g_6;
    t_5 = mix(0.73f, 0.57f, _e158);
    let _e161 = h_4;
    let _e162 = t_5;
    d_14 = (_e161 - _e162);
    let _e166 = gPx;
    w_4 = (0.004f + (_e166 * 0.08f));
    let _e171 = w_4;
    let _e173 = w_4;
    let _e174 = d_14;
    let _e178 = a_16;
    e1_ = smoothstep(-(_e171), _e173, ((_e174 + 0.022f) + (0.03f * (_e178.z - 0.4f))));
    let _e186 = w_4;
    let _e188 = w_4;
    let _e189 = d_14;
    e2_ = smoothstep(-(_e186), _e188, (_e189 - 0.012f));
    let _e194 = e1_;
    if (_e194 <= 0f) {
        {
            let _e197 = c_17;
            let _e207 = p_13;
            let _e212 = s_7;
            let _e217 = textureSample(tx_tNoise, SR, ((_e207 * vec2<f32>(0.052f, 0.031f)) + vec2((_e212 * 0.77f))));
            let _e232 = p_13;
            let _e235 = s_7;
            let _e240 = textureSample(tx_tNoise, SR, ((_e232 * 0.083f) + vec2((_e235 * 0.41f))));
            let _e252 = d_14;
            return (((_e197 * mix(vec3(1f), vec3<f32>(0.86f, 0.84f, 0.83f), vec3((0.8f * smoothstep(0.53f, 0.545f, _e217.y))))) * mix(vec3(1f), vec3<f32>(1.06f, 1.03f, 0.97f), vec3(smoothstep(0.55f, 0.56f, _e240.z)))) * (1f - (0.1f * smoothstep(-0.07f, -0.02f, _e252))));
        }
    }
    let _e257 = fN;
    n0_1 = _e257;
    let _e262 = S(0.66f, 0.61f, 0.54f);
    let _e264 = p_13;
    let _e270 = scan(_e262, 10i, (_e264 / vec2(2.1f)), 0.9f, 0.8f);
    let _e273 = e_4;
    r_13 = (_e270 * (0.84f + (0.3f * _e273.x)));
    let _e279 = r_13;
    q_8 = _e279;
    let _e281 = e2_;
    if (_e281 > 0f) {
        {
            fN = vec2(0f);
            let _e286 = m_7;
            if (_e286 > 4i) {
                let _e292 = S(0.65f, 0.49f, 0.35f);
                let _e294 = p_13;
                let _e295 = s_7;
                let _e296 = muro(_e292, 16i, _e294, _e295);
                local_22 = _e296;
            } else {
                let _e300 = S(0.74f, 0.64f, 0.5f);
                let _e302 = p_13;
                let _e303 = s_7;
                let _e304 = muro(_e300, 14i, _e302, _e303);
                local_22 = _e304;
            }
            let _e306 = local_22;
            q_8 = _e306;
            let _e307 = q_8;
            let _e308 = r_13;
            q_8 = mix(_e307, _e308, vec3(0.3f));
        }
    }
    let _e314 = d_14;
    let _e322 = gPx;
    bo = (smoothstep(0.016f, 0f, abs((_e314 - 0.01f))) * (1f - smoothstep(0.02f, 0.08f, _e322)));
    let _e329 = d_14;
    let _e333 = a_16;
    let _e346 = gPx;
    b1_ = (smoothstep(0.014f, 0f, abs((((_e329 + 0.022f) + (0.03f * (_e333.z - 0.4f))) - 0.006f))) * (1f - smoothstep(0.02f, 0.08f, _e346)));
    let _e351 = c_17;
    let _e352 = r_13;
    let _e355 = b1_;
    let _e359 = q_8;
    let _e362 = bo;
    let _e366 = e2_;
    let _e369 = e1_;
    c_17 = mix(_e351, mix((_e352 * (1f - (0.35f * _e355))), (_e359 * (1f - (0.45f * _e362))), vec3(_e366)), vec3(_e369));
    let _e372 = n0_1;
    let _e375 = b1_;
    let _e378 = fN;
    let _e379 = e2_;
    let _e382 = e1_;
    fN = mix(_e372, mix(vec2<f32>(0f, (0.25f * _e375)), _e378, vec2(_e379)), vec2(_e382));
    let _e385 = c_17;
    return _e385;
}

fn boca(p_14: vec2<f32>, r_14: vec4<f32>, k_8: i32, w_5: f32) -> f32 {
    var p_15: vec2<f32>;
    var r_15: vec4<f32>;
    var k_9: i32;
    var w_6: f32;
    var a_17: f32;
    var x_6: f32;
    var local_23: f32;
    var f_7: f32;
    var local_24: f32;
    var local_25: f32;
    var local_26: f32;

    p_15 = p_14;
    r_15 = r_14;
    k_9 = k_8;
    w_6 = w_5;
    let _e70 = k_9;
    if (_e70 == 0i) {
        return 1f;
    }
    let _e74 = r_15;
    let _e76 = r_15;
    a_17 = ((_e74.z - _e76.x) * 0.5f);
    let _e82 = p_15;
    let _e85 = a_17;
    x_6 = min((abs(_e82.x) / _e85), 1f);
    let _e90 = k_9;
    if (_e90 == 1i) {
        let _e94 = a_17;
        local_23 = min(((0.16f * _e94) * 2f), 0.5f);
    } else {
        let _e100 = a_17;
        local_23 = _e100;
    }
    let _e102 = local_23;
    f_7 = _e102;
    let _e105 = w_6;
    let _e107 = w_6;
    let _e108 = p_15;
    let _e110 = r_15;
    let _e112 = f_7;
    let _e116 = x_6;
    let _e117 = x_6;
    let _e119 = k_9;
    if (_e119 == 1i) {
        local_24 = 0.75f;
    } else {
        local_24 = 1f;
    }
    let _e125 = local_24;
    let _e130 = k_9;
    if (_e130 == 1i) {
        local_25 = 1f;
    } else {
        local_25 = 1f;
    }
    let _e136 = local_25;
    let _e140 = k_9;
    if (_e140 == 1i) {
        local_26 = 2f;
    } else {
        local_26 = 1f;
    }
    let _e146 = local_26;
    return (1f - smoothstep(-(_e105), _e107, (_e108.y - (_e110.w - ((_e112 * (1f - (sqrt(max(0f, (1f - ((_e116 * _e117) * _e125)))) / _e136))) * _e146)))));
}

fn solHueco(q_9: vec2<f32>, r_16: vec4<f32>, z_5: f32) -> f32 {
    var q_10: vec2<f32>;
    var r_17: vec4<f32>;
    var z_6: f32;

    q_10 = q_9;
    r_17 = r_16;
    z_6 = z_5;
    let _e68 = z_6;
    if (_e68 < 0.004f) {
        return 1f;
    }
    let _e72 = gSl;
    if (_e72.z < 0.02f) {
        return 0f;
    }
    let _e77 = q_10;
    let _e78 = gSl;
    let _e80 = gSl;
    let _e84 = z_6;
    let _e87 = r_17;
    let _e89 = z_6;
    let _e93 = gPx;
    let _e97 = caja((_e77 + ((_e78.xy / vec2(_e80.z)) * _e84)), _e87, ((0.012f + (_e89 * 0.03f)) + (_e93 * 0.7f)));
    return _e97;
}

fn jamba(p_16: vec2<f32>, r_18: vec4<f32>) -> f32 {
    var p_17: vec2<f32>;
    var r_19: vec4<f32>;
    var local_27: f32;
    var a_18: f32;
    var local_28: f32;
    var b_13: f32;

    p_17 = p_16;
    r_19 = r_18;
    let _e66 = gDp;
    if (_e66.x > 0f) {
        let _e70 = r_19;
        let _e72 = p_17;
        let _e75 = gDp;
        local_27 = ((_e70.z - _e72.x) / max(_e75.x, 0.0001f));
    } else {
        let _e80 = r_19;
        let _e82 = p_17;
        let _e85 = gDp;
        local_27 = ((_e80.x - _e82.x) / min(_e85.x, -0.0001f));
    }
    let _e92 = local_27;
    a_18 = _e92;
    let _e94 = gDp;
    if (_e94.y > 0f) {
        let _e98 = r_19;
        let _e100 = p_17;
        let _e103 = gDp;
        local_28 = ((_e98.w - _e100.y) / max(_e103.y, 0.0001f));
    } else {
        let _e108 = r_19;
        let _e110 = p_17;
        let _e113 = gDp;
        local_28 = ((_e108.y - _e110.y) / min(_e113.y, -0.0001f));
    }
    let _e120 = local_28;
    b_13 = _e120;
    let _e123 = a_18;
    let _e124 = b_13;
    return max(0f, min(_e123, _e124));
}

fn nJamba(p_18: vec2<f32>, r_20: vec4<f32>) -> vec3<f32> {
    var p_19: vec2<f32>;
    var r_21: vec4<f32>;
    var local_29: f32;
    var a_19: f32;
    var local_30: f32;
    var b_14: f32;
    var local_31: vec3<f32>;
    var local_32: vec3<f32>;
    var local_33: vec3<f32>;

    p_19 = p_18;
    r_21 = r_20;
    let _e66 = gDp;
    if (_e66.x > 0f) {
        let _e70 = r_21;
        let _e72 = p_19;
        let _e75 = gDp;
        local_29 = ((_e70.z - _e72.x) / max(_e75.x, 0.0001f));
    } else {
        let _e80 = r_21;
        let _e82 = p_19;
        let _e85 = gDp;
        local_29 = ((_e80.x - _e82.x) / min(_e85.x, -0.0001f));
    }
    let _e92 = local_29;
    a_19 = _e92;
    let _e94 = gDp;
    if (_e94.y > 0f) {
        let _e98 = r_21;
        let _e100 = p_19;
        let _e103 = gDp;
        local_30 = ((_e98.w - _e100.y) / max(_e103.y, 0.0001f));
    } else {
        let _e108 = r_21;
        let _e110 = p_19;
        let _e113 = gDp;
        local_30 = ((_e108.y - _e110.y) / min(_e113.y, -0.0001f));
    }
    let _e120 = local_30;
    b_14 = _e120;
    let _e122 = a_19;
    let _e123 = b_14;
    if (_e122 < _e123) {
        let _e125 = gDp;
        if (_e125.x > 0f) {
            let _e129 = gT;
            local_31 = -(_e129);
        } else {
            let _e131 = gT;
            local_31 = _e131;
        }
        let _e133 = local_31;
        local_33 = _e133;
    } else {
        let _e134 = gDp;
        if (_e134.y > 0f) {
            local_32 = vec3<f32>(0f, -1f, 0f);
        } else {
            local_32 = vec3<f32>(0f, 1f, 0f);
        }
        let _e148 = local_32;
        local_33 = _e148;
    }
    let _e150 = local_33;
    return _e150;
}

fn sala(p_20: vec2<f32>, lo: vec2<f32>, hi: vec2<f32>, dep: f32, ojo: f32, capa: f32, rumbo: f32) -> vec3<f32> {
    var p_21: vec2<f32>;
    var lo_1: vec2<f32>;
    var hi_1: vec2<f32>;
    var dep_1: f32;
    var ojo_1: f32;
    var capa_1: f32;
    var rumbo_1: f32;
    var iv: vec3<f32>;
    var local_34: f32;
    var tx: f32;
    var local_35: f32;
    var ty: f32;
    var t_6: f32;
    var c_18: vec3<f32>;
    var l_8: f32;

    p_21 = p_20;
    lo_1 = lo;
    hi_1 = hi;
    dep_1 = dep;
    ojo_1 = ojo;
    capa_1 = capa;
    rumbo_1 = rumbo;
    let _e77 = gDl;
    iv = (vec3(1f) / max(abs(_e77), vec3(0.001f)));
    let _e85 = gDl;
    if (_e85.x > 0f) {
        let _e89 = hi_1;
        let _e91 = p_21;
        local_34 = (_e89.x - _e91.x);
    } else {
        let _e94 = p_21;
        let _e96 = lo_1;
        local_34 = (_e94.x - _e96.x);
    }
    let _e100 = local_34;
    let _e101 = iv;
    tx = (_e100 * _e101.x);
    let _e105 = gDl;
    if (_e105.y > 0f) {
        let _e109 = hi_1;
        let _e111 = p_21;
        local_35 = (_e109.y - _e111.y);
    } else {
        let _e114 = p_21;
        let _e116 = lo_1;
        local_35 = (_e114.y - _e116.y);
    }
    let _e120 = local_35;
    let _e121 = iv;
    ty = (_e120 * _e121.y);
    let _e126 = tx;
    let _e127 = ty;
    let _e129 = dep_1;
    let _e130 = iv;
    t_6 = max(0f, min(min(_e126, _e127), (_e129 * _e130.z)));
    let _e136 = p_21;
    let _e141 = gDl;
    let _e142 = t_6;
    let _e145 = lo_1;
    let _e147 = hi_1;
    let _e152 = ojo_1;
    let _e153 = dep_1;
    c_18 = ((vec3<f32>(_e136.x, _e136.y, 0f) + (_e141 * _e142)) - vec3<f32>(((_e145.x + _e147.x) * 0.5f), _e152, (_e153 * 0.4f)));
    let _e159 = c_18;
    l_8 = length(_e159);
    let _e162 = rumbo_1;
    let _e163 = c_18;
    let _e166 = c_18;
    let _e173 = c_18;
    let _e175 = l_8;
    let _e185 = capa_1;
    let _e186 = vec3<f32>((_e162 + (atan2(-(_e163.x), _e166.z) / 6.28318f)), (0.5f - (asin(clamp((_e173.y / _e175), -1f, 1f)) / 2.0944f)), _e185);
    let _e188 = gPx;
    let _e191 = l_8;
    let _e200 = textureSampleLevel(tx_tInt, SR, _e186.xy, i32(floor(_e186.z + 0.5)), max(0f, log2(((_e188 * 244f) / max(_e191, 1f)))));
    return _e200.xyz;
}

fn chorro(p_22: vec2<f32>, alto: f32, s_8: f32) -> f32 {
    var p_23: vec2<f32>;
    var alto_1: f32;
    var s_9: f32;
    var r_22: f32 = 0f;
    var i_2: i32 = 0i;
    var fi: f32;
    var local_36: f32;
    var c_19: f32;
    var x_7: f32;
    var k_10: f32;
    var h_5: f32;
    var cx: f32;
    var wd: f32;
    var local_37: f32;
    var local_38: f32;
    var lo_2: f32;

    p_23 = p_22;
    alto_1 = alto;
    s_9 = s_8;
    loop {
        let _e72 = i_2;
        if !((_e72 < 2i)) {
            break;
        }
        {
            let _e79 = i_2;
            fi = f32(_e79);
            let _e82 = i_2;
            if (_e82 == 0i) {
                local_36 = 0.53f;
            } else {
                local_36 = 1.7f;
            }
            let _e88 = local_36;
            c_19 = _e88;
            let _e90 = p_23;
            let _e92 = c_19;
            let _e94 = p_23;
            let _e98 = s_9;
            let _e102 = p_23;
            let _e106 = fi;
            let _e111 = textureSample(tx_tNoise, SR, vec2<f32>(((_e94.y * 0.043f) + (_e98 * 0.13f)), ((_e102.x * 0.11f) + (_e106 * 0.4f))));
            x_7 = ((_e90.x / _e92) + ((_e111.x - 0.5f) * 0.5f));
            let _e119 = x_7;
            k_10 = floor(_e119);
            let _e122 = k_10;
            let _e123 = s_9;
            let _e124 = fi;
            let _e127 = h22_(_e122, _e123, (_e124 + 0.5f));
            h_5 = _e127;
            let _e129 = h_5;
            if (_e129 < 0.34f) {
                {
                    let _e134 = k_10;
                    let _e137 = s_9;
                    let _e141 = fi;
                    let _e143 = h11_((((_e134 * 1.3f) + (_e137 * 3f)) + _e141));
                    cx = (0.28f + (0.44f * _e143));
                    let _e149 = k_10;
                    let _e152 = s_9;
                    let _e154 = h11_(((_e149 * 1.7f) + _e152));
                    let _e159 = alto_1;
                    let _e161 = k_10;
                    let _e164 = h11_((_e161 + 3f));
                    wd = ((0.03f + (0.2f * _e154)) * (1f + (((0.35f * _e159) * _e164) * 0.2f)));
                    let _e171 = i_2;
                    if (_e171 == 0i) {
                        local_37 = 0.5f;
                    } else {
                        local_37 = 1.4f;
                    }
                    let _e177 = local_37;
                    let _e178 = i_2;
                    if (_e178 == 0i) {
                        local_38 = 3.5f;
                    } else {
                        local_38 = 10f;
                    }
                    let _e184 = local_38;
                    let _e185 = k_10;
                    let _e188 = s_9;
                    let _e192 = h11_((((_e185 * 2.3f) + _e188) + 7f));
                    lo_2 = (_e177 + (_e184 * pow(_e192, 2.5f)));
                    let _e198 = r_22;
                    let _e199 = wd;
                    let _e200 = wd;
                    let _e203 = x_7;
                    let _e205 = cx;
                    let _e209 = lo_2;
                    let _e210 = lo_2;
                    let _e213 = alto_1;
                    let _e217 = alto_1;
                    let _e222 = k_10;
                    let _e225 = h11_((_e222 + 9f));
                    r_22 = max(_e198, (((smoothstep(_e199, (_e200 * 0.15f), abs((fract(_e203) - _e205))) * smoothstep(_e209, (_e210 * 0.1f), _e213)) * step(0f, _e217)) * (0.35f + (0.65f * _e225))));
                }
            }
        }
        continuing {
            let _e76 = i_2;
            i_2 = (_e76 + 1i);
        }
    }
    let _e230 = r_22;
    let _e233 = p_23;
    let _e238 = s_9;
    let _e243 = textureSample(tx_tNoise, SR, ((_e233 * vec2<f32>(1.9f, 0.23f)) + vec2((_e238 * 0.7f))));
    return (_e230 * (0.45f + (0.9f * _e243.y)));
}

fn vid(n_5: i32, u_1: vec2<f32>) -> vec4<f32> {
    var n_6: i32;
    var u_2: vec2<f32>;
    var q_11: vec2<f32>;

    n_6 = n_5;
    u_2 = u_1;
    let _e66 = u_2;
    let _e71 = u_2;
    if ((abs(_e66.x) > 0.5f) || (abs(_e71.y) > 0.5f)) {
        return vec4(0f);
    }
    let _e79 = n_6;
    let _e84 = u_2;
    let _e91 = n_6;
    let _e96 = u_2;
    q_11 = (vec2<f32>((f32((_e79 % 8i)) + clamp((0.5f - _e84.x), 0.01f, 0.99f)), (f32((_e91 / 8i)) + clamp((0.5f - _e96.y), 0.01f, 0.99f))) / vec2<f32>(8f, 4f));
    let _e109 = q_11;
    let _e110 = gPx;
    let _e116 = gPx;
    let _e120 = textureSampleGrad(tx_tVid, SC, _e109, vec2<f32>((_e110 * 0.12f), 0f), vec2<f32>(0f, (_e116 * 0.24f)));
    return _e120;
}

fn ventana(p_24: vec2<f32>, r_23: vec4<f32>, dep_2: f32, pared: vec3<f32>, hojas: i32, cf: vec3<f32>, cp: vec3<f32>, baja: f32, cort: i32, luz: f32, rm: vec4<f32>, suelo: f32, cuart: f32, zoc: f32) -> vec3<f32> {
    var p_25: vec2<f32>;
    var r_24: vec4<f32>;
    var dep_3: f32;
    var pared_1: vec3<f32>;
    var hojas_1: i32;
    var cf_1: vec3<f32>;
    var cp_1: vec3<f32>;
    var baja_1: f32;
    var cort_1: i32;
    var luz_1: f32;
    var rm_1: vec4<f32>;
    var suelo_1: f32;
    var cuart_1: f32;
    var zoc_1: f32;
    var w_7: f32;
    var W: f32;
    var H_2: f32;
    var q_12: vec2<f32>;
    var dj: f32;
    var z_7: f32;
    var c0_1: f32;
    var xm: f32;
    var ym: f32;
    var ed_1: f32;
    var fr: f32;
    var g_7: f32;
    var qc: vec2<f32>;
    var fold: f32;
    var xr: f32;
    var local_39: f32;
    var local_40: f32;
    var local_41: f32;
    var local_42: f32;
    var cm: f32;
    var local_43: vec3<f32>;
    var local_44: vec3<f32>;
    var local_45: f32;
    var cc: vec3<f32>;
    var local_46: vec3<f32>;
    var h_6: vec3<f32>;
    var tl: f32;
    var local_47: vec3<f32>;
    var local_48: vec3<f32>;
    var T: vec3<f32>;
    var on: f32;
    var ent: f32;
    var v_7: vec3<f32>;
    var gl: vec3<f32>;
    var bis: f32;
    var col: vec3<f32>;
    var s1_: f32;
    var k_11: vec2<f32>;
    var dz: f32;
    var s_10: vec2<f32>;
    var yb: f32;
    var e_5: f32;
    var la: f32;
    var nl: f32;
    var c_20: vec3<f32>;
    var hw: f32;
    var hx: f32;
    var n_7: f32;
    var ch_1: f32;
    var yy: f32;
    var cy: f32;
    var d2_: vec2<f32>;
    var pd: f32;
    var su: f32;
    var ju_4: f32;
    var az: f32;
    var ra: f32;
    var bo_1: f32;
    var a_20: vec2<f32>;
    var n_8: vec3<f32>;
    var local_49: f32;

    p_25 = p_24;
    r_24 = r_23;
    dep_3 = dep_2;
    pared_1 = pared;
    hojas_1 = hojas;
    cf_1 = cf;
    cp_1 = cp;
    baja_1 = baja;
    cort_1 = cort;
    luz_1 = luz;
    rm_1 = rm;
    suelo_1 = suelo;
    cuart_1 = cuart;
    zoc_1 = zoc;
    let _e90 = gPx;
    w_7 = max((_e90 * 0.7f), 0.003f);
    let _e96 = r_24;
    let _e98 = r_24;
    W = (_e96.z - _e98.x);
    let _e102 = r_24;
    let _e104 = r_24;
    H_2 = (_e102.w - _e104.y);
    let _e108 = p_25;
    let _e109 = gDp;
    let _e110 = dep_3;
    q_12 = (_e108 + (_e109 * _e110));
    let _e115 = q_12;
    let _e116 = r_24;
    let _e117 = w_7;
    let _e118 = caja(_e115, _e116, _e117);
    dj = (1f - _e118);
    let _e121 = dep_3;
    let _e122 = p_25;
    let _e123 = r_24;
    let _e124 = jamba(_e122, _e123);
    z_7 = min(_e121, _e124);
    let _e127 = W;
    let _e128 = hojas_1;
    c0_1 = (_e127 / f32(_e128));
    let _e132 = q_12;
    let _e134 = r_24;
    let _e137 = c0_1;
    let _e145 = c0_1;
    xm = (abs((fract((((_e132.x - _e134.x) / _e137) + 0.5f)) - 0.5f)) * _e145);
    let _e148 = q_12;
    let _e150 = r_24;
    let _e153 = r_24;
    let _e155 = q_12;
    ym = min((_e148.y - _e150.y), (_e153.w - _e155.y));
    let _e160 = q_12;
    let _e162 = r_24;
    let _e165 = r_24;
    let _e167 = q_12;
    let _e171 = ym;
    ed_1 = min(min((_e160.x - _e162.x), (_e165.z - _e167.x)), _e171);
    let _e176 = w_7;
    let _e179 = w_7;
    let _e181 = xm;
    let _e184 = w_7;
    let _e187 = w_7;
    let _e189 = ym;
    let _e193 = w_7;
    let _e196 = w_7;
    let _e198 = ed_1;
    fr = (1f - ((smoothstep((0.052f - _e176), (0.052f + _e179), _e181) * smoothstep((0.062f - _e184), (0.062f + _e187), _e189)) * smoothstep((0.07f - _e193), (0.07f + _e196), _e198)));
    let _e203 = cuart_1;
    if (_e203 > 0f) {
        let _e206 = fr;
        let _e209 = w_7;
        let _e212 = w_7;
        let _e214 = q_12;
        let _e216 = r_24;
        let _e219 = H_2;
        fr = max(_e206, (1f - smoothstep((0.014f - _e209), (0.014f + _e212), abs(((_e214.y - _e216.y) - (_e219 * 0.7f))))));
    }
    let _e227 = zoc_1;
    if (_e227 > 0f) {
        let _e230 = fr;
        let _e232 = zoc_1;
        let _e233 = w_7;
        let _e235 = zoc_1;
        let _e236 = w_7;
        let _e238 = q_12;
        let _e240 = r_24;
        fr = max(_e230, (1f - smoothstep((_e232 - _e233), (_e235 + _e236), (_e238.y - _e240.y))));
    }
    let _e247 = fr;
    g_7 = (1f - _e247);
    let _e250 = q_12;
    let _e251 = gDp;
    qc = (_e250 + (_e251 * 0.16f));
    let _e258 = qc;
    let _e263 = qc;
    let _e267 = rm_1;
    fold = (0.5f + (0.5f * sin(((_e258.x * 41f) + (3f * sin(((_e263.x * 6.3f) + _e267.z)))))));
    let _e277 = qc;
    let _e279 = r_24;
    let _e281 = r_24;
    let _e288 = W;
    xr = (abs((_e277.x - ((_e279.x + _e281.z) * 0.5f))) / _e288);
    let _e291 = cort_1;
    if (_e291 == 1i) {
        let _e296 = xr;
        let _e298 = qc;
        let _e302 = rm_1;
        local_42 = smoothstep(0.2f, 0.24f, (_e296 + (0.02f * sin(((_e298.y * 3f) + _e302.z)))));
    } else {
        let _e309 = cort_1;
        if (_e309 == 2i) {
            local_41 = 0.86f;
        } else {
            let _e313 = cort_1;
            if (_e313 == 3i) {
                let _e317 = qc;
                let _e319 = r_24;
                let _e321 = H_2;
                local_40 = (0.88f * step(_e317.y, (_e319.y + (_e321 * 0.55f))));
            } else {
                let _e327 = cort_1;
                if (_e327 == 4i) {
                    let _e330 = r_24;
                    let _e332 = H_2;
                    let _e335 = rm_1;
                    let _e342 = qc;
                    local_39 = step((_e330.y + (_e332 * (0.35f + (0.4f * fract(_e335.z))))), _e342.y);
                } else {
                    local_39 = 0f;
                }
                let _e347 = local_39;
                local_40 = _e347;
            }
            let _e349 = local_40;
            local_41 = _e349;
        }
        let _e351 = local_41;
        local_42 = _e351;
    }
    let _e353 = local_42;
    cm = _e353;
    let _e355 = cort_1;
    if (_e355 == 4i) {
        let _e361 = S(0.84f, 0.8f, 0.7f);
        local_44 = _e361;
    } else {
        let _e362 = cort_1;
        if (_e362 == 1i) {
            let _e368 = S(0.8f, 0.74f, 0.62f);
            let _e372 = S(0.46f, 0.42f, 0.44f);
            let _e374 = rm_1;
            local_43 = mix(_e368, _e372, vec3(step(0.6f, fract((_e374.z * 7f)))));
        } else {
            let _e385 = S(0.93f, 0.92f, 0.88f);
            local_43 = _e385;
        }
        let _e387 = local_43;
        local_44 = _e387;
    }
    let _e389 = local_44;
    let _e390 = cort_1;
    if (_e390 == 4i) {
        local_45 = 1f;
    } else {
        let _e396 = fold;
        local_45 = (0.62f + (0.38f * _e396));
    }
    let _e400 = local_45;
    cc = (_e389 * _e400);
    let _e403 = gPx;
    if (_e403 < 0.16f) {
        let _e406 = q_12;
        let _e407 = rm_1;
        let _e411 = suelo_1;
        let _e413 = rm_1;
        let _e417 = suelo_1;
        let _e422 = suelo_1;
        let _e425 = rm_1;
        let _e427 = rm_1;
        let _e429 = sala(_e406, vec2<f32>((_e407.w - 1.9f), _e411), vec2<f32>((_e413.w + 1.9f), (_e417 + 2.55f)), 3.8f, (_e422 + 1.5f), _e425.x, _e427.y);
        local_46 = _e429;
    } else {
        local_46 = vec3<f32>(0.16f, 0.13f, 0.1f);
    }
    let _e435 = local_46;
    h_6 = _e435;
    let _e437 = rm_1;
    tl = fract((_e437.z * 53.7f));
    let _e443 = tl;
    if (_e443 < 0.6f) {
        local_48 = vec3(1f);
    } else {
        let _e448 = tl;
        if (_e448 < 0.91f) {
            local_47 = vec3<f32>(0.8f, 0.98f, 1.3f);
        } else {
            local_47 = vec3<f32>(0.55f, 0.72f, 1.3f);
        }
        let _e460 = local_47;
        local_48 = _e460;
    }
    let _e462 = local_48;
    T = _e462;
    let _e465 = dj;
    on = (1f - _e465);
    let _e472 = W;
    ent = (0.3f + (0.22f * smoothstep(0f, 0.5f, (_e472 - 0.6f))));
    let _e479 = h_6;
    let _e480 = ent;
    let _e484 = cc;
    let _e487 = cm;
    v_7 = mix(((_e479 * _e480) * 0.42f), (_e484 * 0.5f), vec3(_e487));
    let _e491 = luz_1;
    let _e492 = T;
    let _e495 = cm;
    let _e499 = h_6;
    let _e508 = cm;
    let _e509 = cc;
    gl = ((_e491 * _e492) * (((((1f - (_e495 * 0.55f)) * _e499) * vec3<f32>(1.35f, 1.02f, 0.66f)) * 1.25f) + ((_e508 * _e509) * vec3<f32>(0.62f, 0.43f, 0.23f))));
    let _e521 = w_7;
    let _e523 = xm;
    let _e524 = ed_1;
    let _e530 = xm;
    let _e531 = ed_1;
    bis = (smoothstep(0f, (0.012f + _e521), min(_e523, _e524)) * (1f - smoothstep(0.04f, 0.052f, min(_e530, _e531))));
    let _e537 = v_7;
    let _e538 = cf_1;
    let _e541 = bis;
    let _e545 = fr;
    col = mix(_e537, (_e538 * (0.86f + (0.14f * _e541))), vec3(_e545));
    let _e549 = q_12;
    let _e550 = r_24;
    let _e551 = dep_3;
    let _e552 = solHueco(_e549, _e550, _e551);
    s1_ = _e552;
    let _e554 = s1_;
    fSun = _e554;
    let _e559 = ed_1;
    let _e560 = r_24;
    let _e562 = q_12;
    let _e574 = dep_3;
    fSky = (mix(0.62f, 0.95f, smoothstep(0f, 0.35f, min(_e559, ((_e560.w - _e562.y) * 0.7f)))) * mix(1f, 0.8f, smoothstep(0.05f, 0.4f, _e574)));
    let _e578 = g_7;
    fGlass = _e578;
    let _e581 = g_7;
    fRough = mix(0.42f, 0.05f, _e581);
    fN = vec2(0f);
    let _e585 = vNw;
    gN = _e585;
    let _e586 = gl;
    let _e587 = g_7;
    fGlow = (_e586 * _e587);
    let _e589 = g_7;
    let _e592 = gPx;
    if ((_e589 > 0.5f) && (_e592 < 0.08f)) {
        {
            let _e596 = q_12;
            let _e598 = r_24;
            let _e601 = c0_1;
            let _e606 = rm_1;
            k_11 = (floor(vec2<f32>(((_e596.x - _e598.x) / _e601), 0f)) + vec2((_e606.z * 31f)));
            let _e613 = vNw;
            let _e614 = gT;
            let _e615 = k_11;
            let _e617 = h11_(_e615.x);
            let _e623 = q_12;
            let _e627 = k_11;
            let _e636 = k_11;
            let _e640 = h11_((_e636.x + 5f));
            let _e646 = q_12;
            let _e650 = k_11;
            gN = normalize(((_e613 + (_e614 * (((_e617 - 0.5f) * 0.045f) + (0.01f * sin(((_e623.y * 4f) + _e627.x)))))) + vec3<f32>(0f, (((_e640 - 0.5f) * 0.03f) + (0.008f * sin(((_e646.x * 5f) + _e650.x)))), 0f)));
        }
    }
    let _e660 = baja_1;
    if (_e660 > 0.01f) {
        {
            let _e663 = dep_3;
            dz = (_e663 * 0.3f);
            let _e667 = p_25;
            let _e668 = gDp;
            let _e669 = dz;
            s_10 = (_e667 + (_e668 * _e669));
            let _e673 = r_24;
            let _e675 = baja_1;
            let _e676 = H_2;
            yb = (_e673.w - (_e675 * _e676));
            let _e680 = yb;
            let _e681 = w_7;
            let _e683 = yb;
            let _e684 = w_7;
            let _e686 = s_10;
            let _e689 = s_10;
            let _e690 = r_24;
            let _e691 = w_7;
            let _e692 = caja(_e689, _e690, _e691);
            e_5 = (smoothstep((_e680 - _e681), (_e683 + _e684), _e686.y) * _e692);
            let _e695 = s_10;
            let _e697 = yb;
            la = fract(((_e695.y - _e697) / 0.048f));
            let _e706 = gPx;
            nl = (1f - smoothstep(0.012f, 0.035f, _e706));
            let _e710 = cp_1;
            let _e716 = la;
            let _e720 = nl;
            let _e725 = s_10;
            let _e727 = yb;
            let _e732 = rm_1;
            let _e737 = h11_((floor(((_e725.y - _e727) / 0.048f)) + (_e732.z * 9f)));
            let _e746 = s_10;
            let _e748 = yb;
            c_20 = (((_e710 * mix(1f, (0.62f + (0.42f * smoothstep(0f, 0.22f, _e716))), _e720)) * (0.94f + (0.1f * _e737))) * (1f - (0.3f * (1f - smoothstep(0f, 0.045f, (_e746.y - _e748))))));
            let _e756 = cuart_1;
            if (_e756 > 1.5f) {
                {
                    let _e759 = W;
                    hw = (_e759 * 0.5f);
                    let _e763 = s_10;
                    let _e765 = r_24;
                    let _e767 = r_24;
                    hx = abs((_e763.x - ((_e765.x + _e767.z) * 0.5f)));
                    let _e776 = H_2;
                    n_7 = max(2f, floor(((_e776 / 0.52f) + 0.5f)));
                    let _e784 = H_2;
                    let _e787 = n_7;
                    ch_1 = ((_e784 - 0.1f) / _e787);
                    let _e790 = s_10;
                    let _e792 = r_24;
                    yy = ((_e790.y - _e792.y) - 0.05f);
                    let _e798 = yy;
                    let _e799 = ch_1;
                    let _e804 = ch_1;
                    cy = ((fract((_e798 / _e799)) - 0.5f) * _e804);
                    let _e807 = hx;
                    let _e808 = hw;
                    let _e813 = hw;
                    let _e819 = cy;
                    let _e821 = ch_1;
                    d2_ = vec2<f32>((abs((_e807 - (_e808 * 0.5f))) - ((_e813 * 0.5f) - 0.085f)), (abs(_e819) - ((_e821 * 0.5f) - 0.045f)));
                    let _e829 = d2_;
                    let _e831 = d2_;
                    pd = -(max(_e829.x, _e831.y));
                    let _e838 = w_7;
                    let _e840 = pd;
                    let _e845 = w_7;
                    let _e847 = pd;
                    su = (smoothstep(0f, (0.012f + _e838), _e840) * (1f - smoothstep(0.034f, (0.046f + _e845), _e847)));
                    let _e855 = w_7;
                    let _e857 = hx;
                    ju_4 = (1f - smoothstep(0.004f, (0.008f + _e855), _e857));
                    nl = 0f;
                    let _e862 = cp_1;
                    let _e865 = s_10;
                    let _e869 = rm_1;
                    let _e872 = s_10;
                    let _e877 = textureSample(tx_tNoise, SR, vec2<f32>(((_e865.x * 3.1f) + _e869.z), (_e872.y * 0.32f)));
                    let _e884 = su;
                    let _e890 = ju_4;
                    let _e898 = w_7;
                    let _e900 = pd;
                    c_20 = ((((_e862 * (0.92f + (0.16f * _e877.x))) * (1f - (0.42f * _e884))) * (1f - (0.6f * _e890))) * mix(1f, 1.07f, smoothstep(0.04f, (0.05f + _e898), _e900)));
                }
            }
            let _e904 = col;
            let _e905 = c_20;
            let _e906 = e_5;
            col = mix(_e904, _e905, vec3(_e906));
            {
                let _e909 = rm_1;
                az = fract((_e909.z * 17.3f));
                let _e918 = la;
                let _e921 = nl;
                let _e925 = nl;
                ra = (((1f - smoothstep(0.04f, 0.2f, _e918)) * _e921) + (0.11f * (1f - _e925)));
                let _e932 = s_10;
                let _e934 = r_24;
                let _e937 = r_24;
                let _e939 = s_10;
                bo_1 = (smoothstep(0.05f, 0f, min((_e932.x - _e934.x), (_e937.z - _e939.x))) * 0.5f);
                let _e947 = cuart_1;
                if (_e947 > 1.5f) {
                    ra = 0.02f;
                }
                let _e951 = fGlow;
                let _e956 = T;
                let _e958 = luz_1;
                let _e961 = az;
                let _e964 = ra;
                let _e967 = bo_1;
                let _e970 = az;
                let _e974 = e_5;
                fGlow = mix(_e951, (((vec3<f32>(1f, 0.68f, 0.36f) * _e956) * _e958) * ((0.12f + ((_e961 * 1.25f) * _e964)) + ((_e967 * 0.5f) * _e970))), vec3(_e974));
            }
            let _e977 = fGlass;
            let _e979 = e_5;
            fGlass = (_e977 * (1f - _e979));
            let _e982 = fRough;
            let _e984 = e_5;
            fRough = mix(_e982, 0.55f, _e984);
            let _e986 = fSun;
            let _e987 = s_10;
            let _e988 = r_24;
            let _e989 = dz;
            let _e990 = solHueco(_e987, _e988, _e989);
            let _e991 = e_5;
            fSun = mix(_e986, _e990, _e991);
            let _e993 = fSky;
            let _e995 = e_5;
            fSky = mix(_e993, 0.92f, _e995);
            let _e997 = e_5;
            if (_e997 > 0.5f) {
                let _e1000 = vNw;
                let _e1002 = la;
                let _e1007 = nl;
                gN = normalize((_e1000 + vec3<f32>(0f, (((_e1002 - 0.55f) * 0.9f) * _e1007), 0f)));
            }
        }
    }
    let _e1013 = dj;
    if (_e1013 > 0f) {
        {
            let _e1016 = p_25;
            let _e1017 = gDp;
            let _e1018 = z_7;
            a_20 = (_e1016 + (_e1017 * _e1018));
            let _e1022 = p_25;
            let _e1023 = r_24;
            let _e1024 = nJamba(_e1022, _e1023);
            n_8 = _e1024;
            let _e1026 = col;
            let _e1027 = pared_1;
            let _e1028 = dj;
            col = mix(_e1026, _e1027, vec3(_e1028));
            let _e1031 = fGlow;
            let _e1032 = pared_1;
            let _e1033 = T;
            let _e1040 = luz_1;
            let _e1045 = baja_1;
            let _e1049 = cm;
            let _e1055 = dep_3;
            let _e1056 = z_7;
            let _e1059 = dj;
            fGlow = mix(_e1031, (((((((_e1032 * _e1033) * vec3<f32>(1f, 0.72f, 0.42f)) * _e1040) * 0.3f) * (1f - _e1045)) * (1f - (_e1049 * 0.4f))) * smoothstep(0f, _e1055, _e1056)), vec3(_e1059));
            let _e1062 = fGlass;
            let _e1063 = on;
            fGlass = (_e1062 * _e1063);
            let _e1065 = fRough;
            let _e1067 = dj;
            fRough = mix(_e1065, 0.9f, _e1067);
            let _e1069 = dj;
            if (_e1069 > 0.5f) {
                {
                    let _e1072 = n_8;
                    gN = _e1072;
                    let _e1073 = a_20;
                    let _e1074 = r_24;
                    let _e1075 = z_7;
                    let _e1076 = solHueco(_e1073, _e1074, _e1075);
                    fSun = _e1076;
                    let _e1079 = z_7;
                    let _e1080 = dep_3;
                    let _e1083 = n_8;
                    if (_e1083.y < -0.5f) {
                        local_49 = 0.62f;
                    } else {
                        local_49 = 1f;
                    }
                    let _e1091 = local_49;
                    fSky = (mix(1f, 0.62f, (_e1079 / _e1080)) * _e1091);
                }
            }
        }
    }
    let _e1093 = col;
    return _e1093;
}

fn cortina(a_21: f32) -> i32 {
    var a_22: f32;
    var local_50: i32;
    var local_51: i32;
    var local_52: i32;
    var local_53: i32;

    a_22 = a_21;
    let _e64 = a_22;
    if (_e64 < 0.3f) {
        local_53 = 0i;
    } else {
        let _e68 = a_22;
        if (_e68 < 0.55f) {
            local_52 = 1i;
        } else {
            let _e72 = a_22;
            if (_e72 < 0.78f) {
                local_51 = 2i;
            } else {
                let _e76 = a_22;
                if (_e76 < 0.9f) {
                    local_50 = 3i;
                } else {
                    local_50 = 4i;
                }
                let _e82 = local_50;
                local_51 = _e82;
            }
            let _e84 = local_51;
            local_52 = _e84;
        }
        let _e86 = local_52;
        local_53 = _e86;
    }
    let _e88 = local_53;
    return _e88;
}

fn toma() -> Luz {
    let _e62 = fRough;
    let _e63 = fSun;
    let _e64 = fSky;
    let _e65 = fGlass;
    let _e66 = gN;
    let _e67 = fGlow;
    let _e68 = fN;
    return Luz(_e62, _e63, _e64, _e65, _e66, _e67, _e68);
}

fn junta(a_23: Luz, t_7: f32) {
    var a_24: Luz;
    var t_8: f32;

    a_24 = a_23;
    t_8 = t_7;
    let _e66 = a_24;
    let _e68 = fRough;
    let _e69 = t_8;
    fRough = mix(_e66.r, _e68, _e69);
    let _e71 = a_24;
    let _e73 = fSun;
    let _e74 = t_8;
    fSun = mix(_e71.s, _e73, _e74);
    let _e76 = a_24;
    let _e78 = fSky;
    let _e79 = t_8;
    fSky = mix(_e76.k, _e78, _e79);
    let _e81 = fGlass;
    let _e82 = t_8;
    fGlass = (_e81 * _e82);
    let _e84 = a_24;
    let _e86 = fGlow;
    let _e87 = t_8;
    fGlow = mix(_e84.e, _e86, vec3(_e87));
    let _e90 = a_24;
    let _e92 = fN;
    let _e93 = t_8;
    fN = mix(_e90.f, _e92, vec2(_e93));
    let _e96 = t_8;
    if (_e96 < 0.5f) {
        let _e99 = a_24;
        gN = _e99.n;
        return;
    } else {
        return;
    }
}

fn cierre(q_13: vec2<f32>, bw: f32, c_21: vec3<f32>, s_11: i32) -> vec3<f32> {
    var q_14: vec2<f32>;
    var bw_1: f32;
    var c_22: vec3<f32>;
    var s_12: i32;
    var k_12: vec3<f32>;
    var t_9: i32;
    var e_6: f32;
    var g_8: vec4<f32>;

    q_14 = q_13;
    bw_1 = bw;
    c_22 = c_21;
    s_12 = s_11;
    let _e70 = c_22;
    let _e72 = q_14;
    let _e76 = s_12;
    let _e78 = h11_(f32(_e76));
    let _e83 = scan(_e70, 22i, ((_e72 / vec2(1.7f)) + vec2(_e78)), 0.85f, 1.1f);
    k_12 = _e83;
    let _e85 = k_12;
    let _e91 = q_14;
    k_12 = (_e85 * (0.72f + (0.28f * smoothstep(-0.1f, 1.1f, _e91.y))));
    let _e97 = s_12;
    let _e100 = s_12;
    let _e104 = hh(_e100, 3i, 1i, 0i);
    if ((_e97 >= 0i) && (_e104 < 0.06f)) {
        {
            let _e109 = s_12;
            let _e113 = hh(_e109, 3i, 2i, 0i);
            t_9 = (16i + i32((_e113 * 7.99f)));
            let _e120 = s_12;
            let _e124 = hh(_e120, 3i, 3i, 0i);
            e_6 = (1.1f + (_e124 * 0.9f));
            let _e129 = t_9;
            let _e130 = q_14;
            let _e131 = s_12;
            let _e135 = hh(_e131, 3i, 4i, 0i);
            let _e139 = bw_1;
            let _e140 = e_6;
            let _e145 = s_12;
            let _e149 = hh(_e145, 3i, 5i, 0i);
            let _e155 = e_6;
            let _e158 = vid(_e129, ((_e130 - vec2<f32>(((_e135 - 0.5f) * max(0f, (_e139 - _e140))), (0.75f + (_e149 * 0.7f)))) / vec2(_e155)));
            g_8 = _e158;
            let _e160 = k_12;
            let _e161 = g_8;
            let _e165 = g_8;
            k_12 = mix(_e160, (_e161.xyz * 0.8f), vec3(_e165.w));
        }
    }
    fRough = 0.5f;
    let _e170 = k_12;
    return _e170;
}

fn fachada() -> vec3<f32> {
    var kind: i32;
    var fl: i32;
    var sd: i32;
    var ws: i32;
    var pat: i32;
    var fg: i32;
    var mk: i32;
    var mal: i32;
    var s_13: f32;
    var L: f32;
    var H_3: f32;
    var yb_1: f32 = 0f;
    var local_54: f32;
    var pH: f32;
    var m_8: vec2<f32>;
    var vd: vec3<f32>;
    var w_8: f32;
    var wp: vec2<f32>;
    var n1_: vec4<f32>;
    var n2_: vec4<f32>;
    var n3_: vec4<f32>;
    var base: vec3<f32>;
    var pared_2: vec3<f32>;
    var local_55: f32;
    var mugre: f32;
    var pie: f32;
    var local_56: f32;
    var chor: f32;
    var local_57: f32;
    var rm_2: f32;
    var ef: f32;
    var trim: vec3<f32>;
    var mu: i32;
    var cov: f32;
    var gf: f32;
    var fh: f32;
    var vis: f32;
    var a_25: vec4<f32>;
    var b_15: vec4<f32>;
    var d_15: vec4<f32>;
    var pt: f32;
    var u0_: f32;
    var fy: f32;
    var pf: f32;
    var yf: f32;
    var rev: bool;
    var hu_1: f32;
    var hx_1: f32;
    var local_58: f32;
    var local_59: f32;
    var hue: f32;
    var cx_1: f32;
    var h_7: f32;
    var local_60: vec3<f32>;
    var local_61: vec3<f32>;
    var local_62: vec3<f32>;
    var local_63: vec3<f32>;
    var hc: vec3<f32>;
    var t_10: vec2<f32>;
    var f_8: vec2<f32>;
    var tb: f32;
    var local_64: f32;
    var lad: f32;
    var bl: vec3<f32>;
    var local_65: f32;
    var local_66: f32;
    var local_67: f32;
    var e_7: f32;
    var fo: vec3<f32>;
    var local_68: f32;
    var T_1: f32;
    var q_15: vec2<f32>;
    var g_9: vec4<f32>;
    var local_69: f32;
    var an: f32;
    var ga: f32;
    var ci: i32;
    var pi: i32;
    var local_70: array<vec3<f32>, 12> = CARP;
    var cf_2: vec3<f32>;
    var local_71: array<vec3<f32>, 12> = PERS;
    var cp_2: vec3<f32>;
    var ww: f32;
    var wh: f32;
    var sill: f32;
    var x_8: f32;
    var y_7: f32;
    var a_26: f32;
    var lz: f32;
    var far: f32;
    var cie: f32;
    var pz: i32;
    var puerta: bool;
    var local_72: f32;
    var local_73: f32;
    var local_74: f32;
    var baja_2: f32;
    var pq: f32;
    var local_75: f32;
    var pl: f32;
    var local_76: f32;
    var r_25: vec4<f32>;
    var local_77: array<vec2<f32>, 36> = RUMBO;
    var local_78: array<vec2<f32>, 36> = RUMBO;
    var local_79: f32;
    var rm_3: vec4<f32>;
    var local_80: i32;
    var local_81: i32;
    var in1_: f32;
    var h_8: i32;
    var local_82: f32;
    var rec: f32;
    var local_83: f32;
    var ll: f32;
    var l0_: Luz;
    var local_84: vec3<f32>;
    var local_85: i32;
    var local_86: i32;
    var local_87: f32;
    var local_88: f32;
    var local_89: f32;
    var v_8: vec3<f32>;
    var W_1: f32;
    var gf_1: f32;
    var ww_1: f32;
    var wh_1: f32;
    var sill_1: f32;
    var rev_1: f32;
    var local_90: f32;
    var F: f32;
    var fh_1: f32;
    var n_9: f32;
    var cw: f32;
    var cu: f32;
    var co: f32;
    var x_9: f32;
    var f_9: f32;
    var y_8: f32;
    var c_23: i32;
    var fi_1: i32;
    var q_16: i32;
    var local_91: f32;
    var terr: bool;
    var vol: bool;
    var far_1: f32;
    var local_92: f32;
    var b_16: f32;
    var local_93: vec3<f32>;
    var bc: vec3<f32>;
    var lz_1: f32;
    var cort_2: i32;
    var a_27: f32;
    var local_94: f32;
    var local_95: f32;
    var local_96: f32;
    var baja_3: f32;
    var pq_1: f32;
    var local_97: f32;
    var pl_1: f32;
    var local_98: f32;
    var pz_1: i32;
    var cap: f32;
    var local_99: array<vec2<f32>, 36> = RUMBO;
    var local_100: array<vec2<f32>, 36> = RUMBO;
    var local_101: f32;
    var rm_4: vec4<f32>;
    var puerta_1: bool;
    var local_102: i32;
    var hojas_2: i32;
    var local_103: f32;
    var zoc_2: f32;
    var local_104: f32;
    var cu4_: f32;
    var r_26: vec4<f32>;
    var local_105: f32;
    var local_106: array<vec2<f32>, 36> = RUMBO;
    var local_107: i32;
    var local_108: f32;
    var med: vec3<f32>;
    var t_11: vec4<f32>;
    var in1_1: f32;
    var bar: bool;
    var an_1: f32 = 1f;
    var cer_1: f32;
    var local_109: vec3<f32>;
    var pc: vec3<f32>;
    var l0_1: Luz;
    var a1_: f32;
    var local_110: i32;
    var local_111: vec3<f32>;
    var local_112: i32;
    var v_9: vec3<f32>;
    var local_113: f32;
    var bars: f32;
    var local_114: f32;
    var sol: f32;
    var t2_: vec4<f32>;
    var D: f32 = 1.25f;
    var z_8: f32;
    var b_17: vec2<f32>;
    var fondo: f32;
    var local_115: vec3<f32>;
    var n_10: vec3<f32>;
    var cl: vec3<f32>;
    var so: f32;
    var col_1: vec3<f32>;
    var ox: f32;
    var d_16: vec4<f32>;
    var id: f32;
    var v_10: vec3<f32>;
    var local_116: vec3<f32>;
    var bc_1: vec3<f32>;
    var in1_2: f32;
    var R: f32;
    var yc: f32;
    var local_117: f32;
    var rec_1: f32;
    var local_118: f32;
    var ll_1: f32;
    var local_119: f32;
    var ab: f32;
    var pn: vec4<f32>;
    var e_8: vec2<f32>;
    var ee: f32;
    var pm: f32;
    var local_120: f32;
    var local_121: f32;
    var local_122: vec2<f32>;
    var ce_3: f32;
    var l0_2: Luz;
    var local_123: vec3<f32>;
    var v_11: vec3<f32>;
    var cov_1: f32;
    var cov_2: f32;
    var bw_2: f32;
    var x_10: f32;
    var y_9: f32;
    var p_26: vec2<f32>;
    var q_17: i32;
    var zx: i32;
    var sub: i32;
    var top: f32;
    var zo: f32;
    var rev_2: f32;
    var zc: vec3<f32>;
    var local_124: f32;
    var local_125: f32;
    var local_126: f32;
    var zh: f32;
    var fz: bool = false;
    var local_127: f32;
    var ze: f32;
    var pe: i32;
    var local_128: f32;
    var local_129: i32;
    var zm: i32;
    var n0_2: vec2<f32>;
    var z_9: f32;
    var local_130: vec3<f32>;
    var local_131: i32;
    var local_132: i32;
    var local_133: i32;
    var local_134: i32;
    var local_135: i32;
    var local_136: i32;
    var local_137: vec2<f32>;
    var zk: vec3<f32>;
    var l0_3: Luz;
    var hz: f32;
    var local_138: f32;
    var al: f32;
    var local_139: f32;
    var r_27: vec4<f32>;
    var in1_3: f32;
    var rc: bool;
    var local_140: f32;
    var rec_2: f32;
    var ll_2: f32;
    var a_28: f32;
    var lz_2: f32;
    var local_141: vec3<f32>;
    var local_142: f32;
    var local_143: f32;
    var local_144: array<vec2<f32>, 36> = RUMBO;
    var v_12: vec3<f32>;
    var a_29: f32;
    var fp: i32;
    var r_28: vec4<f32>;
    var local_145: i32;
    var local_146: i32;
    var in1_4: f32;
    var rec_3: f32;
    var local_147: bool;
    var local_148: vec3<f32>;
    var local_149: i32;
    var b_18: vec2<f32>;
    var dj_1: f32;
    var z_10: f32;
    var W_2: f32;
    var xl: f32;
    var ed_2: f32;
    var v_13: vec3<f32> = vec3(0f);
    var local_150: array<vec3<f32>, 12> = CARP;
    var mad: vec3<f32>;
    var local_151: f32;
    var local_152: vec3<f32>;
    var h_9: vec3<f32>;
    var g_10: f32 = 0f;
    var local_153: f32;
    var mt: f32;
    var local_154: f32;
    var hx_2: f32;
    var local_155: f32;
    var hw_1: f32;
    var u_3: vec2<f32>;
    var t1_: f32;
    var t2_1: f32;
    var e1_1: vec2<f32>;
    var e2_1: vec2<f32>;
    var bi: f32;
    var local_156: vec2<f32>;
    var e_9: vec2<f32>;
    var local_157: f32;
    var sg: f32;
    var local_158: f32;
    var local_159: bool;
    var local_160: f32;
    var local_161: vec2<f32>;
    var local_162: f32;
    var local_163: f32;
    var po: f32;
    var local_164: f32;
    var dv: f32;
    var hoja: f32;
    var fr_1: f32;
    var ti: f32;
    var local_165: f32;
    var local_166: f32;
    var local_167: f32;
    var local_168: f32;
    var local_169: f32;
    var mo_2: f32;
    var u_4: vec2<f32>;
    var po_1: f32;
    var n_11: f32;
    var k_13: f32;
    var e_10: f32;
    var lj: f32;
    var cl_1: f32;
    var zo_1: f32 = 0.62f;
    var fr_2: f32;
    var ba_1: f32;
    var c2_: vec2<f32>;
    var i_3: i32 = 0i;
    var local_170: f32;
    var local_171: f32;
    var y0_: f32;
    var local_172: f32;
    var y1_: f32;
    var q_18: vec2<f32>;
    var d_17: f32;
    var local_173: f32;
    var local_174: vec2<f32>;
    var q_19: vec2<f32>;
    var d_18: f32;
    var n_12: vec3<f32>;
    var local_175: vec3<f32>;
    var a_30: f32;
    var fp_1: i32;
    var r_29: vec4<f32>;
    var local_176: i32;
    var local_177: i32;
    var in1_5: f32;
    var rec_4: f32;
    var b_19: vec2<f32>;
    var dj_2: f32;
    var c_24: vec3<f32>;
    var v_14: vec3<f32>;
    var k_14: f32;
    var e_11: f32;
    var local_178: f32;
    var e_12: f32;
    var u_5: vec2<f32>;
    var f_10: vec2<f32>;
    var local_179: i32;
    var local_180: f32;
    var pu: f32;
    var d_19: f32;
    var g_11: vec4<f32>;
    var pi_1: f32;
    var ca: f32;
    var ba_2: f32;
    var cw_1: f32;
    var r_30: vec4<f32>;
    var in1_6: f32;
    var local_181: f32;
    var ty_1: f32;
    var t_12: f32;
    var e_13: vec3<f32>;
    var c_25: vec3<f32>;
    var jz: f32;
    var a_31: vec2<f32>;
    var u_6: f32;
    var bc_2: f32;
    var b_20: vec2<f32>;
    var k_15: i32;
    var tr: i32;
    var g_12: vec4<f32> = vec4<f32>(-1.95f, 0.35f, 1.95f, 2.75f);
    var ig: f32;
    var fr_3: f32;
    var local_182: array<i32, 28> = GINT;
    var ii: i32;
    var local_183: array<vec2<f32>, 36> = RUMBO;
    var h_10: vec3<f32>;
    var op: f32;
    var e_14: f32;
    var kk: vec3<f32>;
    var a2_: vec2<f32>;
    var ro: vec3<f32>;
    var lq: vec2<f32>;
    var gr: i32;
    var rot: i32;
    var vin: i32;
    var dx: f32;
    var r_31: vec4<f32>;
    var local_184: f32;
    var pd_1: f32;
    var cl_2: vec3<f32>;
    var im: f32;
    var local_185: f32;
    var y0_1: f32;
    var ar: i32;
    var local_186: i32;
    var local_187: i32;
    var local_188: f32;
    var in1_7: f32;
    var SW: f32;
    var SH: f32;
    var u_7: vec2<f32>;
    var a2_1: vec2<f32>;
    var ro_1: vec3<f32>;
    var local_189: f32;
    var b_21: vec2<f32>;
    var dj_3: f32;
    var local_190: array<vec3<f32>, 12> = PERS;
    var local_191: i32;
    var v_15: vec3<f32>;
    var g_13: vec4<f32>;
    var b_22: vec2<f32>;
    var dj_4: f32;
    var z_11: f32;
    var W_3: f32;
    var pn_1: f32;
    var c0_2: f32;
    var ed_3: f32;
    var xm_1: f32;
    var dd: f32;
    var pu_1: f32;
    var fr_4: f32;
    var ab_1: f32;
    var op_1: f32;
    var local_192: f32;
    var noche: f32;
    var ii_1: i32;
    var vac: bool;
    var local_193: array<vec2<f32>, 36> = RUMBO;
    var local_194: array<vec2<f32>, 36> = RUMBO;
    var local_195: f32;
    var local_196: vec3<f32>;
    var h_11: vec3<f32>;
    var g_14: f32;
    var v_16: vec3<f32>;
    var local_197: vec3<f32>;
    var lc: vec3<f32>;
    var local_198: f32;
    var local_199: f32;
    var k_16: vec4<f32>;
    var local_200: f32;
    var local_201: f32;
    var local_202: f32;
    var k2_: vec4<f32>;
    var k3_: vec4<f32>;
    var local_203: f32;
    var local_204: f32;
    var ti_1: f32;
    var k_17: f32;
    var n_13: vec3<f32>;
    var local_205: vec3<f32>;
    var yb_2: f32;
    var e_15: f32;
    var local_206: array<vec3<f32>, 12> = PERS;
    var k_18: vec3<f32>;

    let _e62 = vA;
    kind = i32((_e62.x + 0.5f));
    let _e68 = vA;
    fl = i32((_e68.y + 0.5f));
    let _e74 = vA;
    sd = i32((_e74.z + 0.5f));
    let _e80 = vA;
    ws = i32((_e80.w + 0.5f));
    let _e86 = vC;
    pat = i32((_e86.z + 0.5f));
    let _e92 = vC;
    fg = i32((_e92.w + 0.5f));
    let _e98 = vD;
    mk = i32((_e98.w + 0.5f));
    let _e104 = mk;
    mal = (_e104 / 32i);
    let _e108 = mk;
    let _e109 = mal;
    mk = (_e108 - (_e109 * 32i));
    let _e113 = vA;
    s_13 = _e113.z;
    let _e116 = vDim;
    L = _e116.x;
    let _e119 = vDim;
    H_3 = _e119.y;
    let _e124 = kind;
    if (_e124 == 10i) {
        {
            let _e127 = H_3;
            if (_e127 < 0f) {
                local_54 = 0.02f;
            } else {
                local_54 = 0.01f;
            }
            let _e133 = local_54;
            pH = _e133;
            let _e135 = H_3;
            H_3 = abs(_e135);
            let _e137 = H_3;
            let _e141 = pH;
            yb_1 = (floor((_e137 / 4096f)) * _e141);
            let _e143 = H_3;
            let _e149 = pH;
            H_3 = ((_e143 - (floor((_e143 / 4096f)) * 4096f)) * _e149);
        }
    }
    let _e151 = vM;
    m_8 = _e151;
    let _e153 = m_8;
    let _e155 = fwidth(_e153.x);
    let _e156 = m_8;
    let _e158 = fwidth(_e156.y);
    gPx = max(_e155, _e158);
    let _e160 = vNw;
    gN = _e160;
    let _e161 = sd;
    let _e162 = ws;
    gS = vec2<i32>((_e161 + (_e162 * 256i)), 0i);
    let _e168 = vNw;
    let _e172 = vNw;
    gT = vec3<f32>(-(_e168.z), 0f, _e172.x);
    let _e175 = vW;
    let _e176 = cameraPosition;
    vd = normalize((_e175 - _e176));
    let _e180 = vd;
    let _e181 = gT;
    let _e183 = vd;
    let _e185 = vd;
    let _e186 = vNw;
    gDl = vec3<f32>(dot(_e180, _e181), _e183.y, max(-(dot(_e185, _e186)), 0.05f));
    let _e192 = gDl;
    let _e194 = gDl;
    gDp = (_e192.xy / vec2(_e194.z));
    let _e200 = global.U_DE[8];
    let _e202 = gT;
    let _e206 = global.U_DE[8];
    let _e211 = global.U_DE[8];
    let _e213 = vNw;
    gSl = vec3<f32>(dot(_e200.xyz, _e202), _e206.y, dot(_e211.xyz, _e213));
    let _e216 = gPx;
    w_8 = max((_e216 * 0.7f), 0.004f);
    let _e222 = vW;
    let _e224 = gT;
    let _e227 = vW;
    wp = vec2<f32>(dot(_e222.xz, _e224.xz), _e227.y);
    let _e231 = vW;
    let _e235 = vW;
    let _e241 = textureSample(tx_tNoise, SR, ((_e231.xz * 0.021f) + vec2((_e235.y * 0.013f))));
    n1_ = _e241;
    let _e243 = wp;
    let _e247 = wp;
    let _e252 = textureSample(tx_tNoise, SR, vec2<f32>((_e243.x * 0.13f), (_e247.y * 0.05f)));
    n2_ = _e252;
    let _e254 = wp;
    let _e258 = wp;
    let _e263 = textureSample(tx_tNoise, SR, vec2<f32>((_e254.x * 0.6f), (_e258.y * 0.021f)));
    n3_ = _e263;
    let _e265 = vD;
    let _e270 = S_1((_e265.xyz / vec3(255f)));
    base = _e270;
    let _e272 = base;
    let _e273 = mk;
    let _e274 = wp;
    let _e275 = s_13;
    let _e276 = muro(_e272, _e273, _e274, _e275);
    pared_2 = _e276;
    let _e278 = mal;
    if (_e278 > 0i) {
        let _e281 = pared_2;
        let _e282 = mal;
        let _e283 = wp;
        let _e284 = m_8;
        let _e286 = kind;
        if (_e286 == 10i) {
            local_55 = 0f;
        } else {
            local_55 = 0f;
        }
        let _e292 = local_55;
        let _e294 = H_3;
        let _e295 = s_13;
        let _e296 = caido(_e281, _e282, _e283, (_e284.y + _e292), _e294, _e295);
        pared_2 = _e296;
    }
    let _e299 = n1_;
    let _e304 = n2_;
    mugre = ((0.84f + (0.24f * _e299.x)) + (0.12f * _e304.y));
    let _e312 = m_8;
    let _e314 = n2_;
    pie = smoothstep(-0.1f, 1.3f, ((_e312.y + (_e314.x * 1.1f)) - 0.4f));
    let _e326 = n2_;
    let _e332 = m_8;
    let _e334 = H_3;
    let _e341 = wp;
    let _e342 = H_3;
    let _e343 = m_8;
    let _e346 = kind;
    if (_e346 < 2i) {
        local_56 = 1f;
    } else {
        local_56 = 0f;
    }
    let _e352 = local_56;
    let _e354 = s_13;
    let _e355 = chorro(_e341, ((_e342 - _e343.y) + _e352), _e354);
    chor = (((0.35f * smoothstep(0.55f, 0.74f, _e326.x)) * smoothstep(0.35f, 1f, (_e332.y / max(_e334, 1f)))) + (1.25f * _e355));
    let _e359 = pared_2;
    let _e360 = mugre;
    let _e367 = pie;
    let _e372 = mk;
    let _e375 = mk;
    if ((_e372 > 1i) && (_e375 < 9i)) {
        local_57 = 0.2f;
    } else {
        local_57 = 0.36f;
    }
    let _e382 = local_57;
    let _e383 = chor;
    pared_2 = (_e359 * ((_e360 * mix(vec3<f32>(0.6f, 0.57f, 0.53f), vec3(1f), vec3(_e367))) * (1f - (_e382 * min(_e383, 1f)))));
    let _e390 = mk;
    let _e393 = mk;
    if ((_e390 < 2i) || (_e393 == 11i)) {
        {
            let _e399 = wp;
            let _e402 = s_13;
            let _e407 = textureSample(tx_tNoise, SR, ((_e399 * 0.037f) + vec2((_e402 * 0.17f))));
            rm_2 = smoothstep(0.6f, 0.63f, _e407.z);
            let _e411 = pared_2;
            let _e412 = pared_2;
            let _e418 = rm_2;
            pared_2 = mix(_e411, (_e412 * vec3<f32>(0.88f, 0.9f, 0.93f)), vec3((_e418 * 0.8f)));
        }
    }
    let _e423 = mk;
    let _e426 = mk;
    if ((_e423 > 1i) && (_e426 < 6i)) {
        {
            let _e432 = wp;
            let _e437 = s_13;
            let _e442 = textureSample(tx_tNoise, SR, ((_e432 * vec2<f32>(0.09f, 0.06f)) + vec2((_e437 * 0.3f))));
            ef = smoothstep(0.6f, 0.8f, _e442.y);
            let _e446 = pared_2;
            let _e447 = pared_2;
            let _e454 = ef;
            pared_2 = mix(_e446, (vec3(dot(_e447, vec3(0.33f))) * 1.25f), vec3((_e454 * 0.28f)));
        }
    }
    let _e461 = global.U_DE[6];
    let _e465 = m_8;
    fLamp = ((_e461.x * 0.12f) * exp((-(max(_e465.y, 0f)) * 0.16f)));
    let _e474 = vD;
    let _e479 = S_1((_e474.xyz / vec3(255f)));
    let _e483 = S(0.82f, 0.79f, 0.71f);
    let _e487 = mugre;
    trim = (mix(_e479, _e483, vec3(0.8f)) * _e487);
    let _e490 = kind;
    if (_e490 == 1i) {
        {
            let _e493 = vB;
            mu = i32((_e493.x + 0.5f));
            let _e499 = vB;
            cov = (_e499.y * 0.5f);
            let _e504 = vB;
            gf = (_e504.z * 0.05f);
            let _e510 = vB;
            fh = max(2.5f, (_e510.w * 0.02f));
            let _e516 = H_3;
            let _e517 = cov;
            vis = (_e516 - _e517);
            let _e520 = wp;
            let _e523 = s_13;
            let _e528 = textureSample(tx_tNoise, SR, ((_e520 * 0.028f) + vec2((_e523 * 0.31f))));
            a_25 = _e528;
            let _e530 = wp;
            let _e533 = s_13;
            let _e538 = textureSample(tx_tNoise, SR, ((_e530 * 0.13f) + vec2((_e533 * 0.17f))));
            b_15 = _e538;
            let _e540 = wp;
            let _e543 = s_13;
            let _e548 = textureSample(tx_tNoise, SR, ((_e540 * 0.61f) + vec2((_e543 * 0.07f))));
            d_15 = _e548;
            let _e552 = a_25;
            let _e555 = d_15;
            pt = smoothstep(0.55f, 0.585f, (_e552.y + (0.12f * (_e555.x - 0.5f))));
            let _e563 = sd;
            let _e564 = ws;
            let _e567 = hh(_e563, _e564, 7i, 1i);
            u0_ = _e567;
            let _e569 = m_8;
            let _e571 = gf;
            fy = (_e569.y - _e571);
            let _e574 = fy;
            let _e575 = fh;
            pf = floor((_e574 / _e575));
            let _e579 = fy;
            let _e580 = pf;
            let _e581 = fh;
            yf = (_e579 - (_e580 * _e581));
            let _e585 = mk;
            let _e588 = mk;
            rev = ((_e585 < 2i) || (_e588 == 11i));
            let _e593 = pared_2;
            let _e600 = pt;
            pared_2 = (_e593 * mix(vec3(1f), vec3<f32>(0.83f, 0.81f, 0.79f), vec3(_e600)));
            let _e604 = cov;
            let _e605 = fh;
            let _e607 = sd;
            let _e608 = ws;
            let _e611 = hh(_e607, _e608, 7i, 2i);
            hu_1 = (_e604 + (_e605 * (1f + floor((_e611 * 2.99f)))));
            let _e619 = L;
            let _e622 = sd;
            let _e623 = ws;
            let _e626 = hh(_e622, _e623, 7i, 3i);
            hx_1 = (_e619 * (0.25f + (0.6f * _e626)));
            let _e631 = rev;
            let _e632 = vis;
            let _e636 = L;
            let _e640 = sd;
            let _e641 = ws;
            let _e644 = hh(_e640, _e641, 7i, 4i);
            if (((_e631 && (_e632 > 5f)) && (_e636 > 5f)) && (_e644 < 0.16f)) {
                let _e652 = w_8;
                let _e654 = m_8;
                let _e656 = hu_1;
                let _e659 = d_15;
                let _e665 = sd;
                let _e666 = ws;
                let _e669 = hh(_e665, _e666, 7i, 5i);
                if (_e669 < 0.5f) {
                    let _e672 = m_8;
                    let _e674 = hx_1;
                    local_58 = (_e672.x - _e674);
                } else {
                    let _e676 = L;
                    let _e677 = m_8;
                    let _e680 = hx_1;
                    local_58 = ((_e676 - _e677.x) - _e680);
                }
                let _e683 = local_58;
                let _e685 = d_15;
                local_59 = (1f - smoothstep(-0.02f, (0.02f + _e652), max(((_e654.y - _e656) - (0.25f * (_e659.x - 0.5f))), (_e683 - (0.2f * (_e685.y - 0.5f))))));
            } else {
                local_59 = 0f;
            }
            let _e696 = local_59;
            hue = _e696;
            let _e698 = hue;
            if (_e698 > 0f) {
                {
                    let _e701 = m_8;
                    cx_1 = floor((_e701.x / 3.3f));
                    let _e707 = cx_1;
                    let _e708 = pf;
                    let _e709 = s_13;
                    let _e710 = h22_(_e707, _e708, _e709);
                    h_7 = _e710;
                    let _e712 = h_7;
                    if (_e712 < 0.22f) {
                        let _e718 = S(0.68f, 0.7f, 0.68f);
                        local_63 = _e718;
                    } else {
                        let _e719 = h_7;
                        if (_e719 < 0.42f) {
                            let _e725 = S(0.73f, 0.72f, 0.63f);
                            local_62 = _e725;
                        } else {
                            let _e726 = h_7;
                            if (_e726 < 0.6f) {
                                let _e732 = S(0.77f, 0.7f, 0.6f);
                                local_61 = _e732;
                            } else {
                                let _e733 = h_7;
                                if (_e733 < 0.72f) {
                                    let _e739 = S(0.7f, 0.72f, 0.73f);
                                    local_60 = _e739;
                                } else {
                                    let _e743 = S(0.78f, 0.74f, 0.66f);
                                    local_60 = _e743;
                                }
                                let _e745 = local_60;
                                local_61 = _e745;
                            }
                            let _e747 = local_61;
                            local_62 = _e747;
                        }
                        let _e749 = local_62;
                        local_63 = _e749;
                    }
                    let _e751 = local_63;
                    hc = _e751;
                    let _e753 = hc;
                    let _e755 = wp;
                    let _e756 = s_13;
                    let _e757 = cx_1;
                    let _e759 = muro(_e753, 1i, _e755, (_e756 + _e757));
                    let _e760 = mugre;
                    hc = ((_e759 * _e760) * 0.93f);
                    let _e764 = h_7;
                    let _e767 = yf;
                    if ((_e764 > 0.82f) && (_e767 < 1.6f)) {
                        {
                            let _e771 = wp;
                            t_10 = (_e771 / vec2(0.15f));
                            let _e776 = t_10;
                            let _e779 = t_10;
                            f_8 = (min(fract(_e776), (vec2(1f) - fract(_e779))) * 0.15f);
                            let _e790 = S(0.82f, 0.83f, 0.8f);
                            let _e791 = mugre;
                            let _e795 = t_10;
                            let _e798 = t_10;
                            let _e801 = s_13;
                            let _e802 = h22_(floor(_e795.x), floor(_e798.y), _e801);
                            let _e811 = gPx;
                            let _e813 = f_8;
                            let _e815 = f_8;
                            hc = (((_e790 * _e791) * (0.93f + (0.1f * _e802))) * (1f - (0.3f * (1f - smoothstep(0f, (0.004f + _e811), min(_e813.x, _e815.y))))));
                        }
                    }
                    let _e825 = m_8;
                    let _e827 = cx_1;
                    tb = smoothstep(0.1f, 0.07f, abs(((_e825.x - (_e827 * 3.3f)) - 0.05f)));
                    let _e836 = hc;
                    let _e840 = S(0.6f, 0.42f, 0.34f);
                    let _e842 = wp;
                    let _e843 = s_13;
                    let _e844 = muro(_e840, 2i, _e842, _e843);
                    let _e845 = mugre;
                    let _e847 = tb;
                    let _e850 = b_15;
                    let _e853 = d_15;
                    hc = mix(_e836, (_e844 * _e845), vec3(max(_e847, smoothstep(0.52f, 0.55f, (_e850.z + (0.2f * (_e853.z - 0.5f)))))));
                    let _e863 = pared_2;
                    let _e864 = hc;
                    let _e865 = hue;
                    pared_2 = mix(_e863, _e864, vec3(_e865));
                }
            }
            let _e868 = rev;
            if _e868 {
                let _e871 = b_15;
                let _e875 = a_25;
                let _e881 = d_15;
                let _e889 = u0_;
                let _e890 = u0_;
                local_64 = smoothstep(0f, 0.012f, ((((_e871.y * 0.55f) + (_e875.z * 0.45f)) + (0.1f * (_e881.y - 0.5f))) - mix(0.74f, 0.56f, (_e889 * _e890))));
            } else {
                local_64 = 0f;
            }
            let _e897 = local_64;
            lad = _e897;
            let _e899 = lad;
            if (_e899 > 0f) {
                {
                    let _e905 = S(0.56f, 0.42f, 0.35f);
                    let _e907 = wp;
                    let _e911 = s_13;
                    let _e914 = muro(_e905, 2i, (_e907 + vec2(1.7f)), (_e911 + 2f));
                    let _e915 = mugre;
                    bl = ((_e914 * _e915) * 0.92f);
                    let _e920 = pared_2;
                    let _e921 = bl;
                    let _e922 = lad;
                    pared_2 = mix(_e920, _e921, vec3(_e922));
                }
            }
            let _e925 = pf;
            let _e928 = sd;
            let _e929 = ws;
            let _e932 = hh(_e928, _e929, 7i, 6i);
            let _e933 = rev;
            if _e933 {
                local_66 = 0.45f;
            } else {
                let _e935 = cov;
                if (_e935 < 0.3f) {
                    local_65 = 0f;
                } else {
                    local_65 = 0.62f;
                }
                let _e941 = local_65;
                local_66 = _e941;
            }
            let _e943 = local_66;
            let _e946 = hue;
            if (((_e925 >= 0f) && (_e932 < _e943)) || (_e946 > 0.5f)) {
                {
                    let _e950 = yf;
                    let _e955 = d_15;
                    let _e962 = w_8;
                    let _e964 = bx(_e950, -0.02f, (0.27f + (0.05f * (_e955.x - 0.5f))), (0.012f + _e962));
                    let _e966 = fy;
                    let _e969 = m_8;
                    let _e971 = H_3;
                    let _e979 = b_15;
                    let _e981 = hue;
                    let _e986 = rev;
                    if _e986 {
                        local_67 = 1f;
                    } else {
                        local_67 = 0.35f;
                    }
                    let _e990 = local_67;
                    e_7 = (((_e964 * step(0f, _e966)) * step(_e969.y, (_e971 - 0.6f))) * mix(1f, smoothstep(0.34f, 0.48f, (_e979.x + (_e981 * 0.4f))), _e990));
                    let _e997 = S(0.6f, 0.58f, 0.55f);
                    let _e999 = wp;
                    let _e1000 = s_13;
                    let _e1001 = muro(_e997, 10i, _e999, _e1000);
                    let _e1002 = mugre;
                    fo = (_e1001 * _e1002);
                    let _e1005 = fo;
                    let _e1009 = S(0.38f, 0.2f, 0.12f);
                    let _e1012 = d_15;
                    fo = mix(_e1005, _e1009, vec3((smoothstep(0.6f, 0.72f, _e1012.z) * 0.55f)));
                    let _e1019 = pared_2;
                    let _e1020 = fo;
                    let _e1021 = e_7;
                    let _e1022 = rev;
                    if _e1022 {
                        local_68 = 0.55f;
                    } else {
                        local_68 = 0.85f;
                    }
                    let _e1026 = local_68;
                    let _e1028 = hue;
                    pared_2 = mix(_e1019, _e1020, vec3((_e1021 * mix(_e1026, 1f, _e1028))));
                }
            }
            let _e1033 = mu;
            if (_e1033 > 0i) {
                {
                    let _e1036 = L;
                    let _e1039 = vis;
                    T_1 = min(min((_e1036 - 1.2f), (_e1039 - 2f)), 10f);
                    let _e1047 = m_8;
                    let _e1049 = L;
                    let _e1053 = T_1;
                    let _e1057 = m_8;
                    let _e1059 = H_3;
                    let _e1062 = T_1;
                    let _e1067 = T_1;
                    q_15 = vec2<f32>((0.5f - ((_e1047.x - (_e1049 * 0.5f)) / _e1053)), (0.5f - ((_e1057.y - ((_e1059 - 0.9f) - (_e1062 * 0.5f))) / _e1067)));
                    let _e1072 = q_15;
                    let _e1076 = q_15;
                    let _e1081 = q_15;
                    let _e1086 = q_15;
                    if ((((_e1072.x > 0f) && (_e1076.x < 1f)) && (_e1081.y > 0f)) && (_e1086.y < 1f)) {
                        {
                            let _e1091 = mu;
                            let _e1097 = mu;
                            let _e1104 = q_15;
                            let _e1115 = gPx;
                            let _e1116 = T_1;
                            let _e1123 = gPx;
                            let _e1124 = T_1;
                            let _e1129 = textureSampleGrad(tx_tMur, SC, ((vec2<f32>(f32(((_e1091 - 1i) % 4i)), f32(((_e1097 - 1i) / 4i))) + clamp(_e1104, vec2(0.004f), vec2(0.996f))) / vec2<f32>(4f, 2f)), vec2<f32>(((_e1115 / _e1116) * 0.25f), 0f), vec2<f32>(0f, ((_e1123 / _e1124) * 0.5f)));
                            g_9 = _e1129;
                            let _e1131 = mu;
                            if (_e1131 < 6i) {
                                local_69 = 1f;
                            } else {
                                local_69 = 0f;
                            }
                            let _e1137 = local_69;
                            an = _e1137;
                            let _e1139 = g_9;
                            let _e1142 = lad;
                            let _e1149 = b_15;
                            let _e1153 = d_15;
                            let _e1160 = an;
                            ga = ((_e1139.w * (1f - _e1142)) * mix(0.94f, (0.8f * smoothstep(0.66f, 0.44f, ((_e1149.x * 0.5f) + (_e1153.y * 0.5f)))), _e1160));
                            let _e1164 = pared_2;
                            let _e1165 = g_9;
                            let _e1169 = mugre;
                            let _e1175 = an;
                            let _e1180 = pared_2;
                            let _e1189 = ga;
                            pared_2 = mix(_e1164, (((_e1165.xyz * (0.55f + (0.45f * _e1169))) * mix(1f, 0.86f, _e1175)) * (0.75f + ((0.25f * dot(_e1180, vec3(0.33f))) / 0.35f))), vec3(_e1189));
                        }
                    }
                }
            }
            let _e1192 = pared_2;
            let _e1197 = m_8;
            let _e1199 = cov;
            let _e1202 = a_25;
            let _e1211 = cov;
            pared_2 = (_e1192 * (1f - ((0.3f * smoothstep(1.6f, 0f, ((_e1197.y - _e1199) + (1.2f * (_e1202.x - 0.5f))))) * step(0.1f, _e1211))));
            let _e1216 = pared_2;
            let _e1219 = wp;
            let _e1223 = H_3;
            let _e1224 = m_8;
            let _e1229 = s_13;
            let _e1232 = chorro((_e1219 + vec2(7f)), ((_e1223 - _e1224.y) + 1f), (_e1229 + 4f));
            pared_2 = (_e1216 * (1f - (0.35f * _e1232)));
            let _e1236 = fRough;
            fRough = max(_e1236, 0.8f);
            let _e1239 = pared_2;
            return _e1239;
        }
    }
    let _e1240 = vE;
    ci = i32((_e1240.x + 0.5f));
    let _e1246 = vE;
    pi = i32((_e1246.y + 0.5f));
    let _e1252 = ci;
    let _e1256 = local_70[_e1252];
    let _e1257 = S_1(_e1256);
    cf_2 = _e1257;
    let _e1259 = pi;
    let _e1263 = local_71[_e1259];
    let _e1264 = S_1(_e1263);
    cp_2 = _e1264;
    let _e1266 = kind;
    if (_e1266 == 10i) {
        {
            let _e1269 = vB;
            ww = (_e1269.x * 0.02f);
            let _e1274 = vB;
            wh = (_e1274.y * 0.02f);
            let _e1279 = vB;
            sill = ((_e1279.z - 50f) * 0.02f);
            let _e1286 = m_8;
            let _e1288 = H_3;
            if (_e1286.y > (_e1288 + 0.02f)) {
                {
                    fRough = 0.92f;
                    let _e1293 = pared_2;
                    return (_e1293 * 0.95f);
                }
            }
            let _e1296 = ww;
            if (_e1296 < 0.05f) {
                let _e1299 = pared_2;
                return _e1299;
            }
            let _e1300 = m_8;
            let _e1302 = L;
            x_8 = (_e1300.x - (_e1302 * 0.5f));
            let _e1307 = m_8;
            let _e1309 = yb_1;
            y_7 = (_e1307.y - _e1309);
            let _e1312 = fl;
            let _e1314 = gS;
            let _e1317 = hh(_e1312, 1i, _e1314.x, 1i);
            a_26 = _e1317;
            let _e1322 = global.U_DE[5];
            let _e1325 = fl;
            let _e1327 = gS;
            let _e1330 = hh(_e1325, 1i, _e1327.x, 3i);
            let _e1334 = global.U_DE[6];
            let _e1339 = fl;
            let _e1341 = gS;
            let _e1344 = hh(_e1339, 1i, _e1341.x, 13i);
            lz = ((step((1f - _e1322.x), _e1330) * _e1334.x) * (0.55f + (0.6f * _e1344)));
            let _e1351 = gPx;
            far = smoothstep(0.3f, 1.1f, _e1351);
            let _e1354 = vC;
            cie = _e1354.x;
            let _e1357 = fl;
            let _e1359 = gS;
            let _e1362 = hh(_e1357, 1i, _e1359.x, 7i);
            pz = i32((_e1362 * 13.99f));
            let _e1367 = fg;
            puerta = ((_e1367 & 1i) != 0i);
            let _e1373 = cie;
            if (_e1373 > 0.5f) {
                let _e1376 = cie;
                local_74 = ((_e1376 - 1f) * 0.01f);
            } else {
                let _e1381 = a_26;
                if (_e1381 < 0.3f) {
                    local_73 = 0f;
                } else {
                    let _e1385 = a_26;
                    if (_e1385 < 0.42f) {
                        local_72 = 1f;
                    } else {
                        let _e1391 = a_26;
                        local_72 = (0.1f + (0.55f * fract((_e1391 * 17.3f))));
                    }
                    let _e1398 = local_72;
                    local_73 = _e1398;
                }
                let _e1400 = local_73;
                local_74 = _e1400;
            }
            let _e1402 = local_74;
            baja_2 = _e1402;
            {
                let _e1404 = fl;
                let _e1406 = gS;
                let _e1409 = hh(_e1404, 1i, _e1406.x, 14i);
                pq = _e1409;
                let _e1411 = lz;
                if (_e1411 > 0f) {
                    local_75 = 0.24f;
                } else {
                    local_75 = 0.46f;
                }
                let _e1417 = local_75;
                pl = _e1417;
                let _e1419 = pq;
                let _e1420 = pl;
                if (_e1419 < _e1420) {
                    let _e1422 = baja_2;
                    let _e1423 = pq;
                    let _e1424 = pq;
                    let _e1429 = global.U_DE[6];
                    let _e1432 = pq;
                    let _e1433 = pl;
                    if (_e1432 < (_e1433 * 0.62f)) {
                        local_76 = 1f;
                    } else {
                        local_76 = 0.75f;
                    }
                    let _e1440 = local_76;
                    baja_2 = max(_e1422, (smoothstep(_e1423, (_e1424 + 0.25f), _e1429.x) * _e1440));
                }
            }
            let _e1443 = ww;
            let _e1447 = sill;
            let _e1448 = ww;
            let _e1451 = sill;
            let _e1452 = wh;
            r_25 = vec4<f32>((-(_e1443) * 0.5f), _e1447, (_e1448 * 0.5f), (_e1451 + _e1452));
            let _e1457 = pz;
            let _e1462 = pz;
            if ((_e1462 % 2i) == 0i) {
                let _e1468 = pz;
                let _e1475 = local_77[(13i + (_e1468 / 2i))];
                local_79 = _e1475.x;
            } else {
                let _e1478 = pz;
                let _e1485 = local_78[(13i + (_e1478 / 2i))];
                local_79 = _e1485.y;
            }
            let _e1488 = local_79;
            let _e1489 = fl;
            let _e1491 = gS;
            let _e1494 = hh(_e1489, 1i, _e1491.x, 8i);
            rm_3 = vec4<f32>(f32((13i + (_e1457 / 2i))), _e1488, _e1494, 0f);
            let _e1498 = x_8;
            let _e1499 = y_7;
            let _e1501 = r_25;
            let _e1502 = w_8;
            let _e1503 = caja(vec2<f32>(_e1498, _e1499), _e1501, _e1502);
            let _e1504 = x_8;
            let _e1505 = y_7;
            let _e1507 = r_25;
            let _e1508 = fg;
            if ((_e1508 & 4i) != 0i) {
                local_81 = 2i;
            } else {
                let _e1514 = fg;
                if ((_e1514 & 64i) != 0i) {
                    local_80 = 1i;
                } else {
                    local_80 = 0i;
                }
                let _e1522 = local_80;
                local_81 = _e1522;
            }
            let _e1524 = local_81;
            let _e1525 = w_8;
            let _e1526 = boca(vec2<f32>(_e1504, _e1505), _e1507, _e1524, _e1525);
            in1_ = (_e1503 * _e1526);
            let _e1529 = fg;
            if ((_e1529 & 8i) != 0i) {
                {
                    let _e1534 = vE;
                    let _e1541 = vE;
                    h_8 = ((i32((_e1534.z + 0.5f)) * 256i) + i32((_e1541.w + 0.5f)));
                    let _e1548 = h_8;
                    let _e1555 = h_8;
                    let _e1564 = h_8;
                    let _e1571 = S_1(vec3<f32>((f32((_e1548 >> 11u)) / 31f), (f32(((_e1555 >> 5u) & 63i)) / 63f), (f32((_e1564 & 31i)) / 31f)));
                    let _e1572 = mugre;
                    trim = (_e1571 * _e1572);
                    let _e1574 = x_8;
                    let _e1575 = y_7;
                    let _e1577 = r_25;
                    let _e1580 = puerta;
                    if _e1580 {
                        local_82 = 0f;
                    } else {
                        local_82 = -0.1f;
                    }
                    let _e1585 = local_82;
                    let _e1590 = w_8;
                    let _e1591 = caja(vec2<f32>(_e1574, _e1575), (_e1577 + vec4<f32>(-0.15f, _e1585, 0.15f, 0.15f)), _e1590);
                    let _e1593 = in1_;
                    rec = (_e1591 * (1f - _e1593));
                    let _e1597 = pared_2;
                    let _e1598 = trim;
                    let _e1599 = rec;
                    pared_2 = mix(_e1597, _e1598, vec3((_e1599 * 0.95f)));
                    let _e1604 = fN;
                    let _e1606 = rec;
                    fN = (_e1604 * (1f - _e1606));
                }
            }
            let _e1609 = x_8;
            let _e1610 = r_25;
            let _e1614 = r_25;
            let _e1619 = w_8;
            let _e1621 = bx(_e1609, (_e1610.x - 0.04f), (_e1614.z + 0.04f), (0.03f + _e1619));
            let _e1622 = r_25;
            let _e1626 = r_25;
            let _e1630 = y_7;
            let _e1634 = r_25;
            let _e1638 = r_25;
            let _e1642 = y_7;
            let _e1646 = puerta;
            if _e1646 {
                local_83 = 0f;
            } else {
                local_83 = 1f;
            }
            let _e1650 = local_83;
            ll = (((_e1621 * smoothstep((_e1622.y - 1.1f), (_e1626.y - 0.05f), _e1630)) * (1f - smoothstep((_e1634.y - 0.06f), (_e1638.y - 0.05f), _e1642))) * _e1650);
            let _e1653 = pared_2;
            let _e1655 = ll;
            let _e1660 = n3_;
            pared_2 = (_e1653 * (1f - (_e1655 * (0.08f + (0.22f * smoothstep(0.42f, 0.66f, _e1660.x))))));
            let _e1668 = in1_;
            if (_e1668 > 0f) {
                {
                    let _e1671 = toma();
                    l0_ = _e1671;
                    let _e1673 = x_8;
                    let _e1674 = y_7;
                    let _e1676 = r_25;
                    let _e1677 = vB;
                    let _e1681 = fg;
                    if ((_e1681 & 8i) != 0i) {
                        let _e1686 = trim;
                        local_84 = (_e1686 * 0.92f);
                    } else {
                        let _e1689 = pared_2;
                        local_84 = _e1689;
                    }
                    let _e1691 = local_84;
                    let _e1692 = ww;
                    if (_e1692 > 2.3f) {
                        local_86 = 3i;
                    } else {
                        let _e1696 = ww;
                        if (_e1696 < 0.72f) {
                            local_85 = 1i;
                        } else {
                            local_85 = 2i;
                        }
                        let _e1702 = local_85;
                        local_86 = _e1702;
                    }
                    let _e1704 = local_86;
                    let _e1705 = cf_2;
                    let _e1706 = cp_2;
                    let _e1707 = baja_2;
                    let _e1708 = fl;
                    let _e1710 = gS;
                    let _e1713 = hh(_e1708, 1i, _e1710.x, 2i);
                    let _e1714 = cortina(_e1713);
                    let _e1715 = lz;
                    let _e1716 = rm_3;
                    let _e1718 = fg;
                    if ((_e1718 & 128i) != 0i) {
                        local_88 = 2f;
                    } else {
                        let _e1724 = fg;
                        if ((_e1724 & 16i) != 0i) {
                            local_87 = 1f;
                        } else {
                            local_87 = 0f;
                        }
                        let _e1732 = local_87;
                        local_88 = _e1732;
                    }
                    let _e1734 = local_88;
                    let _e1735 = puerta;
                    if _e1735 {
                        local_89 = 0.42f;
                    } else {
                        local_89 = 0f;
                    }
                    let _e1739 = local_89;
                    let _e1740 = ventana(vec2<f32>(_e1673, _e1674), _e1676, (_e1677.w * 0.005f), _e1691, _e1704, _e1705, _e1706, _e1707, _e1714, _e1715, _e1716, 0f, _e1734, _e1739);
                    v_8 = _e1740;
                    let _e1742 = l0_;
                    let _e1743 = in1_;
                    junta(_e1742, _e1743);
                    let _e1744 = pared_2;
                    let _e1745 = v_8;
                    let _e1749 = S(0.1f, 0.105f, 0.11f);
                    let _e1750 = cp_2;
                    let _e1752 = baja_2;
                    let _e1758 = far;
                    let _e1761 = in1_;
                    pared_2 = mix(_e1744, mix(_e1745, mix(_e1749, _e1750, vec3((step(0.3f, _e1752) * 0.7f))), vec3(_e1758)), vec3(_e1761));
                    let _e1764 = fGlow;
                    let _e1769 = lz;
                    let _e1771 = in1_;
                    let _e1775 = baja_2;
                    let _e1778 = far;
                    fGlow = mix(_e1764, (((vec3<f32>(1f, 0.68f, 0.38f) * _e1769) * _e1771) * mix(0.62f, 0.14f, _e1775)), vec3(_e1778));
                }
            }
            let _e1781 = pared_2;
            return _e1781;
        }
    }
    let _e1782 = kind;
    if (_e1782 == 0i) {
        {
            let _e1785 = vB;
            W_1 = (_e1785.x * 0.05f);
            let _e1790 = vB;
            gf_1 = (_e1790.y * 0.05f);
            let _e1795 = vB;
            ww_1 = (_e1795.z * 0.02f);
            let _e1800 = vB;
            wh_1 = (_e1800.w * 0.02f);
            let _e1805 = vC;
            sill_1 = ((_e1805.x - 50f) * 0.02f);
            let _e1812 = vC;
            rev_1 = (_e1812.y * 0.005f);
            let _e1817 = m_8;
            let _e1819 = H_3;
            if (_e1817.y > (_e1819 + 0.02f)) {
                {
                    fRough = 0.92f;
                    let _e1824 = pared_2;
                    return (_e1824 * 0.95f);
                }
            }
            let _e1828 = gf_1;
            if (_e1828 < 0.1f) {
                let _e1831 = fl;
                local_90 = f32(_e1831);
            } else {
                let _e1833 = fl;
                local_90 = (f32(_e1833) - 1f);
            }
            let _e1838 = local_90;
            F = max(1f, _e1838);
            let _e1841 = H_3;
            let _e1842 = gf_1;
            let _e1844 = F;
            fh_1 = ((_e1841 - _e1842) / _e1844);
            let _e1848 = L;
            let _e1849 = W_1;
            n_9 = max(1f, floor((_e1848 / _e1849)));
            let _e1854 = L;
            let _e1855 = n_9;
            cw = (_e1854 / _e1855);
            let _e1858 = m_8;
            let _e1860 = cw;
            cu = (_e1858.x / _e1860);
            let _e1863 = cu;
            let _e1866 = n_9;
            co = clamp(floor(_e1863), 0f, (_e1866 - 1f));
            let _e1871 = cu;
            let _e1872 = co;
            let _e1876 = cw;
            x_9 = (((_e1871 - _e1872) - 0.5f) * _e1876);
            let _e1879 = m_8;
            let _e1881 = gf_1;
            let _e1883 = fh_1;
            let _e1887 = F;
            f_9 = clamp(floor(((_e1879.y - _e1881) / _e1883)), 0f, (_e1887 - 1f));
            let _e1892 = m_8;
            let _e1894 = gf_1;
            let _e1896 = f_9;
            let _e1897 = fh_1;
            y_8 = ((_e1892.y - _e1894) - (_e1896 * _e1897));
            let _e1901 = co;
            c_23 = i32(_e1901);
            let _e1904 = f_9;
            fi_1 = i32(_e1904);
            let _e1907 = gS;
            q_16 = _e1907.x;
            let _e1910 = wh_1;
            let _e1911 = fh_1;
            let _e1912 = sill_1;
            wh_1 = min(_e1910, ((_e1911 - _e1912) - 0.28f));
            let _e1917 = ww_1;
            let _e1918 = cw;
            let _e1919 = pat;
            if (_e1919 == 9i) {
                local_91 = 0.1f;
            } else {
                local_91 = 0.34f;
            }
            let _e1925 = local_91;
            ww_1 = min(_e1917, (_e1918 - _e1925));
            let _e1928 = pat;
            let _e1931 = c_23;
            let _e1932 = n_9;
            let _e1934 = pat;
            let _e1935 = columna(_e1931, i32(_e1932), _e1934);
            terr = ((_e1928 > 0i) && _e1935);
            let _e1938 = fg;
            vol = ((_e1938 & 128i) != 0i);
            let _e1946 = gPx;
            far_1 = smoothstep(0.3f, 1.1f, _e1946);
            let _e1949 = fg;
            if ((_e1949 & 2i) != 0i) {
                {
                    let _e1954 = y_8;
                    let _e1958 = w_8;
                    let _e1959 = bx(_e1954, -0.01f, 0.24f, _e1958);
                    let _e1961 = f_9;
                    let _e1962 = gf_1;
                    if (_e1962 > 0.1f) {
                        local_92 = 1f;
                    } else {
                        local_92 = 0f;
                    }
                    let _e1968 = local_92;
                    b_16 = (_e1959 * step(0.5f, (_e1961 + _e1968)));
                    let _e1973 = fg;
                    let _e1978 = mk;
                    let _e1981 = mk;
                    if (((_e1973 & 64i) != 0i) || ((_e1978 > 1i) && (_e1981 < 6i))) {
                        let _e1989 = S(0.76f, 0.72f, 0.65f);
                        let _e1990 = mugre;
                        local_93 = (_e1989 * _e1990);
                    } else {
                        let _e1992 = pared_2;
                        local_93 = (_e1992 * 0.86f);
                    }
                    let _e1996 = local_93;
                    bc = _e1996;
                    let _e1998 = pared_2;
                    let _e1999 = bc;
                    let _e2000 = b_16;
                    pared_2 = mix(_e1998, _e1999, vec3(_e2000));
                    let _e2003 = fN;
                    let _e2005 = b_16;
                    fN = (_e2003 * (1f - _e2005));
                }
            }
            let _e2008 = ww_1;
            let _e2011 = L;
            if ((_e2008 < 0.2f) || (_e2011 < 1.3f)) {
                let _e2015 = pared_2;
                return _e2015;
            }
            let _e2016 = c_23;
            let _e2017 = fi_1;
            let _e2018 = q_16;
            let _e2020 = hh(_e2016, _e2017, _e2018, 3i);
            lz_1 = _e2020;
            let _e2025 = global.U_DE[5];
            let _e2028 = lz_1;
            let _e2032 = global.U_DE[6];
            let _e2037 = c_23;
            let _e2038 = fi_1;
            let _e2039 = q_16;
            let _e2041 = hh(_e2037, _e2038, _e2039, 13i);
            lz_1 = ((step((1f - _e2025.x), _e2028) * _e2032.x) * (0.55f + (0.6f * _e2041)));
            let _e2045 = c_23;
            let _e2046 = fi_1;
            let _e2047 = q_16;
            let _e2049 = hh(_e2045, _e2046, _e2047, 2i);
            let _e2050 = cortina(_e2049);
            cort_2 = _e2050;
            let _e2052 = c_23;
            let _e2053 = fi_1;
            let _e2054 = q_16;
            let _e2056 = hh(_e2052, _e2053, _e2054, 1i);
            a_27 = _e2056;
            let _e2058 = a_27;
            if (_e2058 < 0.26f) {
                local_96 = 0f;
            } else {
                let _e2062 = a_27;
                if (_e2062 < 0.4f) {
                    local_95 = 1f;
                } else {
                    let _e2066 = a_27;
                    if (_e2066 < 0.52f) {
                        local_94 = 0.88f;
                    } else {
                        let _e2072 = a_27;
                        local_94 = (0.1f + (0.55f * fract((_e2072 * 17.3f))));
                    }
                    let _e2079 = local_94;
                    local_95 = _e2079;
                }
                let _e2081 = local_95;
                local_96 = _e2081;
            }
            let _e2083 = local_96;
            baja_3 = _e2083;
            {
                let _e2085 = c_23;
                let _e2086 = fi_1;
                let _e2087 = q_16;
                let _e2089 = hh(_e2085, _e2086, _e2087, 14i);
                pq_1 = _e2089;
                let _e2091 = lz_1;
                if (_e2091 > 0f) {
                    local_97 = 0.24f;
                } else {
                    local_97 = 0.46f;
                }
                let _e2097 = local_97;
                pl_1 = _e2097;
                let _e2099 = pq_1;
                let _e2100 = pl_1;
                if (_e2099 < _e2100) {
                    let _e2102 = baja_3;
                    let _e2103 = pq_1;
                    let _e2104 = pq_1;
                    let _e2109 = global.U_DE[6];
                    let _e2112 = pq_1;
                    let _e2113 = pl_1;
                    if (_e2112 < (_e2113 * 0.62f)) {
                        local_98 = 1f;
                    } else {
                        local_98 = 0.75f;
                    }
                    let _e2120 = local_98;
                    baja_3 = max(_e2102, (smoothstep(_e2103, (_e2104 + 0.25f), _e2109.x) * _e2120));
                }
            }
            let _e2123 = c_23;
            let _e2124 = fi_1;
            let _e2125 = q_16;
            let _e2127 = hh(_e2123, _e2124, _e2125, 7i);
            pz_1 = i32((_e2127 * 13.99f));
            let _e2133 = pz_1;
            cap = f32((13i + (_e2133 / 2i)));
            let _e2139 = cap;
            let _e2140 = pz_1;
            if ((_e2140 % 2i) == 0i) {
                let _e2146 = pz_1;
                let _e2153 = local_99[(13i + (_e2146 / 2i))];
                local_101 = _e2153.x;
            } else {
                let _e2156 = pz_1;
                let _e2163 = local_100[(13i + (_e2156 / 2i))];
                local_101 = _e2163.y;
            }
            let _e2166 = local_101;
            let _e2167 = c_23;
            let _e2168 = fi_1;
            let _e2169 = q_16;
            let _e2171 = hh(_e2167, _e2168, _e2169, 8i);
            rm_4 = vec4<f32>(_e2139, _e2166, _e2171, 0f);
            let _e2175 = fg;
            puerta_1 = ((_e2175 & 1i) != 0i);
            let _e2181 = ww_1;
            if (_e2181 > 2.3f) {
                local_102 = 3i;
            } else {
                local_102 = 2i;
            }
            let _e2187 = local_102;
            hojas_2 = _e2187;
            let _e2189 = puerta_1;
            if _e2189 {
                local_103 = 0.42f;
            } else {
                local_103 = 0f;
            }
            let _e2193 = local_103;
            zoc_2 = _e2193;
            let _e2195 = fg;
            if ((_e2195 & 16i) != 0i) {
                local_104 = 1f;
            } else {
                local_104 = 0f;
            }
            let _e2203 = local_104;
            cu4_ = _e2203;
            let _e2205 = ww_1;
            let _e2209 = sill_1;
            let _e2210 = ww_1;
            let _e2213 = sill_1;
            let _e2214 = wh_1;
            r_26 = vec4<f32>((-(_e2205) * 0.5f), _e2209, (_e2210 * 0.5f), (_e2213 + _e2214));
            let _e2218 = terr;
            let _e2219 = vol;
            if (_e2218 && _e2219) {
                {
                    r_26.y = 0.04f;
                    let _e2225 = fh_1;
                    r_26.w = min(2.25f, (_e2225 - 0.3f));
                    let _e2231 = ww_1;
                    r_26.x = -(max(0.75f, (_e2231 * 0.5f)));
                    let _e2237 = r_26;
                    r_26.z = -(_e2237.x);
                    zoc_2 = 0f;
                    hojas_2 = 2i;
                }
            }
            let _e2242 = fg;
            if ((_e2242 & 4i) != 0i) {
                {
                    baja_3 = 0f;
                    cort_2 = 0i;
                    hojas_2 = 2i;
                }
            }
            let _e2250 = pat;
            if (_e2250 == 8i) {
                {
                    baja_3 = 0f;
                    cort_2 = 0i;
                    hojas_2 = 3i;
                    cu4_ = 0f;
                    let _e2258 = ws;
                    let _e2259 = sd;
                    let _e2262 = hh(_e2258, _e2259, 5i, 5i);
                    if (_e2262 < 0.5f) {
                        local_105 = 5f;
                    } else {
                        local_105 = 12f;
                    }
                    let _e2268 = local_105;
                    rm_4.x = _e2268;
                    let _e2270 = rm_4;
                    let _e2276 = local_106[i32(_e2270.x)];
                    rm_4.y = _e2276.x;
                    let _e2278 = lz_1;
                    lz_1 = (_e2278 * 0.6f);
                }
            }
            let _e2281 = pat;
            if (_e2281 == 9i) {
                {
                    baja_3 = 0f;
                    hojas_2 = 1i;
                    let _e2286 = cort_2;
                    if (_e2286 == 4i) {
                        local_107 = 0i;
                    } else {
                        let _e2290 = cort_2;
                        local_107 = _e2290;
                    }
                    let _e2292 = local_107;
                    cort_2 = _e2292;
                    let _e2293 = fg;
                    if ((_e2293 & 32i) != 0i) {
                        local_108 = 0f;
                    } else {
                        local_108 = 1f;
                    }
                    let _e2301 = local_108;
                    cu4_ = _e2301;
                }
            }
            let _e2305 = S(0.1f, 0.105f, 0.11f);
            let _e2306 = cp_2;
            let _e2308 = baja_3;
            med = mix(_e2305, _e2306, vec3((step(0.3f, _e2308) * 0.7f)));
            let _e2315 = terr;
            let _e2316 = vol;
            if (_e2315 && !(_e2316)) {
                {
                    let _e2319 = cw;
                    let _e2326 = cw;
                    let _e2331 = fh_1;
                    t_11 = vec4<f32>(((-(_e2319) * 0.5f) + 0.13f), 0f, ((_e2326 * 0.5f) - 0.13f), (_e2331 - 0.26f));
                    let _e2336 = x_9;
                    let _e2337 = y_8;
                    let _e2339 = t_11;
                    let _e2340 = w_8;
                    let _e2341 = caja(vec2<f32>(_e2336, _e2337), _e2339, _e2340);
                    in1_1 = _e2341;
                    let _e2343 = fg;
                    bar = ((_e2343 & 32i) != 0i);
                    let _e2351 = c_23;
                    let _e2352 = fi_1;
                    let _e2353 = q_16;
                    let _e2355 = hh(_e2351, _e2352, _e2353, 6i);
                    cer_1 = _e2355;
                    let _e2357 = fg;
                    if ((_e2357 & 64i) != 0i) {
                        let _e2365 = S(0.84f, 0.81f, 0.74f);
                        let _e2366 = mugre;
                        local_109 = (_e2365 * _e2366);
                    } else {
                        let _e2368 = pared_2;
                        local_109 = _e2368;
                    }
                    let _e2370 = local_109;
                    pc = _e2370;
                    let _e2372 = toma();
                    l0_1 = _e2372;
                    let _e2374 = cer_1;
                    if (_e2374 < 0.24f) {
                        {
                            let _e2377 = an_1;
                            let _e2378 = w_8;
                            let _e2380 = an_1;
                            let _e2381 = w_8;
                            let _e2383 = y_8;
                            a1_ = smoothstep((_e2377 - _e2378), (_e2380 + _e2381), _e2383);
                            let _e2386 = x_9;
                            let _e2387 = y_8;
                            let _e2389 = t_11;
                            let _e2391 = an_1;
                            let _e2392 = t_11;
                            let _e2394 = t_11;
                            let _e2398 = pc;
                            let _e2399 = cw;
                            if (_e2399 > 3f) {
                                local_110 = 4i;
                            } else {
                                local_110 = 3i;
                            }
                            let _e2405 = local_110;
                            let _e2406 = cer_1;
                            if (_e2406 < 0.17f) {
                                let _e2413 = vec3<f32>(0.9f, 0.89f, 0.86f);
                                let _e2459 = S_1(_e2413);
                                local_111 = _e2459;
                            } else {
                                let _e2472 = vec3<f32>(0.2f, 0.21f, 0.23f);
                                let _e2510 = S_1(_e2472);
                                local_111 = _e2510;
                            }
                            let _e2512 = local_111;
                            let _e2513 = cp_2;
                            let _e2514 = baja_3;
                            let _e2518 = cer_1;
                            let _e2521 = cer_1;
                            let _e2528 = cort_2;
                            if (_e2528 == 0i) {
                                local_112 = 2i;
                            } else {
                                let _e2532 = cort_2;
                                local_112 = _e2532;
                            }
                            let _e2534 = local_112;
                            let _e2535 = lz_1;
                            let _e2536 = rm_4;
                            let _e2540 = ventana(vec2<f32>(_e2386, _e2387), vec4<f32>(_e2389.x, _e2391, _e2392.z, _e2394.w), 0.07f, _e2398, _e2405, _e2512, _e2513, ((_e2514 * 0.6f) * step(0.5f, ((_e2518 * 8f) - floor((_e2521 * 8f))))), _e2534, _e2535, _e2536, 0f, 0f, 0f);
                            v_9 = _e2540;
                            let _e2542 = l0_1;
                            let _e2543 = in1_1;
                            let _e2544 = a1_;
                            junta(_e2542, (_e2543 * _e2544));
                            let _e2546 = pared_2;
                            let _e2547 = pc;
                            let _e2550 = y_8;
                            let _e2551 = an_1;
                            let _e2554 = an_1;
                            let _e2555 = w_8;
                            let _e2556 = bx(_e2550, (_e2551 - 0.05f), _e2554, _e2555);
                            let _e2560 = v_9;
                            let _e2561 = a1_;
                            let _e2564 = in1_1;
                            return mix(_e2546, mix((_e2547 * (1f - (0.25f * _e2556))), _e2560, vec3(_e2561)), vec3(_e2564));
                        }
                    }
                    let _e2567 = bar;
                    if _e2567 {
                        let _e2571 = w_8;
                        let _e2576 = w_8;
                        let _e2578 = x_9;
                        let _e2591 = gPx;
                        local_113 = (1f - (((1f - smoothstep((0.007f + (_e2571 * 0.5f)), (0.012f + _e2576), (abs((fract((_e2578 / 0.115f)) - 0.5f)) * 0.115f))) * smoothstep(0.05f, 0.02f, _e2591)) * 0.999f));
                    } else {
                        local_113 = 0f;
                    }
                    let _e2599 = local_113;
                    bars = _e2599;
                    let _e2601 = bar;
                    if _e2601 {
                        let _e2603 = bars;
                        let _e2605 = y_8;
                        let _e2606 = an_1;
                        let _e2609 = an_1;
                        let _e2610 = w_8;
                        let _e2611 = bx(_e2605, (_e2606 - 0.05f), _e2609, _e2610);
                        let _e2612 = y_8;
                        let _e2615 = w_8;
                        let _e2616 = bx(_e2612, 0.05f, 0.09f, _e2615);
                        local_114 = max((1f - _e2603), max(_e2611, _e2616));
                    } else {
                        local_114 = 1f;
                    }
                    let _e2621 = local_114;
                    sol = _e2621;
                    let _e2623 = bar;
                    let _e2624 = gPx;
                    if (_e2623 && (_e2624 > 0.035f)) {
                        let _e2628 = sol;
                        sol = max((_e2628 * 0.4f), 0.22f);
                    }
                    let _e2633 = sol;
                    let _e2635 = an_1;
                    let _e2636 = w_8;
                    let _e2638 = an_1;
                    let _e2639 = w_8;
                    let _e2641 = y_8;
                    sol = (_e2633 * (1f - smoothstep((_e2635 - _e2636), (_e2638 + _e2639), _e2641)));
                    let _e2645 = t_11;
                    t2_ = _e2645;
                    let _e2647 = bar;
                    if !(_e2647) {
                        let _e2650 = an_1;
                        t2_.y = _e2650;
                    }
                    let _e2653 = D;
                    let _e2654 = x_9;
                    let _e2655 = y_8;
                    let _e2657 = t_11;
                    let _e2658 = jamba(vec2<f32>(_e2654, _e2655), _e2657);
                    z_8 = min(_e2653, _e2658);
                    let _e2661 = x_9;
                    let _e2662 = y_8;
                    let _e2664 = gDp;
                    let _e2665 = z_8;
                    b_17 = (vec2<f32>(_e2661, _e2662) + (_e2664 * _e2665));
                    let _e2669 = D;
                    let _e2672 = z_8;
                    fondo = step((_e2669 - 0.001f), _e2672);
                    let _e2675 = fondo;
                    if (_e2675 > 0.5f) {
                        let _e2678 = vNw;
                        local_115 = _e2678;
                    } else {
                        let _e2679 = x_9;
                        let _e2680 = y_8;
                        let _e2682 = t_11;
                        let _e2683 = nJamba(vec2<f32>(_e2679, _e2680), _e2682);
                        local_115 = _e2683;
                    }
                    let _e2685 = local_115;
                    n_10 = _e2685;
                    let _e2687 = base;
                    let _e2691 = S(0.86f, 0.83f, 0.76f);
                    let _e2697 = n1_;
                    cl = (mix(_e2687, _e2691, vec3(0.35f)) * (0.85f + (0.2f * _e2697.y)));
                    let _e2703 = n_10;
                    if (_e2703.y > 0.5f) {
                        let _e2710 = S(0.52f, 0.42f, 0.34f);
                        cl = _e2710;
                    }
                    let _e2711 = n_10;
                    if (_e2711.y < -0.5f) {
                        let _e2719 = S(0.82f, 0.8f, 0.75f);
                        cl = _e2719;
                    }
                    let _e2720 = b_17;
                    let _e2721 = t2_;
                    let _e2722 = z_8;
                    let _e2723 = solHueco(_e2720, _e2721, _e2722);
                    so = _e2723;
                    fRough = 0.9f;
                    let _e2726 = n_10;
                    gN = _e2726;
                    let _e2727 = so;
                    fSun = _e2727;
                    let _e2730 = z_8;
                    let _e2731 = D;
                    fSky = mix(0.66f, 0.4f, (_e2730 / _e2731));
                    fGlow = vec3(0f);
                    fN = vec2(0f);
                    let _e2738 = cl;
                    col_1 = _e2738;
                    let _e2740 = fondo;
                    if (_e2740 > 0.5f) {
                        {
                            let _e2743 = c_23;
                            let _e2745 = q_16;
                            let _e2747 = hh(_e2743, 1i, _e2745, 9i);
                            ox = ((_e2747 - 0.5f) * 0.5f);
                            let _e2753 = ox;
                            let _e2757 = ox;
                            d_16 = vec4<f32>((_e2753 - 0.85f), 0.03f, (_e2757 + 0.85f), 2.12f);
                            let _e2763 = b_17;
                            let _e2764 = d_16;
                            let _e2765 = w_8;
                            let _e2766 = caja(_e2763, _e2764, _e2765);
                            id = _e2766;
                            let _e2768 = id;
                            if (_e2768 > 0f) {
                                {
                                    let _e2771 = b_17;
                                    let _e2772 = d_16;
                                    let _e2774 = cl;
                                    let _e2776 = cf_2;
                                    let _e2777 = cp_2;
                                    let _e2778 = baja_3;
                                    let _e2781 = cort_2;
                                    let _e2782 = lz_1;
                                    let _e2783 = rm_4;
                                    let _e2787 = ventana(_e2771, _e2772, 0.05f, _e2774, 2i, _e2776, _e2777, (_e2778 * 0.7f), _e2781, _e2782, _e2783, 0f, 0f, 0f);
                                    v_10 = _e2787;
                                    let _e2789 = fSun;
                                    let _e2790 = so;
                                    fSun = (_e2789 * _e2790);
                                    let _e2792 = fSky;
                                    fSky = (_e2792 * 0.55f);
                                    let _e2795 = cl;
                                    let _e2796 = v_10;
                                    let _e2798 = id;
                                    col_1 = mix(_e2795, _e2796, vec3(step(0.5f, _e2798)));
                                }
                            }
                        }
                    }
                    let _e2802 = fGlow;
                    let _e2803 = lz_1;
                    let _e2804 = cl;
                    let _e2814 = z_8;
                    let _e2815 = D;
                    fGlow = (_e2802 + ((((_e2803 * _e2804) * vec3<f32>(1f, 0.7f, 0.4f)) * 0.1f) * (1f - ((_e2814 / _e2815) * 0.4f))));
                    let _e2822 = sol;
                    if (_e2822 > 0f) {
                        {
                            let _e2825 = bar;
                            if _e2825 {
                                let _e2829 = S(0.1f, 0.1f, 0.11f);
                                let _e2830 = cf_2;
                                local_116 = mix(_e2829, _e2830, vec3(0.4f));
                            } else {
                                let _e2834 = pc;
                                let _e2837 = y_8;
                                let _e2838 = an_1;
                                let _e2841 = an_1;
                                let _e2844 = w_8;
                                let _e2845 = bx(_e2837, (_e2838 - 0.1f), (_e2841 - 0.03f), _e2844);
                                local_116 = (_e2834 * (1f - (0.14f * _e2845)));
                            }
                            let _e2850 = local_116;
                            bc_1 = _e2850;
                            let _e2852 = col_1;
                            let _e2853 = bc_1;
                            let _e2854 = sol;
                            col_1 = mix(_e2852, _e2853, vec3(_e2854));
                            let _e2857 = fSun;
                            let _e2859 = sol;
                            fSun = mix(_e2857, 1f, _e2859);
                            let _e2861 = fSky;
                            let _e2863 = sol;
                            fSky = mix(_e2861, 1f, _e2863);
                            let _e2865 = fGlass;
                            let _e2867 = sol;
                            fGlass = (_e2865 * (1f - _e2867));
                            let _e2870 = fGlow;
                            let _e2872 = sol;
                            fGlow = (_e2870 * (1f - _e2872));
                            let _e2875 = sol;
                            if (_e2875 > 0.5f) {
                                let _e2878 = vNw;
                                gN = _e2878;
                            }
                        }
                    }
                    let _e2879 = l0_1;
                    let _e2880 = in1_1;
                    junta(_e2879, _e2880);
                    let _e2881 = pared_2;
                    let _e2882 = col_1;
                    let _e2883 = in1_1;
                    col_1 = mix(_e2881, _e2882, vec3(_e2883));
                    let _e2886 = col_1;
                    let _e2887 = pared_2;
                    let _e2888 = pc;
                    let _e2891 = base;
                    let _e2897 = in1_1;
                    let _e2900 = far_1;
                    return mix(_e2886, mix(_e2887, mix((_e2888 * 0.8f), (_e2891 * 0.16f), vec3(0.55f)), vec3(_e2897)), vec3((_e2900 * 0.8f)));
                }
            }
            let _e2905 = x_9;
            let _e2906 = y_8;
            let _e2908 = r_26;
            let _e2909 = w_8;
            let _e2910 = caja(vec2<f32>(_e2905, _e2906), _e2908, _e2909);
            in1_2 = _e2910;
            let _e2912 = fg;
            if ((_e2912 & 4i) != 0i) {
                {
                    let _e2917 = ww_1;
                    R = (_e2917 * 0.5f);
                    let _e2921 = r_26;
                    let _e2923 = R;
                    yc = (_e2921.w - _e2923);
                    let _e2926 = in1_2;
                    let _e2928 = R;
                    let _e2929 = w_8;
                    let _e2931 = R;
                    let _e2932 = w_8;
                    let _e2934 = x_9;
                    let _e2936 = y_8;
                    let _e2937 = yc;
                    in1_2 = (_e2926 * (1f - smoothstep((_e2928 - _e2929), (_e2931 + _e2932), length(vec2<f32>(_e2934, max(0f, (_e2936 - _e2937)))))));
                }
            }
            let _e2945 = fg;
            if ((_e2945 & 8i) != 0i) {
                let _e2950 = x_9;
                let _e2951 = y_8;
                let _e2953 = r_26;
                let _e2962 = w_8;
                let _e2963 = caja(vec2<f32>(_e2950, _e2951), (_e2953 + vec4<f32>(-0.14f, -0.05f, 0.14f, 0.17f)), _e2962);
                let _e2965 = in1_2;
                local_117 = (_e2963 * (1f - _e2965));
            } else {
                local_117 = 0f;
            }
            let _e2970 = local_117;
            rec_1 = _e2970;
            let _e2972 = pared_2;
            let _e2973 = trim;
            let _e2974 = rec_1;
            pared_2 = mix(_e2972, _e2973, vec3((_e2974 * 0.9f)));
            let _e2979 = fN;
            let _e2981 = rec_1;
            fN = (_e2979 * (1f - _e2981));
            let _e2984 = x_9;
            let _e2985 = r_26;
            let _e2989 = r_26;
            let _e2994 = w_8;
            let _e2996 = bx(_e2984, (_e2985.x - 0.04f), (_e2989.z + 0.04f), (0.03f + _e2994));
            let _e2997 = r_26;
            let _e3001 = r_26;
            let _e3005 = y_8;
            let _e3009 = r_26;
            let _e3013 = r_26;
            let _e3017 = y_8;
            let _e3021 = puerta_1;
            if _e3021 {
                local_118 = 0f;
            } else {
                local_118 = 1f;
            }
            let _e3025 = local_118;
            ll_1 = (((_e2996 * smoothstep((_e2997.y - 1.1f), (_e3001.y - 0.05f), _e3005)) * (1f - smoothstep((_e3009.y - 0.06f), (_e3013.y - 0.05f), _e3017))) * _e3025);
            let _e3028 = pared_2;
            let _e3030 = ll_1;
            let _e3035 = n3_;
            pared_2 = (_e3028 * (1f - (_e3030 * (0.1f + (0.3f * smoothstep(0.42f, 0.66f, _e3035.x))))));
            let _e3043 = pat;
            let _e3046 = in1_2;
            if ((_e3043 == 9i) && (_e3046 < 1f)) {
                {
                    let _e3050 = y_8;
                    let _e3051 = r_26;
                    if (_e3050 < _e3051.y) {
                        local_119 = 1f;
                    } else {
                        local_119 = 0f;
                    }
                    let _e3057 = local_119;
                    ab = _e3057;
                    let _e3059 = r_26;
                    let _e3064 = r_26;
                    let _e3068 = r_26;
                    pn = vec4<f32>((_e3059.x + 0.03f), 0.1f, (_e3064.z - 0.03f), (_e3068.y - 0.09f));
                    let _e3074 = x_9;
                    let _e3075 = y_8;
                    let _e3077 = pn;
                    let _e3080 = pn;
                    let _e3082 = x_9;
                    let _e3083 = y_8;
                    e_8 = min((vec2<f32>(_e3074, _e3075) - _e3077.xy), (_e3080.zw - vec2<f32>(_e3082, _e3083)));
                    let _e3088 = e_8;
                    let _e3090 = e_8;
                    ee = min(_e3088.x, _e3090.y);
                    let _e3094 = ab;
                    let _e3098 = w_8;
                    let _e3100 = ee;
                    let _e3105 = ab;
                    let _e3111 = w_8;
                    let _e3113 = ee;
                    pm = ((_e3094 * (1f - smoothstep(0f, (0.012f + _e3098), abs(_e3100)))) + ((_e3105 * 0.5f) * (1f - smoothstep(0f, (0.012f + _e3111), abs((_e3113 - 0.045f))))));
                    let _e3122 = pared_2;
                    let _e3125 = pm;
                    pared_2 = (_e3122 * (1f - (0.5f * min(_e3125, 1f))));
                    let _e3131 = ab;
                    let _e3134 = ee;
                    let _e3138 = ee;
                    if (((_e3131 > 0.5f) && (_e3134 > 0f)) && (_e3138 < 0.045f)) {
                        let _e3142 = fN;
                        let _e3143 = e_8;
                        let _e3145 = e_8;
                        if (_e3143.x < _e3145.y) {
                            let _e3148 = x_9;
                            if (_e3148 < 0f) {
                                local_120 = -0.5f;
                            } else {
                                local_120 = 0.5f;
                            }
                            let _e3155 = local_120;
                            local_122 = vec2<f32>(_e3155, 0f);
                        } else {
                            let _e3159 = y_8;
                            if (_e3159 < 0.4f) {
                                local_121 = -0.5f;
                            } else {
                                local_121 = 0.5f;
                            }
                            let _e3166 = local_121;
                            local_122 = vec2<f32>(0f, _e3166);
                        }
                        let _e3169 = local_122;
                        fN = (_e3142 + _e3169);
                    }
                    let _e3171 = y_8;
                    let _e3172 = r_26;
                    let _e3176 = r_26;
                    let _e3180 = w_8;
                    let _e3181 = bx(_e3171, (_e3172.w + 0.1f), (_e3176.w + 0.16f), _e3180);
                    ce_3 = _e3181;
                    let _e3183 = pared_2;
                    let _e3186 = ce_3;
                    let _e3190 = y_8;
                    let _e3191 = r_26;
                    let _e3195 = r_26;
                    let _e3199 = w_8;
                    let _e3200 = bx(_e3190, (_e3191.w + 0.06f), (_e3195.w + 0.1f), _e3199);
                    pared_2 = (_e3183 * ((1f + (0.25f * _e3186)) - (0.35f * _e3200)));
                }
            }
            let _e3204 = in1_2;
            if (_e3204 > 0f) {
                {
                    let _e3207 = toma();
                    l0_2 = _e3207;
                    let _e3209 = x_9;
                    let _e3210 = y_8;
                    let _e3212 = r_26;
                    let _e3213 = rev_1;
                    let _e3214 = fg;
                    if ((_e3214 & 8i) != 0i) {
                        let _e3219 = trim;
                        local_123 = (_e3219 * 0.92f);
                    } else {
                        let _e3222 = pared_2;
                        local_123 = _e3222;
                    }
                    let _e3224 = local_123;
                    let _e3225 = hojas_2;
                    let _e3226 = cf_2;
                    let _e3227 = cp_2;
                    let _e3228 = baja_3;
                    let _e3229 = cort_2;
                    let _e3230 = lz_1;
                    let _e3231 = rm_4;
                    let _e3233 = cu4_;
                    let _e3234 = zoc_2;
                    let _e3235 = ventana(vec2<f32>(_e3209, _e3210), _e3212, _e3213, _e3224, _e3225, _e3226, _e3227, _e3228, _e3229, _e3230, _e3231, 0f, _e3233, _e3234);
                    v_11 = _e3235;
                    let _e3237 = l0_2;
                    let _e3238 = in1_2;
                    junta(_e3237, _e3238);
                    let _e3239 = ww_1;
                    let _e3240 = wh_1;
                    let _e3242 = cw;
                    let _e3243 = fh_1;
                    cov_1 = clamp(((_e3239 * _e3240) / (_e3242 * _e3243)), 0f, 0.85f);
                    let _e3250 = pared_2;
                    let _e3251 = v_11;
                    let _e3252 = med;
                    let _e3253 = far_1;
                    let _e3256 = in1_2;
                    pared_2 = mix(_e3250, mix(_e3251, _e3252, vec3(_e3253)), vec3(_e3256));
                }
            }
            let _e3259 = far_1;
            if (_e3259 > 0f) {
                {
                    let _e3262 = ww_1;
                    let _e3263 = wh_1;
                    let _e3265 = cw;
                    let _e3266 = fh_1;
                    cov_2 = clamp(((_e3262 * _e3263) / (_e3265 * _e3266)), 0f, 0.85f);
                    let _e3273 = pared_2;
                    let _e3274 = base;
                    let _e3275 = mugre;
                    let _e3277 = med;
                    let _e3278 = cov_2;
                    let _e3281 = far_1;
                    pared_2 = mix(_e3273, mix((_e3274 * _e3275), _e3277, vec3(_e3278)), vec3((_e3281 * 0.85f)));
                    let _e3286 = fGlow;
                    let _e3291 = lz_1;
                    let _e3293 = cov_2;
                    let _e3297 = far_1;
                    fGlow = mix(_e3286, (((vec3<f32>(1f, 0.68f, 0.38f) * _e3291) * _e3293) * 0.85f), vec3(_e3297));
                }
            }
            let _e3300 = pared_2;
            return _e3300;
        }
    }
    let _e3301 = L;
    bw_2 = _e3301;
    let _e3303 = m_8;
    let _e3305 = bw_2;
    x_10 = (_e3303.x - (_e3305 * 0.5f));
    let _e3310 = m_8;
    y_9 = _e3310.y;
    let _e3313 = x_10;
    let _e3314 = y_9;
    p_26 = vec2<f32>(_e3313, _e3314);
    let _e3317 = sd;
    let _e3320 = ws;
    q_17 = ((_e3317 * 256i) + _e3320);
    let _e3323 = vC;
    zx = i32((_e3323.x + 0.5f));
    let _e3329 = zx;
    sub = (_e3329 & 3i);
    let _e3333 = vB;
    top = (_e3333.w * 0.02f);
    let _e3338 = vB;
    zo = (_e3338.z * 0.01f);
    let _e3343 = vC;
    rev_2 = (_e3343.y * 0.005f);
    let _e3348 = vB;
    let _e3350 = vB;
    let _e3352 = vC;
    let _e3358 = S_1((vec3<f32>(_e3348.x, _e3350.y, _e3352.w) / vec3(255f)));
    zc = _e3358;
    let _e3360 = kind;
    let _e3363 = kind;
    let _e3367 = kind;
    let _e3371 = kind;
    if ((((_e3360 != 6i) && (_e3363 != 7i)) && (_e3367 != 8i)) && (_e3371 != 2i)) {
        {
            let _e3375 = mk;
            if (_e3375 == 9i) {
                local_126 = 1.05f;
            } else {
                let _e3379 = mk;
                let _e3382 = mk;
                let _e3386 = mk;
                if (((_e3379 == 5i) || (_e3382 < 2i)) || (_e3386 == 11i)) {
                    local_125 = 0.72f;
                } else {
                    let _e3391 = mk;
                    if (_e3391 == 14i) {
                        local_124 = 0f;
                    } else {
                        local_124 = 0f;
                    }
                    let _e3397 = local_124;
                    local_125 = _e3397;
                }
                let _e3399 = local_125;
                local_126 = _e3399;
            }
            let _e3401 = local_126;
            zh = _e3401;
            {
                let _e3405 = kind;
                let _e3408 = kind;
                if ((_e3405 == 4i) || (_e3408 == 8i)) {
                    let _e3412 = vE;
                    local_127 = _e3412.w;
                } else {
                    let _e3414 = vE;
                    local_127 = _e3414.z;
                }
                let _e3417 = local_127;
                ze = _e3417;
                let _e3419 = ze;
                if (_e3419 > 0.5f) {
                    {
                        let _e3422 = zx;
                        pe = (_e3422 >> 4u);
                        let _e3427 = ze;
                        let _e3432 = pe;
                        if (_e3432 > 0i) {
                            let _e3435 = pe;
                            let _e3441 = x_10;
                            local_128 = ((f32((_e3435 - 8i)) * 0.02f) * _e3441);
                        } else {
                            local_128 = 0f;
                        }
                        let _e3445 = local_128;
                        zh = (((_e3427 * 0.02f) - 0.02f) + _e3445);
                        fz = true;
                    }
                }
            }
            let _e3448 = fz;
            if _e3448 {
                let _e3449 = zx;
                local_129 = ((_e3449 >> 2u) & 3i);
            } else {
                local_129 = 0i;
            }
            let _e3457 = local_129;
            zm = _e3457;
            let _e3459 = zh;
            if ((_e3459 > 0f) || fz) {
                {
                    let _e3462 = fN;
                    n0_2 = _e3462;
                    let _e3465 = zh;
                    let _e3466 = w_8;
                    let _e3468 = zh;
                    let _e3469 = w_8;
                    let _e3471 = y_9;
                    z_9 = (1f - smoothstep((_e3465 - _e3466), (_e3468 + _e3469), _e3471));
                    let _e3475 = mk;
                    let _e3478 = fz;
                    if ((_e3475 == 9i) && !(_e3478)) {
                        let _e3484 = S(0.58f, 0.57f, 0.55f);
                        local_130 = _e3484;
                    } else {
                        let _e3485 = zc;
                        local_130 = _e3485;
                    }
                    let _e3487 = local_130;
                    let _e3488 = fz;
                    if _e3488 {
                        let _e3489 = zm;
                        if (_e3489 == 1i) {
                            local_133 = 14i;
                        } else {
                            let _e3493 = zm;
                            if (_e3493 == 2i) {
                                local_132 = 6i;
                            } else {
                                let _e3497 = zm;
                                if (_e3497 == 3i) {
                                    local_131 = 4i;
                                } else {
                                    local_131 = 1i;
                                }
                                let _e3503 = local_131;
                                local_132 = _e3503;
                            }
                            let _e3505 = local_132;
                            local_133 = _e3505;
                        }
                        let _e3507 = local_133;
                        local_136 = _e3507;
                    } else {
                        let _e3508 = mk;
                        if (_e3508 == 9i) {
                            local_135 = 10i;
                        } else {
                            let _e3512 = mk;
                            if (_e3512 == 5i) {
                                local_134 = 8i;
                            } else {
                                local_134 = 1i;
                            }
                            let _e3518 = local_134;
                            local_135 = _e3518;
                        }
                        let _e3520 = local_135;
                        local_136 = _e3520;
                    }
                    let _e3522 = local_136;
                    let _e3523 = zm;
                    if (_e3523 > 0i) {
                        let _e3526 = wp;
                        local_137 = _e3526;
                    } else {
                        let _e3527 = wp;
                        local_137 = (_e3527 + vec2(3.1f));
                    }
                    let _e3532 = local_137;
                    let _e3533 = s_13;
                    let _e3536 = muro(_e3487, _e3522, _e3532, (_e3533 + 3f));
                    let _e3537 = mugre;
                    let _e3543 = y_9;
                    zk = ((_e3536 * _e3537) * (0.7f + (0.3f * smoothstep(0f, 0.5f, _e3543))));
                    let _e3549 = pared_2;
                    let _e3550 = zk;
                    let _e3553 = y_9;
                    let _e3554 = zh;
                    let _e3557 = zh;
                    let _e3558 = w_8;
                    let _e3559 = bx(_e3553, (_e3554 - 0.03f), _e3557, _e3558);
                    let _e3563 = z_9;
                    pared_2 = mix(_e3549, (_e3550 * (1f - (0.35f * _e3559))), vec3(_e3563));
                    let _e3566 = n0_2;
                    let _e3567 = fN;
                    let _e3568 = z_9;
                    fN = mix(_e3566, _e3567, vec2(_e3568));
                }
            }
        }
    }
    let _e3571 = kind;
    if (_e3571 == 9i) {
        {
            fRough = 0.92f;
            let _e3575 = pared_2;
            return _e3575;
        }
    }
    let _e3576 = toma();
    l0_3 = _e3576;
    let _e3578 = q_17;
    hz = (f32((_e3578 % 97i)) / 97f);
    let _e3585 = kind;
    if (_e3585 == 5i) {
        {
            let _e3588 = vC;
            if (_e3588.z > 0.5f) {
                let _e3592 = vC;
                local_138 = (_e3592.z * 0.02f);
            } else {
                local_138 = 0.98f;
            }
            let _e3598 = local_138;
            al = _e3598;
            let _e3600 = vB;
            let _e3605 = al;
            let _e3606 = vB;
            let _e3610 = vC;
            if (_e3610.z > 0.5f) {
                let _e3614 = top;
                local_139 = _e3614;
            } else {
                let _e3615 = top;
                local_139 = min(_e3615, 2.3f);
            }
            let _e3619 = local_139;
            r_27 = vec4<f32>((-(_e3600.z) * 0.01f), _e3605, (_e3606.z * 0.01f), _e3619);
            let _e3622 = sub;
            if (_e3622 == 1i) {
                r_27 = vec4<f32>(-0.4f, 1.7f, 0.4f, 2.3f);
            }
            let _e3631 = p_26;
            let _e3632 = r_27;
            let _e3633 = w_8;
            let _e3634 = caja(_e3631, _e3632, _e3633);
            in1_3 = _e3634;
            let _e3636 = vE;
            rc = (i32((_e3636.w + 0.5f)) == 1i);
            let _e3644 = rc;
            if _e3644 {
                let _e3645 = p_26;
                let _e3646 = r_27;
                let _e3655 = w_8;
                let _e3656 = caja(_e3645, (_e3646 + vec4<f32>(-0.13f, -0.02f, 0.13f, 0.13f)), _e3655);
                let _e3658 = in1_3;
                local_140 = (_e3656 * (1f - _e3658));
            } else {
                local_140 = 0f;
            }
            let _e3663 = local_140;
            rec_2 = _e3663;
            let _e3665 = pared_2;
            let _e3666 = trim;
            let _e3667 = rec_2;
            pared_2 = mix(_e3665, _e3666, vec3((_e3667 * 0.9f)));
            let _e3672 = x_10;
            let _e3673 = r_27;
            let _e3675 = r_27;
            let _e3678 = bx(_e3672, _e3673.x, _e3675.z, 0.05f);
            let _e3679 = al;
            let _e3682 = al;
            let _e3685 = y_9;
            let _e3689 = al;
            let _e3692 = al;
            let _e3695 = y_9;
            ll_2 = ((_e3678 * smoothstep((_e3679 - 0.78f), (_e3682 - 0.03f), _e3685)) * (1f - smoothstep((_e3689 - 0.03f), (_e3692 - 0.01f), _e3695)));
            let _e3700 = pared_2;
            let _e3702 = ll_2;
            let _e3707 = n3_;
            pared_2 = (_e3700 * (1f - (_e3702 * (0.08f + (0.25f * smoothstep(0.42f, 0.66f, _e3707.x))))));
            let _e3715 = in1_3;
            if (_e3715 <= 0f) {
                let _e3718 = pared_2;
                return _e3718;
            }
            let _e3719 = q_17;
            let _e3723 = hh(_e3719, 1i, 1i, 1i);
            a_28 = _e3723;
            let _e3728 = global.U_DE[5];
            let _e3731 = q_17;
            let _e3735 = hh(_e3731, 1i, 1i, 3i);
            let _e3739 = global.U_DE[6];
            lz_2 = (step((1f - _e3728.x), _e3735) * _e3739.x);
            let _e3743 = p_26;
            let _e3744 = r_27;
            let _e3745 = rev_2;
            let _e3746 = rc;
            if _e3746 {
                let _e3747 = trim;
                local_141 = _e3747;
            } else {
                let _e3748 = pared_2;
                local_141 = _e3748;
            }
            let _e3750 = local_141;
            let _e3752 = cf_2;
            let _e3753 = cp_2;
            let _e3754 = a_28;
            if (_e3754 < 0.4f) {
                local_143 = 0f;
            } else {
                let _e3758 = a_28;
                if (_e3758 < 0.6f) {
                    local_142 = 1f;
                } else {
                    let _e3762 = a_28;
                    local_142 = (_e3762 * 0.8f);
                }
                let _e3766 = local_142;
                local_143 = _e3766;
            }
            let _e3768 = local_143;
            let _e3769 = q_17;
            let _e3773 = hh(_e3769, 1i, 1i, 2i);
            let _e3774 = cortina(_e3773);
            let _e3775 = lz_2;
            let _e3777 = q_17;
            let _e3783 = q_17;
            let _e3790 = local_144[(13i + (_e3783 % 7i))];
            let _e3792 = hz;
            let _e3798 = ventana(_e3743, _e3744, _e3745, _e3750, 2i, _e3752, _e3753, _e3768, _e3774, _e3775, vec4<f32>(f32((13i + (_e3777 % 7i))), _e3790.x, _e3792, 0f), 0f, 0f, 0f);
            v_12 = _e3798;
            let _e3800 = l0_3;
            let _e3801 = in1_3;
            junta(_e3800, _e3801);
            let _e3802 = pared_2;
            let _e3803 = v_12;
            let _e3804 = in1_3;
            return mix(_e3802, _e3803, vec3(_e3804));
        }
    }
    let _e3807 = kind;
    if (_e3807 == 3i) {
        {
            let _e3810 = vB;
            a_29 = (_e3810.z * 0.01f);
            let _e3815 = vC;
            fp = i32((_e3815.z + 0.5f));
            let _e3821 = a_29;
            let _e3824 = a_29;
            let _e3825 = top;
            r_28 = vec4<f32>(-(_e3821), 0f, _e3824, _e3825);
            let _e3828 = p_26;
            let _e3829 = r_28;
            let _e3830 = w_8;
            let _e3831 = caja(_e3828, _e3829, _e3830);
            let _e3832 = p_26;
            let _e3833 = r_28;
            let _e3834 = fp;
            if ((_e3834 & 4i) != 0i) {
                local_146 = 1i;
            } else {
                let _e3840 = fp;
                if ((_e3840 & 8i) != 0i) {
                    local_145 = 2i;
                } else {
                    local_145 = 0i;
                }
                let _e3848 = local_145;
                local_146 = _e3848;
            }
            let _e3850 = local_146;
            let _e3851 = w_8;
            let _e3852 = boca(_e3832, _e3833, _e3850, _e3851);
            in1_4 = (_e3831 * _e3852);
            let _e3855 = p_26;
            let _e3856 = r_28;
            let _e3864 = w_8;
            let _e3865 = caja(_e3855, (_e3856 + vec4<f32>(-0.16f, 0f, 0.16f, 0.16f)), _e3864);
            let _e3867 = in1_4;
            rec_3 = (_e3865 * (1f - _e3867));
            let _e3871 = fp;
            if ((_e3871 & 3i) == 0i) {
                let _e3876 = sub;
                let _e3879 = hz;
                local_147 = ((_e3876 < 3i) || (_e3879 < 0.5f));
            } else {
                let _e3883 = fp;
                local_147 = ((_e3883 & 2i) != 0i);
            }
            let _e3889 = local_147;
            if _e3889 {
                let _e3890 = pared_2;
                let _e3891 = sub;
                if (_e3891 == 0i) {
                    let _e3897 = S(0.74f, 0.69f, 0.6f);
                    local_148 = _e3897;
                } else {
                    let _e3901 = S(0.4f, 0.38f, 0.36f);
                    local_148 = _e3901;
                }
                let _e3903 = local_148;
                let _e3904 = sub;
                if (_e3904 == 0i) {
                    local_149 = 6i;
                } else {
                    local_149 = 8i;
                }
                let _e3910 = local_149;
                let _e3911 = wp;
                let _e3912 = s_13;
                let _e3913 = muro(_e3903, _e3910, _e3911, _e3912);
                let _e3914 = mugre;
                let _e3916 = rec_3;
                pared_2 = mix(_e3890, (_e3913 * _e3914), vec3((_e3916 * 0.95f)));
            }
            let _e3921 = in1_4;
            if (_e3921 <= 0f) {
                let _e3924 = pared_2;
                return _e3924;
            }
            let _e3925 = p_26;
            let _e3926 = gDp;
            let _e3927 = rev_2;
            b_18 = (_e3925 + (_e3926 * _e3927));
            let _e3932 = b_18;
            let _e3933 = r_28;
            let _e3934 = w_8;
            let _e3935 = caja(_e3932, _e3933, _e3934);
            dj_1 = (1f - _e3935);
            let _e3938 = rev_2;
            let _e3939 = p_26;
            let _e3940 = r_28;
            let _e3941 = jamba(_e3939, _e3940);
            z_10 = min(_e3938, _e3941);
            let _e3945 = a_29;
            W_2 = (2f * _e3945);
            let _e3948 = b_18;
            xl = abs(_e3948.x);
            let _e3952 = b_18;
            let _e3954 = r_28;
            let _e3957 = r_28;
            let _e3959 = b_18;
            let _e3963 = r_28;
            let _e3965 = b_18;
            ed_2 = min(min((_e3952.x - _e3954.x), (_e3957.z - _e3959.x)), (_e3963.w - _e3965.y));
            let _e3973 = ci;
            let _e3977 = local_150[_e3973];
            let _e3978 = S_1(_e3977);
            mad = _e3978;
            fN = vec2(0f);
            fRough = 0.55f;
            fGlass = 0f;
            let _e3984 = vNw;
            gN = _e3984;
            fGlow = vec3(0f);
            let _e3987 = gPx;
            if (_e3987 < 0.12f) {
                let _e3990 = b_18;
                let _e4001 = hz;
                if (_e4001 < 0.5f) {
                    local_151 = 0.35f;
                } else {
                    local_151 = 0.8f;
                }
                let _e4007 = local_151;
                let _e4008 = sala(_e3990, vec2<f32>(-1.7f, 0f), vec2<f32>(1.7f, 3.1f), 6f, 1.6f, 10f, _e4007);
                local_152 = _e4008;
            } else {
                local_152 = vec3<f32>(0.3f, 0.25f, 0.16f);
            }
            let _e4014 = local_152;
            h_9 = _e4014;
            let _e4018 = sub;
            let _e4021 = sub;
            if ((_e4018 == 0i) || (_e4021 == 3i)) {
                {
                    let _e4025 = sub;
                    if (_e4025 == 0i) {
                        let _e4028 = top;
                        local_153 = (_e4028 - 0.55f);
                    } else {
                        let _e4031 = top;
                        local_153 = _e4031;
                    }
                    let _e4033 = local_153;
                    mt = _e4033;
                    let _e4035 = sub;
                    if (_e4035 == 0i) {
                        let _e4038 = b_18;
                        local_154 = abs(_e4038.x);
                    } else {
                        let _e4041 = b_18;
                        let _e4043 = a_29;
                        local_154 = (_e4041.x + _e4043);
                    }
                    let _e4046 = local_154;
                    hx_2 = _e4046;
                    let _e4048 = sub;
                    if (_e4048 == 0i) {
                        let _e4051 = a_29;
                        local_155 = _e4051;
                    } else {
                        let _e4052 = W_2;
                        local_155 = _e4052;
                    }
                    let _e4054 = local_155;
                    hw_1 = _e4054;
                    let _e4056 = hx_2;
                    let _e4057 = b_18;
                    u_3 = vec2<f32>(_e4056, _e4057.y);
                    let _e4061 = mad;
                    let _e4063 = wp;
                    let _e4069 = s_13;
                    let _e4070 = muro(_e4061, 12i, (_e4063.yx * vec2<f32>(0.5f, 1f)), _e4069);
                    v_13 = (_e4070 * 1.05f);
                    let _e4073 = u_3;
                    let _e4076 = hw_1;
                    let _e4081 = w_8;
                    let _e4082 = caja(_e4073, vec4<f32>(0.12f, 0.18f, (_e4076 - 0.12f), 0.82f), _e4081);
                    t1_ = _e4082;
                    let _e4084 = u_3;
                    let _e4087 = hw_1;
                    let _e4090 = mt;
                    let _e4094 = w_8;
                    let _e4095 = caja(_e4084, vec4<f32>(0.12f, 0.98f, (_e4087 - 0.12f), (_e4090 - 0.16f)), _e4094);
                    t2_1 = _e4095;
                    let _e4097 = u_3;
                    let _e4102 = hw_1;
                    let _e4107 = u_3;
                    e1_1 = min((_e4097 - vec2<f32>(0.12f, 0.18f)), (vec2<f32>((_e4102 - 0.12f), 0.82f) - _e4107));
                    let _e4111 = u_3;
                    let _e4116 = hw_1;
                    let _e4119 = mt;
                    let _e4123 = u_3;
                    e2_1 = min((_e4111 - vec2<f32>(0.12f, 0.98f)), (vec2<f32>((_e4116 - 0.12f), (_e4119 - 0.16f)) - _e4123));
                    let _e4127 = t1_;
                    let _e4131 = e1_1;
                    let _e4133 = e1_1;
                    let _e4139 = t2_1;
                    let _e4143 = e2_1;
                    let _e4145 = e2_1;
                    bi = ((_e4127 * (1f - smoothstep(0.02f, 0.05f, min(_e4131.x, _e4133.y)))) + (_e4139 * (1f - smoothstep(0.02f, 0.05f, min(_e4143.x, _e4145.y)))));
                    let _e4153 = v_13;
                    let _e4156 = bi;
                    v_13 = (_e4153 * (1f - (0.45f * _e4156)));
                    let _e4160 = bi;
                    if (_e4160 > 0.3f) {
                        {
                            let _e4163 = t1_;
                            if (_e4163 > 0.5f) {
                                let _e4166 = e1_1;
                                local_156 = _e4166;
                            } else {
                                let _e4167 = e2_1;
                                local_156 = _e4167;
                            }
                            let _e4169 = local_156;
                            e_9 = _e4169;
                            let _e4171 = u_3;
                            let _e4173 = hw_1;
                            if (_e4171.x < (_e4173 * 0.5f)) {
                                local_157 = 1f;
                            } else {
                                local_157 = -1f;
                            }
                            let _e4181 = local_157;
                            sg = _e4181;
                            let _e4183 = e_9;
                            let _e4185 = e_9;
                            if (_e4183.x < _e4185.y) {
                                let _e4188 = sg;
                                let _e4191 = sub;
                                if (_e4191 == 0i) {
                                    let _e4194 = b_18;
                                    local_158 = sign(_e4194.x);
                                } else {
                                    local_158 = 1f;
                                }
                                let _e4199 = local_158;
                                local_161 = vec2<f32>(((_e4188 * 0.5f) * _e4199), 0f);
                            } else {
                                let _e4204 = t1_;
                                if (_e4204 > 0.5f) {
                                    let _e4207 = u_3;
                                    local_159 = (_e4207.y < 0.5f);
                                } else {
                                    let _e4211 = u_3;
                                    local_159 = (_e4211.y < 1.6f);
                                }
                                let _e4216 = local_159;
                                if _e4216 {
                                    local_160 = 0.5f;
                                } else {
                                    local_160 = -0.5f;
                                }
                                let _e4221 = local_160;
                                local_161 = vec2<f32>(0f, _e4221);
                            }
                            let _e4224 = local_161;
                            fN = _e4224;
                        }
                    }
                    let _e4225 = v_13;
                    let _e4231 = w_8;
                    let _e4233 = sub;
                    if (_e4233 == 0i) {
                        let _e4236 = xl;
                        local_162 = _e4236;
                    } else {
                        local_162 = 1f;
                    }
                    let _e4239 = local_162;
                    v_13 = (_e4225 * (1f - (0.7f * (1f - smoothstep(0.004f, (0.008f + _e4231), _e4239)))));
                    let _e4245 = sub;
                    let _e4248 = hz;
                    if ((_e4245 == 3i) && (_e4248 > 0.35f)) {
                        let _e4252 = u_3;
                        let _e4255 = hw_1;
                        let _e4258 = mt;
                        let _e4262 = w_8;
                        let _e4263 = caja(_e4252, vec4<f32>(0.22f, 1.15f, (_e4255 - 0.22f), (_e4258 - 0.3f)), _e4262);
                        g_10 = _e4263;
                    }
                    let _e4264 = sub;
                    if (_e4264 == 0i) {
                        {
                            let _e4267 = g_10;
                            let _e4268 = mt;
                            let _e4271 = w_8;
                            let _e4273 = mt;
                            let _e4276 = w_8;
                            let _e4278 = b_18;
                            let _e4282 = w_8;
                            let _e4285 = w_8;
                            let _e4287 = ed_2;
                            let _e4292 = w_8;
                            let _e4294 = b_18;
                            g_10 = max(_e4267, ((smoothstep(((_e4268 + 0.05f) - _e4271), ((_e4273 + 0.05f) + _e4276), _e4278.y) * smoothstep((0.06f - _e4282), (0.06f + _e4285), _e4287)) * smoothstep(0.01f, (0.015f + _e4292), (abs((fract((_e4294.x / 0.16f)) - 0.5f)) * 0.16f))));
                            let _e4307 = hz;
                            if (_e4307 > 0.45f) {
                                let _e4310 = g_10;
                                let _e4311 = u_3;
                                let _e4314 = hw_1;
                                let _e4317 = mt;
                                let _e4321 = w_8;
                                let _e4322 = caja(_e4311, vec4<f32>(0.17f, 1.05f, (_e4314 - 0.17f), (_e4317 - 0.25f)), _e4321);
                                let _e4325 = w_8;
                                let _e4327 = u_3;
                                g_10 = max(_e4310, (_e4322 * smoothstep(0.008f, (0.013f + _e4325), (abs((fract((_e4327.x / 0.11f)) - 0.5f)) * 0.11f))));
                            }
                        }
                    }
                    let _e4342 = u_3;
                    let _e4343 = sub;
                    if (_e4343 == 0i) {
                        local_163 = 0.09f;
                    } else {
                        let _e4347 = W_2;
                        local_163 = (_e4347 - 0.1f);
                    }
                    let _e4351 = local_163;
                    po = smoothstep(0.034f, 0.026f, length((_e4342 - vec2<f32>(_e4351, 1.05f))));
                    let _e4358 = v_13;
                    let _e4362 = S(0.72f, 0.58f, 0.3f);
                    let _e4363 = po;
                    v_13 = mix(_e4358, _e4362, vec3(_e4363));
                    let _e4366 = po;
                    let _e4369 = in1_4;
                    fMetal = ((_e4366 * 0.8f) * _e4369);
                    let _e4371 = fRough;
                    let _e4373 = po;
                    fRough = mix(_e4371, 0.3f, _e4373);
                }
            } else {
                {
                    let _e4375 = sub;
                    if (_e4375 == 2i) {
                        local_164 = 0.42f;
                    } else {
                        local_164 = 0f;
                    }
                    let _e4381 = local_164;
                    dv = _e4381;
                    let _e4383 = b_18;
                    let _e4385 = a_29;
                    let _e4386 = dv;
                    hoja = (_e4383.x + (_e4385 * _e4386));
                    let _e4392 = w_8;
                    let _e4395 = w_8;
                    let _e4397 = ed_2;
                    let _e4398 = hoja;
                    let _e4400 = b_18;
                    fr_1 = (1f - smoothstep((0.05f - _e4392), (0.05f + _e4395), min(_e4397, min(abs(_e4398), abs((_e4400.y - 2.12f))))));
                    let _e4410 = fr_1;
                    let _e4413 = w_8;
                    let _e4416 = w_8;
                    let _e4418 = b_18;
                    fr_1 = max(_e4410, (1f - smoothstep((0.1f - _e4413), (0.1f + _e4416), _e4418.y)));
                    let _e4423 = sub;
                    if (_e4423 == 1i) {
                        let _e4426 = fr_1;
                        let _e4430 = w_8;
                        let _e4432 = b_18;
                        fr_1 = max(_e4426, (1f - smoothstep(0.008f, (0.012f + _e4430), (abs((fract((_e4432.x / 0.13f)) - 0.5f)) * 0.13f))));
                    }
                    let _e4446 = fr_1;
                    g_10 = (1f - _e4446);
                    let _e4448 = mad;
                    v_13 = (_e4448 * 0.9f);
                    let _e4451 = b_18;
                    let _e4452 = a_29;
                    let _e4454 = dv;
                    let _e4459 = a_29;
                    let _e4461 = dv;
                    let _e4467 = w_8;
                    let _e4468 = caja(_e4451, vec4<f32>(((-(_e4452) * _e4454) + 0.1f), 0.75f, ((-(_e4459) * _e4461) + 0.135f), 1.55f), _e4467);
                    ti = _e4468;
                    let _e4470 = v_13;
                    let _e4474 = S(0.75f, 0.75f, 0.74f);
                    let _e4475 = ti;
                    v_13 = mix(_e4470, _e4474, vec3(_e4475));
                    let _e4478 = g_10;
                    let _e4480 = ti;
                    g_10 = (_e4478 * (1f - _e4480));
                    fRough = 0.35f;
                    let _e4486 = g_10;
                    let _e4489 = in1_4;
                    fMetal = ((0.3f * (1f - _e4486)) * _e4489);
                }
            }
            let _e4491 = sub;
            if (_e4491 == 3i) {
                {
                    let _e4494 = fp;
                    if ((_e4494 & 32i) != 0i) {
                        local_169 = 1f;
                    } else {
                        let _e4500 = fp;
                        if ((_e4500 & 64i) != 0i) {
                            local_168 = 2f;
                        } else {
                            let _e4506 = hz;
                            if (_e4506 < 0.3f) {
                                local_167 = 3f;
                            } else {
                                let _e4510 = hz;
                                if (_e4510 < 0.52f) {
                                    local_166 = 4f;
                                } else {
                                    let _e4514 = hz;
                                    if (_e4514 < 0.72f) {
                                        local_165 = 1f;
                                    } else {
                                        local_165 = 0f;
                                    }
                                    let _e4520 = local_165;
                                    local_166 = _e4520;
                                }
                                let _e4522 = local_166;
                                local_167 = _e4522;
                            }
                            let _e4524 = local_167;
                            local_168 = _e4524;
                        }
                        let _e4526 = local_168;
                        local_169 = _e4526;
                    }
                    let _e4528 = local_169;
                    mo_2 = _e4528;
                    let _e4530 = b_18;
                    let _e4532 = a_29;
                    let _e4534 = b_18;
                    u_4 = vec2<f32>((_e4530.x + _e4532), _e4534.y);
                    let _e4538 = mo_2;
                    if (_e4538 > 0.5f) {
                        {
                            fN = vec2(0f);
                            fMetal = 0f;
                            g_10 = 0f;
                            let _e4547 = u_4;
                            let _e4548 = W_2;
                            po_1 = smoothstep(0.034f, 0.026f, length((_e4547 - vec2<f32>((_e4548 - 0.09f), 1.05f))));
                            let _e4557 = mo_2;
                            if (_e4557 < 1.5f) {
                                {
                                    let _e4561 = W_2;
                                    n_11 = max(4f, floor((_e4561 / 0.13f)));
                                    let _e4567 = W_2;
                                    let _e4568 = n_11;
                                    k_13 = (_e4567 / _e4568);
                                    let _e4571 = u_4;
                                    let _e4573 = k_13;
                                    let _e4579 = k_13;
                                    e_10 = (abs((fract((_e4571.x / _e4573)) - 0.5f)) * _e4579);
                                    let _e4583 = gPx;
                                    lj = (0.01f + _e4583);
                                    let _e4586 = mad;
                                    let _e4589 = u_4;
                                    let _e4591 = k_13;
                                    let _e4595 = s_13;
                                    let _e4596 = h22_(floor((_e4589.x / _e4591)), 2f, _e4595);
                                    let _e4601 = wp;
                                    let _e4607 = u_4;
                                    let _e4609 = k_13;
                                    let _e4616 = s_13;
                                    let _e4617 = muro((_e4586 * (0.8f + (0.4f * _e4596))), 12i, ((_e4601.yx * vec2<f32>(0.5f, 1f)) + vec2((floor((_e4607.x / _e4609)) * 0.37f))), _e4616);
                                    v_13 = _e4617;
                                    let _e4618 = v_13;
                                    let _e4622 = lj;
                                    let _e4625 = lj;
                                    let _e4626 = k_13;
                                    let _e4629 = e_10;
                                    v_13 = (_e4618 * (1f - (0.65f * (1f - smoothstep((_e4622 * 0.4f), _e4625, ((_e4626 * 0.5f) - _e4629))))));
                                    let _e4636 = b_18;
                                    let _e4641 = b_18;
                                    let _e4646 = b_18;
                                    let _e4648 = top;
                                    cl_1 = min(abs((_e4636.y - 0.45f)), min(abs((_e4641.y - 1.2f)), abs(((_e4646.y - _e4648) + 0.35f))));
                                    let _e4656 = v_13;
                                    let _e4662 = w_8;
                                    let _e4664 = e_10;
                                    let _e4665 = cl_1;
                                    let _e4670 = gPx;
                                    v_13 = mix(_e4656, vec3(0.02f), vec3(((1f - smoothstep(0.01f, (0.014f + _e4662), length(vec2<f32>(_e4664, _e4665)))) * step(_e4670, 0.02f))));
                                }
                            } else {
                                let _e4676 = mo_2;
                                if (_e4676 < 2.5f) {
                                    {
                                        let _e4683 = w_8;
                                        let _e4686 = w_8;
                                        let _e4688 = ed_2;
                                        let _e4689 = b_18;
                                        let _e4691 = zo_1;
                                        fr_2 = (1f - smoothstep((0.055f - _e4683), (0.055f + _e4686), min(_e4688, abs((_e4689.y - _e4691)))));
                                        let _e4701 = w_8;
                                        let _e4703 = u_4;
                                        ba_1 = (1f - smoothstep(0.009f, (0.012f + _e4701), (abs((fract((_e4703.x / 0.115f)) - 0.5f)) * 0.115f)));
                                        let _e4716 = ba_1;
                                        let _e4720 = w_8;
                                        let _e4722 = b_18;
                                        let _e4727 = b_18;
                                        let _e4729 = top;
                                        ba_1 = max(_e4716, (1f - smoothstep(0.01f, (0.014f + _e4720), min(abs((_e4722.y - 1.3f)), abs(((_e4727.y - _e4729) + 0.32f))))));
                                        let _e4738 = zo_1;
                                        let _e4739 = b_18;
                                        let _e4743 = fr_2;
                                        let _e4747 = ba_1;
                                        g_10 = ((step(_e4738, _e4739.y) * (1f - _e4743)) * (1f - _e4747));
                                        let _e4750 = mad;
                                        let _e4753 = ba_1;
                                        v_13 = (_e4750 * mix(0.95f, 0.8f, _e4753));
                                        fRough = 0.4f;
                                    }
                                } else {
                                    let _e4757 = mo_2;
                                    if (_e4757 < 3.5f) {
                                        {
                                            let _e4760 = u_4;
                                            let _e4762 = W_2;
                                            let _e4763 = u_4;
                                            let _e4767 = b_18;
                                            c2_ = vec2<f32>(min(_e4760.x, (_e4762 - _e4763.x)), _e4767.y);
                                            let _e4771 = mad;
                                            let _e4773 = wp;
                                            let _e4779 = s_13;
                                            let _e4780 = muro(_e4771, 12i, (_e4773.yx * vec2<f32>(0.5f, 1f)), _e4779);
                                            v_13 = _e4780;
                                            loop {
                                                let _e4783 = i_3;
                                                if !((_e4783 < 3i)) {
                                                    break;
                                                }
                                                {
                                                    let _e4790 = i_3;
                                                    if (_e4790 == 0i) {
                                                        local_171 = 0.14f;
                                                    } else {
                                                        let _e4794 = i_3;
                                                        if (_e4794 == 1i) {
                                                            local_170 = 0.82f;
                                                        } else {
                                                            local_170 = 1.5f;
                                                        }
                                                        let _e4800 = local_170;
                                                        local_171 = _e4800;
                                                    }
                                                    let _e4802 = local_171;
                                                    y0_ = _e4802;
                                                    let _e4804 = i_3;
                                                    if (_e4804 == 2i) {
                                                        let _e4807 = top;
                                                        local_172 = (_e4807 - 0.14f);
                                                    } else {
                                                        let _e4810 = y0_;
                                                        local_172 = (_e4810 + 0.56f);
                                                    }
                                                    let _e4814 = local_172;
                                                    y1_ = _e4814;
                                                    let _e4816 = c2_;
                                                    let _e4820 = b_18;
                                                    let _e4822 = y0_;
                                                    let _e4825 = W_2;
                                                    let _e4830 = c2_;
                                                    let _e4833 = y1_;
                                                    let _e4834 = b_18;
                                                    q_18 = min(vec2<f32>((_e4816.x - 0.1f), (_e4820.y - _e4822)), vec2<f32>((((_e4825 * 0.5f) - 0.04f) - _e4830.x), (_e4833 - _e4834.y)));
                                                    let _e4840 = q_18;
                                                    let _e4842 = q_18;
                                                    d_17 = min(_e4840.x, _e4842.y);
                                                    let _e4846 = v_13;
                                                    let _e4851 = w_8;
                                                    let _e4853 = d_17;
                                                    let _e4859 = d_17;
                                                    v_13 = (_e4846 * (1f - ((0.45f * smoothstep(0f, (0.006f + _e4851), _e4853)) * (1f - smoothstep(0.022f, 0.04f, _e4859)))));
                                                    let _e4865 = d_17;
                                                    let _e4868 = d_17;
                                                    if ((_e4865 > 0f) && (_e4868 < 0.03f)) {
                                                        let _e4872 = q_18;
                                                        let _e4874 = q_18;
                                                        if (_e4872.x < _e4874.y) {
                                                            let _e4877 = u_4;
                                                            let _e4879 = W_2;
                                                            if (_e4877.x < (_e4879 * 0.5f)) {
                                                                local_173 = 0.4f;
                                                            } else {
                                                                local_173 = -0.4f;
                                                            }
                                                            let _e4887 = local_173;
                                                            local_174 = vec2<f32>(_e4887, 0f);
                                                        } else {
                                                            local_174 = vec2<f32>(0f, 0.4f);
                                                        }
                                                        let _e4894 = local_174;
                                                        fN = _e4894;
                                                    }
                                                }
                                                continuing {
                                                    let _e4787 = i_3;
                                                    i_3 = (_e4787 + 1i);
                                                }
                                            }
                                        }
                                    } else {
                                        {
                                            let _e4895 = mad;
                                            v_13 = _e4895;
                                            let _e4896 = u_4;
                                            let _e4901 = W_2;
                                            let _e4904 = top;
                                            let _e4908 = u_4;
                                            q_19 = min((_e4896 - vec2<f32>(0.13f, 0.2f)), (vec2<f32>((_e4901 - 0.13f), (_e4904 - 0.18f)) - _e4908));
                                            let _e4912 = q_19;
                                            let _e4914 = q_19;
                                            d_18 = min(_e4912.x, _e4914.y);
                                            let _e4918 = v_13;
                                            let _e4923 = w_8;
                                            let _e4925 = d_18;
                                            let _e4931 = d_18;
                                            v_13 = (_e4918 * (1f - ((0.35f * smoothstep(0f, (0.005f + _e4923), _e4925)) * (1f - smoothstep(0.012f, 0.022f, _e4931)))));
                                            let _e4937 = b_18;
                                            let _e4942 = top;
                                            let _e4946 = w_8;
                                            let _e4947 = caja(_e4937, vec4<f32>(-0.09f, 1.42f, 0.09f, (_e4942 - 0.34f)), _e4946);
                                            g_10 = _e4947;
                                            fRough = 0.42f;
                                        }
                                    }
                                }
                            }
                            let _e4949 = v_13;
                            let _e4953 = S(0.62f, 0.55f, 0.38f);
                            let _e4954 = po_1;
                            v_13 = mix(_e4949, _e4953, vec3(_e4954));
                            let _e4957 = po_1;
                            let _e4960 = in1_4;
                            fMetal = ((_e4957 * 0.8f) * _e4960);
                        }
                    }
                }
            }
            let _e4962 = v_13;
            let _e4963 = h_9;
            let _e4966 = g_10;
            v_13 = mix(_e4962, (_e4963 * 0.16f), vec3(_e4966));
            let _e4969 = g_10;
            let _e4970 = h_9;
            let _e4981 = global.U_DE[6];
            fGlow = (((_e4969 * _e4970) * vec3<f32>(1.2f, 0.95f, 0.66f)) * (0.02f + (0.62f * _e4981.x)));
            let _e4986 = g_10;
            fGlass = _e4986;
            let _e4987 = fRough;
            let _e4989 = g_10;
            fRough = mix(_e4987, 0.05f, _e4989);
            let _e4991 = b_18;
            let _e4992 = r_28;
            let _e4993 = rev_2;
            let _e4994 = solHueco(_e4991, _e4992, _e4993);
            fSun = _e4994;
            fSky = 0.68f;
            let _e4996 = dj_1;
            if (_e4996 > 0.5f) {
                {
                    let _e4999 = p_26;
                    let _e5000 = r_28;
                    let _e5001 = nJamba(_e4999, _e5000);
                    n_12 = _e5001;
                    let _e5003 = n_12;
                    if (_e5003.y > 0.5f) {
                        let _e5010 = S(0.46f, 0.44f, 0.41f);
                        local_175 = _e5010;
                    } else {
                        let _e5011 = trim;
                        local_175 = (_e5011 * 0.7f);
                    }
                    let _e5015 = local_175;
                    v_13 = _e5015;
                    let _e5016 = n_12;
                    gN = _e5016;
                    let _e5017 = p_26;
                    let _e5018 = gDp;
                    let _e5019 = z_10;
                    let _e5022 = r_28;
                    let _e5023 = z_10;
                    let _e5024 = solHueco((_e5017 + (_e5018 * _e5019)), _e5022, _e5023);
                    fSun = _e5024;
                    fSky = 0.7f;
                    fGlass = 0f;
                    let _e5033 = global.U_DE[6];
                    fGlow = ((vec3<f32>(1f, 0.7f, 0.4f) * _e5033.x) * 0.05f);
                    fRough = 0.85f;
                    fN = vec2(0f);
                }
            }
            let _e5041 = l0_3;
            let _e5042 = in1_4;
            junta(_e5041, _e5042);
            let _e5043 = pared_2;
            let _e5044 = v_13;
            let _e5045 = in1_4;
            return mix(_e5043, _e5044, vec3(_e5045));
        }
    }
    let _e5048 = kind;
    let _e5051 = kind;
    if ((_e5048 == 4i) || (_e5051 == 8i)) {
        {
            let _e5055 = vB;
            a_30 = (_e5055.z * 0.02f);
            let _e5060 = vC;
            fp_1 = i32((_e5060.z + 0.5f));
            let _e5066 = a_30;
            let _e5069 = a_30;
            let _e5070 = top;
            r_29 = vec4<f32>(-(_e5066), 0f, _e5069, _e5070);
            let _e5073 = p_26;
            let _e5074 = r_29;
            let _e5075 = w_8;
            let _e5076 = caja(_e5073, _e5074, _e5075);
            let _e5077 = p_26;
            let _e5078 = r_29;
            let _e5079 = fp_1;
            if ((_e5079 & 4i) != 0i) {
                local_177 = 1i;
            } else {
                let _e5085 = fp_1;
                if ((_e5085 & 8i) != 0i) {
                    local_176 = 2i;
                } else {
                    local_176 = 0i;
                }
                let _e5093 = local_176;
                local_177 = _e5093;
            }
            let _e5095 = local_177;
            let _e5096 = w_8;
            let _e5097 = boca(_e5077, _e5078, _e5095, _e5096);
            in1_5 = (_e5076 * _e5097);
            let _e5100 = fp_1;
            if ((_e5100 & 2i) != 0i) {
                {
                    let _e5105 = p_26;
                    let _e5106 = r_29;
                    let _e5114 = w_8;
                    let _e5115 = caja(_e5105, (_e5106 + vec4<f32>(-0.2f, 0f, 0.2f, 0.2f)), _e5114);
                    let _e5117 = in1_5;
                    rec_4 = (_e5115 * (1f - _e5117));
                    let _e5121 = pared_2;
                    let _e5125 = S(0.74f, 0.67f, 0.54f);
                    let _e5127 = wp;
                    let _e5128 = s_13;
                    let _e5129 = muro(_e5125, 6i, _e5127, _e5128);
                    let _e5130 = mugre;
                    let _e5132 = rec_4;
                    pared_2 = mix(_e5121, (_e5129 * _e5130), vec3((_e5132 * 0.95f)));
                }
            }
            let _e5137 = in1_5;
            if (_e5137 <= 0f) {
                let _e5140 = pared_2;
                return _e5140;
            }
            let _e5141 = p_26;
            let _e5142 = gDp;
            let _e5143 = rev_2;
            b_19 = (_e5141 + (_e5142 * _e5143));
            let _e5148 = b_19;
            let _e5149 = r_29;
            let _e5150 = w_8;
            let _e5151 = caja(_e5148, _e5149, _e5150);
            dj_2 = (1f - _e5151);
            let _e5154 = vE;
            let _e5156 = vE;
            let _e5158 = vE;
            let _e5164 = S_1((vec3<f32>(_e5154.x, _e5156.y, _e5158.z) / vec3(255f)));
            c_24 = _e5164;
            fN = vec2(0f);
            let _e5169 = sub;
            if (_e5169 == 0i) {
                {
                    let _e5172 = b_19;
                    k_14 = (_e5172.y / 0.52f);
                    let _e5177 = k_14;
                    let _e5180 = k_14;
                    e_11 = (min(fract(_e5177), (1f - fract(_e5180))) * 0.52f);
                    let _e5187 = c_24;
                    let _e5193 = w_8;
                    let _e5195 = e_11;
                    v_14 = (_e5187 * (1f - (0.5f * (1f - smoothstep(0.004f, (0.01f + _e5193), _e5195)))));
                    let _e5202 = k_14;
                    if (fract(_e5202) < 0.5f) {
                        local_178 = 0.35f;
                    } else {
                        local_178 = -0.35f;
                    }
                    let _e5210 = local_178;
                    let _e5214 = e_11;
                    fN.y = (_e5210 * (1f - smoothstep(0.01f, 0.03f, _e5214)));
                    let _e5218 = v_14;
                    let _e5221 = n2_;
                    v_14 = (_e5218 * (0.92f + (0.1f * _e5221.y)));
                }
            } else {
                let _e5226 = sub;
                if (_e5226 == 1i) {
                    {
                        let _e5229 = c_24;
                        let _e5231 = wp;
                        let _e5232 = s_13;
                        let _e5233 = muro(_e5229, 12i, _e5231, _e5232);
                        v_14 = _e5233;
                        let _e5234 = b_19;
                        e_12 = (abs((fract((_e5234.x / 0.12f)) - 0.5f)) * 0.12f);
                        let _e5245 = v_14;
                        let _e5249 = w_8;
                        let _e5252 = e_12;
                        let _e5258 = gPx;
                        v_14 = (_e5245 * (1f - ((0.55f * smoothstep((0.055f - _e5249), 0.058f, _e5252)) * (1f - smoothstep(0.02f, 0.08f, _e5258)))));
                    }
                } else {
                    let _e5264 = sub;
                    if (_e5264 == 3i) {
                        {
                            let _e5267 = b_19;
                            u_5 = (_e5267 / vec2<f32>(0.25f, 0.15f));
                            let _e5274 = u_5;
                            let _e5277 = u_5;
                            let _e5279 = floor(_e5277.y);
                            u_5.x = (_e5274.x + (0.5f * (_e5279 - (floor((_e5279 / 2f)) * 2f))));
                            let _e5287 = u_5;
                            f_10 = abs((fract(_e5287) - vec2(0.5f)));
                            let _e5294 = c_24;
                            let _e5296 = wp;
                            let _e5297 = s_13;
                            let _e5298 = muro(_e5294, 4i, _e5296, _e5297);
                            v_14 = _e5298;
                            let _e5299 = v_14;
                            let _e5303 = S(0.07f, 0.06f, 0.05f);
                            let _e5305 = w_8;
                            let _e5310 = f_10;
                            let _e5314 = w_8;
                            let _e5319 = f_10;
                            let _e5324 = b_19;
                            let _e5328 = b_19;
                            let _e5330 = top;
                            v_14 = mix(_e5299, _e5303, vec3((((smoothstep((0.27f + (_e5305 * 4f)), 0.25f, _e5310.x) * smoothstep((0.36f + (_e5314 * 6f)), 0.33f, _e5319.y)) * step(0.45f, _e5324.y)) * step(_e5328.y, (_e5330 - 0.12f)))));
                        }
                    } else {
                        let _e5337 = b_19;
                        let _e5339 = a_30;
                        let _e5341 = c_24;
                        let _e5342 = fp_1;
                        if ((_e5342 & 16i) != 0i) {
                            local_179 = -1i;
                        } else {
                            let _e5349 = q_17;
                            local_179 = _e5349;
                        }
                        let _e5351 = local_179;
                        let _e5352 = cierre(_e5337, (2f * _e5339), _e5341, _e5351);
                        v_14 = _e5352;
                    }
                }
            }
            let _e5353 = kind;
            let _e5356 = sub;
            let _e5360 = hz;
            if (((_e5353 == 4i) && (_e5356 < 2i)) && (_e5360 < 0.4f)) {
                local_180 = 1f;
            } else {
                local_180 = 0f;
            }
            let _e5367 = local_180;
            pu = _e5367;
            let _e5369 = pu;
            if (_e5369 > 0f) {
                {
                    let _e5372 = b_19;
                    let _e5374 = a_30;
                    let _e5381 = b_19;
                    d_19 = abs(max((abs((_e5372.x - (_e5374 * 0.4f))) - 0.42f), (abs((_e5381.y - 1.05f)) - 0.95f)));
                    let _e5391 = v_14;
                    let _e5397 = w_8;
                    let _e5399 = d_19;
                    v_14 = (_e5391 * (1f - (0.6f * (1f - smoothstep(0.006f, (0.01f + _e5397), _e5399)))));
                }
            }
            let _e5405 = kind;
            let _e5408 = sub;
            let _e5412 = fp_1;
            let _e5417 = hz;
            if (((_e5405 == 4i) && (_e5408 != 3i)) && (((_e5412 & 16i) == 0i) || (_e5417 < 0.3f))) {
                {
                    let _e5423 = b_19;
                    let _e5424 = a_30;
                    let _e5434 = vid(14i, ((_e5423 - vec2<f32>((-(_e5424) * 0.35f), 1.62f)) / vec2(0.62f)));
                    g_11 = _e5434;
                    let _e5436 = v_14;
                    let _e5437 = g_11;
                    let _e5439 = g_11;
                    v_14 = mix(_e5436, _e5437.xyz, vec3(_e5439.w));
                }
            }
            let _e5443 = v_14;
            let _e5448 = b_19;
            let _e5450 = n2_;
            v_14 = (_e5443 * (0.7f + (0.3f * smoothstep(0f, 0.7f, (_e5448.y + (_e5450.x * 0.3f))))));
            fRough = 0.5f;
            let _e5460 = b_19;
            let _e5461 = r_29;
            let _e5462 = rev_2;
            let _e5463 = solHueco(_e5460, _e5461, _e5462);
            fSun = _e5463;
            fSky = 0.8f;
            let _e5465 = vNw;
            gN = _e5465;
            let _e5466 = dj_2;
            if (_e5466 > 0.5f) {
                {
                    let _e5469 = pared_2;
                    v_14 = (_e5469 * 0.8f);
                    let _e5472 = p_26;
                    let _e5473 = r_29;
                    let _e5474 = nJamba(_e5472, _e5473);
                    gN = _e5474;
                    fRough = 0.9f;
                }
            }
            let _e5476 = l0_3;
            let _e5477 = in1_5;
            junta(_e5476, _e5477);
            let _e5478 = pared_2;
            let _e5479 = v_14;
            let _e5480 = in1_5;
            return mix(_e5478, _e5479, vec3(_e5480));
        }
    }
    let _e5483 = kind;
    if (_e5483 == 7i) {
        {
            {
                let _e5487 = p_26;
                let _e5489 = bw_2;
                let _e5495 = bw_2;
                let _e5500 = w_8;
                let _e5501 = bx(_e5487.x, ((-(_e5489) * 0.5f) + 0.24f), ((_e5495 * 0.5f) - 0.24f), _e5500);
                pi_1 = (1f - _e5501);
                let _e5504 = y_9;
                let _e5507 = w_8;
                let _e5508 = bx(_e5504, 3.52f, 3.86f, _e5507);
                ca = _e5508;
                let _e5512 = w_8;
                let _e5515 = w_8;
                let _e5517 = y_9;
                ba_2 = (1f - smoothstep((0.34f - _e5512), (0.34f + _e5515), _e5517));
                let _e5521 = pared_2;
                let _e5523 = pi_1;
                let _e5525 = y_9;
                let _e5528 = w_8;
                let _e5529 = bx(_e5525, 3.46f, 3.52f, _e5528);
                let _e5532 = y_9;
                let _e5535 = w_8;
                let _e5536 = bx(_e5532, 0.34f, 0.37f, _e5535);
                pared_2 = (_e5521 * (1f - (_e5523 * ((0.22f * _e5529) + (0.3f * _e5536)))));
                let _e5542 = pared_2;
                let _e5543 = trim;
                let _e5544 = pi_1;
                let _e5545 = ca;
                pared_2 = mix(_e5542, _e5543, vec3(((_e5544 * _e5545) * 0.5f)));
                let _e5551 = pared_2;
                let _e5554 = ba_2;
                let _e5556 = pi_1;
                pared_2 = (_e5551 * (1f - ((0.12f * _e5554) * _e5556)));
            }
            let _e5560 = bw_2;
            cw_1 = _e5560;
            let _e5562 = cw_1;
            let _e5570 = cw_1;
            r_30 = vec4<f32>(((-(_e5562) * 0.5f) + 0.24f), -0.5f, ((_e5570 * 0.5f) - 0.24f), 3.9f);
            let _e5578 = p_26;
            let _e5579 = r_30;
            let _e5580 = w_8;
            let _e5581 = caja(_e5578, _e5579, _e5580);
            in1_6 = _e5581;
            let _e5583 = in1_6;
            if (_e5583 <= 0f) {
                let _e5586 = pared_2;
                return _e5586;
            }
            let _e5587 = gDl;
            if (_e5587.y > 0f) {
                let _e5592 = y_9;
                let _e5594 = gDl;
                local_181 = ((4.3f - _e5592) / max(_e5594.y, 0.001f));
            } else {
                let _e5599 = y_9;
                let _e5602 = gDl;
                local_181 = ((_e5599 + 0.02f) / max(-(_e5602.y), 0.001f));
            }
            let _e5609 = local_181;
            ty_1 = _e5609;
            let _e5612 = gDl;
            let _e5615 = ty_1;
            t_12 = min((3.8f / _e5612.z), _e5615);
            let _e5618 = m_8;
            let _e5620 = wp;
            let _e5623 = m_8;
            let _e5626 = gDl;
            let _e5628 = t_12;
            let _e5631 = y_9;
            let _e5632 = gDl;
            let _e5634 = t_12;
            let _e5637 = gDl;
            let _e5639 = t_12;
            e_13 = vec3<f32>((((_e5618.x + _e5620.x) - _e5623.x) + (_e5626.x * _e5628)), (_e5631 + (_e5632.y * _e5634)), (_e5637.z * _e5639));
            fN = vec2(0f);
            let _e5646 = p_26;
            let _e5647 = r_30;
            let _e5648 = jamba(_e5646, _e5647);
            jz = _e5648;
            let _e5650 = jz;
            if (_e5650 < 0.52f) {
                {
                    let _e5653 = p_26;
                    let _e5654 = gDp;
                    let _e5655 = jz;
                    a_31 = (_e5653 + (_e5654 * _e5655));
                    let _e5659 = p_26;
                    let _e5660 = r_30;
                    let _e5661 = nJamba(_e5659, _e5660);
                    gN = _e5661;
                    let _e5665 = S(0.78f, 0.73f, 0.64f);
                    let _e5667 = jz;
                    let _e5668 = bw_2;
                    let _e5672 = a_31;
                    let _e5675 = s_13;
                    let _e5676 = muro(_e5665, 6i, vec2<f32>((_e5667 + (_e5668 * 7f)), _e5672.y), _e5675);
                    let _e5677 = mugre;
                    let _e5683 = a_31;
                    c_25 = ((_e5676 * _e5677) * (0.75f + (0.25f * smoothstep(0f, 0.5f, _e5683.y))));
                    let _e5689 = a_31;
                    let _e5690 = r_30;
                    let _e5691 = jz;
                    let _e5692 = solHueco(_e5689, _e5690, _e5691);
                    fSun = _e5692;
                    let _e5694 = jz;
                    fSky = (0.8f - (_e5694 * 0.4f));
                    let _e5698 = c_25;
                    let _e5706 = global.U_DE[6];
                    fGlow = (((_e5698 * vec3<f32>(1f, 0.74f, 0.44f)) * _e5706.x) * 0.25f);
                    let _e5711 = l0_3;
                    let _e5712 = in1_6;
                    junta(_e5711, _e5712);
                    let _e5713 = pared_2;
                    let _e5714 = c_25;
                    let _e5715 = in1_6;
                    return mix(_e5713, _e5714, vec3(_e5715));
                }
            }
            let _e5718 = t_12;
            let _e5719 = ty_1;
            if (_e5718 < _e5719) {
                {
                    let _e5721 = e_13;
                    u_6 = (_e5721.x / 4.6f);
                    let _e5726 = u_6;
                    bc_2 = floor(_e5726);
                    let _e5729 = u_6;
                    let _e5735 = e_13;
                    b_20 = vec2<f32>(((fract(_e5729) - 0.5f) * 4.6f), _e5735.y);
                    let _e5739 = bc_2;
                    k_15 = i32((_e5739 - (floor((_e5739 / 251f)) * 251f)));
                    let _e5747 = k_15;
                    let _e5748 = sd;
                    let _e5751 = hh(_e5747, _e5748, 3i, 1i);
                    tr = i32((_e5751 * 167.99f));
                    let _e5763 = b_20;
                    let _e5764 = g_12;
                    let _e5765 = w_8;
                    let _e5766 = caja(_e5763, _e5764, _e5765);
                    ig = _e5766;
                    let _e5771 = w_8;
                    let _e5773 = b_20;
                    let _e5775 = g_12;
                    let _e5778 = g_12;
                    let _e5780 = b_20;
                    let _e5784 = b_20;
                    let _e5786 = g_12;
                    let _e5789 = g_12;
                    let _e5791 = b_20;
                    let _e5795 = b_20;
                    fr_3 = (1f - smoothstep(0.03f, (0.03f + _e5771), min(min((_e5773.x - _e5775.x), (_e5778.z - _e5780.x)), min(min((_e5784.y - _e5786.y), (_e5789.w - _e5791.y)), abs((abs(_e5795.x) - 0.65f))))));
                    let _e5809 = S(0.7f, 0.62f, 0.5f);
                    let _e5811 = e_13;
                    let _e5813 = e_13;
                    let _e5816 = s_13;
                    let _e5817 = muro(_e5809, 6i, vec2<f32>(_e5811.x, _e5813.y), _e5816);
                    c_25 = _e5817;
                    let _e5818 = tr;
                    let _e5829 = local_182[clamp(((_e5818 % 84i) / 3i), 0i, 27i)];
                    ii = _e5829;
                    let _e5831 = b_20;
                    let _e5841 = ii;
                    let _e5843 = ii;
                    let _e5847 = local_183[_e5843];
                    let _e5849 = sala(_e5831, vec2<f32>(-2.2f, 0f), vec2<f32>(2.2f, 3.1f), 5f, 1.6f, f32(_e5841), _e5847.x);
                    h_10 = _e5849;
                    let _e5851 = c_25;
                    let _e5852 = h_10;
                    let _e5859 = fr_3;
                    let _e5862 = ig;
                    c_25 = mix(_e5851, mix((_e5852 * 0.3f), vec3<f32>(0.04f, 0.03f, 0.025f), vec3(_e5859)), vec3(_e5862));
                    let _e5865 = tr;
                    let _e5870 = k_15;
                    let _e5871 = sd;
                    let _e5874 = hh(_e5870, _e5871, 3i, 2i);
                    let _e5875 = abierto(((_e5865 % 84i) / 3i), _e5874);
                    op = _e5875;
                    let _e5877 = ig;
                    let _e5879 = fr_3;
                    let _e5882 = h_10;
                    let _e5893 = global.U_DE[6];
                    let _e5900 = op;
                    fGlow = (((((_e5877 * (1f - _e5879)) * _e5882) * vec3<f32>(1.1f, 0.95f, 0.75f)) * (0.12f + (0.85f * _e5893.x))) * (0.08f + (0.92f * _e5900)));
                    let _e5904 = ig;
                    let _e5906 = fr_3;
                    fGlass = ((_e5904 * (1f - _e5906)) * 0.6f);
                    let _e5913 = fGlass;
                    fRough = mix(0.9f, 0.06f, _e5913);
                    let _e5915 = op;
                    let _e5918 = k_15;
                    let _e5919 = sd;
                    let _e5922 = hh(_e5918, _e5919, 3i, 3i);
                    if ((_e5915 < 1f) && (_e5922 < 0.8f)) {
                        {
                            let _e5926 = ig;
                            let _e5927 = g_12;
                            let _e5929 = g_12;
                            let _e5931 = op;
                            let _e5933 = b_20;
                            e_14 = (_e5926 * step(mix(_e5927.y, _e5929.w, _e5931), _e5933.y));
                            let _e5938 = b_20;
                            let _e5947 = S(0.58f, 0.59f, 0.59f);
                            let _e5948 = k_15;
                            let _e5949 = cierre((_e5938 - vec2<f32>(0f, 0.35f)), 3.9f, _e5947, _e5948);
                            kk = _e5949;
                            let _e5951 = c_25;
                            let _e5952 = kk;
                            let _e5955 = e_14;
                            c_25 = mix(_e5951, (_e5952 * 0.8f), vec3(_e5955));
                            let _e5958 = fGlow;
                            let _e5960 = e_14;
                            fGlow = (_e5958 * (1f - _e5960));
                            let _e5963 = fGlass;
                            let _e5965 = e_14;
                            fGlass = (_e5963 * (1f - _e5965));
                            fN = vec2(0f);
                            let _e5970 = fRough;
                            let _e5972 = e_14;
                            fRough = mix(_e5970, 0.5f, _e5972);
                        }
                    }
                    let _e5974 = b_20;
                    let _e5979 = b_20;
                    let _e5984 = b_20;
                    if (((abs(_e5974.x) < 1.75f) && (_e5979.y > 2.88f)) && (_e5984.y < 3.54f)) {
                        {
                            let _e5989 = tr;
                            let _e5995 = b_20;
                            let _e6000 = tr;
                            let _e6005 = b_20;
                            a2_ = (vec2<f32>(((f32((_e5989 % 4i)) + 0.5f) - (_e5995.x / 3.5f)), (f32((_e6000 / 4i)) + ((3.54f - _e6005.y) / 0.66f))) / vec2<f32>(4f, 42.667f));
                            let _e6017 = a2_;
                            let _e6018 = gPx;
                            let _e6024 = gPx;
                            let _e6028 = textureSampleGrad(tx_tRot, SC, _e6017, vec2<f32>((_e6018 * 0.07f), 0f), vec2<f32>(0f, (_e6024 * 0.035f)));
                            ro = _e6028.xyz;
                            let _e6031 = ro;
                            c_25 = _e6031;
                            let _e6032 = ro;
                            let _e6037 = global.U_DE[6];
                            fGlow = (_e6032 * (0.05f + (0.6f * _e6037.x)));
                        }
                    }
                    let _e6042 = vNw;
                    gN = _e6042;
                }
            } else {
                let _e6043 = gDl;
                if (_e6043.y > 0f) {
                    {
                        let _e6050 = S(0.8f, 0.74f, 0.64f);
                        c_25 = _e6050;
                        let _e6051 = e_13;
                        let _e6053 = cw_1;
                        let _e6058 = e_13;
                        let _e6062 = cw_1;
                        lq = vec2<f32>((fract((_e6051.x / _e6053)) - 0.5f), ((_e6058.z - 1.9f) / _e6062));
                        let _e6072 = lq;
                        let _e6080 = global.U_DE[6];
                        fGlow = ((vec3<f32>(1f, 0.8f, 0.5f) * smoothstep(0.09f, 0.07f, length(_e6072))) * (0.5f + (5f * _e6080.x)));
                        gN = vec3<f32>(0f, -1f, 0f);
                    }
                } else {
                    {
                        let _e6093 = S(0.62f, 0.57f, 0.5f);
                        let _e6095 = e_13;
                        let _e6102 = scan(_e6093, 17i, (_e6095.xz / vec2(1.8f)), 0.8f, 0.3f);
                        c_25 = _e6102;
                        gN = vec3<f32>(0f, 1f, 0f);
                    }
                }
            }
            let _e6107 = e_13;
            let _e6109 = wp;
            let _e6111 = m_8;
            let _e6114 = bw_2;
            let _e6121 = r_30;
            let _e6122 = e_13;
            let _e6124 = solHueco((_e6107.xy - vec2<f32>(((_e6109.x - _e6111.x) + (_e6114 * 0.5f)), 0f)), _e6121, _e6122.z);
            fSun = _e6124;
            let _e6129 = e_13;
            fSky = mix(0.75f, 0.3f, smoothstep(0f, 3.6f, _e6129.z));
            let _e6133 = fGlow;
            let _e6134 = c_25;
            let _e6142 = global.U_DE[6];
            fGlow = (_e6133 + (((_e6134 * vec3<f32>(1f, 0.74f, 0.44f)) * _e6142.x) * 0.35f));
            let _e6148 = l0_3;
            let _e6149 = in1_6;
            junta(_e6148, _e6149);
            let _e6150 = pared_2;
            let _e6151 = c_25;
            let _e6152 = in1_6;
            return mix(_e6150, _e6151, vec3(_e6152));
        }
    }
    let _e6155 = vB;
    gr = i32((_e6155.x + 0.5f));
    let _e6161 = vB;
    rot = i32((_e6161.y + 0.5f));
    let _e6167 = vC;
    vin = i32((_e6167.z + 0.5f));
    let _e6173 = vE;
    dx = ((_e6173.w - 128f) * 0.05f);
    let _e6180 = bw_2;
    let _e6187 = bw_2;
    let _e6192 = top;
    r_31 = vec4<f32>(((-(_e6180) * 0.5f) + 0.26f), 0f, ((_e6187 * 0.5f) - 0.26f), _e6192);
    let _e6195 = kind;
    if (_e6195 == 2i) {
        local_184 = 0f;
    } else {
        local_184 = 0.52f;
    }
    let _e6201 = local_184;
    pd_1 = _e6201;
    {
        let _e6203 = pared_2;
        cl_2 = _e6203;
        let _e6205 = y_9;
        let _e6206 = H_3;
        let _e6209 = H_3;
        let _e6210 = w_8;
        let _e6211 = bx(_e6205, (_e6206 - 0.16f), _e6209, _e6210);
        im = _e6211;
        let _e6213 = cl_2;
        let _e6214 = trim;
        let _e6217 = im;
        cl_2 = mix(_e6213, (_e6214 * 0.9f), vec3((_e6217 * 0.8f)));
        let _e6222 = cl_2;
        pared_2 = _e6222;
    }
    let _e6223 = x_10;
    let _e6224 = dx;
    let _e6227 = pd_1;
    let _e6229 = kind;
    if ((abs((_e6223 - _e6224)) < _e6227) || (_e6229 == 2i)) {
        local_185 = 0f;
    } else {
        let _e6234 = zo;
        local_185 = _e6234;
    }
    let _e6236 = local_185;
    y0_1 = _e6236;
    let _e6239 = y0_1;
    r_31.y = _e6239;
    let _e6240 = vC;
    ar = i32((_e6240.x + 0.5f));
    let _e6246 = ar;
    if ((_e6246 & 4i) != 0i) {
        local_187 = 1i;
    } else {
        let _e6252 = ar;
        if ((_e6252 & 8i) != 0i) {
            local_186 = 2i;
        } else {
            local_186 = 0i;
        }
        let _e6260 = local_186;
        local_187 = _e6260;
    }
    let _e6262 = local_187;
    ar = _e6262;
    let _e6263 = p_26;
    let _e6264 = r_31;
    let _e6268 = r_31;
    let _e6270 = r_31;
    let _e6273 = w_8;
    let _e6274 = caja(_e6263, vec4<f32>(_e6264.x, -1f, _e6268.z, _e6270.w), _e6273);
    let _e6275 = p_26;
    let _e6276 = r_31;
    let _e6277 = ar;
    let _e6278 = w_8;
    let _e6279 = boca(_e6275, _e6276, _e6277, _e6278);
    let _e6281 = y0_1;
    let _e6282 = w_8;
    let _e6284 = y0_1;
    let _e6285 = w_8;
    let _e6287 = y_9;
    let _e6288 = y0_1;
    if (_e6288 < 0.01f) {
        local_188 = 1f;
    } else {
        local_188 = 0f;
    }
    let _e6294 = local_188;
    in1_7 = ((_e6274 * _e6279) * smoothstep((_e6281 - _e6282), (_e6284 + _e6285), (_e6287 + _e6294)));
    let _e6299 = rot;
    if (_e6299 < 168i) {
        {
            let _e6302 = bw_2;
            SW = min((_e6302 - 0.5f), 3.5f);
            let _e6308 = SW;
            SH = (_e6308 / 5.333f);
            let _e6312 = x_10;
            let _e6313 = SW;
            let _e6315 = y_9;
            let _e6316 = top;
            let _e6320 = SH;
            u_7 = vec2<f32>((_e6312 / _e6313), (((_e6315 - _e6316) - 0.12f) / _e6320));
            let _e6324 = u_7;
            let _e6329 = u_7;
            let _e6334 = u_7;
            if (((abs(_e6324.x) < 0.5f) && (_e6329.y > 0f)) && (_e6334.y < 1f)) {
                {
                    let _e6339 = rot;
                    let _e6345 = u_7;
                    let _e6348 = rot;
                    let _e6354 = u_7;
                    a2_1 = (vec2<f32>(((f32((_e6339 % 4i)) + 0.5f) - _e6345.x), ((f32((_e6348 / 4i)) + 1f) - _e6354.y)) / vec2<f32>(4f, 42.667f));
                    let _e6363 = a2_1;
                    let _e6364 = gPx;
                    let _e6365 = SW;
                    let _e6372 = gPx;
                    let _e6373 = SH;
                    let _e6378 = textureSampleGrad(tx_tRot, SC, _e6363, vec2<f32>(((_e6364 / _e6365) * 0.25f), 0f), vec2<f32>(0f, ((_e6372 / _e6373) * 0.0234f)));
                    ro_1 = _e6378.xyz;
                    let _e6381 = ro_1;
                    pared_2 = _e6381;
                    fRough = 0.45f;
                    fN = vec2(0f);
                    l0_3.r = 0.45f;
                    l0_3.f = vec2(0f);
                    let _e6390 = ro_1;
                    let _e6393 = global.U_DE[6];
                    let _e6396 = kind;
                    if (_e6396 == 6i) {
                        let _e6401 = gr;
                        let _e6402 = q_17;
                        let _e6408 = abierto(_e6401, (f32((_e6402 % 97i)) / 97f));
                        local_189 = (0.03f + (0.72f * _e6408));
                    } else {
                        local_189 = 0.03f;
                    }
                    let _e6413 = local_189;
                    fGlow = ((_e6390 * _e6393.x) * _e6413);
                    let _e6416 = fGlow;
                    l0_3.e = _e6416;
                }
            }
        }
    }
    let _e6417 = in1_7;
    if (_e6417 <= 0f) {
        let _e6420 = pared_2;
        return _e6420;
    }
    let _e6421 = kind;
    if (_e6421 == 2i) {
        {
            let _e6424 = p_26;
            let _e6425 = gDp;
            let _e6426 = rev_2;
            b_21 = (_e6424 + (_e6425 * _e6426));
            let _e6431 = b_21;
            let _e6432 = r_31;
            let _e6433 = w_8;
            let _e6434 = caja(_e6431, _e6432, _e6433);
            let _e6435 = b_21;
            let _e6436 = r_31;
            let _e6437 = ar;
            let _e6438 = w_8;
            let _e6439 = boca(_e6435, _e6436, _e6437, _e6438);
            dj_3 = (1f - (_e6434 * _e6439));
            let _e6443 = b_21;
            let _e6444 = r_31;
            let _e6446 = r_31;
            let _e6452 = S(0.6f, 0.61f, 0.61f);
            let _e6453 = pi;
            let _e6457 = local_190[_e6453];
            let _e6458 = S_1(_e6457);
            let _e6462 = fg;
            if ((_e6462 & 1i) != 0i) {
                local_191 = -1i;
            } else {
                let _e6469 = q_17;
                local_191 = _e6469;
            }
            let _e6471 = local_191;
            let _e6472 = cierre(_e6443, (_e6444.z - _e6446.x), mix(_e6452, _e6458, vec3(0.35f)), _e6471);
            v_15 = _e6472;
            let _e6474 = v_15;
            let _e6477 = b_21;
            let _e6481 = w_8;
            let _e6482 = bx(_e6477.y, 0f, 0.07f, _e6481);
            v_15 = (_e6474 * (1f - (0.5f * _e6482)));
            let _e6486 = vin;
            if (_e6486 == 7i) {
                {
                    let _e6490 = b_21;
                    let _e6491 = dx;
                    let _e6500 = vid(7i, ((_e6490 - vec2<f32>((_e6491 * 0.4f), 1.6f)) / vec2(1.05f)));
                    g_13 = _e6500;
                    let _e6502 = v_15;
                    let _e6503 = g_13;
                    let _e6505 = g_13;
                    v_15 = mix(_e6502, _e6503.xyz, vec3(_e6505.w));
                }
            }
            let _e6509 = b_21;
            let _e6510 = r_31;
            let _e6511 = rev_2;
            let _e6512 = solHueco(_e6509, _e6510, _e6511);
            fSun = _e6512;
            fSky = 0.85f;
            let _e6514 = vNw;
            gN = _e6514;
            let _e6515 = dj_3;
            if (_e6515 > 0.5f) {
                {
                    let _e6518 = pared_2;
                    v_15 = (_e6518 * 0.8f);
                    let _e6521 = p_26;
                    let _e6522 = r_31;
                    let _e6523 = nJamba(_e6521, _e6522);
                    gN = _e6523;
                    fRough = 0.9f;
                    fN = vec2(0f);
                }
            }
            let _e6527 = l0_3;
            let _e6528 = in1_7;
            junta(_e6527, _e6528);
            let _e6529 = pared_2;
            let _e6530 = v_15;
            let _e6531 = in1_7;
            return mix(_e6529, _e6530, vec3(_e6531));
        }
    }
    {
        let _e6534 = p_26;
        let _e6535 = gDp;
        let _e6536 = rev_2;
        b_22 = (_e6534 + (_e6535 * _e6536));
        let _e6541 = b_22;
        let _e6542 = r_31;
        let _e6543 = w_8;
        let _e6544 = caja(_e6541, _e6542, _e6543);
        let _e6545 = b_22;
        let _e6546 = r_31;
        let _e6547 = ar;
        let _e6548 = w_8;
        let _e6549 = boca(_e6545, _e6546, _e6547, _e6548);
        dj_4 = (1f - (_e6544 * _e6549));
        let _e6553 = rev_2;
        let _e6554 = p_26;
        let _e6555 = r_31;
        let _e6556 = jamba(_e6554, _e6555);
        z_11 = min(_e6553, _e6556);
        let _e6559 = r_31;
        let _e6561 = r_31;
        W_3 = (_e6559.z - _e6561.x);
        let _e6566 = W_3;
        pn_1 = max(1f, floor((_e6566 / 1.7f)));
        let _e6572 = W_3;
        let _e6573 = pn_1;
        c0_2 = (_e6572 / _e6573);
        let _e6576 = b_22;
        let _e6578 = r_31;
        let _e6581 = r_31;
        let _e6583 = b_22;
        let _e6587 = b_22;
        let _e6589 = r_31;
        let _e6592 = r_31;
        let _e6594 = b_22;
        ed_3 = min(min((_e6576.x - _e6578.x), (_e6581.z - _e6583.x)), min((_e6587.y - _e6589.y), (_e6592.w - _e6594.y)));
        let _e6600 = b_22;
        let _e6602 = r_31;
        let _e6605 = c0_2;
        let _e6613 = c0_2;
        xm_1 = (abs((fract((((_e6600.x - _e6602.x) / _e6605) + 0.5f)) - 0.5f)) * _e6613);
        let _e6616 = b_22;
        let _e6618 = dx;
        let _e6621 = pd_1;
        dd = abs((abs((_e6616.x - _e6618)) - _e6621));
        let _e6625 = b_22;
        let _e6627 = dx;
        let _e6630 = pd_1;
        pu_1 = step(abs((_e6625.x - _e6627)), _e6630);
        let _e6633 = xm_1;
        let _e6635 = b_22;
        let _e6637 = dx;
        let _e6640 = pd_1;
        xm_1 = mix(_e6633, 1f, step(abs((_e6635.x - _e6637)), (_e6640 + 0.35f)));
        let _e6647 = w_8;
        let _e6650 = w_8;
        let _e6652 = ed_3;
        let _e6653 = xm_1;
        let _e6654 = dd;
        fr_4 = (1f - smoothstep((0.028f - _e6647), (0.028f + _e6650), min(_e6652, min(_e6653, _e6654))));
        let _e6660 = ar;
        if (_e6660 > 0i) {
            let _e6663 = fr_4;
            let _e6665 = b_22;
            let _e6670 = r_31;
            let _e6671 = ar;
            let _e6672 = w_8;
            let _e6673 = boca((_e6665 + vec2<f32>(0f, 0.05f)), _e6670, _e6671, _e6672);
            fr_4 = max(_e6663, (1f - _e6673));
        }
        let _e6676 = pu_1;
        if (_e6676 > 0.5f) {
            {
                let _e6679 = fr_4;
                let _e6682 = w_8;
                let _e6685 = w_8;
                let _e6687 = pd_1;
                let _e6688 = b_22;
                let _e6690 = dx;
                let _e6694 = b_22;
                let _e6699 = b_22;
                fr_4 = max(_e6679, (1f - smoothstep((0.06f - _e6682), (0.06f + _e6685), min((_e6687 - abs((_e6688.x - _e6690))), min(abs((_e6694.y - 2.12f)), (_e6699.y - 0.02f))))));
            }
        }
        let _e6708 = sub;
        if (_e6708 == 1i) {
            let _e6711 = fr_4;
            let _e6715 = w_8;
            let _e6717 = b_22;
            fr_4 = max(_e6711, (1f - smoothstep(0.02f, (0.02f + _e6715), abs((_e6717.y - 2.2f)))));
        }
        let _e6725 = q_17;
        let _e6729 = hh(_e6725, 5i, 1i, 0i);
        ab_1 = _e6729;
        let _e6731 = gr;
        let _e6732 = hz;
        let _e6733 = abierto(_e6731, _e6732);
        op_1 = _e6733;
        let _e6735 = op_1;
        let _e6736 = ab_1;
        let _e6741 = global.U_DE[4];
        let _e6748 = global.U_DE[4];
        if (((_e6736 > 0.6f) && (_e6741.x > 15f)) && (_e6748.x < 23.3f)) {
            local_192 = 0.42f;
        } else {
            local_192 = 0f;
        }
        let _e6756 = local_192;
        noche = max(_e6735, _e6756);
        let _e6759 = vE;
        ii_1 = i32((_e6759.z + 0.5f));
        let _e6765 = vin;
        vac = (_e6765 == 7i);
        let _e6769 = vac;
        if _e6769 {
            let _e6770 = noche;
            noche = (_e6770 * 0f);
        }
        let _e6773 = gPx;
        if (_e6773 < 0.25f) {
            let _e6776 = b_22;
            let _e6777 = bw_2;
            let _e6785 = bw_2;
            let _e6794 = ii_1;
            let _e6796 = hz;
            if (_e6796 < 0.5f) {
                let _e6799 = ii_1;
                let _e6803 = local_193[_e6799];
                local_195 = _e6803.x;
            } else {
                let _e6805 = ii_1;
                let _e6809 = local_194[_e6805];
                local_195 = _e6809.y;
            }
            let _e6812 = local_195;
            let _e6813 = sala(_e6776, vec2<f32>(-(max((_e6777 * 0.5f), 2f)), 0f), vec2<f32>(max((_e6785 * 0.5f), 2f), 3.05f), 5.2f, 1.55f, f32(_e6794), _e6812);
            local_196 = _e6813;
        } else {
            local_196 = vec3<f32>(0.35f, 0.3f, 0.24f);
        }
        let _e6819 = local_196;
        h_11 = _e6819;
        let _e6822 = fr_4;
        g_14 = (1f - _e6822);
        let _e6825 = h_11;
        let _e6828 = cf_2;
        let _e6831 = fr_4;
        v_16 = mix((_e6825 * 0.22f), (_e6828 * 0.8f), vec3(_e6831));
        let _e6835 = gr;
        let _e6838 = gr;
        let _e6842 = gr;
        let _e6846 = gr;
        if ((((_e6835 == 3i) || (_e6838 == 9i)) || (_e6842 == 24i)) || (_e6846 == 21i)) {
            local_197 = vec3<f32>(0.92f, 1f, 1.04f);
        } else {
            local_197 = vec3<f32>(1.12f, 0.98f, 0.78f);
        }
        let _e6859 = local_197;
        lc = _e6859;
        let _e6861 = g_14;
        let _e6862 = h_11;
        let _e6864 = lc;
        let _e6866 = vac;
        if _e6866 {
            local_198 = 0.01f;
        } else {
            let _e6870 = op_1;
            let _e6873 = noche;
            let _e6876 = global.U_DE[6];
            local_198 = ((0.02f + (0.055f * _e6870)) + ((_e6873 * _e6876.x) * 0.95f));
        }
        let _e6883 = local_198;
        fGlow = (((_e6861 * _e6862) * _e6864) * _e6883);
        let _e6885 = gPx;
        if (_e6885 < 0.06f) {
            {
                let _e6888 = hz;
                let _e6892 = b_22;
                let _e6893 = dx;
                let _e6894 = dx;
                if (_e6894 > 0f) {
                    local_199 = -1f;
                } else {
                    local_199 = 1f;
                }
                let _e6901 = local_199;
                let _e6911 = vid(i32((_e6888 * 1.99f)), ((_e6892 - vec2<f32>((_e6893 + (_e6901 * 0.82f)), 1.45f)) / vec2(0.36f)));
                k_16 = _e6911;
                let _e6913 = vin;
                if (_e6913 == 7i) {
                    let _e6917 = b_22;
                    let _e6918 = dx;
                    let _e6928 = vid(7i, ((_e6917 - vec2<f32>((-(_e6918) * 0.5f), 1.5f)) / vec2(0.95f)));
                    k_16 = _e6928;
                }
                let _e6929 = vin;
                let _e6930 = b_22;
                let _e6931 = dx;
                let _e6937 = vin;
                let _e6940 = vin;
                if ((_e6937 == 9i) || (_e6940 == 10i)) {
                    local_200 = 1.75f;
                } else {
                    local_200 = 1.45f;
                }
                let _e6947 = local_200;
                let _e6950 = vin;
                if (_e6950 == 9i) {
                    local_202 = 1.5f;
                } else {
                    let _e6954 = vin;
                    if (_e6954 == 10i) {
                        local_201 = 0.8f;
                    } else {
                        local_201 = 0.72f;
                    }
                    let _e6960 = local_201;
                    local_202 = _e6960;
                }
                let _e6962 = local_202;
                let _e6965 = vid(_e6929, ((_e6930 - vec2<f32>(((-(_e6931) * 0.55f) - 0.2f), _e6947)) / vec2(_e6962)));
                k2_ = _e6965;
                let _e6968 = b_22;
                let _e6969 = dx;
                let _e6976 = vid(3i, ((_e6968 - vec2<f32>(_e6969, 1.35f)) / vec2(0.3f)));
                k3_ = _e6976;
                let _e6978 = vin;
                let _e6981 = vin;
                if ((_e6978 > 0i) && (_e6981 != 7i)) {
                    {
                        let _e6985 = v_16;
                        let _e6986 = k2_;
                        let _e6990 = k2_;
                        let _e6992 = g_14;
                        v_16 = mix(_e6985, (_e6986.xyz * 0.8f), vec3((_e6990.w * _e6992)));
                        let _e6996 = fGlow;
                        let _e6998 = k2_;
                        fGlow = (_e6996 * (1f - (_e6998.w * 0.85f)));
                    }
                }
                let _e7005 = k3_;
                let _e7008 = hz;
                k3_.w = (_e7005.w * step(0.4f, _e7008));
                let _e7011 = v_16;
                let _e7012 = k3_;
                let _e7016 = k3_;
                let _e7018 = g_14;
                v_16 = mix(_e7011, (_e7012.xyz * 0.8f), vec3((_e7016.w * _e7018)));
                let _e7022 = v_16;
                let _e7023 = k_16;
                let _e7027 = k_16;
                let _e7029 = g_14;
                v_16 = mix(_e7022, (_e7023.xyz * 0.8f), vec3((_e7027.w * _e7029)));
                let _e7033 = fGlow;
                let _e7035 = k_16;
                let _e7037 = k3_;
                fGlow = (_e7033 * (1f - (max(_e7035.w, _e7037.w) * 0.85f)));
            }
        }
        let _e7044 = pu_1;
        let _e7045 = b_22;
        let _e7046 = dx;
        let _e7047 = hz;
        if (_e7047 < 0.5f) {
            local_203 = 0.36f;
        } else {
            local_203 = -0.4f;
        }
        let _e7054 = local_203;
        let _e7057 = dx;
        let _e7058 = hz;
        if (_e7058 < 0.5f) {
            local_204 = 0.4f;
        } else {
            local_204 = -0.36f;
        }
        let _e7065 = local_204;
        let _e7069 = w_8;
        let _e7070 = caja(_e7045, vec4<f32>((_e7046 + _e7054), 0.85f, (_e7057 + _e7065), 1.45f), _e7069);
        ti_1 = (_e7044 * _e7070);
        let _e7073 = v_16;
        let _e7077 = S(0.8f, 0.8f, 0.79f);
        let _e7078 = ti_1;
        v_16 = mix(_e7073, _e7077, vec3(_e7078));
        let _e7081 = g_14;
        let _e7083 = ti_1;
        g_14 = (_e7081 * (1f - _e7083));
        let _e7086 = ti_1;
        let _e7089 = in1_7;
        fMetal = ((_e7086 * 0.8f) * _e7089);
        let _e7091 = fGlow;
        let _e7093 = ti_1;
        fGlow = (_e7091 * (1f - _e7093));
        let _e7096 = g_14;
        fGlass = _e7096;
        let _e7099 = g_14;
        fRough = mix(0.4f, 0.04f, _e7099);
        fN = vec2(0f);
        let _e7103 = b_22;
        let _e7104 = r_31;
        let _e7105 = rev_2;
        let _e7106 = solHueco(_e7103, _e7104, _e7105);
        fSun = _e7106;
        fSky = 0.75f;
        let _e7108 = vNw;
        gN = _e7108;
        let _e7109 = g_14;
        if (_e7109 > 0.5f) {
            {
                let _e7112 = b_22;
                let _e7114 = r_31;
                let _e7117 = c0_2;
                let _e7120 = hz;
                k_17 = (floor(((_e7112.x - _e7114.x) / _e7117)) + (_e7120 * 31f));
                let _e7125 = vNw;
                let _e7126 = gT;
                let _e7127 = k_17;
                let _e7128 = h11_(_e7127);
                let _e7134 = b_22;
                let _e7138 = k_17;
                let _e7146 = k_17;
                let _e7149 = h11_((_e7146 + 5f));
                gN = normalize(((_e7125 + (_e7126 * (((_e7128 - 0.5f) * 0.02f) + (0.004f * sin(((_e7134.y * 2f) + _e7138)))))) + vec3<f32>(0f, ((_e7149 - 0.5f) * 0.016f), 0f)));
            }
        }
        let _e7158 = dj_4;
        if (_e7158 > 0.5f) {
            {
                let _e7161 = p_26;
                let _e7162 = r_31;
                let _e7163 = nJamba(_e7161, _e7162);
                n_13 = _e7163;
                let _e7165 = n_13;
                let _e7169 = y0_1;
                if ((_e7165.y > 0.5f) && (_e7169 < 0.01f)) {
                    let _e7176 = S(0.5f, 0.48f, 0.45f);
                    local_205 = _e7176;
                } else {
                    let _e7177 = pared_2;
                    local_205 = (_e7177 * 0.8f);
                }
                let _e7181 = local_205;
                v_16 = _e7181;
                let _e7182 = n_13;
                gN = _e7182;
                let _e7183 = p_26;
                let _e7184 = gDp;
                let _e7185 = z_11;
                let _e7188 = r_31;
                let _e7189 = z_11;
                let _e7190 = solHueco((_e7183 + (_e7184 * _e7185)), _e7188, _e7189);
                fSun = _e7190;
                fSky = 0.75f;
                fGlass = 0f;
                fRough = 0.8f;
                let _e7194 = lc;
                let _e7197 = global.U_DE[6];
                let _e7200 = noche;
                fGlow = (((_e7194 * _e7197.x) * _e7200) * 0.05f);
            }
        }
        let _e7204 = op_1;
        let _e7207 = vac;
        let _e7210 = ab_1;
        let _e7213 = hz;
        if (((_e7204 < 1f) && !(_e7207)) && ((_e7210 < 0.72f) || (_e7213 < 0.1f))) {
            {
                let _e7218 = y0_1;
                let _e7219 = r_31;
                let _e7221 = op_1;
                yb_2 = mix(_e7218, _e7219.w, _e7221);
                let _e7224 = yb_2;
                let _e7225 = w_8;
                let _e7227 = yb_2;
                let _e7228 = w_8;
                let _e7230 = b_22;
                let _e7234 = dj_4;
                e_15 = (smoothstep((_e7224 - _e7225), (_e7227 + _e7228), _e7230.y) * (1f - _e7234));
                let _e7238 = e_15;
                if (_e7238 > 0f) {
                    {
                        let _e7241 = b_22;
                        let _e7242 = W_3;
                        let _e7246 = S(0.6f, 0.61f, 0.61f);
                        let _e7247 = pi;
                        let _e7251 = local_206[_e7247];
                        let _e7252 = S_1(_e7251);
                        let _e7256 = q_17;
                        let _e7257 = cierre(_e7241, _e7242, mix(_e7246, _e7252, vec3(0.35f)), _e7256);
                        k_18 = _e7257;
                        let _e7259 = k_18;
                        let _e7262 = b_22;
                        let _e7264 = yb_2;
                        let _e7265 = yb_2;
                        let _e7268 = w_8;
                        let _e7269 = bx(_e7262.y, _e7264, (_e7265 + 0.07f), _e7268);
                        k_18 = (_e7259 * (1f - (0.6f * _e7269)));
                        let _e7273 = v_16;
                        let _e7274 = k_18;
                        let _e7275 = e_15;
                        v_16 = mix(_e7273, _e7274, vec3(_e7275));
                        let _e7278 = fGlow;
                        let _e7280 = e_15;
                        fGlow = (_e7278 * (1f - _e7280));
                        let _e7283 = fGlass;
                        let _e7285 = e_15;
                        fGlass = (_e7283 * (1f - _e7285));
                        let _e7288 = fRough;
                        let _e7290 = e_15;
                        fRough = mix(_e7288, 0.5f, _e7290);
                        let _e7292 = fMetal;
                        let _e7294 = e_15;
                        fMetal = (_e7292 * (1f - _e7294));
                        let _e7297 = fSun;
                        let _e7298 = b_22;
                        let _e7299 = r_31;
                        let _e7300 = rev_2;
                        let _e7301 = solHueco(_e7298, _e7299, _e7300);
                        let _e7302 = e_15;
                        fSun = mix(_e7297, _e7301, _e7302);
                        let _e7304 = fSky;
                        let _e7306 = e_15;
                        fSky = mix(_e7304, 0.85f, _e7306);
                        let _e7308 = e_15;
                        if (_e7308 > 0.5f) {
                            let _e7311 = vNw;
                            gN = _e7311;
                        }
                    }
                }
            }
        }
        let _e7312 = l0_3;
        let _e7313 = in1_7;
        junta(_e7312, _e7313);
        let _e7314 = pared_2;
        let _e7315 = v_16;
        let _e7316 = in1_7;
        return mix(_e7314, _e7315, vec3(_e7316));
    }
}

fn frag_main() {
    var diffuseColor: vec4<f32>;
    var totalEmissiveRadiance: vec3<f32>;
    var mo_3: f32;
    var roughnessFactor: f32;
    var metalnessFactor: f32;
    var local_207: f32;
    var faceDirection: f32;
    var normal: vec3<f32>;
    var nonPerturbedNormal: vec3<f32>;
    var nf: f32;

    reflectedLight.indirectDiffuse = vec3(1f);
    reflectedLight.indirectSpecular = vec3(1f);
    let _e70 = global.U_DE[0];
    let _e74 = global.U_DE[61];
    let _e78 = global.U_DE[61];
    let _e82 = global.U_DE[2];
    let _e86 = mix(_e70.xyz, _e74.xyz, vec3((_e78.w * _e82.w)));
    let _e89 = global.U_DE[0];
    diffuseColor = vec4<f32>(_e86.x, _e86.y, _e86.z, _e89.w);
    let _e98 = global.U_DE[1];
    let _e102 = global.U_DE[62];
    let _e106 = global.U_DE[61];
    let _e110 = global.U_DE[2];
    totalEmissiveRadiance = mix(_e98.xyz, _e102.xyz, vec3((_e106.w * _e110.w)));
    let _e116 = diffuseColor;
    let _e118 = fachada();
    diffuseColor.x = _e118.x;
    diffuseColor.y = _e118.y;
    diffuseColor.z = _e118.z;
    let _e125 = fGlow;
    let _e126 = diffuseColor;
    let _e128 = diffuseColor;
    let _e146 = vW;
    let _e161 = fLamp;
    let _e164 = fGlass;
    fGlow = (_e125 + (((mix(_e126.xyz, vec3(dot(_e128.xyz, vec3(0.33f))), vec3(0.3f)) * mix(vec3<f32>(1f, 0.82f, 0.62f), vec3<f32>(2.2f, 1.232f, 0.528f), vec3(clamp(((370f - distance(_e146.xz, vec2<f32>(60f, 20f))) / 40f), 0f, 1f)))) * _e161) * (1f - _e164)));
    {
        let _e170 = global.U_DE[7];
        let _e173 = fGlass;
        mo_3 = (_e170.x * (1f - _e173));
        let _e177 = diffuseColor;
        let _e179 = diffuseColor;
        let _e183 = mo_3;
        let _e186 = (_e179.xyz * (1f - (0.26f * _e183)));
        diffuseColor.x = _e186.x;
        diffuseColor.y = _e186.y;
        diffuseColor.z = _e186.z;
        let _e193 = fRough;
        let _e196 = mo_3;
        fRough = (_e193 * (1f - (0.35f * _e196)));
    }
    let _e200 = fRough;
    roughnessFactor = _e200;
    let _e202 = fMetal;
    metalnessFactor = _e202;
    let _e204 = FrontFaP;
    if _e204 {
        local_207 = 1f;
    } else {
        local_207 = -1f;
    }
    let _e209 = local_207;
    faceDirection = _e209;
    let _e211 = vNormal;
    normal = normalize(_e211);
    let _e214 = normal;
    nonPerturbedNormal = _e214;
    {
        let _e218 = vViewPosition;
        nf = (1f / (1f + (length(_e218) * 0.02f)));
        let _e225 = viewMatrix;
        let _e226 = gN;
        let _e227 = gT;
        let _e228 = fN;
        let _e235 = fN;
        let _e239 = nf;
        let _e242 = normalize((_e226 + (((_e227 * _e228.x) + (vec3<f32>(0f, 1f, 0f) * _e235.y)) * _e239)));
        normal = normalize((_e225 * vec4<f32>(_e242.x, _e242.y, _e242.z, 0f)).xyz);
    }
    let _e251 = totalEmissiveRadiance;
    let _e252 = fGlow;
    totalEmissiveRadiance = (_e251 + _e252);
    material.specularColor = vec3(0.04f);
    let _e260 = diffuseColor;
    let _e262 = metalnessFactor;
    material.specularColorBlended = mix(vec3(0.04f), _e260.xyz, vec3(_e262));
    let _e266 = diffuseColor;
    material.diffuseColor = _e266.xyz;
    let _e269 = roughnessFactor;
    material.roughness = _e269;
    let _e271 = material;
    let _e275 = fGlass;
    material.specularColor = mix(_e271.specularColor, vec3(0.085f), vec3(_e275));
    let _e279 = material;
    let _e283 = fGlass;
    material.specularColorBlended = mix(_e279.specularColorBlended, vec3(0.085f), vec3(_e283));
    directLight.color = vec3(1f);
    let _e290 = directLight;
    let _e292 = fSun;
    directLight.color = (_e290.color * _e292);
    let _e295 = reflectedLight;
    let _e297 = fSky;
    reflectedLight.indirectDiffuse = (_e295.indirectDiffuse * _e297);
    let _e300 = reflectedLight;
    let _e302 = fSky;
    let _e308 = fGlass;
    reflectedLight.indirectSpecular = (_e300.indirectSpecular * mix(((_e302 * 0.8f) + 0.2f), 1f, _e308));
    let _e311 = diffuseColor;
    oBase = _e311;
    let _e312 = totalEmissiveRadiance;
    oEmi = _e312;
    let _e313 = roughnessFactor;
    let _e314 = metalnessFactor;
    let _e315 = material;
    oRM = vec4<f32>(_e313, _e314, _e315.specularColor.x, 1f);
    let _e320 = normal;
    let _e326 = viewMatrix;
    oNor = normalize((vec4<f32>(_e320.x, _e320.y, _e320.z, 0f) * _e326).xyz);
    let _e330 = directLight;
    oSun = _e330.color;
    let _e332 = reflectedLight;
    oDif = _e332.indirectDiffuse;
    let _e334 = reflectedLight;
    oSpe = _e334.indirectSpecular;
    return;
}

fn main_1() {
    frag_main();
    let _e63 = oBase;
    salP = _e63;
    return;
}


struct Sal {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec4<f32>,
  @location(1) wn: vec3<f32>,
  @location(2) vM: vec2<f32>,
  @location(3) vW: vec3<f32>,
  @location(4) @interpolate(flat) vNw: vec3<f32>,
  @location(5) @interpolate(flat) vA: vec4<f32>,
  @location(6) @interpolate(flat) vB: vec4<f32>,
  @location(7) @interpolate(flat) vC: vec4<f32>,
  @location(8) @interpolate(flat) vD: vec4<f32>,
  @location(9) @interpolate(flat) vE: vec4<f32>,
  @location(10) @interpolate(flat) vDim: vec2<f32>,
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
  vA = i.vA;
  vB = i.vB;
  vC = i.vC;
  vD = i.vD;
  vE = i.vE;
  vDim = i.vDim;
  frag_main();
  oBase = vec4<f32>(oBase.rgb * mix(0.5, 1.0, max(max(oSun.x, step(gSl.z, 0.02)), global.U_DE[2].z)), oBase.a);

  var p = pbr_types::pbr_input_new();
  p.material.base_color = vec4<f32>(clamp(oBase.rgb, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
  p.material.emissive = vec4<f32>(max(oEmi, vec3<f32>(0.0)) * global.U_DE[3].w * view.exposure, 0.0);
  p.material.perceptual_roughness = clamp(oRM.x, 0.045, 1.0); p.material.metallic = clamp(oRM.y, 0.0, 1.0);
  var deja = clamp(oSpe.x, 0.0, 1.0);
  if (fGlass > 0.0) {
    let rebota = reflect(normalize(i.wp.xyz - view.world_position), normalize(oNor));
    let rumbo = atan2(rebota.z, rebota.x) * 7.0 + dot(i.vW.xz, vec2<f32>(0.021, 0.027));
    let cornisa = 0.32 + 0.30 * fract(sin(floor(rumbo) * 12.9898) * 43758.547) + 0.05 * step(0.5, fract(rumbo * 3.0));
    deja *= 1.0 - 0.9 * fGlass * (1.0 - smoothstep(cornisa - 0.02, cornisa + 0.02, rebota.y / max(length(rebota.xz), 0.05)));
  }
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
