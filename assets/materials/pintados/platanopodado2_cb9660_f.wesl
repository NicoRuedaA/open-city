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
var<private> vT: f32;
var<private> vO: vec3<f32>;
var<private> vNo: vec3<f32>;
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
    let _e7 = x_1;
    let _e8 = x_1;
    return (_e7 * _e8);
}

fn dYn(v: f32) -> f32 {
    var v_1: f32;

    v_1 = v;
    let _e7 = v_1;
    let _e8 = dpdy(_e7);
    return -(_e8);
}

fn dYn_1(v_2: vec2<f32>) -> vec2<f32> {
    var v_3: vec2<f32>;

    v_3 = v_2;
    let _e7 = v_3;
    let _e8 = dpdy(_e7);
    return -(_e8);
}

fn dYn_2(v_4: vec3<f32>) -> vec3<f32> {
    var v_5: vec3<f32>;

    v_5 = v_4;
    let _e7 = v_5;
    let _e8 = dpdy(_e7);
    return -(_e8);
}

fn inverseTransformDirection(dir: vec3<f32>, m: mat4x4<f32>) -> vec3<f32> {
    var dir_1: vec3<f32>;
    var m_1: mat4x4<f32>;

    dir_1 = dir;
    m_1 = m;
    let _e9 = dir_1;
    let _e15 = m_1;
    return normalize((vec4<f32>(_e9.x, _e9.y, _e9.z, 0f) * _e15).xyz);
}

fn h3_(p: vec3<f32>) -> f32 {
    var p_1: vec3<f32>;

    p_1 = p;
    let _e28 = p_1;
    p_1 = fract(((_e28 * 0.3183099f) + vec3(0.1f)));
    let _e35 = p_1;
    p_1 = (_e35 * 17f);
    let _e38 = p_1;
    let _e40 = p_1;
    let _e43 = p_1;
    let _e46 = p_1;
    let _e48 = p_1;
    let _e51 = p_1;
    return fract((((_e38.x * _e40.y) * _e43.z) * ((_e46.x + _e48.y) + _e51.z)));
}

fn n3_(x_2: vec3<f32>) -> f32 {
    var x_3: vec3<f32>;
    var i: vec3<f32>;
    var f: vec3<f32>;

    x_3 = x_2;
    let _e28 = x_3;
    i = floor(_e28);
    let _e31 = x_3;
    f = fract(_e31);
    let _e34 = f;
    let _e35 = f;
    let _e39 = f;
    f = ((_e34 * _e35) * (vec3(3f) - (2f * _e39)));
    let _e44 = i;
    let _e45 = h3_(_e44);
    let _e46 = i;
    let _e55 = h3_((_e46 + vec3<f32>(1f, 0f, 0f)));
    let _e56 = f;
    let _e59 = i;
    let _e68 = h3_((_e59 + vec3<f32>(0f, 1f, 0f)));
    let _e69 = i;
    let _e78 = h3_((_e69 + vec3<f32>(1f, 1f, 0f)));
    let _e79 = f;
    let _e82 = f;
    let _e85 = i;
    let _e94 = h3_((_e85 + vec3<f32>(0f, 0f, 1f)));
    let _e95 = i;
    let _e104 = h3_((_e95 + vec3<f32>(1f, 0f, 1f)));
    let _e105 = f;
    let _e108 = i;
    let _e117 = h3_((_e108 + vec3<f32>(0f, 1f, 1f)));
    let _e118 = i;
    let _e127 = h3_((_e118 + vec3<f32>(1f, 1f, 1f)));
    let _e128 = f;
    let _e131 = f;
    let _e134 = f;
    return mix(mix(mix(_e45, _e55, _e56.x), mix(_e68, _e78, _e79.x), _e82.y), mix(mix(_e94, _e104, _e105.x), mix(_e117, _e127, _e128.x), _e131.y), _e134.z);
}

fn frag_main() {
    var diffuseColor: vec4<f32>;
    var totalEmissiveRadiance: vec3<f32>;
    var dv: f32;
    var fi: f32;
    var q: vec3<f32>;
    var a: f32;
    var b: f32;
    var f_1: f32;
    var k: vec3<f32>;
    var mz: f32;
    var mad: vec3<f32>;
    var local: vec3<f32>;
    var roughnessFactor: f32;
    var metalnessFactor: f32;
    var local_1: f32;
    var faceDirection: f32;
    var normal: vec3<f32>;
    var nonPerturbedNormal: vec3<f32>;
    var e: f32 = 0.012f;
    var r: f32;
    var o: f32;
    var d: vec3<f32>;

    reflectedLight.indirectDiffuse = vec3(1f);
    reflectedLight.indirectSpecular = vec3(1f);
    let _e34 = global.U_DE[0];
    let _e38 = global.U_DE[61];
    let _e42 = global.U_DE[61];
    let _e46 = global.U_DE[2];
    let _e50 = mix(_e34.xyz, _e38.xyz, vec3((_e42.w * _e46.w)));
    let _e53 = global.U_DE[0];
    diffuseColor = vec4<f32>(_e50.x, _e50.y, _e50.z, _e53.w);
    let _e62 = global.U_DE[1];
    let _e66 = global.U_DE[62];
    let _e70 = global.U_DE[61];
    let _e74 = global.U_DE[2];
    totalEmissiveRadiance = mix(_e62.xyz, _e66.xyz, vec3((_e70.w * _e74.w)));
    let _e80 = vViewPosition;
    dv = length(_e80);
    let _e86 = dv;
    fi = (1f - smoothstep(14f, 40f, _e86));
    let _e90 = vO;
    q = (_e90 * vec3<f32>(7.5f, 5f, 7.5f));
    let _e97 = q;
    let _e98 = n3_(_e97);
    let _e101 = q;
    let _e107 = n3_(((_e101 * 2.3f) + vec3(5f)));
    a = ((_e98 * 0.62f) + (_e107 * 0.38f));
    let _e112 = q;
    let _e118 = n3_(((_e112 * 0.8f) + vec3(31f)));
    let _e121 = q;
    let _e127 = n3_(((_e121 * 3.1f) + vec3(9f)));
    b = ((_e118 * 0.6f) + (_e127 * 0.4f));
    let _e132 = vO;
    let _e135 = n3_((_e132 * 46f));
    f_1 = _e135;
    let _e147 = a;
    k = mix(vec3<f32>(0.7f, 0.69f, 0.63f), vec3<f32>(0.55f, 0.55f, 0.5f), vec3(smoothstep(0.46f, 0.5f, _e147)));
    let _e152 = k;
    let _e159 = b;
    k = mix(_e152, vec3<f32>(0.255f, 0.255f, 0.205f), vec3((smoothstep(0.585f, 0.61f, _e159) * 0.9f)));
    let _e165 = k;
    let _e172 = a;
    k = mix(_e165, vec3<f32>(0.18f, 0.16f, 0.12f), vec3((smoothstep(0.66f, 0.685f, _e172) * 0.85f)));
    let _e178 = k;
    let _e181 = f_1;
    let _e183 = fi;
    k = (_e178 * ((0.9f + ((0.2f * _e181) * _e183)) + 0.05f));
    let _e189 = k;
    let _e194 = vO;
    k = (_e189 * mix(0.72f, 1f, smoothstep(0f, 0.5f, _e194.y)));
    let _e199 = vO;
    let _e202 = n3_((_e199 * 13f));
    let _e205 = vO;
    let _e208 = n3_((_e205 * 34f));
    mz = ((_e202 * 0.5f) + (_e208 * 0.5f));
    let _e223 = mz;
    let _e233 = mz;
    let _e241 = f_1;
    mad = (mix(mix(vec3<f32>(0.105f, 0.08f, 0.056f), vec3<f32>(0.27f, 0.225f, 0.17f), vec3(smoothstep(0.34f, 0.5f, _e223))), vec3<f32>(0.5f, 0.47f, 0.4f), vec3((smoothstep(0.6f, 0.7f, _e233) * 0.8f))) * (0.8f + (0.4f * _e241)));
    let _e246 = vT;
    if (_e246 > 1.05f) {
        let _e249 = mad;
        mad = mix(_e249, vec3<f32>(0.15f, 0.1f, 0.062f), vec3(0.7f));
    }
    let _e257 = diffuseColor;
    let _e259 = vT;
    if (_e259 > 1.5f) {
        local = vec3<f32>(0.15f, 0.098f, 0.06f);
    } else {
        let _e266 = k;
        let _e267 = mad;
        let _e270 = vT;
        let _e273 = vO;
        let _e276 = n3_((_e273 * 14f));
        local = mix(_e266, _e267, vec3((smoothstep(0.42f, 0.62f, (min(_e270, 1f) + ((_e276 - 0.5f) * 0.5f))) * 0.92f)));
    }
    let _e288 = local;
    diffuseColor.x = _e288.x;
    diffuseColor.y = _e288.y;
    diffuseColor.z = _e288.z;
    let _e297 = global.U_DE[1];
    roughnessFactor = _e297.w;
    let _e302 = global.U_DE[2];
    metalnessFactor = _e302.x;
    let _e305 = FrontFaP;
    if _e305 {
        local_1 = 1f;
    } else {
        local_1 = -1f;
    }
    let _e310 = local_1;
    faceDirection = _e310;
    let _e312 = vNormal;
    normal = normalize(_e312);
    let _e315 = normal;
    nonPerturbedNormal = _e315;
    let _e317 = vT;
    let _e320 = fi;
    if ((_e317 < 1.5f) && (_e320 > 0.01f)) {
        {
            let _e328 = vT;
            r = mix(9f, 24f, min(_e328, 1f));
            let _e333 = vO;
            let _e334 = r;
            let _e336 = n3_((_e333 * _e334));
            o = _e336;
            let _e338 = vO;
            let _e339 = e;
            let _e346 = r;
            let _e348 = n3_(((_e338 + vec3<f32>(_e339, 0f, 0f)) * _e346));
            let _e349 = o;
            let _e351 = vO;
            let _e353 = e;
            let _e359 = r;
            let _e361 = n3_(((_e351 + vec3<f32>(0f, _e353, 0f)) * _e359));
            let _e362 = o;
            let _e364 = vO;
            let _e367 = e;
            let _e372 = r;
            let _e374 = n3_(((_e364 + vec3<f32>(0f, 0f, _e367)) * _e372));
            let _e375 = o;
            let _e378 = e;
            d = (vec3<f32>((_e348 - _e349), (_e361 - _e362), (_e374 - _e375)) / vec3(_e378));
            let _e382 = normal;
            let _e383 = viewMatrix;
            let _e384 = d;
            let _e394 = vT;
            let _e399 = fi;
            normal = normalize((_e382 - (((_e383 * vec4<f32>(_e384.x, _e384.y, _e384.z, 0f)).xyz * mix(0.006f, 0.03f, min(_e394, 1f))) * _e399)));
        }
    }
    material.specularColor = vec3(0.04f);
    let _e409 = diffuseColor;
    let _e411 = metalnessFactor;
    material.specularColorBlended = mix(vec3(0.04f), _e409.xyz, vec3(_e411));
    let _e415 = diffuseColor;
    material.diffuseColor = _e415.xyz;
    let _e418 = roughnessFactor;
    material.roughness = _e418;
    directLight.color = vec3(1f);
    let _e422 = diffuseColor;
    oBase = _e422;
    let _e423 = totalEmissiveRadiance;
    oEmi = _e423;
    let _e424 = roughnessFactor;
    let _e425 = metalnessFactor;
    let _e426 = material;
    oRM = vec4<f32>(_e424, _e425, _e426.specularColor.x, 1f);
    let _e431 = normal;
    let _e437 = viewMatrix;
    oNor = normalize((vec4<f32>(_e431.x, _e431.y, _e431.z, 0f) * _e437).xyz);
    let _e441 = directLight;
    oSun = _e441.color;
    let _e443 = reflectedLight;
    oDif = _e443.indirectDiffuse;
    let _e445 = reflectedLight;
    oSpe = _e445.indirectSpecular;
    return;
}

fn main_1() {
    frag_main();
    let _e27 = oBase;
    salP = _e27;
    return;
}


struct Sal {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec4<f32>,
  @location(1) wn: vec3<f32>,
  @location(2) vT: f32,
  @location(3) vO: vec3<f32>,
  @location(4) vNo: vec3<f32>,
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
  vT = i.vT;
  vO = i.vO;
  vNo = i.vNo;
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
