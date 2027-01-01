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
var<private> vT0_: i32;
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

fn rel(l: i32, p: vec2<f32>) -> vec3<f32> {
    var l_1: i32;
    var p_1: vec2<f32>;
    var local: array<vec3<f32>, 23> = MED;

    l_1 = l;
    p_1 = p;
    let _e39 = p_1;
    let _e40 = l_1;
    let _e44 = vec3<f32>(_e39.x, _e39.y, f32(_e40));
    let _e48 = textureSample(tx_tCol, SR, _e44.xy, i32(floor(_e44.z + 0.5)));
    let _e50 = l_1;
    let _e54 = local[_e50];
    return (_e48.xyz / _e54);
}

fn nrm(l_2: i32, p_2: vec2<f32>) -> vec3<f32> {
    var l_3: i32;
    var p_3: vec2<f32>;
    var v_6: vec3<f32>;

    l_3 = l_2;
    p_3 = p_2;
    let _e39 = p_3;
    let _e40 = l_3;
    let _e44 = vec3<f32>(_e39.x, _e39.y, f32(_e40));
    let _e48 = textureSample(tx_tNrm, SR, _e44.xy, i32(floor(_e44.z + 0.5)));
    v_6 = _e48.xyz;
    let _e51 = v_6;
    let _e57 = ((_e51.xy * 2f) - vec2(1f));
    let _e58 = v_6;
    return vec3<f32>(_e57.x, _e57.y, _e58.z);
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
    let _e41 = p_5;
    x0_ = ((floor((_e41.x / 9f)) + 0.5f) * 9f);
    loop {
        let _e54 = k;
        if !((_e54 < 2i)) {
            break;
        }
        {
            let _e61 = x0_;
            let _e62 = k;
            let _e67 = p_5;
            let _e71 = p_5;
            let _e75 = p_5;
            l_4 = vec3<f32>(((_e61 + (f32(_e62) * 9f)) - _e67.x), (0.15f - _e71.y), (2.8f - _e75.z));
            let _e80 = l_4;
            r = length(_e80);
            let _e83 = e;
            let _e84 = n_1;
            let _e85 = l_4;
            let _e87 = r;
            let _e91 = r;
            e = (_e83 + (max((dot(_e84, _e85) / _e87), 0f) * pow(_e91, -1.35f)));
        }
        continuing {
            let _e58 = k;
            k = (_e58 + 1i);
        }
    }
    let _e97 = e;
    return _e97;
}

fn h2_(p_6: vec2<f32>) -> f32 {
    var p_7: vec2<f32>;

    p_7 = p_6;
    let _e40 = p_7;
    p_7 = fract((_e40 * vec2<f32>(0.1031f, 0.103f)));
    let _e46 = p_7;
    let _e47 = p_7;
    let _e48 = p_7;
    p_7 = (_e46 + vec2(dot(_e47, (_e48.yx + vec2(33.33f)))));
    let _e56 = p_7;
    let _e58 = p_7;
    let _e61 = p_7;
    return fract(((_e56.x + _e58.y) * _e61.y));
}

fn vn(p_8: vec2<f32>) -> f32 {
    var p_9: vec2<f32>;
    var i: vec2<f32>;
    var f: vec2<f32>;

    p_9 = p_8;
    let _e40 = p_9;
    i = floor(_e40);
    let _e43 = p_9;
    f = fract(_e43);
    let _e46 = f;
    let _e47 = f;
    let _e51 = f;
    f = ((_e46 * _e47) * (vec2(3f) - (2f * _e51)));
    let _e56 = i;
    let _e57 = h2_(_e56);
    let _e58 = i;
    let _e65 = h2_((_e58 + vec2<f32>(1f, 0f)));
    let _e66 = f;
    let _e69 = i;
    let _e76 = h2_((_e69 + vec2<f32>(0f, 1f)));
    let _e77 = i;
    let _e84 = h2_((_e77 + vec2<f32>(1f, 1f)));
    let _e85 = f;
    let _e88 = f;
    return mix(mix(_e57, _e65, _e66.x), mix(_e76, _e84, _e85.x), _e88.y);
}

fn fb(p_10: vec2<f32>) -> f32 {
    var p_11: vec2<f32>;

    p_11 = p_10;
    let _e40 = p_11;
    let _e41 = vn(_e40);
    let _e44 = p_11;
    let _e50 = vn(((_e44 * 2.13f) + vec2(7f)));
    let _e54 = p_11;
    let _e60 = vn(((_e54 * 4.7f) + vec2(3f)));
    return (((_e41 * 0.55f) + (_e50 * 0.29f)) + (_e60 * 0.16f));
}

fn br(l_5: i32, p_12: vec2<f32>) -> vec3<f32> {
    var l_6: i32;
    var p_13: vec2<f32>;
    var local_1: array<vec3<f32>, 6> = BM;

    l_6 = l_5;
    p_13 = p_12;
    let _e42 = p_13;
    let _e43 = l_6;
    let _e47 = vec3<f32>(_e42.x, _e42.y, f32(_e43));
    let _e51 = textureSample(tx_bCol, SR, _e47.xy, i32(floor(_e47.z + 0.5)));
    let _e53 = l_6;
    let _e57 = local_1[_e53];
    return (_e51.xyz / _e57);
}

fn bn(l_7: i32, p_14: vec2<f32>, k_1: f32) {
    var l_8: i32;
    var p_15: vec2<f32>;
    var k_2: f32;
    var n_2: vec3<f32>;

    l_8 = l_7;
    p_15 = p_14;
    k_2 = k_1;
    let _e44 = p_15;
    let _e45 = l_8;
    let _e49 = vec3<f32>(_e44.x, _e44.y, f32(_e45));
    let _e53 = textureSample(tx_bNrm, SR, _e49.xy, i32(floor(_e49.z + 0.5)));
    n_2 = _e53.xyz;
    let _e56 = gN;
    let _e58 = gN;
    let _e60 = n_2;
    let _e67 = k_2;
    let _e69 = (_e58.xy + (((_e60.xy * 2f) - vec2(1f)) * _e67));
    gN.x = _e69.x;
    gN.y = _e69.y;
    let _e74 = n_2;
    gR = _e74.z;
    return;
}

fn edad(q: vec2<f32>, y: f32) -> f32 {
    var q_1: vec2<f32>;
    var y_1: f32;
    var c: f32;
    var m_2: f32;

    q_1 = q;
    y_1 = y;
    let _e42 = q_1;
    let _e46 = q_1;
    let _e51 = fb(vec2<f32>((_e42.x * 1.7f), (_e46.y * 0.1f)));
    c = _e51;
    let _e53 = q_1;
    let _e59 = fb(((_e53 * 0.23f) + vec2(11f)));
    m_2 = _e59;
    let _e65 = c;
    let _e70 = m_2;
    let _e76 = m_2;
    let _e85 = y_1;
    let _e86 = m_2;
    return (((1f - ((0.34f * smoothstep(0.56f, 0.8f, _e65)) * smoothstep(0.35f, 0.6f, _e70))) * (0.8f + (0.4f * _e76))) * (0.74f + (0.26f * smoothstep(-0.2f, 2.2f, ((_e85 + (_e86 * 1.5f)) - 0.6f)))));
}

fn frag_main() {
    var diffuseColor: vec4<f32>;
    var totalEmissiveRadiance: vec3<f32>;
    var q_2: vec2<f32>;
    var c_1: vec3<f32>;
    var n_3: vec3<f32>;
    var w: f32;
    var k_3: f32;
    var P: f32 = 0.25f;
    var s: f32;
    var w_1: f32;
    var k_4: f32;
    var e_1: f32;
    var s_1: f32;
    var k_5: f32;
    var w_2: f32;
    var s_2: f32;
    var k_6: f32;
    var f_1: f32;
    var T: vec2<f32> = vec2<f32>(3f, 0.92f);
    var g: vec2<f32>;
    var w_3: vec2<f32>;
    var k_7: f32;
    var T_1: vec2<f32> = vec2<f32>(0.4f, 0.2f);
    var b: vec2<f32>;
    var id: vec2<f32>;
    var g_1: vec2<f32>;
    var w_4: f32;
    var j: f32;
    var l_9: f32;
    var n_4: vec3<f32>;
    var P_1: f32 = 1.05f;
    var x_2: f32;
    var w_5: f32;
    var k_8: f32;
    var n_5: vec3<f32>;
    var P_2: f32 = 0.177f;
    var s_3: f32;
    var w_6: f32;
    var k_9: f32;
    var y_2: f32;
    var w_7: f32;
    var l_10: f32;
    var T_2: vec2<f32> = vec2(4f);
    var g_2: vec2<f32>;
    var w_8: vec2<f32>;
    var j_1: f32;
    var n_6: vec3<f32>;
    var T_3: vec2<f32> = vec2<f32>(3.4f, 3.3f);
    var g_3: vec2<f32>;
    var w_9: vec2<f32>;
    var j_2: f32;
    var n_7: vec3<f32>;
    var n_8: vec3<f32>;
    var k_10: f32;
    var t: vec3<f32>;
    var l_11: f32;
    var n_9: vec3<f32>;
    var p_16: vec2<f32>;
    var t_1: vec3<f32>;
    var l_12: f32;
    var n_10: vec3<f32>;
    var ti: vec2<f32>;
    var u: f32;
    var p_17: vec2<f32>;
    var r_1: f32;
    var a: f32;
    var H: f32 = 0.62f;
    var k_11: f32;
    var n_11: f32;
    var u_1: f32;
    var w_10: f32;
    var L: f32;
    var g_4: vec2<f32>;
    var j_3: f32;
    var t_2: f32;
    var ce: f32;
    var se: f32;
    var canto: bool;
    var s_4: vec3<f32>;
    var T_4: vec2<f32> = vec2(4f);
    var g_5: vec2<f32>;
    var w_11: vec2<f32>;
    var j_4: f32;
    var n_12: vec3<f32>;
    var p_18: vec2<f32>;
    var n_13: vec3<f32>;
    var p_19: vec2<f32>;
    var n_14: vec3<f32>;
    var roughnessFactor: f32;
    var local_2: f32;
    var metalnessFactor: f32;
    var local_3: f32;
    var faceDirection: f32;
    var normal: vec3<f32>;
    var nonPerturbedNormal: vec3<f32>;
    var t_3: i32;
    var h: f32;
    var local_4: f32;
    var local_5: f32;
    var local_6: f32;
    var local_7: f32;
    var local_8: f32;
    var e_2: f32;
    var local_9: vec3<f32>;
    var local_10: vec3<f32>;
    var l_13: vec3<f32>;
    var local_11: vec3<f32>;

    reflectedLight.indirectDiffuse = vec3(1f);
    reflectedLight.indirectSpecular = vec3(1f);
    let _e46 = global.U_DE[0];
    let _e50 = global.U_DE[61];
    let _e54 = global.U_DE[61];
    let _e58 = global.U_DE[2];
    let _e62 = mix(_e46.xyz, _e50.xyz, vec3((_e54.w * _e58.w)));
    let _e65 = global.U_DE[0];
    diffuseColor = vec4<f32>(_e62.x, _e62.y, _e62.z, _e65.w);
    let _e74 = global.U_DE[1];
    let _e78 = global.U_DE[62];
    let _e82 = global.U_DE[61];
    let _e86 = global.U_DE[2];
    totalEmissiveRadiance = mix(_e74.xyz, _e78.xyz, vec3((_e82.w * _e86.w)));
    let _e92 = diffuseColor;
    let _e94 = diffuseColor;
    let _e96 = vColor;
    let _e97 = (_e94.xyz * _e96);
    diffuseColor.x = _e97.x;
    diffuseColor.y = _e97.y;
    diffuseColor.z = _e97.z;
    {
        let _e104 = vU;
        q_2 = _e104;
        let _e106 = diffuseColor;
        c_1 = _e106.xyz;
        let _e109 = vT0_;
        if (_e109 == 0i) {
            {
                let _e112 = c_1;
                let _e116 = q_2;
                let _e120 = br(1i, (_e116 / vec2(2.5f)));
                let _e126 = q_2;
                let _e129 = fb((_e126 * 3f));
                c_1 = (_e112 * (mix(vec3(1f), _e120, vec3(0.9f)) * (0.93f + (0.14f * _e129))));
                let _e135 = q_2;
                bn(1i, (_e135 / vec2(2.5f)), 0.8f);
                let _e140 = c_1;
                let _e142 = q_2;
                let _e143 = vP;
                let _e145 = edad(_e142, _e143.y);
                c_1 = (_e140 * mix(1f, _e145, 0.75f));
                gR = 0.82f;
            }
        } else {
            let _e150 = vT0_;
            if (_e150 == 1i) {
                {
                    let _e153 = c_1;
                    let _e157 = q_2;
                    let _e161 = rel(10i, (_e157 / vec2(2.2f)));
                    c_1 = (_e153 * mix(vec3(1f), _e161, vec3(0.8f)));
                    let _e167 = q_2;
                    let _e171 = nrm(10i, (_e167 / vec2(2.2f)));
                    n_3 = _e171;
                    let _e173 = gN;
                    let _e175 = gN;
                    let _e177 = n_3;
                    let _e181 = (_e175.xy + (_e177.xy * 0.5f));
                    gN.x = _e181.x;
                    gN.y = _e181.y;
                    gR = 0.93f;
                    let _e187 = c_1;
                    let _e188 = q_2;
                    let _e189 = vP;
                    let _e191 = edad(_e188, _e189.y);
                    c_1 = (_e187 * _e191);
                }
            } else {
                let _e193 = vT0_;
                if (_e193 == 2i) {
                    {
                        gR = 0.55f;
                    }
                } else {
                    let _e197 = vT0_;
                    if (_e197 == 3i) {
                        {
                            gR = 0.07f;
                        }
                    } else {
                        let _e201 = vT0_;
                        if (_e201 == 4i) {
                            {
                                {
                                    let _e204 = q_2;
                                    let _e206 = fwidth(_e204.y);
                                    w = _e206;
                                    let _e208 = q_2;
                                    k_3 = (abs((fract((_e208.y / 0.05f)) - 0.5f)) * 2f);
                                    let _e219 = c_1;
                                    let _e224 = k_3;
                                    let _e230 = w;
                                    c_1 = (_e219 * (1f - ((0.22f * smoothstep(0.75f, 0.95f, _e224)) * (1f - smoothstep(0.02f, 0.05f, _e230)))));
                                    let _e236 = c_1;
                                    let _e239 = q_2;
                                    let _e244 = fb((_e239 * vec2<f32>(3f, 0.4f)));
                                    c_1 = (_e236 * (0.92f + (0.12f * _e244)));
                                    gR = 0.55f;
                                }
                            }
                        } else {
                            let _e249 = vT0_;
                            if (_e249 == 5i) {
                                {
                                    {
                                        let _e254 = q_2;
                                        let _e256 = P;
                                        s = (abs((fract((_e254.x / _e256)) - 0.5f)) * 2f);
                                        let _e265 = q_2;
                                        let _e267 = fwidth(_e265.x);
                                        let _e268 = P;
                                        w_1 = (_e267 / _e268);
                                        let _e274 = w_1;
                                        k_4 = (1f - smoothstep(0.22f, 0.62f, _e274));
                                        let _e280 = s;
                                        let _e284 = s;
                                        e_1 = (smoothstep(0.4f, 0.48f, _e280) - smoothstep(0.74f, 0.82f, _e284));
                                        let _e288 = c_1;
                                        let _e293 = s;
                                        let _e296 = k_4;
                                        let _e301 = k_4;
                                        c_1 = (_e288 * ((1f - ((0.16f * smoothstep(0.42f, 0.82f, _e293)) * _e296)) - (0.05f * (1f - _e301))));
                                        let _e307 = gN;
                                        let _e309 = e_1;
                                        let _e312 = q_2;
                                        let _e314 = P;
                                        let _e321 = k_4;
                                        gN.x = (_e307.x + (((_e309 * 0.75f) * sign((fract((_e312.x / _e314)) - 0.5f))) * _e321));
                                        let _e324 = c_1;
                                        let _e327 = q_2;
                                        let _e331 = q_2;
                                        let _e336 = fb(vec2<f32>((_e327.x * 0.6f), (_e331.y * 0.13f)));
                                        c_1 = (_e324 * (0.9f + (0.2f * _e336)));
                                        let _e340 = c_1;
                                        let _e345 = q_2;
                                        let _e349 = q_2;
                                        let _e357 = fb((vec2<f32>((_e345.x * 2.1f), (_e349.y * 0.1f)) + vec2(5f)));
                                        c_1 = (_e340 * (1f - (0.16f * smoothstep(0.55f, 0.8f, _e357))));
                                        gR = 0.5f;
                                    }
                                }
                            } else {
                                let _e363 = vT0_;
                                if (_e363 == 6i) {
                                    {
                                        {
                                            let _e366 = q_2;
                                            s_1 = fract((_e366.x / 0.25f));
                                            let _e374 = s_1;
                                            let _e379 = s_1;
                                            k_5 = (smoothstep(0f, 0.12f, _e374) * (1f - smoothstep(0.38f, 0.5f, _e379)));
                                            let _e384 = c_1;
                                            let _e387 = k_5;
                                            c_1 = (_e384 * (0.8f + (0.25f * _e387)));
                                            let _e392 = gN;
                                            let _e396 = s_1;
                                            let _e400 = s_1;
                                            let _e405 = s_1;
                                            let _e410 = s_1;
                                            gN.x = (_e392.x + ((((smoothstep(0f, 0.06f, _e396) - smoothstep(0.12f, 0.18f, _e400)) - smoothstep(0.36f, 0.42f, _e405)) + smoothstep(0.48f, 0.54f, _e410)) * 0f));
                                            let _e416 = c_1;
                                            let _e419 = q_2;
                                            let _e422 = fb((_e419 * 0.4f));
                                            c_1 = (_e416 * (0.85f + (0.3f * _e422)));
                                            gR = 0.5f;
                                        }
                                    }
                                } else {
                                    let _e427 = vT0_;
                                    if (_e427 == 7i) {
                                        {
                                            {
                                                let _e430 = q_2;
                                                let _e432 = fwidth(_e430.x);
                                                w_2 = (_e432 + 0.002f);
                                                let _e436 = q_2;
                                                s_2 = abs((fract((_e436.x + 0.5f)) - 0.5f));
                                                let _e448 = w_2;
                                                let _e450 = s_2;
                                                k_6 = (1f - smoothstep(0.006f, (0.012f + _e448), _e450));
                                                let _e454 = c_1;
                                                let _e457 = k_6;
                                                let _e462 = w_2;
                                                c_1 = (_e454 * (1f - ((0.38f * _e457) * (1f - smoothstep(0.02f, 0.1f, _e462)))));
                                                let _e468 = q_2;
                                                f_1 = abs((fract((_e468.x / 0.125f)) - 0.5f));
                                                let _e478 = gN;
                                                let _e482 = f_1;
                                                let _e486 = q_2;
                                                let _e498 = w_2;
                                                gN.x = (_e478.x + (((smoothstep(0.4f, 0.5f, _e482) * 0.1f) * sign((fract((_e486.x / 0.125f)) - 0.5f))) * (1f - smoothstep(0.01f, 0.04f, _e498))));
                                                let _e503 = c_1;
                                                let _e506 = q_2;
                                                let _e510 = q_2;
                                                let _e515 = fb(vec2<f32>((_e506.x * 0.5f), (_e510.y * 0.16f)));
                                                c_1 = (_e503 * (0.93f + (0.14f * _e515)));
                                                gR = 0.46f;
                                            }
                                        }
                                    } else {
                                        let _e520 = vT0_;
                                        if (_e520 == 8i) {
                                            {
                                                {
                                                    let _e527 = q_2;
                                                    let _e528 = T;
                                                    let _e539 = T;
                                                    g = (abs((fract(((_e527 / _e528) + vec2<f32>(0.5f, 0.5f))) - vec2(0.5f))) * _e539);
                                                    let _e542 = q_2;
                                                    let _e543 = fwidth(_e542);
                                                    w_3 = (_e543 + vec2(0.002f));
                                                    let _e551 = w_3;
                                                    let _e554 = g;
                                                    let _e561 = w_3;
                                                    let _e564 = g;
                                                    k_7 = max((1f - smoothstep(0.008f, (0.014f + _e551.x), _e554.x)), (1f - smoothstep(0.008f, (0.014f + _e561.y), _e564.y)));
                                                    let _e570 = c_1;
                                                    let _e573 = q_2;
                                                    let _e574 = T;
                                                    let _e580 = h2_(floor(((_e573 / _e574) + vec2(0.5f))));
                                                    let _e585 = k_7;
                                                    let _e590 = w_3;
                                                    let _e592 = w_3;
                                                    c_1 = (_e570 * ((0.95f + (0.1f * _e580)) * (1f - ((0.45f * _e585) * (1f - smoothstep(0.03f, 0.14f, max(_e590.x, _e592.y)))))));
                                                    let _e601 = c_1;
                                                    let _e604 = q_2;
                                                    let _e607 = fb((_e604 * 0.3f));
                                                    c_1 = (_e601 * (0.94f + (0.12f * _e607)));
                                                    gR = 0.38f;
                                                }
                                            }
                                        } else {
                                            let _e612 = vT0_;
                                            if (_e612 == 9i) {
                                                {
                                                    {
                                                        let _e619 = q_2;
                                                        let _e620 = T_1;
                                                        b = (_e619 / _e620);
                                                        let _e624 = b;
                                                        let _e627 = b;
                                                        let _e629 = floor(_e627.y);
                                                        b.x = (_e624.x + (0.5f * (_e629 - (floor((_e629 / 2f)) * 2f))));
                                                        let _e637 = b;
                                                        id = floor(_e637);
                                                        let _e640 = b;
                                                        let _e643 = b;
                                                        let _e648 = T_1;
                                                        g_1 = (min(fract(_e640), (vec2(1f) - fract(_e643))) * _e648);
                                                        let _e651 = q_2;
                                                        let _e653 = fwidth(_e651.x);
                                                        let _e654 = q_2;
                                                        let _e656 = fwidth(_e654.y);
                                                        w_4 = (max(_e653, _e656) + 0.001f);
                                                        let _e664 = w_4;
                                                        let _e666 = g_1;
                                                        let _e668 = g_1;
                                                        j = (1f - smoothstep(0.004f, (0.008f + _e664), min(_e666.x, _e668.y)));
                                                        let _e677 = w_4;
                                                        l_9 = (1f - smoothstep(0.03f, 0.13f, _e677));
                                                        let _e681 = c_1;
                                                        let _e685 = id;
                                                        let _e686 = h2_(_e685);
                                                        let _e691 = j;
                                                        let _e695 = l_9;
                                                        let _e697 = l_9;
                                                        let _e703 = l_9;
                                                        c_1 = (_e681 * (mix(1f, ((0.9f + (0.2f * _e686)) * (1f - (0.3f * _e691))), _e695) * (((_e697 * 0.5f) + 0.5f) + ((1f - _e703) * 0.47f))));
                                                        let _e710 = c_1;
                                                        let _e713 = q_2;
                                                        let _e716 = fb((_e713 * 0.5f));
                                                        c_1 = (_e710 * (0.9f + (0.2f * _e716)));
                                                        let _e721 = q_2;
                                                        let _e725 = nrm(10i, (_e721 / vec2(1.2f)));
                                                        n_4 = _e725;
                                                        let _e727 = gN;
                                                        let _e729 = gN;
                                                        let _e731 = n_4;
                                                        let _e735 = l_9;
                                                        let _e737 = (_e729.xy + ((_e731.xy * 0.4f) * _e735));
                                                        gN.x = _e737.x;
                                                        gN.y = _e737.y;
                                                        gR = 0.94f;
                                                    }
                                                }
                                            } else {
                                                let _e743 = vT0_;
                                                if (_e743 == 10i) {
                                                    {
                                                        {
                                                            let _e748 = q_2;
                                                            let _e750 = P_1;
                                                            let _e756 = P_1;
                                                            x_2 = (abs((fract((_e748.x / _e750)) - 0.5f)) * _e756);
                                                            let _e759 = q_2;
                                                            let _e761 = fwidth(_e759.x);
                                                            w_5 = (_e761 + 0.002f);
                                                            let _e768 = w_5;
                                                            let _e770 = x_2;
                                                            k_8 = (1f - smoothstep(0.012f, (0.022f + _e768), _e770));
                                                            let _e775 = q_2;
                                                            let _e779 = nrm(10i, (_e775 / vec2(1.6f)));
                                                            n_5 = _e779;
                                                            let _e781 = gN;
                                                            let _e783 = gN;
                                                            let _e785 = n_5;
                                                            let _e789 = (_e783.xy + (_e785.xy * 0.6f));
                                                            gN.x = _e789.x;
                                                            gN.y = _e789.y;
                                                            let _e794 = c_1;
                                                            let _e797 = k_8;
                                                            let _e802 = w_5;
                                                            let _e810 = q_2;
                                                            let _e814 = rel(10i, (_e810 / vec2(1.9f)));
                                                            let _e821 = q_2;
                                                            let _e823 = P_1;
                                                            let _e828 = h2_(vec2<f32>(floor((_e821.x / _e823)), 3f));
                                                            c_1 = (_e794 * (((1f - ((0.45f * _e797) * (1f - smoothstep(0.04f, 0.2f, _e802)))) * mix(vec3(1f), _e814, vec3(0.7f))) * (0.94f + (0.12f * _e828))));
                                                            let _e833 = c_1;
                                                            let _e838 = q_2;
                                                            let _e842 = q_2;
                                                            let _e847 = fb(vec2<f32>((_e838.x * 2.3f), (_e842.y * 0.18f)));
                                                            c_1 = (_e833 * (1f - (0.34f * smoothstep(0.52f, 0.78f, _e847))));
                                                            gR = 0.93f;
                                                        }
                                                    }
                                                } else {
                                                    let _e853 = vT0_;
                                                    if (_e853 == 11i) {
                                                        {
                                                            {
                                                                let _e858 = q_2;
                                                                let _e860 = P_2;
                                                                s_3 = ((_e858.x / _e860) * 6.2832f);
                                                                let _e865 = q_2;
                                                                let _e867 = fwidth(_e865.x);
                                                                let _e868 = P_2;
                                                                w_6 = (_e867 / _e868);
                                                                let _e874 = w_6;
                                                                k_9 = (1f - smoothstep(0.22f, 0.6f, _e874));
                                                                let _e879 = gN;
                                                                let _e881 = s_3;
                                                                let _e885 = k_9;
                                                                gN.x = (_e879.x + ((cos(_e881) * 0.55f) * _e885));
                                                                let _e888 = c_1;
                                                                let _e893 = s_3;
                                                                let _e898 = k_9;
                                                                c_1 = (_e888 * (1f - ((0.14f * (0.5f + (0.5f * sin(_e893)))) * _e898)));
                                                                let _e902 = c_1;
                                                                let _e905 = q_2;
                                                                let _e908 = fb((_e905 * 0.5f));
                                                                c_1 = (_e902 * (0.8f + (0.4f * _e908)));
                                                                let _e912 = c_1;
                                                                let _e913 = c_1;
                                                                let _e922 = q_2;
                                                                let _e930 = fb(((_e922 * vec2<f32>(0.9f, 0.5f)) + vec2(9f)));
                                                                c_1 = mix(_e912, (_e913 * vec3<f32>(0.55f, 0.53f, 0.46f)), vec3((0.6f * smoothstep(0.5f, 0.72f, _e930))));
                                                                let _e935 = q_2;
                                                                y_2 = (abs((fract((_e935.y / 1.5f)) - 0.5f)) * 1.5f);
                                                                let _e946 = c_1;
                                                                let _e952 = q_2;
                                                                let _e954 = fwidth(_e952.y);
                                                                let _e956 = y_2;
                                                                c_1 = (_e946 * (1f - (0.25f * (1f - smoothstep(0.01f, (0.03f + _e954), _e956)))));
                                                                gR = 0.93f;
                                                            }
                                                        }
                                                    } else {
                                                        let _e963 = vT0_;
                                                        if (_e963 == 12i) {
                                                            {
                                                                {
                                                                    let _e966 = q_2;
                                                                    let _e968 = fwidth(_e966.x);
                                                                    let _e969 = q_2;
                                                                    let _e971 = fwidth(_e969.y);
                                                                    w_7 = max(_e968, _e971);
                                                                    let _e977 = w_7;
                                                                    l_10 = (1f - smoothstep(0.004f, 0.02f, _e977));
                                                                    let _e981 = c_1;
                                                                    let _e985 = q_2;
                                                                    let _e990 = vn((_e985 * vec2<f32>(150f, 95f)));
                                                                    let _e993 = l_10;
                                                                    c_1 = (_e981 * mix(1f, (0.62f + (0.76f * _e990)), _e993));
                                                                    let _e996 = c_1;
                                                                    let _e999 = q_2;
                                                                    let _e1002 = fb((_e999 * 0.21f));
                                                                    c_1 = (_e996 * (0.86f + (0.28f * _e1002)));
                                                                    let _e1006 = c_1;
                                                                    let _e1007 = c_1;
                                                                    let _e1014 = q_2;
                                                                    let _e1017 = vn((_e1014 * 31f));
                                                                    let _e1019 = l_10;
                                                                    c_1 = mix(_e1006, (_e1007 * vec3<f32>(1.5f, 1.35f, 1.2f)), vec3(((0.12f * _e1017) * _e1019)));
                                                                    gR = 0.95f;
                                                                }
                                                            }
                                                        } else {
                                                            let _e1024 = vT0_;
                                                            if (_e1024 == 13i) {
                                                                {
                                                                    {
                                                                        let _e1030 = q_2;
                                                                        let _e1031 = T_2;
                                                                        let _e1038 = T_2;
                                                                        g_2 = (abs((fract((_e1030 / _e1031)) - vec2(0.5f))) * _e1038);
                                                                        let _e1041 = q_2;
                                                                        let _e1042 = fwidth(_e1041);
                                                                        w_8 = (_e1042 + vec2(0.002f));
                                                                        let _e1050 = w_8;
                                                                        let _e1052 = w_8;
                                                                        let _e1057 = g_2;
                                                                        let _e1059 = g_2;
                                                                        j_1 = (1f - smoothstep(0.012f, (0.02f + max(_e1050.x, _e1052.y)), (2f - max(_e1057.x, _e1059.y))));
                                                                        let _e1067 = q_2;
                                                                        let _e1071 = nrm(10i, (_e1067 / vec2(2f)));
                                                                        n_6 = _e1071;
                                                                        let _e1073 = gN;
                                                                        let _e1075 = gN;
                                                                        let _e1077 = n_6;
                                                                        let _e1081 = (_e1075.xy + (_e1077.xy * 0.35f));
                                                                        gN.x = _e1081.x;
                                                                        gN.y = _e1081.y;
                                                                        let _e1086 = c_1;
                                                                        let _e1090 = q_2;
                                                                        let _e1094 = rel(10i, (_e1090 / vec2(2.6f)));
                                                                        let _e1100 = q_2;
                                                                        let _e1103 = fb((_e1100 * 0.4f));
                                                                        let _e1109 = j_1;
                                                                        c_1 = (_e1086 * ((mix(vec3(1f), _e1094, vec3(0.5f)) * (0.86f + (0.28f * _e1103))) * (1f - (0.4f * _e1109))));
                                                                        let _e1114 = c_1;
                                                                        let _e1119 = q_2;
                                                                        let _e1125 = fb(((_e1119 * 0.8f) + vec2(21f)));
                                                                        c_1 = (_e1114 * (1f - (0.42f * smoothstep(0.62f, 0.82f, _e1125))));
                                                                        gR = 0.86f;
                                                                    }
                                                                }
                                                            } else {
                                                                let _e1131 = vT0_;
                                                                if (_e1131 == 14i) {
                                                                    {
                                                                        {
                                                                            let _e1138 = q_2;
                                                                            let _e1139 = T_3;
                                                                            let _e1146 = T_3;
                                                                            g_3 = (abs((fract((_e1138 / _e1139)) - vec2(0.5f))) * _e1146);
                                                                            let _e1149 = q_2;
                                                                            let _e1150 = fwidth(_e1149);
                                                                            w_9 = (_e1150 + vec2(0.002f));
                                                                            let _e1158 = w_9;
                                                                            let _e1161 = T_3;
                                                                            let _e1165 = g_3;
                                                                            let _e1173 = w_9;
                                                                            let _e1176 = T_3;
                                                                            let _e1180 = g_3;
                                                                            j_2 = max((1f - smoothstep(0.01f, (0.018f + _e1158.x), ((_e1161.x * 0.5f) - _e1165.x))), (1f - smoothstep(0.01f, (0.018f + _e1173.y), ((_e1176.y * 0.5f) - _e1180.y))));
                                                                            let _e1188 = q_2;
                                                                            let _e1192 = nrm(10i, (_e1188 / vec2(0.9f)));
                                                                            n_7 = _e1192;
                                                                            let _e1194 = gN;
                                                                            let _e1196 = gN;
                                                                            let _e1198 = n_7;
                                                                            let _e1202 = (_e1196.xy + (_e1198.xy * 0.9f));
                                                                            gN.x = _e1202.x;
                                                                            gN.y = _e1202.y;
                                                                            let _e1207 = c_1;
                                                                            let _e1211 = q_2;
                                                                            let _e1215 = rel(10i, (_e1211 / vec2(0.8f)));
                                                                            let _e1221 = q_2;
                                                                            let _e1222 = T_3;
                                                                            let _e1225 = h2_(floor((_e1221 / _e1222)));
                                                                            let _e1231 = j_2;
                                                                            let _e1236 = w_9;
                                                                            let _e1238 = w_9;
                                                                            c_1 = (_e1207 * ((mix(vec3(1f), _e1215, vec3(0.8f)) * (0.93f + (0.14f * _e1225))) * (1f - ((0.5f * _e1231) * (1f - smoothstep(0.04f, 0.2f, max(_e1236.x, _e1238.y)))))));
                                                                            let _e1247 = c_1;
                                                                            let _e1252 = q_2;
                                                                            let _e1256 = q_2;
                                                                            let _e1261 = fb(vec2<f32>((_e1252.x * 1.7f), (_e1256.y * 0.14f)));
                                                                            c_1 = (_e1247 * (1f - (0.22f * smoothstep(0.55f, 0.8f, _e1261))));
                                                                            gR = 0.94f;
                                                                        }
                                                                    }
                                                                } else {
                                                                    let _e1267 = vT0_;
                                                                    if (_e1267 == 15i) {
                                                                        {
                                                                            let _e1270 = c_1;
                                                                            let _e1274 = q_2;
                                                                            let _e1278 = rel(7i, (_e1274 / vec2(2.5f)));
                                                                            c_1 = (_e1270 * mix(vec3(1f), _e1278, vec3(0.85f)));
                                                                            let _e1284 = q_2;
                                                                            let _e1288 = nrm(7i, (_e1284 / vec2(2.5f)));
                                                                            n_8 = _e1288;
                                                                            let _e1290 = gN;
                                                                            let _e1292 = gN;
                                                                            let _e1294 = n_8;
                                                                            let _e1298 = (_e1292.xy + (_e1294.xy * 0.45f));
                                                                            gN.x = _e1298.x;
                                                                            gN.y = _e1298.y;
                                                                            let _e1303 = n_8;
                                                                            gR = _e1303.z;
                                                                            let _e1305 = c_1;
                                                                            let _e1308 = q_2;
                                                                            let _e1311 = fb((_e1308 * 0.4f));
                                                                            c_1 = (_e1305 * (0.86f + (0.28f * _e1311)));
                                                                            let _e1315 = c_1;
                                                                            let _e1320 = vP;
                                                                            c_1 = (_e1315 * (0.8f + (0.2f * smoothstep(0f, 2f, _e1320.y))));
                                                                        }
                                                                    } else {
                                                                        let _e1326 = vT0_;
                                                                        if (_e1326 == 16i) {
                                                                            {
                                                                                {
                                                                                    let _e1331 = q_2;
                                                                                    let _e1337 = fb(((_e1331 * 0.55f) + vec2(3f)));
                                                                                    k_10 = smoothstep(0.44f, 0.56f, _e1337);
                                                                                    let _e1340 = c_1;
                                                                                    let _e1342 = q_2;
                                                                                    let _e1346 = br(3i, (_e1342 / vec2(1.75f)));
                                                                                    let _e1348 = q_2;
                                                                                    let _e1351 = q_2;
                                                                                    let _e1361 = br(3i, ((vec2<f32>(-(_e1348.x), _e1351.y) / vec2(1.95f)) + vec2<f32>(0.37f, 0.61f)));
                                                                                    let _e1362 = k_10;
                                                                                    let _e1367 = q_2;
                                                                                    let _e1373 = fb(((_e1367 * 0.22f) + vec2(11f)));
                                                                                    c_1 = (_e1340 * (mix(_e1346, _e1361, vec3(_e1362)) * (0.78f + (0.44f * _e1373))));
                                                                                }
                                                                                let _e1379 = q_2;
                                                                                bn(3i, (_e1379 / vec2(1.75f)), 0.9f);
                                                                                let _e1384 = c_1;
                                                                                let _e1385 = q_2;
                                                                                let _e1386 = vP;
                                                                                let _e1388 = edad(_e1385, _e1386.y);
                                                                                c_1 = (_e1384 * _e1388);
                                                                                gR = 0.94f;
                                                                            }
                                                                        } else {
                                                                            let _e1391 = vT0_;
                                                                            if (_e1391 == 17i) {
                                                                                {
                                                                                    {
                                                                                        let _e1395 = q_2;
                                                                                        let _e1399 = rel(7i, (_e1395 / vec2(2.5f)));
                                                                                        t = _e1399;
                                                                                        let _e1401 = t;
                                                                                        l_11 = dot(_e1401, vec3<f32>(0.4f, 0.4f, 0.2f));
                                                                                        let _e1408 = c_1;
                                                                                        let _e1409 = l_11;
                                                                                        let _e1411 = t;
                                                                                        c_1 = (_e1408 * ((mix(vec3(_e1409), _e1411, vec3(0.35f)) * 0.55f) + vec3(0.45f)));
                                                                                        let _e1422 = q_2;
                                                                                        let _e1426 = nrm(7i, (_e1422 / vec2(2.5f)));
                                                                                        n_9 = _e1426;
                                                                                        let _e1428 = gN;
                                                                                        let _e1430 = gN;
                                                                                        let _e1432 = n_9;
                                                                                        let _e1436 = (_e1430.xy + (_e1432.xy * 0.35f));
                                                                                        gN.x = _e1436.x;
                                                                                        gN.y = _e1436.y;
                                                                                        gR = 0.88f;
                                                                                        let _e1442 = c_1;
                                                                                        let _e1445 = q_2;
                                                                                        let _e1448 = fb((_e1445 * 0.4f));
                                                                                        c_1 = (_e1442 * (0.86f + (0.28f * _e1448)));
                                                                                        let _e1452 = c_1;
                                                                                        let _e1457 = q_2;
                                                                                        let _e1461 = q_2;
                                                                                        let _e1466 = fb(vec2<f32>((_e1457.x * 1.3f), (_e1461.y * 0.12f)));
                                                                                        c_1 = (_e1452 * (1f - (0.22f * smoothstep(0.55f, 0.8f, _e1466))));
                                                                                    }
                                                                                }
                                                                            } else {
                                                                                let _e1471 = vT0_;
                                                                                if (_e1471 == 18i) {
                                                                                    {
                                                                                        let _e1474 = c_1;
                                                                                        let _e1477 = q_2;
                                                                                        let _e1480 = fb((_e1477 * 0.35f));
                                                                                        let _e1485 = q_2;
                                                                                        let _e1488 = vn((_e1485 * 23f));
                                                                                        let _e1493 = q_2;
                                                                                        let _e1495 = fwidth(_e1493.x);
                                                                                        c_1 = (_e1474 * ((0.8f + (0.4f * _e1480)) * (0.9f + ((0.2f * _e1488) * (1f - smoothstep(0.01f, 0.04f, _e1495))))));
                                                                                        let _e1502 = c_1;
                                                                                        let _e1503 = c_1;
                                                                                        let _e1516 = q_2;
                                                                                        let _e1522 = fb(((_e1516 * 0.17f) + vec2(5f)));
                                                                                        c_1 = mix(_e1502, (vec3(dot(_e1503, vec3(0.33f))) * vec3<f32>(1.05f, 1f, 0.93f)), vec3((0.45f * smoothstep(0.5f, 0.75f, _e1522))));
                                                                                        gR = 0.93f;
                                                                                    }
                                                                                } else {
                                                                                    let _e1528 = vT0_;
                                                                                    if (_e1528 == 19i) {
                                                                                        {
                                                                                            let _e1531 = q_2;
                                                                                            p_16 = (_e1531 / vec2<f32>(2.35f, 2.5f));
                                                                                            let _e1538 = p_16;
                                                                                            let _e1539 = rel(13i, _e1538);
                                                                                            t_1 = _e1539;
                                                                                            let _e1541 = t_1;
                                                                                            l_12 = dot(_e1541, vec3<f32>(0.3f, 0.6f, 0.1f));
                                                                                            let _e1548 = c_1;
                                                                                            let _e1549 = l_12;
                                                                                            let _e1551 = t_1;
                                                                                            c_1 = (_e1548 * mix(vec3(_e1549), _e1551, vec3(0.42f)));
                                                                                            let _e1557 = p_16;
                                                                                            let _e1558 = nrm(13i, _e1557);
                                                                                            n_10 = _e1558;
                                                                                            let _e1560 = gN;
                                                                                            let _e1562 = gN;
                                                                                            let _e1564 = n_10;
                                                                                            let _e1570 = (_e1562.xy + (_e1564.xy * vec2<f32>(1.1f, 1f)));
                                                                                            gN.x = _e1570.x;
                                                                                            gN.y = _e1570.y;
                                                                                            gR = 0.9f;
                                                                                            let _e1576 = c_1;
                                                                                            let _e1579 = q_2;
                                                                                            let _e1582 = fb((_e1579 * 0.35f));
                                                                                            c_1 = (_e1576 * (0.66f + (0.7f * _e1582)));
                                                                                            {
                                                                                                let _e1586 = q_2;
                                                                                                ti = floor((_e1586 / vec2<f32>(0.215f, 0.42f)));
                                                                                                let _e1593 = ti;
                                                                                                let _e1594 = h2_(_e1593);
                                                                                                u = _e1594;
                                                                                                let _e1596 = c_1;
                                                                                                let _e1599 = u;
                                                                                                c_1 = (_e1596 * (0.72f + (0.56f * _e1599)));
                                                                                                let _e1603 = c_1;
                                                                                                let _e1604 = c_1;
                                                                                                let _e1613 = ti;
                                                                                                let _e1617 = h2_((_e1613 + vec2(9f)));
                                                                                                c_1 = mix(_e1603, (_e1604.yyy * vec3<f32>(1.35f, 1.12f, 0.86f)), vec3((0.55f * step(0.55f, _e1617))));
                                                                                            }
                                                                                            let _e1622 = c_1;
                                                                                            let _e1629 = l_12;
                                                                                            let _e1636 = q_2;
                                                                                            let _e1642 = fb(((_e1636 * 0.55f) + vec2(9f)));
                                                                                            c_1 = mix(_e1622, (vec3<f32>(0.15f, 0.135f, 0.11f) * (0.6f + (0.6f * _e1629))), vec3((0.62f * smoothstep(0.5f, 0.74f, _e1642))));
                                                                                        }
                                                                                    } else {
                                                                                        let _e1647 = vT0_;
                                                                                        if (_e1647 == 20i) {
                                                                                            {
                                                                                                gR = 0.42f;
                                                                                                let _e1651 = c_1;
                                                                                                let _e1654 = q_2;
                                                                                                let _e1657 = fb((_e1654 * 2f));
                                                                                                c_1 = (_e1651 * (0.7f + (0.6f * _e1657)));
                                                                                            }
                                                                                        } else {
                                                                                            let _e1661 = vT0_;
                                                                                            if (_e1661 == 21i) {
                                                                                                {
                                                                                                    {
                                                                                                        let _e1664 = vP;
                                                                                                        p_17 = _e1664.xz;
                                                                                                        let _e1667 = p_17;
                                                                                                        r_1 = length(_e1667);
                                                                                                        let _e1670 = p_17;
                                                                                                        let _e1672 = p_17;
                                                                                                        a = ((atan2(_e1670.y, _e1672.x) / 6.28318f) + 0.5f);
                                                                                                        let _e1682 = r_1;
                                                                                                        let _e1683 = H;
                                                                                                        k_11 = floor((_e1682 / _e1683));
                                                                                                        let _e1689 = k_11;
                                                                                                        let _e1693 = H;
                                                                                                        n_11 = max(6f, floor((((6.28318f * (_e1689 + 0.5f)) * _e1693) / 0.95f)));
                                                                                                        let _e1700 = a;
                                                                                                        let _e1701 = n_11;
                                                                                                        let _e1704 = k_11;
                                                                                                        u_1 = ((_e1700 * _e1701) + (0.5f * (_e1704 - (floor((_e1704 / 2f)) * 2f))));
                                                                                                        let _e1713 = p_17;
                                                                                                        let _e1715 = fwidth(_e1713.x);
                                                                                                        let _e1716 = p_17;
                                                                                                        let _e1718 = fwidth(_e1716.y);
                                                                                                        w_10 = (max(_e1715, _e1718) + 0.001f);
                                                                                                        let _e1724 = r_1;
                                                                                                        let _e1726 = n_11;
                                                                                                        L = ((6.28318f * _e1724) / _e1726);
                                                                                                        let _e1729 = u_1;
                                                                                                        let _e1732 = u_1;
                                                                                                        let _e1736 = L;
                                                                                                        let _e1738 = r_1;
                                                                                                        let _e1739 = H;
                                                                                                        let _e1743 = r_1;
                                                                                                        let _e1744 = H;
                                                                                                        let _e1749 = H;
                                                                                                        g_4 = vec2<f32>((min(fract(_e1729), (1f - fract(_e1732))) * _e1736), (min(fract((_e1738 / _e1739)), (1f - fract((_e1743 / _e1744)))) * _e1749));
                                                                                                        let _e1756 = w_10;
                                                                                                        let _e1758 = g_4;
                                                                                                        let _e1760 = g_4;
                                                                                                        j_3 = (1f - smoothstep(0.006f, (0.011f + _e1756), min(_e1758.x, _e1760.y)));
                                                                                                        let _e1766 = u_1;
                                                                                                        let _e1768 = k_11;
                                                                                                        let _e1770 = h2_(vec2<f32>(floor(_e1766), _e1768));
                                                                                                        t_2 = _e1770;
                                                                                                        let _e1775 = w_10;
                                                                                                        ce = (1f - smoothstep(0.03f, 0.14f, _e1775));
                                                                                                        let _e1779 = a;
                                                                                                        se = abs((fract((_e1779 * 14f)) - 0.5f));
                                                                                                        let _e1787 = r_1;
                                                                                                        let _e1790 = r_1;
                                                                                                        let _e1794 = r_1;
                                                                                                        let _e1797 = r_1;
                                                                                                        let _e1802 = se;
                                                                                                        canto = ((((_e1787 > 5.6f) && (_e1790 < 8.1f)) || ((_e1794 > 12.4f) && (_e1797 < 14.3f))) && (_e1802 < 0.3f));
                                                                                                        let _e1807 = canto;
                                                                                                        if _e1807 {
                                                                                                            {
                                                                                                                let _e1809 = p_17;
                                                                                                                let _e1813 = br(3i, (_e1809 / vec2(1.3f)));
                                                                                                                let _e1817 = p_17;
                                                                                                                let _e1822 = br(3i, (_e1817.yx / vec2(0.55f)));
                                                                                                                s_4 = (_e1813 * mix(vec3(1f), _e1822, vec3(0.6f)));
                                                                                                                let _e1832 = s_4;
                                                                                                                let _e1836 = p_17;
                                                                                                                let _e1837 = fb(_e1836);
                                                                                                                c_1 = ((vec3<f32>(0.225f, 0.185f, 0.145f) * _e1832) * (0.8f + (0.4f * _e1837)));
                                                                                                                let _e1842 = p_17;
                                                                                                                bn(3i, (_e1842 / vec2(0.8f)), 0.9f);
                                                                                                                gR = 0.9f;
                                                                                                            }
                                                                                                        } else {
                                                                                                            {
                                                                                                                let _e1848 = c_1;
                                                                                                                let _e1851 = t_2;
                                                                                                                let _e1857 = p_17;
                                                                                                                let _e1861 = t_2;
                                                                                                                let _e1864 = br(1i, ((_e1857 / vec2(1.9f)) + vec2(_e1861)));
                                                                                                                let _e1871 = j_3;
                                                                                                                let _e1873 = ce;
                                                                                                                c_1 = (_e1848 * (((0.8f + (0.36f * _e1851)) * mix(vec3(1f), _e1864, vec3(0.8f))) * (1f - ((0.45f * _e1871) * _e1873))));
                                                                                                                let _e1878 = c_1;
                                                                                                                let _e1879 = c_1;
                                                                                                                let _e1887 = t_2;
                                                                                                                c_1 = mix(_e1878, (_e1879 * vec3<f32>(1.08f, 0.95f, 0.82f)), vec3((0.5f * step(0.7f, _e1887))));
                                                                                                                let _e1893 = p_17;
                                                                                                                let _e1897 = t_2;
                                                                                                                bn(1i, ((_e1893 / vec2(1.9f)) + vec2(_e1897)), 0.5f);
                                                                                                                let _e1901 = gN;
                                                                                                                let _e1903 = gN;
                                                                                                                let _e1905 = ce;
                                                                                                                let _e1906 = (_e1903.xy * _e1905);
                                                                                                                gN.x = _e1906.x;
                                                                                                                gN.y = _e1906.y;
                                                                                                                gR = 0.8f;
                                                                                                            }
                                                                                                        }
                                                                                                        let _e1912 = c_1;
                                                                                                        let _e1915 = p_17;
                                                                                                        let _e1918 = fb((_e1915 * 0.3f));
                                                                                                        c_1 = (_e1912 * (0.88f + (0.24f * _e1918)));
                                                                                                    }
                                                                                                }
                                                                                            } else {
                                                                                                let _e1922 = vT0_;
                                                                                                if (_e1922 == 22i) {
                                                                                                    {
                                                                                                        gR = 0.07f;
                                                                                                    }
                                                                                                } else {
                                                                                                    let _e1926 = vT0_;
                                                                                                    if (_e1926 == 23i) {
                                                                                                        {
                                                                                                            gR = 0.07f;
                                                                                                        }
                                                                                                    } else {
                                                                                                        let _e1930 = vT0_;
                                                                                                        if (_e1930 == 24i) {
                                                                                                            {
                                                                                                                gR = 0.07f;
                                                                                                            }
                                                                                                        } else {
                                                                                                            let _e1934 = vT0_;
                                                                                                            if (_e1934 == 25i) {
                                                                                                                {
                                                                                                                    let _e1937 = c_1;
                                                                                                                    let _e1941 = q_2;
                                                                                                                    let _e1945 = br(1i, (_e1941 / vec2(2.5f)));
                                                                                                                    let _e1951 = q_2;
                                                                                                                    let _e1954 = fb((_e1951 * 3f));
                                                                                                                    c_1 = (_e1937 * (mix(vec3(1f), _e1945, vec3(0.9f)) * (0.93f + (0.14f * _e1954))));
                                                                                                                    let _e1960 = q_2;
                                                                                                                    bn(1i, (_e1960 / vec2(2.5f)), 0.8f);
                                                                                                                    let _e1965 = c_1;
                                                                                                                    let _e1967 = q_2;
                                                                                                                    let _e1968 = vP;
                                                                                                                    let _e1970 = edad(_e1967, _e1968.y);
                                                                                                                    c_1 = (_e1965 * mix(1f, _e1970, 0.75f));
                                                                                                                    gR = 0.82f;
                                                                                                                }
                                                                                                            } else {
                                                                                                                let _e1975 = vT0_;
                                                                                                                if (_e1975 == 26i) {
                                                                                                                    {
                                                                                                                        {
                                                                                                                            let _e1981 = q_2;
                                                                                                                            let _e1982 = T_4;
                                                                                                                            let _e1989 = T_4;
                                                                                                                            g_5 = (abs((fract((_e1981 / _e1982)) - vec2(0.5f))) * _e1989);
                                                                                                                            let _e1992 = q_2;
                                                                                                                            let _e1993 = fwidth(_e1992);
                                                                                                                            w_11 = (_e1993 + vec2(0.002f));
                                                                                                                            let _e2001 = w_11;
                                                                                                                            let _e2003 = w_11;
                                                                                                                            let _e2008 = g_5;
                                                                                                                            let _e2010 = g_5;
                                                                                                                            j_4 = (1f - smoothstep(0.012f, (0.02f + max(_e2001.x, _e2003.y)), (2f - max(_e2008.x, _e2010.y))));
                                                                                                                            let _e2018 = q_2;
                                                                                                                            let _e2022 = nrm(10i, (_e2018 / vec2(2f)));
                                                                                                                            n_12 = _e2022;
                                                                                                                            let _e2024 = gN;
                                                                                                                            let _e2026 = gN;
                                                                                                                            let _e2028 = n_12;
                                                                                                                            let _e2032 = (_e2026.xy + (_e2028.xy * 0.35f));
                                                                                                                            gN.x = _e2032.x;
                                                                                                                            gN.y = _e2032.y;
                                                                                                                            let _e2037 = c_1;
                                                                                                                            let _e2041 = q_2;
                                                                                                                            let _e2045 = rel(10i, (_e2041 / vec2(2.6f)));
                                                                                                                            let _e2051 = q_2;
                                                                                                                            let _e2054 = fb((_e2051 * 0.4f));
                                                                                                                            let _e2060 = j_4;
                                                                                                                            c_1 = (_e2037 * ((mix(vec3(1f), _e2045, vec3(0.5f)) * (0.86f + (0.28f * _e2054))) * (1f - (0.4f * _e2060))));
                                                                                                                            let _e2065 = c_1;
                                                                                                                            let _e2070 = q_2;
                                                                                                                            let _e2076 = fb(((_e2070 * 0.8f) + vec2(21f)));
                                                                                                                            c_1 = (_e2065 * (1f - (0.42f * smoothstep(0.62f, 0.82f, _e2076))));
                                                                                                                            gR = 0.86f;
                                                                                                                        }
                                                                                                                    }
                                                                                                                } else {
                                                                                                                    let _e2082 = vT0_;
                                                                                                                    if (_e2082 == 27i) {
                                                                                                                        {
                                                                                                                            let _e2085 = c_1;
                                                                                                                            let _e2089 = q_2;
                                                                                                                            let _e2093 = br(1i, (_e2089 / vec2(2.5f)));
                                                                                                                            let _e2099 = q_2;
                                                                                                                            let _e2102 = fb((_e2099 * 3f));
                                                                                                                            c_1 = (_e2085 * (mix(vec3(1f), _e2093, vec3(0.9f)) * (0.93f + (0.14f * _e2102))));
                                                                                                                            let _e2108 = q_2;
                                                                                                                            bn(1i, (_e2108 / vec2(2.5f)), 0.8f);
                                                                                                                            let _e2113 = c_1;
                                                                                                                            let _e2115 = q_2;
                                                                                                                            let _e2116 = vP;
                                                                                                                            let _e2118 = edad(_e2115, _e2116.y);
                                                                                                                            c_1 = (_e2113 * mix(1f, _e2118, 0.75f));
                                                                                                                            gR = 0.82f;
                                                                                                                        }
                                                                                                                    } else {
                                                                                                                        let _e2123 = vT0_;
                                                                                                                        if (_e2123 == 28i) {
                                                                                                                            {
                                                                                                                                {
                                                                                                                                    let _e2126 = q_2;
                                                                                                                                    p_18 = (_e2126 * vec2<f32>(0.666f, 0.832f));
                                                                                                                                    let _e2133 = p_18;
                                                                                                                                    p_18.y = -(_e2133.y);
                                                                                                                                    let _e2136 = c_1;
                                                                                                                                    let _e2140 = p_18;
                                                                                                                                    let _e2141 = rel(9i, _e2140);
                                                                                                                                    c_1 = (_e2136 * mix(vec3(1f), _e2141, vec3(0.45f)));
                                                                                                                                    let _e2147 = p_18;
                                                                                                                                    let _e2148 = nrm(9i, _e2147);
                                                                                                                                    n_13 = _e2148;
                                                                                                                                    let _e2150 = gN;
                                                                                                                                    let _e2152 = gN;
                                                                                                                                    let _e2154 = n_13;
                                                                                                                                    let _e2158 = (_e2152.xy + (_e2154.xy * 0.6f));
                                                                                                                                    gN.x = _e2158.x;
                                                                                                                                    gN.y = _e2158.y;
                                                                                                                                    gR = 0.9f;
                                                                                                                                    let _e2164 = c_1;
                                                                                                                                    let _e2167 = q_2;
                                                                                                                                    let _e2170 = fb((_e2167 * 0.4f));
                                                                                                                                    c_1 = (_e2164 * (0.84f + (0.3f * _e2170)));
                                                                                                                                    let _e2174 = c_1;
                                                                                                                                    let _e2179 = vP;
                                                                                                                                    c_1 = (_e2174 * (0.82f + (0.18f * smoothstep(0f, 1.6f, _e2179.y))));
                                                                                                                                }
                                                                                                                            }
                                                                                                                        } else {
                                                                                                                            let _e2185 = vT0_;
                                                                                                                            if (_e2185 == 29i) {
                                                                                                                                {
                                                                                                                                    {
                                                                                                                                        let _e2188 = q_2;
                                                                                                                                        p_19 = _e2188;
                                                                                                                                        let _e2191 = p_19;
                                                                                                                                        p_19.y = -(_e2191.y);
                                                                                                                                        let _e2194 = c_1;
                                                                                                                                        let _e2198 = p_19;
                                                                                                                                        let _e2199 = rel(8i, _e2198);
                                                                                                                                        c_1 = (_e2194 * mix(vec3(1f), _e2199, vec3(0.45f)));
                                                                                                                                        let _e2205 = p_19;
                                                                                                                                        let _e2206 = nrm(8i, _e2205);
                                                                                                                                        n_14 = _e2206;
                                                                                                                                        let _e2208 = gN;
                                                                                                                                        let _e2210 = gN;
                                                                                                                                        let _e2212 = n_14;
                                                                                                                                        let _e2216 = (_e2210.xy + (_e2212.xy * 0.6f));
                                                                                                                                        gN.x = _e2216.x;
                                                                                                                                        gN.y = _e2216.y;
                                                                                                                                        gR = 0.9f;
                                                                                                                                        let _e2222 = c_1;
                                                                                                                                        let _e2225 = q_2;
                                                                                                                                        let _e2228 = fb((_e2225 * 0.4f));
                                                                                                                                        c_1 = (_e2222 * (0.84f + (0.3f * _e2228)));
                                                                                                                                        let _e2232 = c_1;
                                                                                                                                        let _e2237 = vP;
                                                                                                                                        c_1 = (_e2232 * (0.82f + (0.18f * smoothstep(0f, 1.6f, _e2237.y))));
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
        let _e2243 = diffuseColor;
        let _e2245 = c_1;
        diffuseColor.x = _e2245.x;
        diffuseColor.y = _e2245.y;
        diffuseColor.z = _e2245.z;
    }
    let _e2252 = gR;
    roughnessFactor = clamp(_e2252, 0.05f, 1f);
    let _e2257 = vT0_;
    if (_e2257 == 2i) {
        local_2 = 0.35f;
    } else {
        local_2 = 0f;
    }
    let _e2263 = local_2;
    metalnessFactor = _e2263;
    let _e2265 = FrontFaP;
    if _e2265 {
        local_3 = 1f;
    } else {
        local_3 = -1f;
    }
    let _e2270 = local_3;
    faceDirection = _e2270;
    let _e2272 = vNormal;
    let _e2274 = faceDirection;
    normal = (normalize(_e2272) * _e2274);
    let _e2277 = normal;
    nonPerturbedNormal = _e2277;
    let _e2279 = normal;
    let _e2280 = vT;
    let _e2281 = gN;
    let _e2284 = vB;
    let _e2285 = gN;
    normal = normalize((_e2279 + (((_e2280 * _e2281.x) + (_e2284 * _e2285.y)) * 0.9f)));
    let _e2293 = totalEmissiveRadiance;
    let _e2294 = diffuseColor;
    let _e2298 = global.U_DE[5];
    totalEmissiveRadiance = (_e2293 + (((_e2294.xyz * _e2298.x) * 0.1f) * vec3<f32>(0.075f, 0.062f, 0.046f)));
    {
        let _e2309 = vT0_;
        t_3 = (_e2309 - 22i);
        let _e2313 = t_3;
        let _e2318 = global.U_DE[5];
        if ((_e2313 >= 0i) && (_e2318.x > 0.01f)) {
            {
                let _e2325 = global.U_DE[4];
                h = (_e2325.x - (floor((_e2325.x / 24f)) * 24f));
                let _e2333 = t_3;
                if (_e2333 == 5i) {
                    let _e2338 = h;
                    let _e2341 = h;
                    local_8 = ((9f * step(17.5f, _e2338)) * step(_e2341, 22.5f));
                } else {
                    let _e2345 = t_3;
                    if (_e2345 == 0i) {
                        local_7 = 1f;
                    } else {
                        let _e2349 = t_3;
                        if (_e2349 == 1i) {
                            let _e2353 = h;
                            let _e2355 = h;
                            local_6 = (step(8f, _e2353) * step(_e2355, 22f));
                        } else {
                            let _e2359 = t_3;
                            if (_e2359 == 2i) {
                                let _e2363 = h;
                                let _e2365 = h;
                                let _e2370 = h;
                                let _e2372 = h;
                                local_5 = (max((step(18f, _e2363) * step(_e2365, 24f)), (step(6f, _e2370) * step(_e2372, 9f))) * 0.55f);
                            } else {
                                let _e2379 = t_3;
                                if (_e2379 == 3i) {
                                    local_4 = 7f;
                                } else {
                                    local_4 = 0f;
                                }
                                let _e2385 = local_4;
                                local_5 = _e2385;
                            }
                            let _e2387 = local_5;
                            local_6 = _e2387;
                        }
                        let _e2389 = local_6;
                        local_7 = _e2389;
                    }
                    let _e2391 = local_7;
                    local_8 = _e2391;
                }
                let _e2393 = local_8;
                e_2 = _e2393;
                let _e2395 = t_3;
                if (_e2395 == 5i) {
                    local_10 = vec3<f32>(0.95f, 0.98f, 1f);
                } else {
                    let _e2402 = t_3;
                    if (_e2402 == 3i) {
                        local_9 = vec3<f32>(1f, 0.97f, 0.9f);
                    } else {
                        let _e2415 = vU;
                        let _e2418 = fb((_e2415 * 1.3f));
                        let _e2425 = vU;
                        local_9 = ((vec3<f32>(1f, 0.74f, 0.44f) * (0.3f + (0.22f * _e2418))) * (0.7f + (0.3f * step(0.5f, fract((_e2425.y / 0.55f))))));
                    }
                    let _e2435 = local_9;
                    local_10 = _e2435;
                }
                let _e2437 = local_10;
                l_13 = _e2437;
                let _e2439 = totalEmissiveRadiance;
                let _e2440 = t_3;
                if (_e2440 == 4i) {
                    let _e2443 = diffuseColor;
                    let _e2447 = global.U_DE[5];
                    let _e2457 = vP;
                    let _e2463 = vP;
                    local_11 = ((((_e2443.xyz * _e2447.x) * vec3<f32>(1f, 0.95f, 0.86f)) * 0.9f) * exp((-(dot((_e2457.xz - vec2<f32>(0f, 1f)), (_e2463.xz - vec2<f32>(0f, 1f)))) / 95f)));
                } else {
                    let _e2475 = l_13;
                    let _e2476 = e_2;
                    let _e2480 = global.U_DE[5];
                    local_11 = ((_e2475 * _e2476) * _e2480.x);
                }
                let _e2484 = local_11;
                totalEmissiveRadiance = (_e2439 + _e2484);
            }
        }
    }
    material.specularColor = vec3(0.04f);
    let _e2492 = diffuseColor;
    let _e2494 = metalnessFactor;
    material.specularColorBlended = mix(vec3(0.04f), _e2492.xyz, vec3(_e2494));
    let _e2498 = diffuseColor;
    material.diffuseColor = _e2498.xyz;
    let _e2501 = roughnessFactor;
    material.roughness = _e2501;
    directLight.color = vec3(1f);
    let _e2505 = diffuseColor;
    oBase = _e2505;
    let _e2506 = totalEmissiveRadiance;
    oEmi = _e2506;
    let _e2507 = roughnessFactor;
    let _e2508 = metalnessFactor;
    let _e2509 = material;
    oRM = vec4<f32>(_e2507, _e2508, _e2509.specularColor.x, 1f);
    let _e2514 = normal;
    let _e2520 = viewMatrix;
    oNor = normalize((vec4<f32>(_e2514.x, _e2514.y, _e2514.z, 0f) * _e2520).xyz);
    let _e2524 = directLight;
    oSun = _e2524.color;
    let _e2526 = reflectedLight;
    oDif = _e2526.indirectDiffuse;
    let _e2528 = reflectedLight;
    oSpe = _e2528.indirectSpecular;
    return;
}

fn main_1() {
    frag_main();
    let _e39 = oBase;
    salP = _e39;
    return;
}


struct Sal {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec4<f32>,
  @location(1) wn: vec3<f32>,
  @location(2) @interpolate(flat) vT0: i32,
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
  vT0_ = i.vT0;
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
