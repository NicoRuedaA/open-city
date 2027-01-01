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
var tx_tSc: texture_2d<f32>;
@group(3) @binding(5) 
var tx_tSn: texture_2d<f32>;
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
var<private> vK: vec2<f32>;
var<private> vP: vec3<f32>;
var<private> vN0_: vec3<f32>;
var<private> oBase: vec4<f32>;
var<private> oEmi: vec3<f32>;
var<private> oNor: vec3<f32>;
var<private> oSun: vec3<f32>;
var<private> oDif: vec3<f32>;
var<private> oSpe: vec3<f32>;
var<private> oRM: vec4<f32>;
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
    var an: vec3<f32>;
    var local: vec2<f32>;
    var local_1: vec2<f32>;
    var su: vec2<f32>;
    var sn: vec4<f32>;
    var ni: f32;
    var lej: f32;
    var local_2: f32;
    var local_3: f32;
    var local_4: f32;
    var local_5: f32;
    var roughnessFactor: f32;
    var metalnessFactor: f32;
    var local_6: f32;
    var faceDirection: f32;
    var normal: vec3<f32>;
    var nonPerturbedNormal: vec3<f32>;
    var t: vec3<f32>;

    reflectedLight.indirectDiffuse = vec3(1f);
    reflectedLight.indirectSpecular = vec3(1f);
    let _e36 = global.U_DE[0];
    let _e40 = global.U_DE[61];
    let _e44 = global.U_DE[61];
    let _e48 = global.U_DE[2];
    let _e52 = mix(_e36.xyz, _e40.xyz, vec3((_e44.w * _e48.w)));
    let _e55 = global.U_DE[0];
    diffuseColor = vec4<f32>(_e52.x, _e52.y, _e52.z, _e55.w);
    let _e64 = global.U_DE[1];
    let _e68 = global.U_DE[62];
    let _e72 = global.U_DE[61];
    let _e76 = global.U_DE[2];
    totalEmissiveRadiance = mix(_e64.xyz, _e68.xyz, vec3((_e72.w * _e76.w)));
    let _e82 = vN0_;
    an = abs(_e82);
    let _e85 = an;
    if (_e85.y > 0.72f) {
        let _e89 = vP;
        local_1 = _e89.xz;
    } else {
        let _e91 = an;
        let _e93 = an;
        if (_e91.z > _e93.x) {
            let _e96 = vP;
            local = _e96.xy;
        } else {
            let _e98 = vP;
            local = _e98.zy;
        }
        let _e101 = local;
        local_1 = _e101;
    }
    let _e103 = local_1;
    let _e107 = vK;
    su = ((_e103 / vec2(0.55f)) + (floor((_e107.x + 0.5f)) * vec2<f32>(0.37f, 0.61f)));
    let _e118 = su;
    let _e119 = textureSample(tx_tSn, SR, _e118);
    sn = _e119;
    let _e121 = su;
    let _e122 = dpdx(_e121);
    let _e123 = su;
    let _e124 = dpdx(_e123);
    let _e126 = su;
    let _e127 = dYn_1(_e126);
    let _e128 = su;
    let _e129 = dYn_1(_e128);
    ni = max(dot(_e122, _e124), dot(_e127, _e129));
    let _e135 = ni;
    lej = smoothstep(0.00002f, 0.0004f, _e135);
    let _e138 = vK;
    let _e142 = sn;
    let _e144 = vK;
    if (_e144.x > 1.5f) {
        local_2 = 0.6f;
    } else {
        local_2 = 0.34f;
    }
    let _e151 = local_2;
    let _e152 = vK;
    if (_e152.x > 1.5f) {
        local_3 = 1.1f;
    } else {
        local_3 = 0f;
    }
    let _e159 = local_3;
    let _e160 = lej;
    if ((_e138.x > 0.5f) && (_e142.w < mix(_e151, _e159, _e160))) {
        discard;
    }
    let _e164 = diffuseColor;
    let _e166 = su;
    let _e167 = textureSample(tx_tSc, SR, _e166);
    let _e169 = vK;
    if (_e169.x < 0.5f) {
        local_5 = 0.4f;
    } else {
        let _e174 = vK;
        if (_e174.x < 1.5f) {
            local_4 = 0.8f;
        } else {
            local_4 = 1.1f;
        }
        let _e181 = local_4;
        local_5 = _e181;
    }
    let _e183 = local_5;
    let _e189 = vK;
    let _e196 = lej;
    let _e198 = (((_e167.xyz * _e183) * mix(0.5f, 1f, smoothstep(0f, 0.5f, _e189.y))) * mix(1f, 0.84f, _e196));
    diffuseColor.x = _e198.x;
    diffuseColor.y = _e198.y;
    diffuseColor.z = _e198.z;
    let _e209 = global.U_DE[4];
    roughnessFactor = mix(0.72f, 0.38f, _e209.x);
    let _e215 = global.U_DE[2];
    metalnessFactor = _e215.x;
    let _e218 = FrontFaP;
    if _e218 {
        local_6 = 1f;
    } else {
        local_6 = -1f;
    }
    let _e223 = local_6;
    faceDirection = _e223;
    let _e225 = vNormal;
    normal = normalize(_e225);
    let _e228 = normal;
    nonPerturbedNormal = _e228;
    {
        let _e230 = sn;
        t = ((_e230.xyz * 2f) - vec3(1f));
        let _e238 = normal;
        let _e239 = t;
        let _e240 = _e239.xy;
        let _e248 = lej;
        normal = normalize((_e238 + ((vec3<f32>(_e240.x, _e240.y, 0f) * 0.75f) * (1f - (_e248 * 0.6f)))));
    }
    material.specularColor = vec3(0.04f);
    let _e261 = diffuseColor;
    let _e263 = metalnessFactor;
    material.specularColorBlended = mix(vec3(0.04f), _e261.xyz, vec3(_e263));
    let _e267 = diffuseColor;
    material.diffuseColor = _e267.xyz;
    let _e270 = roughnessFactor;
    material.roughness = _e270;
    directLight.color = vec3(1f);
    let _e274 = diffuseColor;
    oBase = _e274;
    let _e275 = totalEmissiveRadiance;
    oEmi = _e275;
    let _e276 = roughnessFactor;
    let _e277 = metalnessFactor;
    let _e278 = material;
    oRM = vec4<f32>(_e276, _e277, _e278.specularColor.x, 1f);
    let _e283 = normal;
    let _e289 = viewMatrix;
    oNor = normalize((vec4<f32>(_e283.x, _e283.y, _e283.z, 0f) * _e289).xyz);
    let _e293 = directLight;
    oSun = _e293.color;
    let _e295 = reflectedLight;
    oDif = _e295.indirectDiffuse;
    let _e297 = reflectedLight;
    oSpe = _e297.indirectSpecular;
    return;
}

fn main_1() {
    frag_main();
    let _e29 = oBase;
    salP = _e29;
    return;
}


struct Sal {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec4<f32>,
  @location(1) wn: vec3<f32>,
  @location(2) vK: vec2<f32>,
  @location(3) vP: vec3<f32>,
  @location(4) vN0: vec3<f32>,
}

struct Pintado { p: pbr_types::PbrInput, a: f32 }
fn pinta(i: Sal, ff: bool) -> Pintado {
  let mudanza = global.U_DE[3].xyz;
  var vp = view.view_from_world; vp[3] = view.view_from_world * vec4<f32>(mudanza, 1.0);
  viewMatrix = vp;
  cameraPosition = (view.world_position - mudanza);
  FragCoP = i.pos;
  @if(MOTION_VECTOR_PREPASS) { FragCoP = vec4<f32>(i.pos.xy + 5.588238 * f32(globals.frame_count % 64u), i.pos.zw); }
  FrontFaP = ff;
  vViewPosition = -(view.view_from_world * i.wp).xyz;
  vNormal = normalize((view.view_from_world * vec4<f32>(i.wn, 0.0)).xyz);
  vK = i.vK;
  vP = i.vP;
  vN0_ = i.vN0;
  frag_main();
  if (oBase.a < mix(0.5, fract(52.9829189 * fract(dot(FragCoP.xy, vec2<f32>(0.06711056, 0.00583715)))), 0.8)) { discard; }
  oRM.z *= 0.15;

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
