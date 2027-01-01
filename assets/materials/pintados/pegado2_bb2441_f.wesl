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
@group(3) @binding(5) 
var tx_tAt: texture_2d<f32>;
@group(3) @binding(6) 
var tx_tAtN: texture_2d<f32>;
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
var<private> vW: vec3<f32>;
var<private> vU: vec4<f32>;
var<private> vC: vec4<f32>;
var<private> vT: vec2<f32>;
var<private> vNw: vec3<f32>;
var<private> oBase: vec4<f32>;
var<private> oEmi: vec3<f32>;
var<private> oNor: vec3<f32>;
var<private> oSun: vec3<f32>;
var<private> oDif: vec3<f32>;
var<private> oSpe: vec3<f32>;
var<private> oRM: vec4<f32>;
var<private> gRough: f32 = 0.9f;
var<private> gN: vec2<f32> = vec2(0f);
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
    let _e40 = p_1;
    let _e41 = l_1;
    let _e45 = vec3<f32>(_e40.x, _e40.y, f32(_e41));
    let _e49 = textureSample(tx_tCol, SR, _e45.xy, i32(floor(_e45.z + 0.5)));
    let _e51 = l_1;
    let _e55 = local[_e51];
    return (_e49.xyz / _e55);
}

fn nrm(l_2: i32, p_2: vec2<f32>) -> vec3<f32> {
    var l_3: i32;
    var p_3: vec2<f32>;
    var v_6: vec3<f32>;

    l_3 = l_2;
    p_3 = p_2;
    let _e40 = p_3;
    let _e41 = l_3;
    let _e45 = vec3<f32>(_e40.x, _e40.y, f32(_e41));
    let _e49 = textureSample(tx_tNrm, SR, _e45.xy, i32(floor(_e45.z + 0.5)));
    v_6 = _e49.xyz;
    let _e52 = v_6;
    let _e58 = ((_e52.xy * 2f) - vec2(1f));
    let _e59 = v_6;
    return vec3<f32>(_e58.x, _e58.y, _e59.z);
}

fn frag_main() {
    var diffuseColor: vec4<f32>;
    var totalEmissiveRadiance: vec3<f32>;
    var cl: f32;
    var kd: f32;
    var us: f32;
    var c: vec3<f32>;
    var al: f32 = 1f;
    var T: vec2<f32>;
    var p_4: vec2<f32>;
    var D: f32;
    var n1_: vec4<f32>;
    var n2_: vec4<f32>;
    var n3_: vec4<f32>;
    var as_: vec3<f32>;
    var an: vec3<f32>;
    var cer: f32;
    var t: vec4<f32>;
    var q: vec3<f32>;
    var k: vec2<f32>;
    var e: vec2<f32>;
    var ed: f32;
    var gast: f32;
    var ch: f32;
    var rueda: f32;
    var lack: f32;
    var cr: f32;
    var crk: f32;
    var fw: f32;
    var w: vec3<f32>;
    var dirt: f32;
    var rim: f32;
    var ed_1: f32;
    var q_1: vec3<f32>;
    var e_1: vec2<f32>;
    var ed_2: f32;
    var fw_1: f32;
    var a2_: vec3<f32>;
    var q_2: vec3<f32>;
    var se: f32;
    var v_7: f32;
    var roughnessFactor: f32;
    var metalnessFactor: f32;
    var local_1: f32;
    var faceDirection: f32;
    var normal: vec3<f32>;
    var nonPerturbedNormal: vec3<f32>;
    var nf: f32;

    reflectedLight.indirectDiffuse = vec3(1f);
    reflectedLight.indirectSpecular = vec3(1f);
    let _e44 = global.U_DE[0];
    let _e48 = global.U_DE[61];
    let _e52 = global.U_DE[61];
    let _e56 = global.U_DE[2];
    let _e60 = mix(_e44.xyz, _e48.xyz, vec3((_e52.w * _e56.w)));
    let _e63 = global.U_DE[0];
    diffuseColor = vec4<f32>(_e60.x, _e60.y, _e60.z, _e63.w);
    let _e72 = global.U_DE[1];
    let _e76 = global.U_DE[62];
    let _e80 = global.U_DE[61];
    let _e84 = global.U_DE[2];
    totalEmissiveRadiance = mix(_e72.xyz, _e76.xyz, vec3((_e80.w * _e84.w)));
    let _e90 = vC;
    cl = floor(((_e90.w * 255f) + 0.5f));
    let _e98 = cl;
    kd = (_e98 - (floor((_e98 / 4f)) * 4f));
    let _e105 = cl;
    us = (floor((_e105 / 4f)) / 31f);
    let _e115 = vT;
    T = normalize(_e115);
    let _e118 = vW;
    p_4 = _e118.xz;
    let _e121 = vViewPosition;
    D = length(_e121);
    let _e124 = p_4;
    let _e127 = textureSample(tx_tNoise, SR, (_e124 * 0.11f));
    n1_ = _e127;
    let _e129 = p_4;
    let _e132 = textureSample(tx_tNoise, SR, (_e129 * 0.9f));
    n2_ = _e132;
    let _e134 = p_4;
    let _e137 = textureSample(tx_tNoise, SR, (_e134 * 3.7f));
    n3_ = _e137;
    let _e140 = p_4;
    let _e144 = rel(0i, (_e140 / vec2(2.6f)));
    as_ = _e144;
    let _e147 = p_4;
    let _e151 = nrm(0i, (_e147 / vec2(2.6f)));
    an = _e151;
    let _e156 = D;
    cer = (1f - smoothstep(12f, 45f, _e156));
    let _e160 = kd;
    if (_e160 < 0.5f) {
        {
            let _e163 = vU;
            let _e165 = textureSample(tx_tAt, SC, _e163.xy);
            t = _e165;
            let _e167 = vU;
            let _e169 = textureSample(tx_tAtN, SC, _e167.xy);
            q = _e169.xyz;
            let _e172 = t;
            let _e174 = vC;
            c = (_e172.xyz * _e174.xyz);
            let _e177 = c;
            let _e178 = c;
            let _e182 = c;
            let _e184 = c;
            c = mix((((_e177 * _e178) * 0f) + _e182), _e184, vec3(1f));
            let _e188 = t;
            let _e190 = vU;
            al = (_e188.w * _e190.z);
            let _e193 = q;
            k = ((_e193.xy * 2f) - vec2(1f));
            let _e201 = k;
            let _e203 = T;
            let _e206 = k;
            let _e209 = T;
            let _e213 = k;
            let _e215 = T;
            let _e218 = k;
            let _e221 = T;
            gN = vec2<f32>(((_e201.x * _e203.x) - (-(_e206.y) * _e209.y)), -(((_e213.x * _e215.y) + (-(_e218.y) * _e221.x))));
            let _e227 = q;
            gRough = _e227.z;
            let _e229 = c;
            let _e232 = n1_;
            let _e237 = n2_;
            c = (_e229 * ((0.62f + (0.5f * _e232.y)) + (0.2f * _e237.x)));
        }
    } else {
        let _e242 = kd;
        if (_e242 < 1.5f) {
            {
                let _e245 = vU;
                let _e247 = vU;
                let _e249 = vU;
                e = min(_e245.xy, (_e247.zw - _e249.xy));
                let _e254 = e;
                let _e256 = e;
                ed = min(_e254.x, _e256.y);
                let _e262 = us;
                gast = mix(0.05f, 0.56f, _e262);
                let _e265 = n2_;
                let _e269 = n3_;
                let _e274 = n1_;
                ch = (((_e265.y * 0.55f) + (_e269.x * 0.3f)) + (_e274.z * 0.35f));
                let _e282 = n1_;
                rueda = smoothstep(0.42f, 0.62f, _e282.x);
                let _e288 = ch;
                let _e291 = gast;
                let _e294 = rueda;
                let _e299 = as_;
                lack = smoothstep(0.6f, 0.74f, (((_e288 * 0.72f) + (_e291 * (0.3f + (0.22f * _e294)))) + ((_e299.x - 1f) * 0.22f)));
                let _e308 = lack;
                let _e311 = ed;
                let _e313 = n3_;
                let _e321 = us;
                lack = max(_e308, smoothstep(0.028f, 0f, (_e311 - ((0.022f * ((_e313.y * 1.6f) - 0.5f)) * (0.5f + _e321)))));
                let _e327 = n3_;
                let _e334 = n2_;
                cr = ((abs((_e327.z - 0.5f)) * 2f) + (abs((_e334.z - 0.5f)) * 1.2f));
                let _e346 = cr;
                let _e349 = cer;
                let _e352 = gast;
                crk = (((1f - smoothstep(0.035f, 0.075f, _e346)) * _e349) * (0.35f + _e352));
                let _e356 = ed;
                let _e357 = fwidth(_e356);
                fw = (_e357 + 0.0001f);
                let _e361 = fw;
                let _e365 = fw;
                let _e366 = ed;
                al = smoothstep((-(_e361) * 0.2f), _e365, _e366);
                let _e368 = al;
                let _e370 = lack;
                al = (_e368 * (1f - (_e370 * 0.94f)));
                let _e375 = al;
                let _e378 = crk;
                al = (_e375 * (1f - (0.75f * _e378)));
                let _e382 = vC;
                w = (_e382.xyz * 0.8f);
                let _e389 = n2_;
                let _e394 = as_;
                dirt = ((0.56f + (0.5f * _e389.y)) + ((0.12f * (_e394.x - 1f)) * 2f));
                let _e403 = w;
                let _e404 = dirt;
                let _e410 = gast;
                let _e412 = rueda;
                let _e422 = n1_;
                c = (((_e403 * min(_e404, 1.05f)) * (1f - ((0.3f * _e410) * _e412))) * mix(vec3(1f), vec3<f32>(0.93f, 0.9f, 0.82f), vec3(_e422.y)));
                let _e427 = c;
                let _e432 = ed;
                c = (_e427 * (0.8f + (0.2f * smoothstep(0f, 0.05f, _e432))));
                let _e439 = ed;
                let _e444 = ed;
                let _e448 = cer;
                rim = ((smoothstep(0f, 0.012f, _e439) * (1f - smoothstep(0.012f, 0.03f, _e444))) * _e448);
                let _e451 = c;
                let _e454 = rim;
                c = (_e451 * (1f - (0.18f * _e454)));
                let _e458 = an;
                let _e462 = n3_;
                let _e466 = n3_;
                let _e473 = cer;
                gN = ((_e458.xy * 0.45f) + ((vec2<f32>((_e462.x - 0.5f), (_e466.y - 0.5f)) * 0.35f) * _e473));
                let _e478 = n2_;
                gRough = (0.62f + (0.2f * _e478.x));
            }
        } else {
            let _e482 = kd;
            let _e485 = us;
            if ((_e482 < 2.5f) && (_e485 > 0.9f)) {
                {
                    let _e489 = vU;
                    let _e491 = vU;
                    let _e493 = vU;
                    ed_1 = min(_e489.y, (_e491.w - _e493.y));
                    let _e499 = ed_1;
                    let _e500 = fwidth(_e499);
                    let _e503 = ed_1;
                    al = smoothstep(0f, (_e500 + 0.004f), _e503);
                    let _e506 = p_4;
                    let _e510 = nrm(4i, (_e506 / vec2(2f)));
                    q_1 = _e510;
                    let _e517 = p_4;
                    let _e521 = rel(4i, (_e517 / vec2(2f)));
                    let _e525 = n1_;
                    let _e530 = n2_;
                    c = ((vec3<f32>(0.245f, 0.08f, 0.058f) * _e521) * ((0.8f + (0.24f * _e525.y)) + (0.16f * _e530.x)));
                    let _e535 = c;
                    let _e542 = n1_;
                    let _e546 = n2_;
                    c = mix(_e535, vec3<f32>(0.12f, 0.1f, 0.085f), vec3((smoothstep(0.52f, 0.72f, ((_e542.y * 0.6f) + (_e546.y * 0.45f))) * 0.35f)));
                    let _e556 = q_1;
                    gN = (_e556.xy * 0.8f);
                    let _e560 = q_1;
                    gRough = _e560.z;
                }
            } else {
                let _e562 = kd;
                if (_e562 < 2.5f) {
                    {
                        let _e565 = vU;
                        let _e567 = vU;
                        let _e569 = vU;
                        e_1 = min(_e565.xy, (_e567.zw - _e569.xy));
                        let _e574 = e_1;
                        let _e576 = e_1;
                        let _e580 = n3_;
                        ed_2 = (min(_e574.x, _e576.y) - (0.018f * (_e580.x - 0.4f)));
                        let _e587 = ed_2;
                        let _e588 = fwidth(_e587);
                        fw_1 = (_e588 + 0.001f);
                        let _e592 = fw_1;
                        let _e594 = fw_1;
                        let _e595 = ed_2;
                        al = (smoothstep(-(_e592), _e594, _e595) * 0.92f);
                        let _e600 = p_4;
                        let _e608 = rel(0i, ((_e600.yx / vec2(1.7f)) + vec2(0.31f)));
                        a2_ = _e608;
                        let _e611 = p_4;
                        let _e619 = nrm(0i, ((_e611.yx / vec2(1.7f)) + vec2(0.31f)));
                        q_2 = _e619;
                        let _e623 = vC;
                        let _e633 = a2_;
                        let _e640 = n2_;
                        c = (((((vec3(0.15f) * _e623.xyz) / vec3(0.46f)) * 0.5f) * (vec3(0.35f) + (0.65f * _e633))) * (0.84f + (0.32f * _e640.y)));
                        let _e648 = ed_2;
                        se = (1f - smoothstep(0.02f, 0.045f, _e648));
                        let _e652 = c;
                        let _e655 = se;
                        c = mix(_e652, vec3(0.02f), vec3((_e655 * 0.75f)));
                        let _e660 = q_2;
                        let _e665 = se;
                        gN = ((_e660.xy * 0.9f) * (1f - _e665));
                        let _e668 = q_2;
                        let _e671 = se;
                        gRough = mix(_e668.z, 0.72f, _e671);
                    }
                } else {
                    {
                        let _e673 = vU;
                        v_7 = abs(_e673.y);
                        let _e677 = vU;
                        let _e682 = v_7;
                        let _e688 = n1_;
                        let _e695 = n2_;
                        let _e704 = global.U_DE[4];
                        al = ((((_e677.z * (1f - smoothstep(0.15f, 1f, _e682))) * (0.15f + (1.3f * _e688.y))) * (0.7f + (0.6f * _e695.x))) * (1f - (0.25f * _e704.x)));
                        c = vec3<f32>(0.028f, 0.027f, 0.026f);
                        let _e713 = an;
                        gN = (_e713.xy * 0.5f);
                        gRough = 0.74f;
                    }
                }
            }
        }
    }
    let _e718 = al;
    if (_e718 < 0.004f) {
        discard;
    }
    let _e721 = kd;
    let _e724 = kd;
    if ((_e721 < 1.5f) && (_e724 > 0.5f)) {
        {
            let _e728 = c;
            let _e733 = global.U_DE[4];
            c = (_e728 * mix(1f, 0.8f, _e733.x));
            let _e737 = gRough;
            let _e741 = global.U_DE[4];
            gRough = mix(_e737, 0.16f, _e741.x);
            let _e744 = gN;
            let _e749 = global.U_DE[4];
            gN = (_e744 * (1f - (0.6f * _e749.x)));
        }
    } else {
        {
            let _e754 = c;
            let _e759 = global.U_DE[4];
            c = (_e754 * mix(1f, 0.62f, _e759.x));
            let _e763 = gRough;
            let _e764 = gRough;
            let _e769 = global.U_DE[4];
            gRough = mix(_e763, min(_e764, 0.3f), _e769.x);
            let _e772 = gN;
            let _e777 = global.U_DE[4];
            gN = (_e772 * (1f - (0.4f * _e777.x)));
        }
    }
    let _e782 = c;
    let _e783 = al;
    diffuseColor = vec4<f32>(_e782.x, _e782.y, _e782.z, _e783);
    let _e788 = gRough;
    roughnessFactor = _e788;
    let _e792 = global.U_DE[2];
    metalnessFactor = _e792.x;
    let _e795 = FrontFaP;
    if _e795 {
        local_1 = 1f;
    } else {
        local_1 = -1f;
    }
    let _e800 = local_1;
    faceDirection = _e800;
    let _e802 = vNormal;
    normal = normalize(_e802);
    let _e805 = normal;
    nonPerturbedNormal = _e805;
    {
        let _e809 = vViewPosition;
        nf = (1f / (1f + (length(_e809) * 0.02f)));
        let _e816 = viewMatrix;
        let _e817 = vNw;
        let _e819 = gN;
        let _e822 = gN;
        let _e828 = nf;
        let _e831 = normalize((normalize(_e817) + ((vec3<f32>(_e819.x, 0f, -(_e822.y)) * 0.9f) * _e828)));
        normal = normalize((_e816 * vec4<f32>(_e831.x, _e831.y, _e831.z, 0f)).xyz);
    }
    material.specularColor = vec3(0.04f);
    let _e846 = diffuseColor;
    let _e848 = metalnessFactor;
    material.specularColorBlended = mix(vec3(0.04f), _e846.xyz, vec3(_e848));
    let _e852 = diffuseColor;
    material.diffuseColor = _e852.xyz;
    let _e855 = roughnessFactor;
    material.roughness = _e855;
    directLight.color = vec3(1f);
    let _e859 = diffuseColor;
    oBase = _e859;
    let _e860 = totalEmissiveRadiance;
    oEmi = _e860;
    let _e861 = roughnessFactor;
    let _e862 = metalnessFactor;
    let _e863 = material;
    oRM = vec4<f32>(_e861, _e862, _e863.specularColor.x, 1f);
    let _e868 = normal;
    let _e874 = viewMatrix;
    oNor = normalize((vec4<f32>(_e868.x, _e868.y, _e868.z, 0f) * _e874).xyz);
    let _e878 = directLight;
    oSun = _e878.color;
    let _e880 = reflectedLight;
    oDif = _e880.indirectDiffuse;
    let _e882 = reflectedLight;
    oSpe = _e882.indirectSpecular;
    return;
}

fn main_1() {
    frag_main();
    let _e37 = oBase;
    salP = _e37;
    return;
}


struct Sal {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec4<f32>,
  @location(1) wn: vec3<f32>,
  @location(2) vW: vec3<f32>,
  @location(3) vU: vec4<f32>,
  @location(4) vC: vec4<f32>,
  @location(5) vT: vec2<f32>,
  @location(6) vNw: vec3<f32>,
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
  vW = i.vW;
  vU = i.vU;
  vC = i.vC;
  vT = i.vT;
  vNw = i.vNw;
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
