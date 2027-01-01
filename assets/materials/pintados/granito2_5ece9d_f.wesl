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
var<private> vW: vec3<f32>;
var<private> vS: vec2<f32>;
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
var<private> gRef: f32 = 0f;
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
    let _e37 = p_1;
    let _e38 = l_1;
    let _e42 = vec3<f32>(_e37.x, _e37.y, f32(_e38));
    let _e46 = textureSample(tx_tCol, SR, _e42.xy, i32(floor(_e42.z + 0.5)));
    let _e48 = l_1;
    let _e52 = local[_e48];
    return (_e46.xyz / _e52);
}

fn nrm(l_2: i32, p_2: vec2<f32>) -> vec3<f32> {
    var l_3: i32;
    var p_3: vec2<f32>;
    var v_6: vec3<f32>;

    l_3 = l_2;
    p_3 = p_2;
    let _e37 = p_3;
    let _e38 = l_3;
    let _e42 = vec3<f32>(_e37.x, _e37.y, f32(_e38));
    let _e46 = textureSample(tx_tNrm, SR, _e42.xy, i32(floor(_e42.z + 0.5)));
    v_6 = _e46.xyz;
    let _e49 = v_6;
    let _e55 = ((_e49.xy * 2f) - vec2(1f));
    let _e56 = v_6;
    return vec3<f32>(_e55.x, _e55.y, _e56.z);
}

fn frag_main() {
    var diffuseColor: vec4<f32>;
    var totalEmissiveRadiance: vec3<f32>;
    var a: vec4<f32>;
    var b: vec4<f32>;
    var n: vec4<f32>;
    var g: vec4<f32>;
    var f: f32;
    var fw: f32;
    var j: f32;
    var r: f32;
    var fr: f32;
    var c: vec3<f32>;
    var pz: f32;
    var pud: f32;
    var q: vec2<f32>;
    var pz_1: f32;
    var f_1: f32;
    var fw_1: f32;
    var j_1: f32;
    var gr: f32;
    var g2_: f32;
    var mn: f32;
    var big: f32;
    var dt: f32;
    var c_1: vec3<f32>;
    var low: f32;
    var ar: f32;
    var roughnessFactor: f32;
    var metalnessFactor: f32;
    var local_1: f32;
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
    let _e87 = vS;
    if (_e87.y < -0.001f) {
        {
            let _e92 = vW;
            let _e96 = textureSample(tx_tNoise, SR, (_e92.xz * 0.11f));
            a = _e96;
            let _e98 = vW;
            let _e102 = textureSample(tx_tNoise, SR, (_e98.xz * 0.9f));
            b = _e102;
            let _e104 = vW;
            let _e108 = textureSample(tx_tNoise, SR, (_e104.xz * 4.3f));
            n = _e108;
            let _e110 = vW;
            let _e114 = textureSample(tx_tNoise, SR, (_e110.xz * 0.0125f));
            g = _e114;
            let _e116 = vS;
            f = (fract((_e116.x * 0.5f)) * 2f);
            let _e124 = vS;
            let _e126 = fwidth(_e124.x);
            fw = (_e126 + 0.002f);
            let _e133 = fw;
            let _e135 = f;
            let _e137 = f;
            let _e145 = fw;
            j = ((1f - smoothstep(0.005f, (0.005f + _e133), min(_e135, (2f - _e137)))) * (1f - smoothstep(0.1f, 0.4f, _e145)));
            let _e150 = vS;
            r = -(_e150.y);
            let _e154 = vS;
            let _e156 = fwidth(_e154.y);
            fr = (_e156 + 0.001f);
            let _e166 = a;
            let _e173 = b;
            let _e181 = n;
            c = (((vec3<f32>(0.15f, 0.146f, 0.136f) * (0.62f + (0.5f * _e166.y))) * (0.74f + (0.45f * _e173.x))) * mix(1f, (0.6f + (0.7f * _e181.w)), 0.5f));
            let _e189 = c;
            let _e192 = vS;
            c = (_e189 * (0.92f + (0.16f * fract((sin((floor((_e192.x * 0.5f)) * 12.98f)) * 437.5f)))));
            let _e206 = c;
            let _e213 = n;
            let _e221 = r;
            let _e223 = b;
            let _e233 = a;
            let _e237 = b;
            c = mix(_e206, (vec3<f32>(0.085f, 0.074f, 0.058f) * (0.6f + (0.8f * _e213.x))), vec3((((1f - smoothstep(0f, 0.2f, (_e221 + (0.22f * (_e223.y - 0.5f))))) * smoothstep(0.3f, 0.6f, ((_e233.x * 0.6f) + (_e237.z * 0.45f)))) * 0.75f)));
            let _e248 = c;
            let _e253 = b;
            let _e257 = n;
            c = mix(_e248, vec3(0.03f), vec3((smoothstep(0.62f, 0.74f, ((_e253.y * 0.6f) + (_e257.y * 0.45f))) * 0.35f)));
            let _e267 = c;
            let _e270 = j;
            c = (_e267 * (1f - (0.55f * _e270)));
            let _e274 = c;
            let _e280 = fr;
            let _e283 = r;
            c = (_e274 * (1f - (0.5f * (1f - smoothstep(0f, (0.012f + _e280), (0.3f - _e283))))));
            let _e290 = c;
            let _e296 = fr;
            let _e298 = r;
            c = (_e290 * (1f - (0.45f * (1f - smoothstep(0f, (0.02f + _e296), _e298)))));
            let _e304 = g;
            let _e308 = a;
            let _e313 = b;
            pz = ((((_e304.y * 0.5f) + (_e308.y * 0.34f)) + (_e313.x * 0.16f)) + 0.085f);
            let _e323 = pz;
            let _e329 = global.U_DE[4];
            pud = (smoothstep(0.52f, 0.57f, _e323) * smoothstep(0.25f, 0.8f, _e329.x));
            let _e334 = diffuseColor;
            let _e336 = c;
            let _e341 = global.U_DE[4];
            let _e347 = pud;
            let _e350 = ((_e336 * mix(1f, 0.56f, _e341.x)) * (1f - (0.35f * _e347)));
            diffuseColor.x = _e350.x;
            diffuseColor.y = _e350.y;
            diffuseColor.z = _e350.z;
            let _e361 = global.U_DE[4];
            let _e365 = pud;
            gRough = mix(mix(0.86f, 0.34f, _e361.x), 0.06f, _e365);
            let _e367 = pud;
            let _e372 = global.U_DE[4];
            gRef = max((_e367 * 0.82f), (_e372.x * 0.17f));
        }
    } else {
        {
            let _e377 = vS;
            let _e379 = vS;
            q = vec2<f32>(_e377.x, _e379.y);
            let _e383 = vS;
            pz_1 = floor(_e383.x);
            let _e387 = vS;
            f_1 = fract(_e387.x);
            let _e391 = vS;
            let _e393 = fwidth(_e391.x);
            fw_1 = (_e393 + 0.002f);
            let _e400 = fw_1;
            let _e402 = f_1;
            let _e404 = f_1;
            j_1 = (1f - smoothstep(0.006f, (0.006f + _e400), min(_e402, (1f - _e404))));
            let _e410 = j_1;
            let _e414 = fw_1;
            j_1 = (_e410 * (1f - smoothstep(0.1f, 0.4f, _e414)));
            let _e418 = q;
            let _e423 = textureSample(tx_tNoise, SR, (_e418 * vec2<f32>(4.1f, 4.1f)));
            gr = _e423.w;
            let _e426 = q;
            let _e432 = textureSample(tx_tNoise, SR, ((_e426 * 2.3f) + vec2(0.4f)));
            g2_ = _e432.w;
            let _e435 = vW;
            let _e439 = textureSample(tx_tNoise, SR, (_e435.xz * 0.31f));
            mn = _e439.y;
            let _e442 = vW;
            let _e446 = textureSample(tx_tNoise, SR, (_e442.xz * 0.05f));
            big = _e446.x;
            let _e452 = vS;
            let _e456 = fwidth((_e452.x * 4f));
            dt = (1f - smoothstep(0.02f, 0.12f, _e456));
            let _e466 = pz_1;
            c_1 = (vec3<f32>(0.335f, 0.33f, 0.318f) * (0.86f + (0.28f * fract((sin((_e466 * 12.98f)) * 437.5f)))));
            let _e477 = c_1;
            let _e481 = gr;
            let _e484 = dt;
            c_1 = (_e477 * mix(1f, (0.62f + (0.62f * _e481)), _e484));
            let _e487 = c_1;
            let _e492 = g2_;
            let _e496 = dt;
            c_1 = mix(_e487, vec3(0.09f), vec3(((smoothstep(0.7f, 0.8f, _e492) * 0.55f) * _e496)));
            let _e500 = c_1;
            let _e503 = mn;
            c_1 = (_e500 * (0.72f + (0.5f * _e503)));
            let _e509 = vS;
            low = smoothstep(0.11f, 0f, _e509.y);
            let _e513 = c_1;
            let _e516 = low;
            c_1 = (_e513 * (1f - (0.55f * _e516)));
            let _e520 = c_1;
            let _e527 = big;
            let _e530 = mn;
            c_1 = mix(_e520, vec3<f32>(0.1f, 0.095f, 0.085f), vec3((smoothstep(0.52f, 0.68f, ((_e527 * 0.6f) + (_e530 * 0.5f))) * 0.35f)));
            let _e541 = vS;
            let _e547 = vS;
            ar = (smoothstep(0.1f, 0.14f, _e541.y) * (1f - smoothstep(0.15f, 0.18f, _e547.y)));
            let _e553 = c_1;
            let _e556 = ar;
            c_1 = (_e553 * (1f + (0.16f * _e556)));
            let _e560 = c_1;
            let _e565 = mn;
            let _e567 = gr;
            let _e571 = low;
            c_1 = mix(_e560, vec3(0.035f), vec3(((smoothstep(0.6f, 0.72f, (_e565 + (0.25f * _e567))) * _e571) * 0.5f)));
            let _e577 = c_1;
            let _e580 = j_1;
            c_1 = (_e577 * (1f - (0.72f * _e580)));
            let _e584 = diffuseColor;
            let _e586 = c_1;
            let _e591 = global.U_DE[4];
            let _e594 = (_e586 * mix(1f, 0.62f, _e591.x));
            diffuseColor.x = _e594.x;
            diffuseColor.y = _e594.y;
            diffuseColor.z = _e594.z;
            let _e603 = ar;
            let _e609 = global.U_DE[4];
            gRough = mix((0.82f - (0.18f * _e603)), 0.3f, _e609.x);
        }
    }
    let _e612 = gRough;
    roughnessFactor = _e612;
    let _e616 = global.U_DE[2];
    metalnessFactor = _e616.x;
    let _e619 = FrontFaP;
    if _e619 {
        local_1 = 1f;
    } else {
        local_1 = -1f;
    }
    let _e624 = local_1;
    faceDirection = _e624;
    let _e626 = vNormal;
    normal = normalize(_e626);
    let _e629 = normal;
    nonPerturbedNormal = _e629;
    material.specularColor = vec3(0.04f);
    let _e637 = diffuseColor;
    let _e639 = metalnessFactor;
    material.specularColorBlended = mix(vec3(0.04f), _e637.xyz, vec3(_e639));
    let _e643 = diffuseColor;
    material.diffuseColor = _e643.xyz;
    let _e646 = roughnessFactor;
    material.roughness = _e646;
    directLight.color = vec3(1f);
    let _e650 = diffuseColor;
    oBase = _e650;
    let _e651 = totalEmissiveRadiance;
    oEmi = _e651;
    let _e652 = roughnessFactor;
    let _e653 = metalnessFactor;
    let _e654 = material;
    oRM = vec4<f32>(_e652, _e653, _e654.specularColor.x, 1f);
    let _e659 = normal;
    let _e665 = viewMatrix;
    oNor = normalize((vec4<f32>(_e659.x, _e659.y, _e659.z, 0f) * _e665).xyz);
    let _e669 = directLight;
    oSun = _e669.color;
    let _e671 = reflectedLight;
    oDif = _e671.indirectDiffuse;
    let _e673 = reflectedLight;
    oSpe = _e673.indirectSpecular;
    let _e677 = gRef;
    FragColP.w = (1f - _e677);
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
  @location(2) vW: vec3<f32>,
  @location(3) vS: vec2<f32>,
  @location(4) vNw: vec3<f32>,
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
  vS = i.vS;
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
