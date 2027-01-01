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
var tx_tNoise: texture_2d<f32>;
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
var<private> vK: f32;
var<private> vQ: vec3<f32>;
var<private> vN0_: vec3<f32>;
var<private> oBase: vec4<f32>;
var<private> oEmi: vec3<f32>;
var<private> oNor: vec3<f32>;
var<private> oSun: vec3<f32>;
var<private> oDif: vec3<f32>;
var<private> oSpe: vec3<f32>;
var<private> oRM: vec4<f32>;
var<private> zN: vec3<f32> = vec3(0f);
var<private> zR: f32 = 0.95f;
var<private> salP: vec4<f32>;

fn pow2_(x: f32) -> f32 {
    var x_1: f32;

    x_1 = x;
    let _e10 = x_1;
    let _e11 = x_1;
    return (_e10 * _e11);
}

fn dYn(v: f32) -> f32 {
    var v_1: f32;

    v_1 = v;
    let _e10 = v_1;
    let _e11 = dpdy(_e10);
    return -(_e11);
}

fn dYn_1(v_2: vec2<f32>) -> vec2<f32> {
    var v_3: vec2<f32>;

    v_3 = v_2;
    let _e10 = v_3;
    let _e11 = dpdy(_e10);
    return -(_e11);
}

fn dYn_2(v_4: vec3<f32>) -> vec3<f32> {
    var v_5: vec3<f32>;

    v_5 = v_4;
    let _e10 = v_5;
    let _e11 = dpdy(_e10);
    return -(_e11);
}

fn inverseTransformDirection(dir: vec3<f32>, m: mat4x4<f32>) -> vec3<f32> {
    var dir_1: vec3<f32>;
    var m_1: mat4x4<f32>;

    dir_1 = dir;
    m_1 = m;
    let _e12 = dir_1;
    let _e18 = m_1;
    return normalize((vec4<f32>(_e12.x, _e12.y, _e12.z, 0f) * _e18).xyz);
}

fn rel(l: i32, p: vec2<f32>) -> vec3<f32> {
    var l_1: i32;
    var p_1: vec2<f32>;
    var local: array<vec3<f32>, 23> = MED;

    l_1 = l;
    p_1 = p;
    let _e36 = p_1;
    let _e37 = l_1;
    let _e41 = vec3<f32>(_e36.x, _e36.y, f32(_e37));
    let _e45 = textureSample(tx_tCol, SR, _e41.xy, i32(floor(_e41.z + 0.5)));
    let _e47 = l_1;
    let _e51 = local[_e47];
    return (_e45.xyz / _e51);
}

fn nrm(l_2: i32, p_2: vec2<f32>) -> vec3<f32> {
    var l_3: i32;
    var p_3: vec2<f32>;
    var v_6: vec3<f32>;

    l_3 = l_2;
    p_3 = p_2;
    let _e36 = p_3;
    let _e37 = l_3;
    let _e41 = vec3<f32>(_e36.x, _e36.y, f32(_e37));
    let _e45 = textureSample(tx_tNrm, SR, _e41.xy, i32(floor(_e41.z + 0.5)));
    v_6 = _e45.xyz;
    let _e48 = v_6;
    let _e54 = ((_e48.xy * 2f) - vec2(1f));
    let _e55 = v_6;
    return vec3<f32>(_e54.x, _e54.y, _e55.z);
}

fn az(v_7: vec2<f32>) -> f32 {
    var v_8: vec2<f32>;

    v_8 = v_7;
    let _e34 = v_8;
    return fract((sin(dot(_e34, vec2<f32>(41.3f, 17.9f))) * 9137.3f));
}

fn laja(p_4: vec2<f32>) -> vec3<f32> {
    var p_5: vec2<f32>;
    var n: vec2<f32>;
    var f: vec2<f32>;
    var a: f32 = 9f;
    var b: f32 = 9f;
    var q: f32 = 0f;
    var j: i32 = -1i;
    var i: i32;
    var g: vec2<f32>;
    var c: vec2<f32>;
    var d: f32;

    p_5 = p_4;
    let _e34 = p_5;
    n = floor(_e34);
    let _e37 = p_5;
    let _e38 = n;
    f = (_e37 - _e38);
    loop {
        let _e50 = j;
        if !((_e50 <= 1i)) {
            break;
        }
        i = -1i;
        loop {
            let _e60 = i;
            if !((_e60 <= 1i)) {
                break;
            }
            {
                let _e67 = i;
                let _e69 = j;
                g = vec2<f32>(f32(_e67), f32(_e69));
                let _e73 = g;
                let _e78 = n;
                let _e79 = g;
                let _e81 = az((_e78 + _e79));
                let _e82 = n;
                let _e83 = g;
                let _e88 = az(((_e82 + _e83) + vec2(37f)));
                let _e92 = f;
                c = (((_e73 + vec2(0.18f)) + (0.64f * vec2<f32>(_e81, _e88))) - _e92);
                let _e95 = c;
                let _e96 = c;
                d = dot(_e95, _e96);
                let _e99 = d;
                let _e100 = a;
                if (_e99 < _e100) {
                    {
                        let _e102 = a;
                        b = _e102;
                        let _e103 = d;
                        a = _e103;
                        let _e104 = n;
                        let _e105 = g;
                        let _e110 = az(((_e104 + _e105) + vec2(11f)));
                        q = _e110;
                    }
                } else {
                    let _e111 = b;
                    let _e112 = d;
                    b = min(_e111, _e112);
                }
            }
            continuing {
                let _e64 = i;
                i = (_e64 + 1i);
            }
        }
        continuing {
            let _e54 = j;
            j = (_e54 + 1i);
        }
    }
    let _e114 = b;
    let _e116 = a;
    let _e119 = q;
    let _e120 = a;
    return vec3<f32>((sqrt(_e114) - sqrt(_e116)), _e119, sqrt(_e120));
}

fn frag_main() {
    var diffuseColor: vec4<f32>;
    var totalEmissiveRadiance: vec3<f32>;
    var p_6: vec2<f32>;
    var a_1: vec4<f32>;
    var b_1: vec4<f32>;
    var c_1: vec4<f32>;
    var g3_: vec4<f32>;
    var col: vec3<f32>;
    var fw: f32;
    var cer: f32;
    var p1_: vec2<f32>;
    var p2_: vec2<f32>;
    var mx: f32;
    var gr: vec3<f32>;
    var n6_: vec3<f32>;
    var zc: vec3<f32>;
    var chi: f32;
    var e: vec2<f32>;
    var i_1: vec2<f32>;
    var f_1: vec2<f32>;
    var j_1: f32;
    var t: f32;
    var d3_: vec4<f32>;
    var q_1: i32;
    var local_1: vec3<f32>;
    var local_2: vec3<f32>;
    var local_3: vec3<f32>;
    var local_4: vec3<f32>;
    var k: vec3<f32>;
    var ce: f32;
    var gn: f32;
    var g2_: f32;
    var lo: vec2<f32>;
    var jl: f32;
    var e_1: vec2<f32>;
    var u: vec2<f32>;
    var i_2: vec2<f32>;
    var f_2: vec2<f32>;
    var u2_: vec2<f32>;
    var j_2: f32;
    var j2_: f32;
    var d_1: vec2<f32>;
    var e_2: vec2<f32>;
    var s1_: f32;
    var s2_: f32;
    var oc: bool;
    var pr: bool;
    var local_5: vec2<f32>;
    var local_6: vec2<f32>;
    var g_1: vec2<f32>;
    var i_3: vec2<f32>;
    var f_3: vec2<f32>;
    var local_7: vec2<f32>;
    var m_2: vec2<f32>;
    var jd: f32;
    var bo: f32;
    var j_3: f32;
    var local_8: f32;
    var t_1: f32;
    var local_9: vec3<f32>;
    var ju: f32;
    var l_4: vec3<f32>;
    var j_4: f32;
    var roughnessFactor: f32;
    var metalnessFactor: f32;
    var faceDirection: f32 = 1f;
    var normal: vec3<f32>;
    var nonPerturbedNormal: vec3<f32>;

    reflectedLight.indirectDiffuse = vec3(1f);
    reflectedLight.indirectSpecular = vec3(1f);
    let _e40 = global.U_DE[0];
    let _e44 = global.U_DE[61];
    let _e48 = global.U_DE[61];
    let _e52 = global.U_DE[2];
    let _e56 = mix(_e40.xyz, _e44.xyz, vec3((_e48.w * _e52.w)));
    let _e59 = global.U_DE[0];
    diffuseColor = vec4<f32>(_e56.x, _e56.y, _e56.z, _e59.w);
    let _e68 = global.U_DE[1];
    let _e72 = global.U_DE[62];
    let _e76 = global.U_DE[61];
    let _e80 = global.U_DE[2];
    totalEmissiveRadiance = mix(_e68.xyz, _e72.xyz, vec3((_e76.w * _e80.w)));
    let _e86 = vQ;
    p_6 = _e86.xz;
    let _e89 = p_6;
    let _e92 = textureSample(tx_tNoise, SR, (_e89 * 0.0125f));
    a_1 = _e92;
    let _e94 = p_6;
    let _e97 = textureSample(tx_tNoise, SR, (_e94 * 0.11f));
    b_1 = _e97;
    let _e99 = p_6;
    let _e102 = textureSample(tx_tNoise, SR, (_e99 * 0.9f));
    c_1 = _e102;
    let _e104 = p_6;
    let _e107 = textureSample(tx_tNoise, SR, (_e104 * 3.7f));
    g3_ = _e107;
    let _e110 = p_6;
    let _e112 = fwidth(_e110.x);
    let _e113 = p_6;
    let _e115 = fwidth(_e113.y);
    fw = max(_e112, _e115);
    let _e121 = fw;
    cer = (1f - smoothstep(0.03f, 0.14f, _e121));
    let _e125 = p_6;
    p1_ = (_e125 / vec2(1.05f));
    let _e130 = p_6;
    let _e134 = p_6;
    let _e139 = p_6;
    let _e143 = p_6;
    p2_ = ((vec2<f32>(((_e130.x * 0.73f) - (_e134.y * 0.68f)), ((_e139.x * 0.68f) + (_e143.y * 0.73f))) / vec2(1.6f)) + vec2(0.37f));
    let _e158 = b_1;
    let _e162 = a_1;
    mx = smoothstep(0.4f, 0.62f, ((_e158.y * 0.6f) + (_e162.x * 0.4f)));
    let _e170 = p1_;
    let _e171 = rel(6i, _e170);
    let _e173 = p2_;
    let _e174 = rel(6i, _e173);
    let _e175 = mx;
    gr = mix(_e171, _e174, vec3(_e175));
    let _e180 = p1_;
    let _e181 = nrm(6i, _e180);
    let _e183 = p2_;
    let _e184 = nrm(6i, _e183);
    let _e185 = mx;
    n6_ = mix(_e181, _e184, vec3(_e185));
    let _e195 = gr;
    let _e202 = b_1;
    let _e211 = a_1;
    let _e215 = b_1;
    zc = (((vec3<f32>(0.42f, 0.352f, 0.265f) * mix(vec3(1f), _e195, vec3(0.62f))) * (0.84f + (0.32f * _e202.x))) * (1f - (0.2f * smoothstep(0.5f, 0.66f, ((_e211.y * 0.6f) + (_e215.z * 0.4f))))));
    {
        let _e226 = g3_;
        let _e229 = cer;
        chi = (step(0.8f, _e226.w) * _e229);
        let _e232 = zc;
        let _e235 = chi;
        let _e237 = c_1;
        zc = (_e232 * (1f + ((0.35f * _e235) * (_e237.x - 0.35f))));
    }
    let _e244 = vK;
    if (_e244 > 13.5f) {
        {
            let _e247 = p_6;
            let _e252 = p_6;
            e = (vec2<f32>(dot(_e247, vec2<f32>(0.812f, 0.584f)), dot(_e252, vec2<f32>(-0.584f, 0.812f))) / vec2<f32>(0.6f, 0.4f));
            let _e265 = e;
            let _e268 = e;
            let _e270 = floor(_e268.y);
            e.x = (_e265.x + (0.5f * (_e270 - (floor((_e270 / 2f)) * 2f))));
            let _e278 = e;
            i_1 = floor(_e278);
            let _e281 = e;
            let _e284 = e;
            f_1 = (min(fract(_e281), (vec2(1f) - fract(_e284))) * vec2<f32>(0.6f, 0.4f));
            let _e297 = fw;
            let _e299 = f_1;
            let _e301 = f_1;
            let _e304 = c_1;
            j_1 = (1f - smoothstep(0.006f, (0.022f + _e297), (min(_e299.x, _e301.y) + ((_e304.y - 0.5f) * 0.014f))));
            let _e314 = i_1;
            let _e315 = az(_e314);
            t = _e315;
            let _e323 = t;
            let _e329 = g3_;
            let _e336 = b_1;
            col = (((vec3<f32>(0.335f, 0.318f, 0.278f) * (0.8f + (0.34f * _e323))) * (0.78f + (0.4f * _e329.w))) * (0.84f + (0.3f * _e336.x)));
            let _e341 = col;
            let _e349 = a_1;
            let _e353 = c_1;
            col = mix(_e341, vec3<f32>(0.24f, 0.22f, 0.17f), vec3((0.45f * smoothstep(0.48f, 0.7f, ((_e349.x * 0.4f) + (_e353.x * 0.6f))))));
            let _e362 = col;
            let _e371 = c_1;
            let _e375 = j_1;
            let _e378 = cer;
            col = mix(_e362, mix(vec3<f32>(0.085f, 0.1f, 0.05f), vec3<f32>(0.13f, 0.115f, 0.085f), vec3(_e371.z)), vec3((_e375 * mix(0.45f, 0.9f, _e378))));
            let _e383 = zN;
            let _e385 = t;
            let _e386 = i_1;
            let _e390 = az((_e386 + vec2(7f)));
            let _e397 = cer;
            let _e398 = (((vec2<f32>(_e385, _e390) - vec2(0.5f)) * 0.06f) * _e397);
            zN.x = _e398.x;
            zN.y = _e398.y;
            zR = 0.9f;
        }
    } else {
        let _e404 = vK;
        if (_e404 > 12.5f) {
            {
                let _e407 = p_6;
                let _e413 = textureSample(tx_tNoise, SR, ((_e407 * 0.37f) + vec2(0.3f)));
                d3_ = _e413;
                let _e421 = gr;
                let _e428 = b_1;
                let _e433 = d3_;
                let _e440 = a_1;
                let _e447 = c_1;
                col = ((((vec3<f32>(0.265f, 0.198f, 0.132f) * mix(vec3(1f), _e421, vec3(0.5f))) * ((0.7f + (0.34f * _e428.x)) + (0.3f * _e433.y))) * (0.86f + (0.28f * _e440.x))) * (0.82f + (0.3f * _e447.w)));
                let _e452 = col;
                let _e458 = g3_;
                let _e461 = cer;
                col = mix(_e452, vec3<f32>(0.36f, 0.31f, 0.25f), vec3(((step(0.84f, _e458.w) * _e461) * 0.5f)));
                let _e467 = n6_;
                zN = (_e467 * vec3<f32>(0.8f, 0.8f, 1f));
                zR = 0.97f;
            }
        } else {
            let _e474 = vK;
            if (_e474 > 11.5f) {
                {
                    let _e485 = c_1;
                    let _e489 = g3_;
                    col = (vec3<f32>(0.56f, 0.56f, 0.53f) * mix(0.55f, 1f, smoothstep(0.3f, 0.52f, ((_e485.y * 0.6f) + (_e489.w * 0.4f)))));
                    zR = 0.75f;
                }
            } else {
                let _e498 = vK;
                if (_e498 > 10.5f) {
                    {
                        let _e507 = gr;
                        let _e514 = b_1;
                        col = ((vec3<f32>(0.545f, 0.425f, 0.275f) * mix(vec3(1f), _e507, vec3(0.45f))) * (0.86f + (0.28f * _e514.x)));
                        let _e519 = n6_;
                        zN = (_e519 * vec3<f32>(0.5f, 0.5f, 1f));
                        zR = 0.96f;
                    }
                } else {
                    let _e526 = vK;
                    if (_e526 > 5.5f) {
                        {
                            let _e529 = vK;
                            q_1 = (i32((_e529 + 0.5f)) - 6i);
                            let _e536 = q_1;
                            if (_e536 == 0i) {
                                local_4 = vec3<f32>(0.235f, 0.275f, 0.285f);
                            } else {
                                let _e543 = q_1;
                                if (_e543 == 1i) {
                                    local_3 = vec3<f32>(0.06f, 0.105f, 0.225f);
                                } else {
                                    let _e550 = q_1;
                                    if (_e550 == 2i) {
                                        local_2 = vec3<f32>(0.15f, 0.062f, 0.058f);
                                    } else {
                                        let _e557 = q_1;
                                        if (_e557 == 3i) {
                                            local_1 = vec3<f32>(0.42f, 0.135f, 0.095f);
                                        } else {
                                            local_1 = vec3<f32>(0.165f, 0.285f, 0.265f);
                                        }
                                        let _e569 = local_1;
                                        local_2 = _e569;
                                    }
                                    let _e571 = local_2;
                                    local_3 = _e571;
                                }
                                let _e573 = local_3;
                                local_4 = _e573;
                            }
                            let _e575 = local_4;
                            k = _e575;
                            let _e580 = fw;
                            ce = (1f - smoothstep(0.0012f, 0.004f, _e580));
                            let _e585 = p_6;
                            let _e589 = az(floor((_e585 * 160f)));
                            let _e590 = ce;
                            gn = mix(0.5f, _e589, _e590);
                            let _e594 = p_6;
                            let _e601 = az((floor((_e594 * 160f)) + vec2(7f)));
                            let _e602 = ce;
                            g2_ = mix(0.5f, _e601, _e602);
                            let _e605 = k;
                            let _e608 = gn;
                            let _e612 = c_1;
                            let _e617 = g3_;
                            let _e624 = b_1;
                            let _e629 = a_1;
                            col = ((_e605 * (((0.6f + (0.4f * _e608)) + (0.38f * _e612.w)) + (0.22f * _e617.x))) * ((0.86f + (0.22f * _e624.x)) + (0.1f * _e629.y)));
                            let _e634 = col;
                            let _e638 = g2_;
                            let _e642 = ce;
                            col = mix(_e634, vec3(0.045f), vec3(((step(0.9f, _e638) * 0.6f) * _e642)));
                            let _e646 = p_6;
                            lo = abs((fract((_e646 / vec2(1f))) - vec2(0.5f)));
                            let _e658 = lo;
                            let _e660 = lo;
                            let _e664 = cer;
                            jl = (smoothstep(0.494f, 0.498f, max(_e658.x, _e660.y)) * _e664);
                            let _e667 = col;
                            let _e670 = jl;
                            col = (_e667 * (1f - (0.3f * _e670)));
                            let _e674 = col;
                            let _e682 = a_1;
                            let _e686 = c_1;
                            col = mix(_e674, vec3<f32>(0.24f, 0.21f, 0.16f), vec3((0.35f * smoothstep(0.5f, 0.72f, ((_e682.y * 0.6f) + (_e686.y * 0.4f))))));
                            let _e695 = zN;
                            let _e697 = gn;
                            let _e698 = g2_;
                            let _e704 = ((vec2<f32>(_e697, _e698) - vec2(0.5f)) * 0.25f);
                            zN.x = _e704.x;
                            zN.y = _e704.y;
                            zR = 0.92f;
                        }
                    } else {
                        let _e710 = vK;
                        if (_e710 > 4.5f) {
                            {
                                let _e713 = p_6;
                                let _e718 = p_6;
                                e_1 = vec2<f32>(dot(_e713, vec2<f32>(0.8317f, 0.5552f)), dot(_e718, vec2<f32>(-0.5552f, 0.8317f)));
                                let _e726 = e_1;
                                u = (_e726 / vec2(0.4f));
                                let _e731 = u;
                                i_2 = floor(_e731);
                                let _e734 = u;
                                f_2 = abs((fract(_e734) - vec2(0.5f)));
                                let _e741 = e_1;
                                u2_ = abs((fract((_e741 / vec2(0.2f))) - vec2(0.5f)));
                                let _e753 = f_2;
                                let _e755 = f_2;
                                let _e759 = cer;
                                j_2 = (smoothstep(0.487f, 0.495f, max(_e753.x, _e755.y)) * _e759);
                                let _e764 = u2_;
                                let _e766 = u2_;
                                let _e770 = cer;
                                j2_ = (smoothstep(0.46f, 0.49f, max(_e764.x, _e766.y)) * _e770);
                                let _e779 = i_2;
                                let _e780 = az(_e779);
                                let _e786 = b_1;
                                let _e793 = j_2;
                                let _e799 = j2_;
                                let _e805 = g3_;
                                col = (((((vec3<f32>(0.435f, 0.292f, 0.255f) * (0.88f + (0.22f * _e780))) * (0.82f + (0.34f * _e786.x))) * (1f - (0.42f * _e793))) * (1f - (0.14f * _e799))) * (0.9f + (0.2f * _e805.w)));
                                let _e810 = col;
                                let _e818 = a_1;
                                let _e822 = c_1;
                                col = mix(_e810, vec3<f32>(0.22f, 0.2f, 0.18f), vec3((0.3f * smoothstep(0.5f, 0.7f, ((_e818.x * 0.5f) + (_e822.y * 0.5f))))));
                                let _e831 = zN;
                                let _e833 = i_2;
                                let _e837 = az((_e833 + vec2(3f)));
                                let _e838 = i_2;
                                let _e842 = az((_e838 + vec2(9f)));
                                let _e849 = cer;
                                let _e850 = (((vec2<f32>(_e837, _e842) - vec2(0.5f)) * 0.05f) * _e849);
                                zN.x = _e850.x;
                                zN.y = _e850.y;
                                zR = 0.88f;
                            }
                        } else {
                            let _e856 = vK;
                            if (_e856 > 3.5f) {
                                {
                                    let _e859 = p_6;
                                    d_1 = (_e859 - vec2<f32>(-220.3f, 191.8f));
                                    let _e866 = d_1;
                                    let _e872 = d_1;
                                    e_2 = vec2<f32>(dot(_e866, vec2<f32>(-0.555f, 0.832f)), dot(_e872, vec2<f32>(0.832f, 0.555f)));
                                    let _e879 = e_2;
                                    let _e883 = e_2;
                                    s1_ = ((_e879.x * 0.707f) + (_e883.y * 0.707f));
                                    let _e889 = e_2;
                                    let _e893 = e_2;
                                    s2_ = ((_e889.x * 0.707f) - (_e893.y * 0.707f));
                                    let _e899 = s1_;
                                    let _e901 = s2_;
                                    let _e906 = e_2;
                                    let _e909 = e_2;
                                    oc = ((min(abs(_e899), abs(_e901)) > 2.6f) || ((abs(_e906.x) + abs(_e909.y)) < 3.6f));
                                    let _e917 = s1_;
                                    let _e919 = s2_;
                                    pr = (abs(_e917) < abs(_e919));
                                    let _e923 = oc;
                                    if _e923 {
                                        let _e924 = e_2;
                                        local_6 = (_e924 / vec2<f32>(1f, 0.6f));
                                    } else {
                                        let _e929 = pr;
                                        if _e929 {
                                            let _e930 = s2_;
                                            let _e931 = s1_;
                                            local_5 = vec2<f32>(_e930, _e931);
                                        } else {
                                            let _e933 = s1_;
                                            let _e934 = s2_;
                                            local_5 = vec2<f32>(_e933, _e934);
                                        }
                                        let _e937 = local_5;
                                        local_6 = (_e937 / vec2<f32>(0.8f, 0.4f));
                                    }
                                    let _e943 = local_6;
                                    g_1 = _e943;
                                    let _e946 = g_1;
                                    let _e949 = g_1;
                                    let _e951 = floor(_e949.y);
                                    g_1.x = (_e946.x + (0.5f * (_e951 - (floor((_e951 / 2f)) * 2f))));
                                    let _e959 = g_1;
                                    i_3 = floor(_e959);
                                    let _e962 = g_1;
                                    f_3 = fract(_e962);
                                    let _e965 = f_3;
                                    let _e967 = f_3;
                                    let _e971 = oc;
                                    if _e971 {
                                        local_7 = vec2<f32>(1f, 0.6f);
                                    } else {
                                        local_7 = vec2<f32>(0.8f, 0.4f);
                                    }
                                    let _e979 = local_7;
                                    m_2 = (min(_e965, (vec2(1f) - _e967)) * _e979);
                                    let _e982 = m_2;
                                    let _e984 = m_2;
                                    jd = min(_e982.x, _e984.y);
                                    let _e988 = s1_;
                                    let _e990 = s2_;
                                    let _e996 = e_2;
                                    let _e999 = e_2;
                                    bo = min(abs((min(abs(_e988), abs(_e990)) - 2.6f)), (abs(((abs(_e996.x) + abs(_e999.y)) - 3.6f)) * 0.7f));
                                    let _e1010 = e_2;
                                    let _e1013 = e_2;
                                    if ((abs(_e1010.x) + abs(_e1013.y)) < 3.6f) {
                                        bo = 9f;
                                    }
                                    let _e1023 = fw;
                                    let _e1025 = jd;
                                    let _e1026 = bo;
                                    let _e1030 = cer;
                                    j_3 = ((1f - smoothstep(0.004f, (0.009f + _e1023), min(_e1025, _e1026))) * _e1030);
                                    let _e1033 = i_3;
                                    let _e1034 = oc;
                                    if _e1034 {
                                        local_8 = 0f;
                                    } else {
                                        local_8 = 51f;
                                    }
                                    let _e1038 = local_8;
                                    let _e1041 = az((_e1033 + vec2(_e1038)));
                                    t_1 = _e1041;
                                    let _e1043 = oc;
                                    if _e1043 {
                                        local_9 = vec3<f32>(0.4f, 0.285f, 0.19f);
                                    } else {
                                        local_9 = vec3<f32>(0.33f, 0.325f, 0.305f);
                                    }
                                    let _e1053 = local_9;
                                    let _e1056 = t_1;
                                    let _e1062 = g3_;
                                    let _e1069 = b_1;
                                    col = (((_e1053 * (0.84f + (0.3f * _e1056))) * (0.8f + (0.4f * _e1062.w))) * (0.86f + (0.28f * _e1069.x)));
                                    let _e1074 = col;
                                    let _e1075 = col;
                                    let _e1083 = a_1;
                                    let _e1087 = c_1;
                                    col = mix(_e1074, (_e1075 * vec3<f32>(0.7f, 0.7f, 0.66f)), vec3((smoothstep(0.45f, 0.68f, ((_e1083.x * 0.6f) + (_e1087.x * 0.4f))) * 0.6f)));
                                    let _e1097 = col;
                                    let _e1100 = j_3;
                                    col = (_e1097 * (1f - (0.55f * _e1100)));
                                    let _e1104 = zN;
                                    let _e1106 = t_1;
                                    let _e1107 = i_3;
                                    let _e1111 = az((_e1107 + vec2(19f)));
                                    let _e1118 = cer;
                                    let _e1119 = (((vec2<f32>(_e1106, _e1111) - vec2(0.5f)) * 0.035f) * _e1118);
                                    zN.x = _e1119.x;
                                    zN.y = _e1119.y;
                                    zR = 0.74f;
                                }
                            } else {
                                let _e1125 = vK;
                                if (_e1125 > 1.5f) {
                                    {
                                        let _e1128 = vK;
                                        ju = abs((fract(_e1128) - 0.49f));
                                        let _e1140 = g3_;
                                        let _e1147 = b_1;
                                        let _e1156 = ju;
                                        let _e1159 = cer;
                                        col = (((vec3<f32>(0.265f, 0.268f, 0.268f) * (0.8f + (0.4f * _e1140.w))) * (0.86f + (0.28f * _e1147.x))) * (1f - ((0.45f * smoothstep(0.48f, 0.486f, _e1156)) * _e1159)));
                                        zR = 0.78f;
                                    }
                                } else {
                                    let _e1164 = vK;
                                    if (_e1164 > 0.5f) {
                                        {
                                            let _e1167 = p_6;
                                            let _e1170 = c_1;
                                            let _e1178 = laja(((_e1167 * 4.3f) + ((_e1170.xy - vec2(0.5f)) * 1.1f)));
                                            l_4 = _e1178;
                                            let _e1183 = fw;
                                            let _e1187 = l_4;
                                            j_4 = (1f - smoothstep(0.04f, (0.13f + (_e1183 * 3f)), _e1187.x));
                                            let _e1198 = l_4;
                                            let _e1205 = g3_;
                                            let _e1210 = zc;
                                            let _e1213 = j_4;
                                            let _e1217 = cer;
                                            col = mix(((vec3<f32>(0.36f, 0.34f, 0.3f) * (0.8f + (0.3f * _e1198.y))) * (0.8f + (0.4f * _e1205.w))), (_e1210 * 0.72f), vec3((_e1213 * mix(1f, 0.45f, (1f - _e1217)))));
                                            let _e1223 = zN;
                                            let _e1225 = l_4;
                                            let _e1227 = l_4;
                                            let _e1238 = cer;
                                            let _e1239 = (((vec2<f32>(_e1225.y, fract((_e1227.y * 7.3f))) - vec2(0.5f)) * 0.22f) * _e1238);
                                            zN.x = _e1239.x;
                                            zN.y = _e1239.y;
                                            zR = 0.85f;
                                        }
                                    } else {
                                        {
                                            let _e1245 = zc;
                                            col = _e1245;
                                            let _e1246 = n6_;
                                            zN = (_e1246 * vec3<f32>(0.42f, 0.42f, 1f));
                                            let _e1252 = n6_;
                                            zR = _e1252.z;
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
    let _e1254 = col;
    let _e1259 = global.U_DE[4];
    col = (_e1254 * mix(1f, 0.62f, _e1259.x));
    let _e1263 = zR;
    let _e1267 = global.U_DE[4];
    zR = mix(_e1263, 0.45f, (_e1267.x * 0.8f));
    let _e1272 = diffuseColor;
    let _e1274 = col;
    diffuseColor.x = _e1274.x;
    diffuseColor.y = _e1274.y;
    diffuseColor.z = _e1274.z;
    let _e1281 = zR;
    roughnessFactor = clamp(_e1281, 0.3f, 1f);
    let _e1288 = global.U_DE[2];
    metalnessFactor = _e1288.x;
    let _e1293 = viewMatrix;
    let _e1294 = vN0_;
    let _e1295 = zN;
    let _e1298 = zN;
    let _e1305 = vViewPosition;
    let _e1313 = normalize((_e1294 + ((vec3<f32>(_e1295.x, 0f, -(_e1298.y)) * 0.8f) / vec3((1f + (length(_e1305) * 0.03f))))));
    normal = normalize((_e1293 * vec4<f32>(_e1313.x, _e1313.y, _e1313.z, 0f)).xyz);
    let _e1323 = normal;
    nonPerturbedNormal = _e1323;
    material.specularColor = vec3(0.04f);
    let _e1331 = diffuseColor;
    let _e1333 = metalnessFactor;
    material.specularColorBlended = mix(vec3(0.04f), _e1331.xyz, vec3(_e1333));
    let _e1337 = diffuseColor;
    material.diffuseColor = _e1337.xyz;
    let _e1340 = roughnessFactor;
    material.roughness = _e1340;
    directLight.color = vec3(1f);
    let _e1344 = diffuseColor;
    oBase = _e1344;
    let _e1345 = totalEmissiveRadiance;
    oEmi = _e1345;
    let _e1346 = roughnessFactor;
    let _e1347 = metalnessFactor;
    let _e1348 = material;
    oRM = vec4<f32>(_e1346, _e1347, _e1348.specularColor.x, 1f);
    let _e1353 = normal;
    let _e1359 = viewMatrix;
    oNor = normalize((vec4<f32>(_e1353.x, _e1353.y, _e1353.z, 0f) * _e1359).xyz);
    let _e1363 = directLight;
    oSun = _e1363.color;
    let _e1365 = reflectedLight;
    oDif = _e1365.indirectDiffuse;
    let _e1367 = reflectedLight;
    oSpe = _e1367.indirectSpecular;
    return;
}

fn main_1() {
    frag_main();
    let _e33 = oBase;
    salP = _e33;
    return;
}


struct Sal {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec4<f32>,
  @location(1) wn: vec3<f32>,
  @location(2) vK: f32,
  @location(3) vQ: vec3<f32>,
  @location(4) vN0: vec3<f32>,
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
  vK = i.vK;
  vQ = i.vQ;
  vN0_ = i.vN0;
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
