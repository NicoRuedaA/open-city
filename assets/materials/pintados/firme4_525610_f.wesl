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
var<private> vV: vec4<f32>;
var<private> vW4_: vec4<f32>;
var<private> vX: vec4<f32>;
var<private> vP: vec3<f32>;
var<private> vNw: vec3<f32>;
var<private> oBase: vec4<f32>;
var<private> oEmi: vec3<f32>;
var<private> oNor: vec3<f32>;
var<private> oSun: vec3<f32>;
var<private> oDif: vec3<f32>;
var<private> oSpe: vec3<f32>;
var<private> oRM: vec4<f32>;
var<private> gL: f32 = 0f;
var<private> gRough: f32 = 0.9f;
var<private> gRef: f32 = 0f;
var<private> gN: vec2<f32> = vec2(0f);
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

fn raya(d: f32, w: f32, f: f32) -> f32 {
    var d_1: f32;
    var w_1: f32;
    var f_1: f32;

    d_1 = d;
    w_1 = w;
    f_1 = f;
    let _e42 = d_1;
    let _e43 = f_1;
    let _e47 = w_1;
    let _e51 = d_1;
    let _e52 = f_1;
    let _e56 = w_1;
    let _e62 = f_1;
    return clamp(((min((_e42 + (_e43 * 0.5f)), (_e47 * 0.5f)) - max((_e51 - (_e52 * 0.5f)), (-(_e56) * 0.5f))) / _e62), 0f, 1f);
}

fn frag_main() {
    var diffuseColor: vec4<f32>;
    var totalEmissiveRadiance: vec3<f32>;
    var o: f32;
    var h: f32;
    var s: f32;
    var sem: f32;
    var n: f32;
    var cl: f32;
    var uno: f32;
    var D: f32;
    var p_4: vec2<f32>;
    var a: vec4<f32>;
    var b: vec4<f32>;
    var c: vec4<f32>;
    var e: vec4<f32>;
    var fo: f32;
    var fs: f32;
    var cer: f32;
    var local_1: f32;
    var lado: f32;
    var cu: f32;
    var local_2: f32;
    var arc: f32;
    var R: f32;
    var q: f32;
    var lin: vec2<f32>;
    var t: f32;
    var z: vec3<f32>;
    var k: vec3<f32>;
    var an: f32;
    var u: f32;
    var ca: f32;
    var x_2: f32;
    var en: f32;
    var local_3: f32;
    var viejo: f32;
    var g: vec2<f32>;
    var g2_: vec2<f32>;
    var mx: f32;
    var t_1: vec3<f32>;
    var k_1: vec3<f32>;
    var col: vec3<f32>;
    var ro: f32;
    var tr: f32;
    var ht: f32;
    var hp: f32;
    var par: f32;
    var sp: f32;
    var lp: f32;
    var dp: f32;
    var pa: f32;
    var i: f32 = 1f;
    var gr: f32;
    var local_4: f32;
    var wl: f32;
    var L: f32 = 0f;
    var ap: f32;
    var bd: f32;
    var mo: f32;
    var dd: f32;
    var fz: f32;
    var z0_: f32;
    var local_5: f32;
    var local_6: f32;
    var lg: f32;
    var local_7: f32;
    var hu: f32;
    var per: f32;
    var z_1: f32;
    var dis: f32;
    var i_1: f32 = 1f;
    var gas: f32;
    var le: f32;
    var pud: f32;
    var roughnessFactor: f32;
    var metalnessFactor: f32;
    var local_8: f32;
    var faceDirection: f32;
    var normal: vec3<f32>;
    var nonPerturbedNormal: vec3<f32>;
    var nf: f32;
    var D_1: f32;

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
    let _e90 = vV;
    o = _e90.x;
    let _e93 = vV;
    h = _e93.y;
    let _e96 = vW4_;
    s = _e96.x;
    let _e99 = vW4_;
    sem = _e99.w;
    let _e102 = vW4_;
    n = _e102.y;
    let _e105 = vW4_;
    cl = floor(_e105.z);
    let _e110 = vW4_;
    uno = step(0.25f, fract(_e110.z));
    let _e115 = vViewPosition;
    D = length(_e115);
    let _e118 = vP;
    p_4 = _e118.xz;
    let _e121 = p_4;
    let _e124 = textureSample(tx_tNoise, SR, (_e121 * 0.0125f));
    a = _e124;
    let _e126 = p_4;
    let _e129 = textureSample(tx_tNoise, SR, (_e126 * 0.11f));
    b = _e129;
    let _e131 = p_4;
    let _e134 = textureSample(tx_tNoise, SR, (_e131 * 0.9f));
    c = _e134;
    let _e136 = p_4;
    let _e139 = textureSample(tx_tNoise, SR, (_e136 * 3.7f));
    e = _e139;
    let _e141 = o;
    let _e142 = fwidth(_e141);
    fo = max(_e142, 0.0001f);
    let _e146 = s;
    let _e147 = fwidth(_e146);
    fs = max(_e147, 0.0001f);
    let _e154 = D;
    cer = (1f - smoothstep(14f, 60f, _e154));
    let _e158 = o;
    if (_e158 < 0f) {
        let _e161 = vX;
        local_1 = _e161.x;
    } else {
        let _e163 = vX;
        local_1 = _e163.y;
    }
    let _e166 = local_1;
    lado = (_e166 * 6f);
    let _e173 = lado;
    let _e177 = vX;
    cu = ((1f - smoothstep(3.1f, 3.2f, _e173)) * (1f - _e177.w));
    let _e182 = o;
    if (_e182 < 0f) {
        let _e185 = vV;
        local_2 = _e185.z;
    } else {
        let _e187 = vV;
        local_2 = _e187.w;
    }
    let _e190 = local_2;
    arc = _e190;
    let _e192 = h;
    let _e193 = arc;
    R = (_e192 + _e193);
    let _e196 = R;
    let _e197 = o;
    let _e200 = c;
    let _e207 = b;
    let _e214 = vX;
    let _e219 = cu;
    let _e220 = lado;
    let _e225 = lado;
    q = ((((_e196 - abs(_e197)) + ((_e200.y - 0.5f) * 0.07f)) + (((_e207.x - 0.5f) * 0.1f) * (1f - _e214.w))) + (_e219 * (min(_e220, 1.62f) + (0.3f * step(0.02f, _e225)))));
    let _e234 = vX;
    lin = step(vec2(0.085f), _e234.xy);
    let _e238 = q;
    if (_e238 < 0f) {
        {
            let _e241 = q;
            t = (-(_e241) / 1.5f);
            let _e246 = lado;
            let _e249 = cu;
            let _e253 = vX;
            let _e258 = t;
            let _e259 = c;
            let _e263 = b;
            let _e268 = e;
            if ((((_e246 < 0.5f) || (_e249 > 0.5f)) || (_e253.w > 0.5f)) || ((_e258 + (((((_e259.x * 0.6f) + (_e263.y * 0.5f)) + (_e268.y * 0.25f)) - 0.62f) * 1.1f)) > 0.86f)) {
                discard;
            }
            let _e286 = p_4;
            let _e290 = rel(4i, (_e286 / vec2(1.3f)));
            let _e294 = c;
            let _e299 = b;
            z = ((vec3<f32>(0.255f, 0.215f, 0.16f) * _e290) * ((0.62f + (0.5f * _e294.y)) + (0.25f * _e299.x)));
            let _e305 = z;
            let _e311 = p_4;
            let _e315 = rel(6i, (_e311 / vec2(2f)));
            let _e319 = t;
            z = mix(_e305, (vec3<f32>(0.175f, 0.14f, 0.092f) * _e315), vec3((smoothstep(0.35f, 0.9f, _e319) * 0.8f)));
            let _e325 = z;
            let _e331 = q;
            z = (_e325 * (1f - (0.35f * (1f - smoothstep(0f, 0.1f, -(_e331))))));
            let _e339 = p_4;
            let _e343 = nrm(4i, (_e339 / vec2(1.3f)));
            k = _e343;
            let _e345 = diffuseColor;
            let _e347 = z;
            let _e352 = global.U_DE[4];
            let _e355 = (_e347 * mix(1f, 0.66f, _e352.x));
            diffuseColor.x = _e355.x;
            diffuseColor.y = _e355.y;
            diffuseColor.z = _e355.z;
            let _e362 = k;
            gRough = _e362.z;
            let _e364 = k;
            gN = _e364.xy;
        }
    } else {
        {
            let _e367 = h;
            let _e369 = n;
            an = ((2f * _e367) / _e369);
            let _e372 = o;
            let _e373 = h;
            let _e375 = an;
            u = ((_e372 + _e373) / _e375);
            let _e378 = u;
            let _e381 = n;
            ca = clamp(floor(_e378), 0f, (_e381 - 1f));
            let _e386 = u;
            let _e388 = n;
            let _e395 = an;
            x_2 = ((fract(clamp(_e386, 0f, (_e388 - 0.0001f))) - 0.5f) * _e395);
            let _e398 = o;
            let _e400 = h;
            en = step(abs(_e398), _e400);
            let _e403 = cl;
            if (_e403 < 0.5f) {
                let _e406 = sem;
                local_3 = (_e406 * 0.35f);
            } else {
                let _e409 = sem;
                local_3 = _e409;
            }
            let _e411 = local_3;
            viejo = _e411;
            let _e413 = p_4;
            g = (_e413 / vec2(2.6f));
            let _e418 = g;
            let _e422 = g;
            let _e427 = g;
            let _e431 = g;
            g2_ = ((vec2<f32>(((_e418.x * 0.73f) - (_e422.y * 0.68f)), ((_e427.x * 0.68f) + (_e431.y * 0.73f))) * 0.61f) + vec2(0.37f));
            let _e445 = b;
            let _e449 = a;
            mx = smoothstep(0.4f, 0.62f, ((_e445.y * 0.6f) + (_e449.x * 0.4f)));
            let _e457 = g;
            let _e458 = rel(0i, _e457);
            let _e460 = g2_;
            let _e461 = rel(0i, _e460);
            let _e462 = mx;
            t_1 = mix(_e458, _e461, vec3(_e462));
            let _e467 = g;
            let _e468 = nrm(0i, _e467);
            let _e470 = g2_;
            let _e471 = nrm(0i, _e470);
            let _e472 = mx;
            k_1 = mix(_e468, _e471, vec3(_e472));
            let _e484 = viejo;
            let _e489 = b;
            let _e496 = t_1;
            col = ((mix(vec3<f32>(0.066f, 0.066f, 0.069f), vec3<f32>(0.108f, 0.106f, 0.101f), vec3(_e484)) * (0.8f + (0.4f * _e489.x))) * (vec3(0.72f) + (0.28f * _e496)));
            let _e502 = col;
            let _e506 = a;
            col = (_e502 * mix(1f, (0.9f + (0.2f * _e506.y)), 1f));
            let _e513 = x_2;
            let _e523 = en;
            ro = (exp(-(pow(((abs(_e513) - 0.82f) / 0.34f), 2f))) * _e523);
            let _e526 = col;
            let _e529 = ro;
            let _e533 = b;
            col = (_e526 * (1f - ((0.2f * _e529) * (0.6f + (0.6f * _e533.z)))));
            let _e540 = col;
            let _e543 = x_2;
            let _e551 = en;
            let _e555 = b;
            col = (_e540 * (1f - (((0.22f * exp(-(pow((_e543 / 0.3f), 2f)))) * _e551) * smoothstep(0.35f, 0.7f, _e555.y))));
            let _e561 = col;
            let _e562 = col;
            let _e571 = en;
            let _e575 = o;
            let _e577 = h;
            col = mix(_e561, ((_e562 * 1.22f) + vec3<f32>(0.012f, 0.011f, 0.009f)), vec3((((1f - _e571) * smoothstep(0f, 0.25f, (abs(_e575) - _e577))) * 0.75f)));
            let _e585 = s;
            let _e588 = sem;
            tr = floor(((_e585 / 43f) + (_e588 * 7f)));
            let _e594 = tr;
            let _e597 = sem;
            ht = fract((sin(((_e594 * 91.7f) + (_e597 * 37f))) * 4375.5f));
            let _e606 = ht;
            hp = fract((_e606 * 17.3f));
            let _e612 = ht;
            let _e614 = x_2;
            let _e616 = an;
            let _e621 = hp;
            let _e622 = n;
            let _e624 = ca;
            let _e629 = ca;
            let _e630 = hp;
            let _e631 = n;
            par = (((step(0.72f, _e612) * step(abs(_e614), (_e616 * 0.5f))) * step((_e621 * _e622), (_e624 + 1f))) * step(_e629, (_e630 * _e631)));
            let _e636 = s;
            let _e639 = sem;
            sp = (fract(((_e636 / 43f) + (_e639 * 7f))) * 43f);
            let _e648 = hp;
            lp = (5f + (_e648 * 22f));
            let _e653 = sp;
            let _e657 = lp;
            let _e659 = sp;
            let _e662 = an;
            let _e667 = x_2;
            dp = min(min((_e653 - 4f), ((4f + _e657) - _e659)), (((_e662 * 0.5f) - 0.06f) - abs(_e667)));
            let _e672 = par;
            let _e673 = fs;
            let _e675 = fs;
            let _e676 = dp;
            let _e679 = en;
            pa = ((_e672 * smoothstep(-(_e673), _e675, _e676)) * _e679);
            let _e682 = col;
            let _e683 = col;
            let _e686 = hp;
            let _e692 = pa;
            col = mix(_e682, (_e683 * mix(0.7f, 1.28f, fract((_e686 * 9f)))), vec3(_e692));
            let _e695 = col;
            let _e698 = par;
            let _e699 = en;
            let _e704 = fs;
            let _e706 = dp;
            let _e713 = cer;
            col = mix(_e695, vec3(0.018f), vec3(((((_e698 * _e699) * (1f - smoothstep(0.02f, (0.05f + _e704), abs(_e706)))) * 0.8f) * _e713)));
            loop {
                let _e719 = i;
                let _e720 = n;
                if !((_e719 < _e720)) {
                    break;
                }
                let _e726 = col;
                let _e729 = o;
                let _e730 = h;
                let _e732 = an;
                let _e733 = i;
                let _e740 = c;
                let _e744 = fo;
                let _e745 = raya((((_e729 + _e730) - (_e732 * _e733)) - 0.16f), (0.018f + (0.02f * _e740.x)), _e744);
                let _e747 = cer;
                col = (_e726 * (1f - ((0.45f * _e745) * _e747)));
                continuing {
                    let _e723 = i;
                    i = (_e723 + 1f);
                }
            }
            let _e751 = b;
            let _e758 = c;
            gr = ((abs((_e751.z - 0.5f)) * 2f) + (abs((_e758.z - 0.5f)) * 0.9f));
            let _e767 = col;
            let _e770 = viejo;
            let _e775 = gr;
            let _e779 = cer;
            col = (_e767 * (1f - (((0.55f * _e770) * (1f - smoothstep(0.02f, 0.055f, _e775))) * _e779)));
            let _e783 = col;
            let _e790 = c;
            let _e798 = q;
            let _e799 = b;
            let _e811 = vX;
            let _e816 = cu;
            col = mix(_e783, (vec3<f32>(0.15f, 0.122f, 0.086f) * (0.6f + (0.8f * _e790.w))), vec3(((((1f - smoothstep(0f, 0.55f, (_e798 + ((_e799.y - 0.5f) * 0.5f)))) * 0.55f) * (1f - _e811.w)) * (1f - _e816))));
            let _e821 = k_1;
            let _e825 = ro;
            gN = (_e821.xy * (1f - (0.4f * _e825)));
            let _e829 = k_1;
            let _e832 = ro;
            gRough = clamp((_e829.z - (0.1f * _e832)), 0.4f, 1f);
            let _e838 = cl;
            if (_e838 < 0.5f) {
                local_4 = 0.18f;
            } else {
                local_4 = 0.12f;
            }
            let _e844 = local_4;
            wl = _e844;
            ap = smoothstep(0f, 1f, 1f);
            let _e856 = cl;
            let _e859 = uno;
            if ((_e856 < 2.5f) || (_e859 > 0.5f)) {
                {
                    let _e863 = o;
                    let _e864 = h;
                    let _e866 = wl;
                    let _e870 = wl;
                    let _e871 = fo;
                    let _e872 = raya(((_e863 - _e864) - (_e866 * 0.4f)), _e870, _e871);
                    let _e873 = lin;
                    let _e876 = o;
                    let _e877 = h;
                    let _e879 = wl;
                    let _e883 = wl;
                    let _e884 = fo;
                    let _e885 = raya(((_e876 + _e877) + (_e879 * 0.4f)), _e883, _e884);
                    let _e886 = lin;
                    bd = ((_e872 * _e873.y) + (_e885 * _e886.x));
                    let _e892 = o;
                    let _e893 = h;
                    let _e895 = wl;
                    let _e899 = wl;
                    let _e900 = fo;
                    let _e901 = raya(((_e892 - _e893) - (_e895 * 0.4f)), _e899, _e900);
                    let _e903 = lin;
                    let _e907 = o;
                    let _e908 = h;
                    let _e910 = wl;
                    let _e914 = wl;
                    let _e915 = fo;
                    let _e916 = raya(((_e907 + _e908) + (_e910 * 0.4f)), _e914, _e915);
                    let _e918 = lin;
                    mo = (1f - ((_e901 * (1f - _e903.y)) + (_e916 * (1f - _e918.x))));
                    let _e925 = bd;
                    L = _e925;
                    let _e926 = cl;
                    let _e929 = n;
                    if ((_e926 < 0.5f) && (_e929 > 1.5f)) {
                        {
                            let _e933 = s;
                            let _e942 = fs;
                            let _e943 = raya(((fract((_e933 / 2f)) * 2f) - 0.5f), 1f, _e942);
                            dd = _e943;
                            let _e945 = L;
                            let _e946 = dd;
                            let _e947 = o;
                            let _e948 = h;
                            let _e953 = fo;
                            let _e954 = raya(((_e947 - _e948) - 0.15f), 0.3f, _e953);
                            let _e956 = lin;
                            let _e960 = o;
                            let _e961 = h;
                            let _e966 = fo;
                            let _e967 = raya(((_e960 + _e961) + 0.15f), 0.3f, _e966);
                            let _e969 = lin;
                            L = (_e945 + (_e946 * ((_e954 * (1f - _e956.y)) + (_e967 * (1f - _e969.x)))));
                        }
                    }
                    let _e976 = cl;
                    let _e979 = cu;
                    let _e983 = lado;
                    if (((_e976 < 0.5f) && (_e979 > 0.5f)) && (_e983 > 0.5f)) {
                        {
                            let _e987 = s;
                            let _e988 = o;
                            let _e991 = fwidth((_e987 + abs(_e988)));
                            fz = max(_e991, 0.0001f);
                            let _e995 = s;
                            let _e996 = o;
                            z0_ = (abs((fract(((_e995 + abs(_e996)) / 2.4f)) - 0.5f)) * 2.4f);
                            let _e1008 = L;
                            let _e1010 = z0_;
                            let _e1012 = fz;
                            let _e1019 = h;
                            let _e1020 = wl;
                            let _e1024 = o;
                            let _e1028 = o;
                            if (_e1028 > 0f) {
                                local_5 = 1f;
                            } else {
                                local_5 = 0f;
                            }
                            let _e1036 = local_5;
                            L = (_e1008 + ((clamp((((0.42f - _e1010) / _e1012) + 0.5f), 0f, 1f) * step(((_e1019 + _e1020) + 0.25f), abs(_e1024))) * _e1036));
                        }
                    }
                }
            }
            let _e1039 = cl;
            let _e1042 = uno;
            if ((_e1039 < 0.5f) && (_e1042 > 0.5f)) {
                local_6 = 5f;
            } else {
                local_6 = 3.5f;
            }
            let _e1049 = local_6;
            lg = _e1049;
            let _e1051 = cl;
            let _e1054 = uno;
            if ((_e1051 < 0.5f) && (_e1054 > 0.5f)) {
                local_7 = 12f;
            } else {
                local_7 = 9f;
            }
            let _e1061 = local_7;
            hu = _e1061;
            let _e1063 = lg;
            let _e1064 = hu;
            per = (_e1063 + _e1064);
            let _e1067 = s;
            let _e1068 = per;
            z_1 = (_e1067 - (floor((_e1067 / _e1068)) * _e1068));
            let _e1074 = z_1;
            let _e1075 = fs;
            let _e1079 = lg;
            let _e1081 = z_1;
            let _e1082 = fs;
            let _e1089 = fs;
            dis = clamp(((min((_e1074 + (_e1075 * 0.5f)), _e1079) - max((_e1081 - (_e1082 * 0.5f)), 0f)) / _e1089), 0f, 1f);
            let _e1095 = dis;
            let _e1096 = lg;
            let _e1097 = per;
            let _e1099 = per;
            let _e1102 = per;
            let _e1105 = fs;
            dis = mix(_e1095, (_e1096 / _e1097), smoothstep((_e1099 * 0.4f), (_e1102 * 1.2f), _e1105));
            let _e1108 = uno;
            if (_e1108 > 0.5f) {
                {
                    loop {
                        let _e1113 = i_1;
                        let _e1114 = n;
                        if !((_e1113 < _e1114)) {
                            break;
                        }
                        let _e1120 = L;
                        let _e1121 = o;
                        let _e1122 = h;
                        let _e1124 = an;
                        let _e1125 = i_1;
                        let _e1129 = fo;
                        let _e1130 = raya(((_e1121 + _e1122) - (_e1124 * _e1125)), 0.12f, _e1129);
                        let _e1131 = dis;
                        L = (_e1120 + (_e1130 * _e1131));
                        continuing {
                            let _e1117 = i_1;
                            i_1 = (_e1117 + 1f);
                        }
                    }
                }
            } else {
                let _e1134 = h;
                let _e1137 = cl;
                if ((_e1134 > 2.4f) && (_e1137 < 3.5f)) {
                    let _e1141 = L;
                    let _e1142 = o;
                    let _e1144 = fo;
                    let _e1145 = raya(_e1142, 0.12f, _e1144);
                    let _e1146 = dis;
                    let _e1150 = vX;
                    L = (_e1141 + (_e1145 * mix(_e1146, 1f, smoothstep(0.4f, 0.6f, _e1150.z))));
                }
            }
            let _e1156 = L;
            L = (_e1156 * 0.93f);
            let _e1161 = viejo;
            gas = mix(0.06f, 0.42f, _e1161);
            let _e1166 = c;
            let _e1170 = e;
            let _e1175 = b;
            let _e1180 = gas;
            let _e1184 = t_1;
            le = smoothstep(0.7f, 0.95f, (((((_e1166.y * 0.45f) + (_e1170.x * 0.45f)) + (_e1175.z * 0.25f)) + (_e1180 * 0.28f)) + ((_e1184.x - 1f) * 0.2f)));
            let _e1193 = L;
            let _e1195 = le;
            let _e1198 = cer;
            let _e1203 = cer;
            let _e1206 = gas;
            L = (_e1193 * ((1f - ((_e1195 * 0.85f) * _e1198)) - ((0.12f * (1f - _e1203)) * _e1206)));
            let _e1210 = col;
            let _e1217 = b;
            let _e1224 = ro;
            let _e1228 = L;
            col = mix(_e1210, ((vec3<f32>(0.62f, 0.62f, 0.59f) * (0.74f + (0.34f * _e1217.y))) * (1f - (0.25f * _e1224))), vec3(clamp(_e1228, 0f, 1f)));
            let _e1234 = gN;
            let _e1237 = L;
            gN = (_e1234 * (1f - (0.5f * _e1237)));
            let _e1241 = L;
            let _e1249 = global.U_DE[4];
            gL = (clamp(_e1241, 0f, 1f) * (1f - (0.6f * _e1249.x)));
            let _e1256 = a;
            let _e1260 = b;
            let _e1265 = c;
            let _e1271 = ro;
            let _e1279 = global.U_DE[4];
            pud = (smoothstep(0.6f, 0.64f, ((((_e1256.y * 0.5f) + (_e1260.y * 0.34f)) + (_e1265.x * 0.16f)) + (0.05f * _e1271))) * smoothstep(0.25f, 0.8f, _e1279.x));
            let _e1284 = col;
            let _e1289 = global.U_DE[4];
            let _e1294 = pud;
            col = (_e1284 * (mix(1f, 0.58f, _e1289.x) * (1f - (0.3f * _e1294))));
            let _e1299 = gRough;
            let _e1303 = global.U_DE[4];
            gRough = mix(_e1299, 0.32f, _e1303.x);
            let _e1306 = gRough;
            let _e1308 = pud;
            gRough = mix(_e1306, 0.06f, _e1308);
            let _e1310 = gN;
            let _e1313 = pud;
            gN = (_e1310 * (1f - (0.9f * _e1313)));
            let _e1317 = pud;
            let _e1322 = global.U_DE[4];
            let _e1330 = D;
            gRef = (max((_e1317 * 0.8f), (_e1322.x * 0.17f)) * (1f - smoothstep(260f, 420f, _e1330)));
            let _e1334 = diffuseColor;
            let _e1336 = col;
            diffuseColor.x = _e1336.x;
            diffuseColor.y = _e1336.y;
            diffuseColor.z = _e1336.z;
        }
    }
    let _e1343 = gRough;
    roughnessFactor = _e1343;
    let _e1347 = global.U_DE[2];
    metalnessFactor = _e1347.x;
    let _e1350 = FrontFaP;
    if _e1350 {
        local_8 = 1f;
    } else {
        local_8 = -1f;
    }
    let _e1355 = local_8;
    faceDirection = _e1355;
    let _e1357 = vNormal;
    normal = normalize(_e1357);
    let _e1360 = normal;
    nonPerturbedNormal = _e1360;
    {
        let _e1364 = vViewPosition;
        nf = (1f / (1f + (length(_e1364) * 0.012f)));
        let _e1371 = viewMatrix;
        let _e1372 = vNw;
        let _e1374 = gN;
        let _e1377 = gN;
        let _e1383 = nf;
        let _e1386 = normalize((normalize(_e1372) + ((vec3<f32>(_e1374.x, 0f, -(_e1377.y)) * 0.9f) * _e1383)));
        normal = normalize((_e1371 * vec4<f32>(_e1386.x, _e1386.y, _e1386.z, 0f)).xyz);
    }
    {
        let _e1395 = vViewPosition;
        D_1 = length(_e1395);
        let _e1398 = totalEmissiveRadiance;
        let _e1403 = gL;
        let _e1407 = global.U_DE[5];
        let _e1414 = D_1;
        let _e1420 = D_1;
        totalEmissiveRadiance = (_e1398 + (((((vec3<f32>(1f, 0.97f, 0.88f) * _e1403) * _e1407.x) * 0.055f) * smoothstep(4f, 14f, _e1414)) * (1f - smoothstep(45f, 150f, _e1420))));
    }
    material.specularColor = vec3(0.04f);
    let _e1431 = diffuseColor;
    let _e1433 = metalnessFactor;
    material.specularColorBlended = mix(vec3(0.04f), _e1431.xyz, vec3(_e1433));
    let _e1437 = diffuseColor;
    material.diffuseColor = _e1437.xyz;
    let _e1440 = roughnessFactor;
    material.roughness = _e1440;
    directLight.color = vec3(1f);
    let _e1444 = diffuseColor;
    oBase = _e1444;
    let _e1445 = totalEmissiveRadiance;
    oEmi = _e1445;
    let _e1446 = roughnessFactor;
    let _e1447 = metalnessFactor;
    let _e1448 = material;
    oRM = vec4<f32>(_e1446, _e1447, _e1448.specularColor.x, 1f);
    let _e1453 = normal;
    let _e1459 = viewMatrix;
    oNor = normalize((vec4<f32>(_e1453.x, _e1453.y, _e1453.z, 0f) * _e1459).xyz);
    let _e1463 = directLight;
    oSun = _e1463.color;
    let _e1465 = reflectedLight;
    oDif = _e1465.indirectDiffuse;
    let _e1467 = reflectedLight;
    oSpe = _e1467.indirectSpecular;
    let _e1471 = gRef;
    FragColP.w = (1f - _e1471);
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
  @location(2) vV: vec4<f32>,
  @location(3) vW4: vec4<f32>,
  @location(4) vX: vec4<f32>,
  @location(5) vP: vec3<f32>,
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
  vV = i.vV;
  vW4_ = i.vW4;
  vX = i.vX;
  vP = i.vP;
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
