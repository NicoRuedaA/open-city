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
var tx_tImp: texture_2d<f32>;
@group(3) @binding(5) 
var tx_tImn: texture_2d<f32>;
var<private> uOjo: vec3<f32>;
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
var<private> vF: f32;
var<private> vL: vec2<f32>;
var<private> vI: vec4<f32>;
var<private> vK: vec3<f32>;
var<private> vG: vec2<f32>;
var<private> vT: vec3<f32>;
var<private> vB: f32;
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

fn trama(p: vec2<f32>) -> f32 {
    var p_1: vec2<f32>;

    p_1 = p;
    let _e36 = p_1;
    return fract((52.982918f * fract(dot(_e36, vec2<f32>(0.06711056f, 0.00583715f)))));
}

fn celda(c: vec2<f32>) -> vec2<f32> {
    var c_1: vec2<f32>;
    var k: vec2<f32>;

    c_1 = c;
    let _e35 = vK;
    k = clamp(_e35.xy, vec2(0.006f), vec2(0.994f));
    let _e43 = c_1;
    let _e44 = k;
    let _e48 = global.U_DE[22];
    return ((_e43 + _e44) / _e48.xy);
}

fn lee_tImn_f(dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    var dx_1: vec2<f32>;
    var dy_1: vec2<f32>;

    dx_1 = dx;
    dy_1 = dy;
    let _e37 = vI;
    let _e39 = celda(_e37.xy);
    let _e40 = dx_1;
    let _e41 = dy_1;
    let _e42 = textureSampleGrad(tx_tImn, SC, _e39, _e40, _e41);
    let _e43 = vI;
    let _e45 = celda(_e43.zw);
    let _e46 = dx_1;
    let _e47 = dy_1;
    let _e48 = textureSampleGrad(tx_tImn, SC, _e45, _e46, _e47);
    let _e49 = vK;
    return mix(_e42, _e48, vec4(_e49.z));
}

fn lee_tImp_f(dx_2: vec2<f32>, dy_2: vec2<f32>) -> vec4<f32> {
    var dx_3: vec2<f32>;
    var dy_3: vec2<f32>;

    dx_3 = dx_2;
    dy_3 = dy_2;
    let _e37 = vI;
    let _e39 = celda(_e37.xy);
    let _e40 = dx_3;
    let _e41 = dy_3;
    let _e42 = textureSampleGrad(tx_tImp, SC, _e39, _e40, _e41);
    let _e43 = vI;
    let _e45 = celda(_e43.zw);
    let _e46 = dx_3;
    let _e47 = dy_3;
    let _e48 = textureSampleGrad(tx_tImp, SC, _e45, _e46, _e47);
    let _e49 = vK;
    return mix(_e42, _e48, vec4(_e49.z));
}

fn frag_main() {
    var diffuseColor: vec4<f32>;
    var totalEmissiveRadiance: vec3<f32>;
    var dx_4: vec2<f32>;
    var dy_4: vec2<f32>;
    var I0_: vec4<f32>;
    var a: f32;
    var g: vec2<f32>;
    var j: vec2<f32>;
    var I1_: vec4<f32>;
    var cc: vec3<f32>;
    var roughnessFactor: f32;
    var metalnessFactor: f32;
    var no: vec3<f32>;
    var normal: vec3<f32>;
    var nonPerturbedNormal: vec3<f32>;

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
    let _e92 = vK;
    let _e94 = dpdx(_e92.xy);
    let _e97 = global.U_DE[22];
    dx_4 = (_e94 / _e97.xy);
    let _e101 = vK;
    let _e103 = dYn_1(_e101.xy);
    let _e106 = global.U_DE[22];
    dy_4 = (_e103 / _e106.xy);
    let _e110 = dx_4;
    let _e111 = dy_4;
    let _e112 = lee_tImp_f(_e110, _e111);
    I0_ = _e112;
    let _e114 = vF;
    let _e117 = FragCoP;
    let _e119 = trama(_e117.xy);
    let _e120 = vF;
    if ((_e114 < 1f) && (_e119 >= _e120)) {
        discard;
    }
    let _e123 = I0_;
    a = _e123.w;
    {
        let _e126 = dx_4;
        let _e129 = global.U_DE[22];
        g = ((_e126 * _e129.xy) * 160f);
        let _e135 = dy_4;
        let _e138 = global.U_DE[22];
        j = ((_e135 * _e138.xy) * 160f);
        let _e144 = a;
        let _e149 = g;
        let _e150 = g;
        let _e152 = j;
        let _e153 = j;
        a = (_e144 * (1f + (0.1f * max(0f, (0.5f * log2((max(dot(_e149, _e150), dot(_e152, _e153)) + 0.00000001f)))))));
    }
    let _e164 = vB;
    if (_e164 > 0.5f) {
        let _e167 = I0_;
        let _e178 = FragCoP;
        let _e183 = trama((_e178.xy + vec2(7f)));
        a = (floor((((min((_e167.w * 1.12f), 1f) * 4f) + 0.15f) + (0.7f * _e183))) / 4f);
    } else {
        let _e189 = a;
        let _e192 = a;
        let _e193 = fwidth(_e192);
        a = clamp((((_e189 - 0.42f) / max(_e193, 0.7f)) + 0.5f), 0f, 1f);
    }
    let _e202 = a;
    if (_e202 < 0.02f) {
        discard;
    }
    let _e205 = dx_4;
    let _e206 = dy_4;
    let _e207 = lee_tImn_f(_e205, _e206);
    let _e208 = I0_;
    I1_ = (_e207 / vec4(max(_e208.w, 0.02f)));
    let _e215 = I0_;
    let _e217 = I0_;
    cc = (_e215.xyz / vec3(max(_e217.w, 0.02f)));
    let _e224 = vB;
    gFino = _e224;
    let _e225 = vB;
    let _e228 = cc;
    let _e230 = cc;
    gHoja = max(_e225, smoothstep(0.98f, 1.04f, (_e228.y / max(_e230.x, 0.01f))));
    let _e237 = gHoja;
    let _e239 = vB;
    gLejos = (_e237 * (1f - _e239));
    let _e242 = I1_;
    gAo = _e242.w;
    let _e247 = gAo;
    let _e250 = gHoja;
    gLuz = mix(1f, (0.45f + (0.55f * _e247)), _e250);
    let _e252 = diffuseColor;
    let _e254 = diffuseColor;
    let _e256 = cc;
    let _e262 = vT;
    let _e265 = gHoja;
    let _e269 = (_e254.xyz * (pow(_e256, vec3(2.2f)) * mix(vec3(1f), (_e262 * 0.86f), vec3(_e265))));
    diffuseColor.x = _e269.x;
    diffuseColor.y = _e269.y;
    diffuseColor.z = _e269.z;
    let _e277 = a;
    diffuseColor.w = _e277;
    let _e280 = global.U_DE[1];
    roughnessFactor = _e280.w;
    let _e285 = global.U_DE[2];
    metalnessFactor = _e285.x;
    let _e288 = I1_;
    no = ((_e288.xyz * 2f) - vec3(1f));
    let _e296 = vG;
    let _e298 = no;
    let _e301 = vG;
    let _e303 = no;
    let _e307 = no;
    let _e309 = vG;
    let _e312 = no;
    let _e315 = vG;
    let _e317 = no;
    no = vec3<f32>(((_e296.x * _e298.x) + (_e301.y * _e303.z)), _e307.y, ((-(_e309.y) * _e312.x) + (_e315.x * _e317.z)));
    let _e322 = viewMatrix;
    let _e323 = no;
    normal = normalize((_e322 * vec4<f32>(_e323.x, _e323.y, _e323.z, 0f)).xyz);
    let _e333 = normal;
    nonPerturbedNormal = _e333;
    material.specularColor = vec3(0.04f);
    let _e341 = diffuseColor;
    let _e343 = metalnessFactor;
    material.specularColorBlended = mix(vec3(0.04f), _e341.xyz, vec3(_e343));
    let _e347 = diffuseColor;
    material.diffuseColor = _e347.xyz;
    let _e350 = roughnessFactor;
    material.roughness = _e350;
    directLight.color = vec3(1f);
    let _e355 = reflectedLight;
    let _e357 = gAo;
    let _e364 = gHoja;
    let _e366 = gFino;
    reflectedLight.indirectDiffuse = (_e355.indirectDiffuse * (_e357 * mix(vec3(1f), vec3<f32>(1.42f, 1.42f, 1.12f), vec3((_e364 * (1f - _e366))))));
    let _e374 = reflectedLight;
    let _e376 = diffuseColor;
    let _e380 = global.U_DE[23];
    let _e389 = gAo;
    let _e397 = vL;
    let _e400 = vL;
    let _e403 = vL;
    let _e412 = gAo;
    reflectedLight.indirectDiffuse = (_e374.indirectDiffuse + ((_e376.xyz * _e380.x) * ((vec3<f32>(0.03f, 0.027f, 0.026f) * (0.4f + (0.6f * _e389))) + (((vec3<f32>(0.2f, 0.145f, 0.085f) * _e397.x) * exp(((-(_e400.y) * _e403.y) * 0.045f))) * (0.35f + (0.65f * _e412))))));
    let _e420 = reflectedLight;
    let _e422 = gAo;
    let _e423 = gAo;
    let _e427 = gHoja;
    reflectedLight.indirectSpecular = (_e420.indirectSpecular * ((_e422 * _e423) * mix(1f, 0.45f, _e427)));
    let _e431 = diffuseColor;
    oBase = _e431;
    let _e432 = totalEmissiveRadiance;
    oEmi = _e432;
    let _e433 = roughnessFactor;
    let _e434 = metalnessFactor;
    let _e435 = material;
    oRM = vec4<f32>(_e433, _e434, _e435.specularColor.x, 1f);
    let _e440 = normal;
    let _e446 = viewMatrix;
    oNor = normalize((vec4<f32>(_e440.x, _e440.y, _e440.z, 0f) * _e446).xyz);
    let _e450 = directLight;
    oSun = _e450.color;
    let _e452 = reflectedLight;
    oDif = _e452.indirectDiffuse;
    let _e454 = reflectedLight;
    oSpe = _e454.indirectSpecular;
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
  @location(2) vF: f32,
  @location(3) vL: vec2<f32>,
  @location(4) vI: vec4<f32>,
  @location(5) vK: vec3<f32>,
  @location(6) vG: vec2<f32>,
  @location(7) vT: vec3<f32>,
  @location(8) vB: f32,
}

struct Pintado { p: pbr_types::PbrInput, a: f32 }
fn pinta(i: Sal, ff: bool) -> Pintado {
  let mudanza = global.U_DE[3].xyz;
  var vp = view.view_from_world; vp[3] = view.view_from_world * vec4<f32>(mudanza, 1.0);
  viewMatrix = vp;
  cameraPosition = (view.world_position - mudanza);
  uOjo = (view.world_position - mudanza);
  FragCoP = i.pos;
  @if(MOTION_VECTOR_PREPASS) { FragCoP = vec4<f32>(i.pos.xy + 5.588238 * f32(globals.frame_count % 64u), i.pos.zw); }
  FrontFaP = ff;
  vViewPosition = -(view.view_from_world * i.wp).xyz;
  vNormal = normalize((view.view_from_world * vec4<f32>(i.wn, 0.0)).xyz);
  vF = i.vF;
  vL = i.vL;
  vI = i.vI;
  vK = i.vK;
  vG = i.vG;
  vT = i.vT;
  vB = i.vB;
  frag_main();
  let hoja = gHoja * (1.0 - gFino); let verde = smoothstep(0.95, 1.05, oBase.g / max(oBase.r, 0.002)); oBase = vec4<f32>(oBase.rgb * mix(vec3<f32>(1.0 + 0.2 * gFino), mix(vec3<f32>(1.1, 1.05, 0.85), vec3<f32>(1.35, 1.45, 1.2), verde), hoja), oBase.a * (1.0 - 0.3 * gFino)); let queda = mix(1.0, 0.3, hoja) * mix(1.0, 0.6, gFino); oNor = normalize(oNor * queda + vec3<f32>(0.0, 1.0 - queda, 0.0)); oRM.z *= mix(1.0, 0.04, max(hoja, gFino));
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
