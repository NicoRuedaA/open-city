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
var tx_map: texture_2d<f32>;
@group(3) @binding(5) 
var tx_tNoise: texture_2d<f32>;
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
var<private> vP: vec3<f32>;
var<private> vQ: vec3<f32>;
var<private> vH: f32;
var<private> vMapUv: vec2<f32>;
var<private> vColor: vec3<f32>;
var<private> oBase: vec4<f32>;
var<private> oEmi: vec3<f32>;
var<private> oNor: vec3<f32>;
var<private> oSun: vec3<f32>;
var<private> oDif: vec3<f32>;
var<private> oSpe: vec3<f32>;
var<private> oRM: vec4<f32>;
var<private> gOx: f32 = 0f;
var<private> gPo: f32 = 0f;
var<private> salP: vec4<f32>;

fn pow2_(x: f32) -> f32 {
    var x_1: f32;

    x_1 = x;
    let _e9 = x_1;
    let _e10 = x_1;
    return (_e9 * _e10);
}

fn dYn(v: f32) -> f32 {
    var v_1: f32;

    v_1 = v;
    let _e9 = v_1;
    let _e10 = dpdy(_e9);
    return -(_e10);
}

fn dYn_1(v_2: vec2<f32>) -> vec2<f32> {
    var v_3: vec2<f32>;

    v_3 = v_2;
    let _e9 = v_3;
    let _e10 = dpdy(_e9);
    return -(_e10);
}

fn dYn_2(v_4: vec3<f32>) -> vec3<f32> {
    var v_5: vec3<f32>;

    v_5 = v_4;
    let _e9 = v_5;
    let _e10 = dpdy(_e9);
    return -(_e10);
}

fn inverseTransformDirection(dir: vec3<f32>, m: mat4x4<f32>) -> vec3<f32> {
    var dir_1: vec3<f32>;
    var m_1: mat4x4<f32>;

    dir_1 = dir;
    m_1 = m;
    let _e11 = dir_1;
    let _e17 = m_1;
    return normalize((vec4<f32>(_e11.x, _e11.y, _e11.z, 0f) * _e17).xyz);
}

fn frag_main() {
    var diffuseColor: vec4<f32>;
    var totalEmissiveRadiance: vec3<f32>;
    var U: vec2<f32>;
    var n: f32;
    var q: vec2<f32>;
    var a: f32;
    var b: f32;
    var c: f32;
    var bajo: f32;
    var cerca: f32;
    var arr: f32;
    var peg: bool;
    var d0_: vec3<f32>;
    var gr: f32;
    var ch: f32;
    var r1_: vec4<f32>;
    var r2_: vec4<f32>;
    var ry: f32;
    var ox: f32;
    var cag: f32;
    var roughnessFactor: f32;
    var metalnessFactor: f32;
    var local: f32;
    var faceDirection: f32;
    var normal: vec3<f32>;
    var nonPerturbedNormal: vec3<f32>;

    reflectedLight.indirectDiffuse = vec3(1f);
    reflectedLight.indirectSpecular = vec3(1f);
    let _e41 = global.U_DE[0];
    let _e45 = global.U_DE[61];
    let _e49 = global.U_DE[61];
    let _e53 = global.U_DE[2];
    let _e57 = mix(_e41.xyz, _e45.xyz, vec3((_e49.w * _e53.w)));
    let _e60 = global.U_DE[0];
    diffuseColor = vec4<f32>(_e57.x, _e57.y, _e57.z, _e60.w);
    let _e69 = global.U_DE[1];
    let _e73 = global.U_DE[62];
    let _e77 = global.U_DE[61];
    let _e81 = global.U_DE[2];
    totalEmissiveRadiance = mix(_e69.xyz, _e73.xyz, vec3((_e77.w * _e81.w)));
    {
        let _e87 = vMapUv;
        U = _e87;
        let _e89 = U;
        let _e93 = U;
        if ((_e89.y > 0.9063f) && (_e93.x > 0.75f)) {
            {
                let _e98 = vH;
                let _e101 = U;
                n = floor((fract(((_e98 * 5.7f) + (floor((_e101.x * 8f)) * 0.41f))) * 6f));
                let _e114 = n;
                if (_e114 < 4f) {
                    let _e117 = U;
                    let _e124 = n;
                    let _e128 = U;
                    U = vec2<f32>(((fract((_e117.x * 8f)) * 0.125f) + (_e124 * 0.125f)), ((_e128.y - 0.90625f) + 0.29297f));
                }
            }
        }
        let _e135 = diffuseColor;
        let _e136 = U;
        let _e137 = textureSample(tx_map, SC, _e136);
        diffuseColor = (_e135 * _e137);
    }
    let _e139 = diffuseColor;
    let _e141 = diffuseColor;
    let _e143 = vColor;
    let _e144 = (_e141.xyz * _e143);
    diffuseColor.x = _e144.x;
    diffuseColor.y = _e144.y;
    diffuseColor.z = _e144.z;
    {
        let _e151 = vP;
        let _e153 = vP;
        let _e156 = vP;
        q = vec2<f32>((_e151.x + _e153.z), _e156.y);
        let _e160 = q;
        let _e163 = textureSample(tx_tNoise, SR, (_e160 * 0.55f));
        a = _e163.y;
        let _e166 = q;
        let _e171 = textureSample(tx_tNoise, SR, (_e166 * vec2<f32>(2.7f, 0.5f)));
        b = _e171.x;
        let _e174 = q;
        let _e177 = textureSample(tx_tNoise, SR, (_e174 * 4f));
        c = _e177.w;
        let _e182 = vQ;
        let _e185 = a;
        bajo = smoothstep(0.55f, 0f, (_e182.y + (0.25f * (_e185 - 0.5f))));
        let _e192 = diffuseColor;
        let _e194 = diffuseColor;
        let _e198 = a;
        let _e203 = b;
        let _e207 = (_e194.xyz * ((0.8f + (0.36f * _e198)) * (0.92f + (0.14f * _e203))));
        diffuseColor.x = _e207.x;
        diffuseColor.y = _e207.y;
        diffuseColor.z = _e207.z;
        let _e214 = diffuseColor;
        let _e216 = diffuseColor;
        let _e222 = bajo;
        let _e227 = c;
        let _e232 = mix(_e216.xyz, vec3<f32>(0.105f, 0.092f, 0.074f), vec3(((_e222 * 0.55f) * (0.4f + (0.8f * _e227)))));
        diffuseColor.x = _e232.x;
        diffuseColor.y = _e232.y;
        diffuseColor.z = _e232.z;
        let _e242 = vViewPosition;
        cerca = (1f - smoothstep(14f, 45f, length(_e242)));
        let _e247 = vNormal;
        let _e249 = viewMatrix;
        arr = dot(normalize(_e247), (_e249 * vec4<f32>(0f, 1f, 0f, 0f)).xyz);
        let _e259 = vMapUv;
        let _e263 = vMapUv;
        let _e268 = vMapUv;
        let _e272 = vMapUv;
        let _e277 = vMapUv;
        peg = (((_e259.y > 0.7813f) && (_e263.x > 0.75f)) || (((_e268.y > 0.9063f) && (_e272.x > 0.5f)) && (_e277.x < 0.6251f)));
        let _e284 = peg;
        let _e285 = vH;
        let _e288 = vMapUv;
        if (_e284 && (fract(((_e285 * 7.3f) + (floor((_e288.x * 8f)) * 0.37f))) < 0.48f)) {
            discard;
        }
        let _e300 = diffuseColor;
        d0_ = _e300.xyz;
        let _e303 = d0_;
        gr = dot(_e303, vec3(0.333f));
        let _e308 = d0_;
        let _e309 = gr;
        let _e318 = vH;
        d0_ = mix(_e308, ((vec3(_e309) * 1.12f) + vec3(0.012f)), vec3((0.1f + (0.22f * fract((_e318 * 3.7f))))));
        let _e326 = d0_;
        let _e329 = vH;
        d0_ = (_e326 * (0.86f + (0.24f * fract((_e329 * 5.1f)))));
        let _e336 = q;
        let _e340 = vH;
        let _e342 = q;
        let _e347 = textureSample(tx_tNoise, SR, vec2<f32>(((_e336.x * 3.1f) + _e340), (_e342.y * 0.21f)));
        let _e351 = q;
        let _e355 = q;
        let _e359 = vH;
        let _e362 = textureSample(tx_tNoise, SR, vec2<f32>((_e351.x * 5.3f), ((_e355.y * 0.37f) + _e359)));
        ch = ((_e347.y * 0.6f) + (_e362.x * 0.4f));
        let _e368 = d0_;
        let _e373 = ch;
        let _e377 = arr;
        let _e383 = a;
        d0_ = (_e368 * (1f - (((0.26f * smoothstep(0.5f, 0.8f, _e373)) * (1f - abs(_e377))) * (0.4f + (0.9f * _e383)))));
        let _e389 = q;
        let _e393 = q;
        let _e398 = q;
        let _e402 = q;
        let _e410 = vH;
        let _e413 = textureSample(tx_tNoise, SR, ((vec2<f32>(((_e389.x * 0.9f) + (_e393.y * 1.7f)), ((_e398.y * 14f) - (_e402.x * 3f))) * 0.9f) + vec2(_e410)));
        r1_ = _e413;
        let _e415 = q;
        let _e419 = q;
        let _e424 = q;
        let _e431 = textureSample(tx_tNoise, SR, (vec2<f32>(((_e415.x * 13f) + (_e419.y * 2f)), (_e424.y * 0.8f)) * 0.7f));
        r2_ = _e431;
        let _e435 = r1_;
        let _e439 = a;
        let _e444 = r2_;
        let _e448 = b;
        ry = ((smoothstep(0.735f, 0.765f, _e435.z) * step(0.45f, _e439)) + (smoothstep(0.75f, 0.78f, _e444.x) * step(0.52f, _e448)));
        let _e453 = ry;
        let _e454 = cerca;
        let _e458 = vQ;
        ry = (_e453 * (_e454 * (1f - smoothstep(1.1f, 1.7f, _e458.y))));
        let _e464 = peg;
        if !(_e464) {
            let _e466 = d0_;
            let _e467 = d0_;
            let _e475 = vM;
            let _e481 = ry;
            d0_ = mix(_e466, mix(((_e467 * 1.9f) + vec3(0.05f)), vec3(0.3f), vec3((_e475.y * 0.5f))), vec3((clamp(_e481, 0f, 1f) * 0.55f)));
        }
        let _e491 = b;
        let _e494 = c;
        let _e498 = a;
        let _e505 = vQ;
        let _e512 = vM;
        let _e520 = vH;
        let _e528 = vM;
        ox = (smoothstep(0.6f, 0.7f, (((((((_e491 * 0.45f) + (_e494 * 0.35f)) + (_e498 * 0.25f)) + (0.05f * smoothstep(0.35f, 0f, _e505.y))) - (0.05f * step(0.7f, _e512.y))) - 0.02f) + (0.05f * (_e520 - 0.5f)))) * smoothstep(0.05f, 0.3f, _e528.y));
        let _e533 = d0_;
        let _e540 = c;
        let _e544 = ox;
        d0_ = mix(_e533, (vec3<f32>(0.088f, 0.046f, 0.024f) * (0.5f + (1f * _e540))), vec3((_e544 * 0.75f)));
        let _e549 = ox;
        gOx = _e549;
        let _e552 = arr;
        let _e556 = a;
        gPo = (smoothstep(0.35f, 0.95f, _e552) * (0.35f + (0.65f * _e556)));
        let _e560 = d0_;
        let _e567 = b;
        let _e571 = gPo;
        let _e578 = global.U_DE[4];
        d0_ = mix(_e560, (vec3<f32>(0.2f, 0.185f, 0.155f) * (0.7f + (0.5f * _e567))), vec3(((_e571 * 0.5f) * (1f - (0.6f * _e578.x)))));
        let _e587 = vP;
        let _e591 = vH;
        let _e594 = textureSample(tx_tNoise, SR, ((_e587.xz * 1.7f) + vec2(_e591)));
        let _e599 = arr;
        let _e602 = cerca;
        cag = ((smoothstep(0.8f, 0.83f, _e594.y) * smoothstep(0.5f, 0.9f, _e599)) * _e602);
        let _e605 = d0_;
        let _e610 = cag;
        d0_ = mix(_e605, vec3<f32>(0.55f, 0.54f, 0.5f), vec3((_e610 * 0.7f)));
        let _e615 = diffuseColor;
        let _e617 = d0_;
        let _e622 = global.U_DE[4];
        let _e625 = vM;
        let _e630 = (_e617 * mix(1f, 0.82f, (_e622.x * (1f - _e625.y))));
        diffuseColor.x = _e630.x;
        diffuseColor.y = _e630.y;
        diffuseColor.z = _e630.z;
    }
    let _e637 = diffuseColor;
    let _e641 = global.U_DE[2];
    if (_e637.w < _e641.y) {
        discard;
    }
    let _e644 = vM;
    let _e648 = vP;
    let _e650 = vP;
    let _e653 = vP;
    let _e658 = textureSample(tx_tNoise, SR, (vec2<f32>((_e648.x + _e650.z), _e653.y) * 1.3f));
    roughnessFactor = clamp((_e644.x * (0.82f + (0.42f * _e658.x))), 0.06f, 1f);
    let _e667 = roughnessFactor;
    let _e669 = gOx;
    let _e670 = gPo;
    roughnessFactor = mix(_e667, 0.92f, max(_e669, (_e670 * 0.7f)));
    let _e675 = roughnessFactor;
    let _e676 = roughnessFactor;
    let _e681 = global.U_DE[4];
    roughnessFactor = mix(_e675, min(_e676, 0.22f), (_e681.x * 0.75f));
    let _e686 = vM;
    let _e689 = gOx;
    let _e694 = gPo;
    metalnessFactor = ((_e686.y * (1f - _e689)) * (1f - (0.5f * _e694)));
    let _e699 = FrontFaP;
    if _e699 {
        local = 1f;
    } else {
        local = -1f;
    }
    let _e704 = local;
    faceDirection = _e704;
    let _e706 = vNormal;
    normal = normalize(_e706);
    let _e709 = normal;
    nonPerturbedNormal = _e709;
    material.specularColor = vec3(0.04f);
    let _e717 = diffuseColor;
    let _e719 = metalnessFactor;
    material.specularColorBlended = mix(vec3(0.04f), _e717.xyz, vec3(_e719));
    let _e723 = diffuseColor;
    material.diffuseColor = _e723.xyz;
    let _e726 = roughnessFactor;
    material.roughness = _e726;
    directLight.color = vec3(1f);
    let _e730 = diffuseColor;
    oBase = _e730;
    let _e731 = totalEmissiveRadiance;
    oEmi = _e731;
    let _e732 = roughnessFactor;
    let _e733 = metalnessFactor;
    let _e734 = material;
    oRM = vec4<f32>(_e732, _e733, _e734.specularColor.x, 1f);
    let _e739 = normal;
    let _e745 = viewMatrix;
    oNor = normalize((vec4<f32>(_e739.x, _e739.y, _e739.z, 0f) * _e745).xyz);
    let _e749 = directLight;
    oSun = _e749.color;
    let _e751 = reflectedLight;
    oDif = _e751.indirectDiffuse;
    let _e753 = reflectedLight;
    oSpe = _e753.indirectSpecular;
    return;
}

fn main_1() {
    frag_main();
    let _e34 = oBase;
    salP = _e34;
    return;
}


struct Sal {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec4<f32>,
  @location(1) wn: vec3<f32>,
  @location(2) vM: vec2<f32>,
  @location(3) vP: vec3<f32>,
  @location(4) vQ: vec3<f32>,
  @location(5) vH: f32,
  @location(6) vMapUv: vec2<f32>,
  @location(7) vColor: vec3<f32>,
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
  vP = i.vP;
  vQ = i.vQ;
  vH = i.vH;
  vMapUv = i.vMapUv;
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
