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
    var H: f32 = 0.135f;
    var fw: f32;
    var p_16: vec2<f32>;
    var r_2: f32;
    var A: f32;
    var u: f32;
    var id: vec2<f32>;
    var f_1: vec2<f32>;
    var e_2: vec2<f32>;
    var d_1: f32;
    var b: f32;
    var k_4: f32;
    var t: f32;
    var z: f32;
    var local_3: vec3<f32>;
    var local_4: vec3<f32>;
    var pi: vec3<f32>;
    var g: vec2<f32>;
    var roughnessFactor: f32;
    var metalnessFactor: f32;
    var local_5: f32;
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
            let _e112 = q_2;
            let _e114 = fwidth(_e112.x);
            let _e115 = q_2;
            let _e117 = fwidth(_e115.y);
            fw = (_e114 + _e117);
            let _e120 = q_2;
            let _e121 = q_2;
            let _e124 = vn((_e121 * 3.1f));
            let _e125 = q_2;
            let _e131 = vn(((_e125 * 3.1f) + vec2(9f)));
            p_16 = (_e120 + (vec2<f32>(_e124, _e131) * 0.05f));
            let _e137 = p_16;
            let _e139 = H;
            r_2 = floor((_e137.x / _e139));
            let _e145 = r_2;
            let _e148 = h2_(vec2<f32>(_e145, 4f));
            A = (0.125f + (0.08f * _e148));
            let _e152 = p_16;
            let _e154 = A;
            let _e156 = r_2;
            let _e159 = h2_(vec2<f32>(_e156, 1f));
            u = ((_e152.y / _e154) + (_e159 * 5f));
            let _e164 = r_2;
            let _e165 = u;
            id = vec2<f32>(_e164, floor(_e165));
            let _e169 = p_16;
            let _e171 = H;
            let _e174 = u;
            f_1 = vec2<f32>(fract((_e169.x / _e171)), fract(_e174));
            let _e178 = f_1;
            let _e180 = f_1;
            let _e184 = H;
            let _e185 = A;
            e_2 = (min(_e178, (vec2(1f) - _e180)) * vec2<f32>(_e184, _e185));
            let _e190 = e_2;
            let _e196 = e_2;
            d_1 = length(vec2<f32>(max((0.03f - _e190.x), 0f), max((0.03f - _e196.y), 0f)));
            let _e207 = fw;
            let _e209 = d_1;
            let _e211 = q_2;
            let _e214 = vn((_e211 * 37f));
            b = (1f - smoothstep(0.017f, (0.029f + _e207), (_e209 + (0.012f * (_e214 - 0.5f)))));
            let _e225 = fw;
            k_4 = (1f - smoothstep(0.03f, 0.13f, _e225));
            let _e229 = id;
            let _e233 = h2_((_e229 + vec2(3f)));
            t = _e233;
            let _e235 = id;
            let _e239 = h2_((_e235 + vec2(21f)));
            z = _e239;
            let _e244 = q_2;
            let _e248 = t;
            let _e251 = br(0i, ((_e244 / vec2(1.3f)) + vec2(_e248)));
            let _e257 = t;
            let _e263 = z;
            if (_e263 < 0.25f) {
                local_4 = vec3<f32>(1.1f, 0.93f, 0.76f);
            } else {
                let _e270 = z;
                if (_e270 > 0.8f) {
                    local_3 = vec3<f32>(0.84f, 0.89f, 0.95f);
                } else {
                    local_3 = vec3(1f);
                }
                let _e280 = local_3;
                local_4 = _e280;
            }
            let _e282 = local_4;
            pi = ((mix(vec3(1f), _e251, vec3(0.8f)) * (0.8f + (0.5f * _e257))) * mix(vec3(1f), _e282, vec3(0.8f)));
            let _e288 = c_1;
            let _e297 = q_2;
            let _e300 = vn((_e297 * 60f));
            let _e304 = pi;
            let _e305 = b;
            let _e308 = k_4;
            c_1 = (_e288 * mix(vec3(0.9f), mix((vec3<f32>(0.4f, 0.37f, 0.33f) * (0.8f + (0.4f * _e300))), _e304, vec3(_e305)), vec3(_e308)));
            let _e312 = f_1;
            g = ((_e312 - vec2(0.5f)) * 2f);
            let _e319 = gN;
            let _e321 = gN;
            let _e323 = g;
            let _e324 = g;
            let _e326 = g;
            let _e330 = b;
            let _e332 = k_4;
            let _e334 = q_2;
            let _e337 = vn((_e334 * 24f));
            let _e338 = q_2;
            let _e344 = vn(((_e338 * 24f) + vec2(31f)));
            let _e351 = k_4;
            let _e354 = (_e321.xy + ((((((_e323 * _e324) * _e326) * 0.55f) * _e330) * _e332) + (((vec2<f32>(_e337, _e344) - vec2(0.5f)) * 0.3f) * _e351)));
            gN.x = _e354.x;
            gN.y = _e354.y;
            let _e361 = b;
            let _e362 = k_4;
            gR = mix(0.95f, 0.74f, (_e361 * _e362));
            let _e365 = c_1;
            let _e368 = q_2;
            let _e371 = fb((_e368 * 0.6f));
            c_1 = (_e365 * (0.82f + (0.3f * _e371)));
        }
        let _e375 = diffuseColor;
        let _e377 = c_1;
        diffuseColor.x = _e377.x;
        diffuseColor.y = _e377.y;
        diffuseColor.z = _e377.z;
    }
    let _e384 = gR;
    roughnessFactor = clamp(_e384, 0.05f, 1f);
    let _e391 = global.U_DE[2];
    metalnessFactor = _e391.x;
    let _e394 = FrontFaP;
    if _e394 {
        local_5 = 1f;
    } else {
        local_5 = -1f;
    }
    let _e399 = local_5;
    faceDirection = _e399;
    let _e401 = vNormal;
    let _e403 = faceDirection;
    normal = (normalize(_e401) * _e403);
    let _e406 = normal;
    nonPerturbedNormal = _e406;
    let _e408 = normal;
    let _e409 = vT;
    let _e410 = gN;
    let _e413 = vB;
    let _e414 = gN;
    normal = normalize((_e408 + (((_e409 * _e410.x) + (_e413 * _e414.y)) * 0.9f)));
    let _e422 = totalEmissiveRadiance;
    let _e423 = diffuseColor;
    let _e427 = global.U_DE[6];
    let _e441 = vW;
    let _e457 = global.U_DE[4];
    let _e462 = global.U_DE[4];
    let _e470 = vH;
    let _e473 = vU;
    let _e475 = vP;
    let _e481 = gN;
    let _e484 = (_e481.xy * 0.9f);
    let _e490 = foco(vec3<f32>(_e473.x, max(_e475.y, 0f), 0f), normalize(vec3<f32>(_e484.x, _e484.y, 1f)));
    let _e498 = vW;
    let _e499 = vK;
    let _e501 = torre(_e498, normalize(_e499));
    totalEmissiveRadiance = (_e422 + (((_e423.xyz * _e427.x) * 1f) * ((mix(mix(vec3<f32>(1f, 0.83f, 0.61f), vec3<f32>(1.25f, 0.7f, 0.3f), vec3(clamp(((370f - distance(_e441.xz, vec2<f32>(60f, 20f))) / 40f), 0f, 1f))), _e457.xyz, vec3(_e462.w)) * (0.075f + ((2.2f * (1f - _e470)) * _e490))) + (vec3<f32>(0.92f, 0.87f, 0.79f) * _e501))));
    material.specularColor = vec3(0.04f);
    let _e512 = diffuseColor;
    let _e514 = metalnessFactor;
    material.specularColorBlended = mix(vec3(0.04f), _e512.xyz, vec3(_e514));
    let _e518 = diffuseColor;
    material.diffuseColor = _e518.xyz;
    let _e521 = roughnessFactor;
    material.roughness = _e521;
    directLight.color = vec3(1f);
    let _e525 = diffuseColor;
    oBase = _e525;
    let _e526 = totalEmissiveRadiance;
    oEmi = _e526;
    let _e527 = roughnessFactor;
    let _e528 = metalnessFactor;
    let _e529 = material;
    oRM = vec4<f32>(_e527, _e528, _e529.specularColor.x, 1f);
    let _e534 = normal;
    let _e540 = viewMatrix;
    oNor = normalize((vec4<f32>(_e534.x, _e534.y, _e534.z, 0f) * _e540).xyz);
    let _e544 = directLight;
    oSun = _e544.color;
    let _e546 = reflectedLight;
    oDif = _e546.indirectDiffuse;
    let _e548 = reflectedLight;
    oSpe = _e548.indirectSpecular;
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
