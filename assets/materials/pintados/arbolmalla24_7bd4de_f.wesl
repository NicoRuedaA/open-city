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

@group(3) @binding(0) 
var<uniform> global: Un;
@group(3) @binding(1) 
var SR: sampler;
@group(3) @binding(2) 
var SC: sampler;
@group(3) @binding(3) 
var SN: sampler;
@group(3) @binding(4) 
var tx_tHoja: texture_2d<f32>;
@group(3) @binding(5) 
var tx_tNor: texture_2d<f32>;
@group(3) @binding(18) 
var tx_tCor: texture_2d_array<f32>;
var<private> uOjo: vec3<f32>;
var<private> uTime: f32;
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
var<private> vL: vec2<f32>;
var<private> vU: vec2<f32>;
var<private> vD: vec3<f32>;
var<private> vColor: vec3<f32>;
var<private> oBase: vec4<f32>;
var<private> oEmi: vec3<f32>;
var<private> oNor: vec3<f32>;
var<private> oSun: vec3<f32>;
var<private> oDif: vec3<f32>;
var<private> oSpe: vec3<f32>;
var<private> oRM: vec4<f32>;
var<private> gHoja: f32 = 1f;
var<private> gFino: f32 = 0f;
var<private> gLuz: f32 = 1f;
var<private> gAo: f32 = 1f;
var<private> gLejos: f32 = 0f;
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

fn tono(c: vec3<f32>) -> vec3<f32> {
    var c_1: vec3<f32>;

    c_1 = c;
    let _e34 = c_1;
    let _e41 = c_1;
    return (mix(vec3(dot(_e34, vec3<f32>(0.2126f, 0.7152f, 0.0722f))), _e41, vec3(0.8f)) * vec3<f32>(0.8f, 0.8f, 0.95f));
}

fn nivel(u: vec2<f32>) -> f32 {
    var u_1: vec2<f32>;
    var a: vec2<f32>;
    var b: vec2<f32>;

    u_1 = u;
    let _e34 = u_1;
    let _e35 = dpdx(_e34);
    a = _e35;
    let _e37 = u_1;
    let _e38 = dYn_1(_e37);
    b = _e38;
    let _e42 = a;
    let _e43 = a;
    let _e45 = b;
    let _e46 = b;
    return max(0f, (0.5f * log2((max(dot(_e42, _e43), dot(_e45, _e46)) + 0.00000001f))));
}

fn corte_tNor_f(u_2: vec2<f32>, n: f32) -> f32 {
    var u_3: vec2<f32>;
    var n_1: f32;

    u_3 = u_2;
    n_1 = n;
    let _e36 = u_3;
    let _e37 = textureSample(tx_tNor, SC, _e36);
    let _e40 = u_3;
    let _e41 = n_1;
    let _e43 = nivel((_e40 * _e41));
    return (_e37.w * (1f + (_e43 * 0.16f)));
}

fn trama(p: vec2<f32>) -> f32 {
    var p_1: vec2<f32>;

    p_1 = p;
    let _e35 = p_1;
    return fract((52.982918f * fract(dot(_e35, vec2<f32>(0.06711056f, 0.00583715f)))));
}

fn hueco(u_4: vec2<f32>) -> bool {
    var u_5: vec2<f32>;

    u_5 = u_4;
    let _e35 = u_5;
    if (step(0.5f, _e35.y) < 0.5f) {
        let _e40 = u_5;
        let _e42 = corte_tNor_f(_e40, 2048f);
        return (_e42 < 0.5f);
    }
    let _e45 = u_5;
    let _e46 = textureSample(tx_tNor, SC, _e45);
    let _e51 = FragCoP;
    let _e53 = trama(_e51.xy);
    let _e56 = u_5;
    let _e59 = nivel((_e56 * 2048f));
    return ((_e46.w * 1.25f) < mix(0.35f, _e53, smoothstep(0.2f, 1.5f, _e59)));
}

fn frag_main() {
    var diffuseColor: vec4<f32>;
    var totalEmissiveRadiance: vec3<f32>;
    var cu: vec3<f32>;
    var a_1: f32;
    var gn: vec3<f32>;
    var ca: f32;
    var l: f32;
    var cr: f32;
    var local: f32;
    var ag: f32;
    var hj: vec4<f32>;
    var co: vec4<f32>;
    var roughnessFactor: f32;
    var metalnessFactor: f32;
    var normal: vec3<f32>;
    var q0_: vec3<f32>;
    var q1_: vec3<f32>;
    var s0_: vec2<f32>;
    var s1_: vec2<f32>;
    var c1_: vec3<f32>;
    var c0_: vec3<f32>;
    var T: vec3<f32>;
    var B: vec3<f32>;
    var dt: f32;
    var local_1: f32;
    var k: f32;
    var t: vec3<f32>;
    var e: vec3<f32> = vec3<f32>(0.001953125f, 0f, 0f);
    var h: f32;
    var hx: f32;
    var hy: f32;
    var nonPerturbedNormal: vec3<f32>;

    reflectedLight.indirectDiffuse = vec3(1f);
    reflectedLight.indirectSpecular = vec3(1f);
    let _e45 = global.U_DE[0];
    let _e49 = global.U_DE[61];
    let _e53 = global.U_DE[61];
    let _e57 = global.U_DE[2];
    let _e61 = mix(_e45.xyz, _e49.xyz, vec3((_e53.w * _e57.w)));
    let _e64 = global.U_DE[0];
    diffuseColor = vec4<f32>(_e61.x, _e61.y, _e61.z, _e64.w);
    let _e73 = global.U_DE[1];
    let _e77 = global.U_DE[62];
    let _e81 = global.U_DE[61];
    let _e85 = global.U_DE[2];
    totalEmissiveRadiance = mix(_e73.xyz, _e77.xyz, vec3((_e81.w * _e85.w)));
    let _e91 = vD;
    gHoja = step(_e91.y, 0.5f);
    let _e95 = gHoja;
    let _e97 = vU;
    gFino = (_e95 * step(0.5f, _e97.y));
    let _e101 = vU;
    let _e102 = vD;
    cu = vec3<f32>(_e101.x, _e101.y, max((_e102.y - 1f), 0f));
    let _e113 = vU;
    let _e115 = corte_tNor_f(_e113, 2048f);
    let _e116 = gHoja;
    a_1 = mix(1f, _e115, _e116);
    {
        let _e119 = vViewPosition;
        let _e120 = dpdx(_e119);
        let _e121 = vViewPosition;
        let _e122 = dYn_2(_e121);
        gn = cross(_e120, _e122);
        let _e125 = gn;
        let _e127 = vViewPosition;
        ca = abs(dot(normalize(_e125), normalize(_e127)));
        let _e132 = a_1;
        let _e136 = ca;
        let _e138 = gHoja;
        let _e140 = gFino;
        a_1 = (_e132 * mix(1f, smoothstep(0.02f, 0.3f, _e136), (_e138 * (1f - _e140))));
    }
    {
        let _e145 = vU;
        let _e148 = nivel((_e145 * 2048f));
        l = _e148;
        let _e150 = vU;
        let _e151 = textureSample(tx_tNor, SC, _e150);
        cr = _e151.w;
        let _e154 = a_1;
        let _e157 = a_1;
        let _e158 = fwidth(_e157);
        let _e167 = cr;
        let _e170 = a_1;
        let _e172 = vU;
        let _e174 = corte_tNor_f(_e172, 2048f);
        let _e183 = l;
        let _e185 = gHoja;
        a_1 = mix(clamp((((_e154 - 0.5f) / max(_e158, 0.02f)) + 0.5f), 0f, 1f), clamp((((_e167 * 1.45f) * _e170) / max(_e174, 0.001f)), 0f, 1f), (smoothstep(2.6f, 4.6f, _e183) * _e185));
        let _e188 = gHoja;
        let _e189 = vU;
        let _e193 = vU;
        let _e195 = vU;
        if (_e195.y < 0.25f) {
            local = 0.75f;
        } else {
            local = 0.5f;
        }
        let _e202 = local;
        ag = (_e188 * (step(_e189.y, 0.5f) * step(_e193.x, _e202)));
        let _e207 = ag;
        if (_e207 > 0.5f) {
            {
                let _e210 = vU;
                let _e213 = textureSampleBias(tx_tNor, SC, _e210, -0.7f);
                cr = _e213.w;
                let _e215 = cr;
                let _e218 = cr;
                let _e219 = fwidth(_e218);
                let _e229 = cr;
                let _e235 = l;
                a_1 = mix(clamp((((_e215 - 0.45f) / max(_e219, 0.02f)) + 0.5f), 0f, 1f), min(1f, (_e229 * 1.25f)), smoothstep(0.8f, 2.4f, _e235));
                let _e238 = a_1;
                let _e244 = FragCoP;
                let _e246 = trama(_e244.xy);
                a_1 = (floor((((_e238 * 4f) + 0.15f) + (0.7f * _e246))) / 4f);
            }
        }
        let _e252 = gFino;
        if (_e252 > 0.5f) {
            {
                let _e255 = vU;
                let _e258 = textureSampleBias(tx_tNor, SC, _e255, -1.1f);
                cr = _e258.w;
                let _e260 = cr;
                let _e263 = cr;
                let _e264 = fwidth(_e263);
                let _e274 = cr;
                let _e280 = l;
                a_1 = mix(clamp((((_e260 - 0.35f) / max(_e264, 0.02f)) + 0.5f), 0f, 1f), min(1f, (_e274 * 1.7f)), smoothstep(0.6f, 2f, _e280));
                let _e283 = a_1;
                let _e289 = FragCoP;
                let _e291 = trama(_e289.xy);
                a_1 = (floor((((_e283 * 4f) + 0.25f) + (0.5f * _e291))) / 4f);
                @if(MOTION_VECTOR_PREPASS) { a_1 = step(0.45f, textureSampleBias(tx_tNor, SC, vU, -3.0f).w); }
                @if(!MOTION_VECTOR_PREPASS) { a_1 = step(0.4f, textureSampleBias(tx_tNor, SC, vU, -1.6f).w); }
            }
        }
        let _e297 = a_1;
        if (_e297 < 0.03f) {
            discard;
        }
    }
    let _e300 = vD;
    let _e304 = FragCoP;
    let _e306 = trama(_e304.xy);
    let _e307 = vD;
    if ((_e300.z > 0f) && (_e306 < _e307.z)) {
        discard;
    }
    let _e311 = vU;
    let _e312 = textureSample(tx_tHoja, SC, _e311);
    hj = _e312;
    let _e314 = cu;
    let _e318 = textureSample(tx_tCor, SR, _e314.xy, i32(floor(_e314.z + 0.5)));
    co = _e318;
    let _e320 = vD;
    gAo = _e320.x;
    let _e325 = vD;
    let _e329 = gHoja;
    gLuz = mix(1f, (0.45f + (0.55f * _e325.x)), _e329);
    let _e331 = diffuseColor;
    let _e333 = diffuseColor;
    let _e335 = co;
    let _e339 = vColor;
    let _e341 = hj;
    let _e343 = tono(_e341.xyz);
    let _e344 = hj;
    let _e348 = gFino;
    let _e354 = vD;
    let _e359 = gHoja;
    let _e362 = (_e333.xyz * mix((_e335.xyz * 0.9f), ((_e339.xyz * mix(_e343, (_e344.xyz * 0.72f), vec3(_e348))) * (0.8f + (0.35f * _e354.x))), vec3(_e359)));
    diffuseColor.x = _e362.x;
    diffuseColor.y = _e362.y;
    diffuseColor.z = _e362.z;
    let _e370 = a_1;
    diffuseColor.w = _e370;
    let _e373 = global.U_DE[1];
    roughnessFactor = _e373.w;
    let _e378 = global.U_DE[2];
    metalnessFactor = _e378.x;
    let _e381 = vNormal;
    normal = normalize(_e381);
    {
        let _e384 = vViewPosition;
        let _e386 = dpdx(-(_e384));
        q0_ = _e386;
        let _e388 = vViewPosition;
        let _e390 = dYn_2(-(_e388));
        q1_ = _e390;
        let _e392 = vU;
        let _e393 = dpdx(_e392);
        s0_ = _e393;
        let _e395 = vU;
        let _e396 = dYn_1(_e395);
        s1_ = _e396;
        let _e398 = q1_;
        let _e399 = normal;
        c1_ = cross(_e398, _e399);
        let _e402 = normal;
        let _e403 = q0_;
        c0_ = cross(_e402, _e403);
        let _e406 = c1_;
        let _e407 = s0_;
        let _e410 = c0_;
        let _e411 = s1_;
        T = ((_e406 * _e407.x) + (_e410 * _e411.x));
        let _e416 = c1_;
        let _e417 = s0_;
        let _e420 = c0_;
        let _e421 = s1_;
        B = ((_e416 * _e417.y) + (_e420 * _e421.y));
        let _e426 = T;
        let _e427 = T;
        let _e429 = B;
        let _e430 = B;
        dt = max(dot(_e426, _e427), dot(_e429, _e430));
        let _e434 = dt;
        if (_e434 == 0f) {
            local_1 = 0f;
        } else {
            let _e438 = dt;
            local_1 = inverseSqrt(_e438);
        }
        let _e441 = local_1;
        k = _e441;
        let _e443 = gHoja;
        if (_e443 > 0.5f) {
            {
                let _e446 = vU;
                let _e447 = textureSample(tx_tNor, SC, _e446);
                t = ((_e447.xyz * 2f) - vec3(1f));
                let _e455 = T;
                let _e456 = t;
                let _e459 = B;
                let _e460 = t;
                let _e464 = k;
                let _e468 = normal;
                let _e469 = t;
                normal = normalize((((((_e455 * _e456.x) + (_e459 * _e460.y)) * _e464) * 0.85f) + (_e468 * max(_e469.z, 0.3f))));
            }
        } else {
            {
                let _e483 = co;
                h = dot(_e483.xyz, vec3(0.33f));
                let _e489 = cu;
                let _e490 = e;
                let _e492 = (_e489 + _e490.xyz);
                let _e496 = textureSample(tx_tCor, SR, _e492.xy, i32(floor(_e492.z + 0.5)));
                let _e501 = h;
                hx = (dot(_e496.xyz, vec3(0.33f)) - _e501);
                let _e504 = cu;
                let _e505 = e;
                let _e507 = (_e504 + _e505.yxz);
                let _e511 = textureSample(tx_tCor, SR, _e507.xy, i32(floor(_e507.z + 0.5)));
                let _e516 = h;
                hy = (dot(_e511.xyz, vec3(0.33f)) - _e516);
                let _e519 = normal;
                let _e520 = T;
                let _e521 = hx;
                let _e523 = B;
                let _e524 = hy;
                let _e527 = k;
                let _e532 = vViewPosition;
                normal = normalize((_e519 - (((((_e520 * _e521) + (_e523 * _e524)) * _e527) * 3.2f) / vec3((1f + (length(_e532) * 0.12f))))));
            }
        }
    }
    let _e541 = normal;
    nonPerturbedNormal = _e541;
    material.specularColor = vec3(0.04f);
    let _e549 = diffuseColor;
    let _e551 = metalnessFactor;
    material.specularColorBlended = mix(vec3(0.04f), _e549.xyz, vec3(_e551));
    let _e555 = diffuseColor;
    material.diffuseColor = _e555.xyz;
    let _e558 = roughnessFactor;
    material.roughness = _e558;
    directLight.color = vec3(1f);
    let _e563 = reflectedLight;
    let _e565 = gAo;
    let _e572 = gHoja;
    let _e574 = gFino;
    reflectedLight.indirectDiffuse = (_e563.indirectDiffuse * (_e565 * mix(vec3(1f), vec3<f32>(1.42f, 1.42f, 1.12f), vec3((_e572 * (1f - _e574))))));
    let _e582 = reflectedLight;
    let _e584 = diffuseColor;
    let _e588 = global.U_DE[5];
    let _e597 = gAo;
    let _e605 = vL;
    let _e608 = vL;
    let _e611 = vL;
    let _e620 = gAo;
    reflectedLight.indirectDiffuse = (_e582.indirectDiffuse + ((_e584.xyz * _e588.x) * ((vec3<f32>(0.03f, 0.027f, 0.026f) * (0.4f + (0.6f * _e597))) + (((vec3<f32>(0.2f, 0.145f, 0.085f) * _e605.x) * exp(((-(_e608.y) * _e611.y) * 0.045f))) * (0.35f + (0.65f * _e620))))));
    let _e628 = reflectedLight;
    let _e630 = gAo;
    let _e631 = gAo;
    let _e635 = gHoja;
    reflectedLight.indirectSpecular = (_e628.indirectSpecular * ((_e630 * _e631) * mix(1f, 0.45f, _e635)));
    let _e639 = diffuseColor;
    oBase = _e639;
    let _e640 = totalEmissiveRadiance;
    oEmi = _e640;
    let _e641 = roughnessFactor;
    let _e642 = metalnessFactor;
    let _e643 = material;
    oRM = vec4<f32>(_e641, _e642, _e643.specularColor.x, 1f);
    let _e648 = normal;
    let _e654 = viewMatrix;
    oNor = normalize((vec4<f32>(_e648.x, _e648.y, _e648.z, 0f) * _e654).xyz);
    let _e658 = directLight;
    oSun = _e658.color;
    let _e660 = reflectedLight;
    oDif = _e660.indirectDiffuse;
    let _e662 = reflectedLight;
    oSpe = _e662.indirectSpecular;
    return;
}

fn main_1() {
    frag_main();
    let _e38 = oBase;
    salP = _e38;
    return;
}


struct Sal {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec4<f32>,
  @if(MOTION_VECTOR_PREPASS)
  @location(14) wa: vec4<f32>,
  @location(1) wn: vec3<f32>,
  @location(2) vL: vec2<f32>,
  @location(3) vU: vec2<f32>,
  @location(4) vD: vec3<f32>,
  @location(5) vColor: vec3<f32>,
}

struct Pintado { p: pbr_types::PbrInput, a: f32 }
fn pinta(i: Sal, ff: bool) -> Pintado {
  let mudanza = global.U_DE[3].xyz;
  var vp = view.view_from_world; vp[3] = view.view_from_world * vec4<f32>(mudanza, 1.0);
  viewMatrix = vp;
  cameraPosition = (view.world_position - mudanza);
  uOjo = (view.world_position - mudanza);
  uTime = globals.time;
  FragCoP = i.pos;
  @if(MOTION_VECTOR_PREPASS) { FragCoP = vec4<f32>(i.pos.xy + 5.588238 * f32(globals.frame_count % 64u), i.pos.zw); }
  FrontFaP = ff;
  vViewPosition = -(view.view_from_world * i.wp).xyz;
  vNormal = normalize((view.view_from_world * vec4<f32>(i.wn, 0.0)).xyz);
  vL = i.vL;
  vU = i.vU;
  vD = i.vD;
  vColor = i.vColor;
  frag_main();
  let hoja = gHoja * (1.0 - gFino); let verde = smoothstep(0.95, 1.05, oBase.g / max(oBase.r, 0.002)); oBase = vec4<f32>(oBase.rgb * mix(vec3<f32>(1.0 + 0.15 * gFino), mix(vec3<f32>(1.1, 1.05, 0.85), vec3<f32>(1.4, 1.4, 1.15), verde), hoja), oBase.a * (1.0 - 0.0 * gFino)); let queda = mix(1.0, 0.6, hoja) * mix(1.0, 1.0, gFino); oNor = normalize(oNor * queda + vec3<f32>(0.0, 1.0 - queda, 0.0)); oRM.z *= mix(1.0, 0.04, max(hoja, gFino));
  if (oBase.a < mix(0.5, fract(52.9829189 * fract(dot(FragCoP.xy, vec2<f32>(0.06711056, 0.00583715)))), 0.8)) { discard; }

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
  o.mov = calculate_motion_vector(i.wp, i.wa);
  @if(DEFERRED_PREPASS)
  o.deferred = deferred_gbuffer_from_pbr_input(q.p);
  @if(DEFERRED_PREPASS)
  o.luz = q.p.material.deferred_lighting_pass_id;
  return o;
}
@if(PREPASS_PIPELINE && !PREPASS_FRAGMENT)
@fragment
fn fragment(i: Sal) { FragCoP = i.pos; let fuera = hueco(i.vU) && i.vD.y < 0.5; if (fuera) { discard; } }
@if(!PREPASS_PIPELINE)
@fragment
fn fragment(i: Sal, @builtin(front_facing) ff: bool) -> @location(0) vec4<f32> {
  let q = pinta(i, ff);
  var c = pbr_functions::apply_pbr_lighting(q.p);
  c = pbr_functions::main_pass_post_lighting_processing(q.p, vec4<f32>(c.rgb, q.a));
  return vec4<f32>(c.rgb, q.a);
}
