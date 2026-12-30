import bevy_pbr::render::{mesh_functions, view_transformations::position_world_to_clip, mesh_view_bindings::view};
@if(PREPASS_PIPELINE) import bevy_render::globals::Globals;
@if(!PREPASS_PIPELINE) import bevy_pbr::render::mesh_view_bindings::globals;
@if(PREPASS_PIPELINE) @group(0) @binding(1) var<uniform> globals: Globals;
struct Un {
    U_DE: array<vec4<f32>, 64>,
}

struct VertexOutput {
    @builtin(position) gl_Position: vec4<f32>,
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
var<private> PosM: vec3<f32>;
var<private> modelMatrix: mat4x4<f32>;
var<private> viewMatrix: mat4x4<f32>;
var<private> instanceMatrix: mat4x4<f32>;
var<private> projectionMatrix: mat4x4<f32>;
var<private> PosP: vec4<f32>;
var<private> normalMatrix: mat3x3<f32>;
var<private> cameraPosition: vec3<f32>;
var<private> uOjo: vec3<f32>;
var<private> uTime: f32;
var<private> vL: vec2<f32>;
var<private> vU: vec2<f32>;
var<private> vD: vec3<f32>;
var<private> vColor: vec3<f32>;
var<private> aL: f32;
var<private> aC: vec4<f32>;
var<private> aD: vec2<f32>;
var<private> position: vec3<f32>;
var<private> normal: vec3<f32>;
var<private> uv: vec2<f32>;
var<private> color: vec3<f32>;
var<private> gl_Position: vec4<f32>;

fn pow2_(x: f32) -> f32 {
    var x_1: f32;

    x_1 = x;
    let _e11 = x_1;
    let _e12 = x_1;
    return (_e11 * _e12);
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

fn mallaPos(p: vec3<f32>, M: mat4x4<f32>) -> vec3<f32> {
    var p_1: vec3<f32>;
    var M_1: mat4x4<f32>;
    var dd: f32;
    var f: f32;
    var leaf: f32;
    var k: f32;
    var ph: f32;
    var h: f32;
    var q: f32;

    p_1 = p;
    M_1 = M;
    let _e33 = uOjo;
    let _e36 = M_1[3];
    dd = distance(_e33, _e36.xyz);
    let _e44 = dd;
    let _e47 = global.U_DE[4];
    f = mix(1f, 0.52f, smoothstep(0.3f, 1f, (_e44 / _e47.x)));
    let _e54 = aD;
    leaf = step(_e54.y, 0.5f);
    let _e60 = f;
    let _e63 = f;
    let _e66 = aC;
    let _e73 = f;
    k = ((1f - smoothstep((_e60 - 0.05f), (_e63 + 0.02f), _e66.w)) * mix(1f, 1.24f, ((1f - _e73) / 0.48f)));
    let _e80 = p_1;
    let _e81 = aC;
    let _e83 = p_1;
    let _e84 = aC;
    let _e87 = k;
    let _e90 = leaf;
    p_1 = mix(_e80, (_e81.xyz + ((_e83 - _e84.xyz) * _e87)), vec3(_e90));
    let _e95 = M_1[3];
    let _e101 = M_1[3];
    ph = ((_e95.x * 0.21f) + (_e101.z * 0.17f));
    let _e107 = p_1;
    let _e109 = p_1;
    h = ((_e107.y * _e109.y) * 0.0011f);
    let _e115 = p_1;
    let _e117 = p_1;
    let _e119 = h;
    let _e120 = uTime;
    let _e123 = ph;
    let _e126 = uTime;
    let _e129 = ph;
    let _e136 = (_e117.xz + (_e119 * vec2<f32>(sin(((_e120 * 1.1f) + _e123)), cos(((_e126 * 0.83f) + (_e129 * 1.3f))))));
    p_1.x = _e136.x;
    p_1.z = _e136.y;
    let _e141 = aC;
    let _e148 = ph;
    q = (dot(_e141.xyz, vec3<f32>(2.1f, 1.3f, 1.7f)) + _e148);
    let _e151 = p_1;
    let _e152 = leaf;
    let _e158 = dd;
    let _e161 = global.U_DE[4];
    let _e168 = uTime;
    let _e171 = q;
    let _e174 = uTime;
    let _e177 = q;
    let _e184 = uTime;
    let _e187 = q;
    let _e194 = p_1;
    let _e195 = aC;
    p_1 = (_e151 + (((((_e152 * 0.03f) * (1f - smoothstep(0.5f, 1f, (_e158 / _e161.x)))) * vec3<f32>(sin(((_e168 * 2.3f) + _e171)), (sin(((_e174 * 2.9f) + (_e177 * 1.7f))) * 0.8f), cos(((_e184 * 1.9f) + (_e187 * 1.3f))))) * length((_e194 - _e195.xyz))) * 2f));
    let _e203 = uv;
    vU = _e203;
    let _e204 = aD;
    let _e207 = global.U_DE[4];
    let _e214 = global.U_DE[4];
    let _e217 = dd;
    vD = vec3<f32>(_e204.x, _e204.y, smoothstep((_e207.y * 0.86f), _e214.y, _e217));
    let _e222 = p_1;
    return _e222;
}

fn vert_main() {
    var objectNormal: vec3<f32>;
    var transformed: vec3<f32>;
    var mvPosition: vec4<f32>;

    let _e29 = color;
    vColor = _e29;
    let _e30 = normal;
    objectNormal = _e30;
    let _e32 = position;
    let _e33 = instanceMatrix;
    let _e34 = mallaPos(_e32, _e33);
    transformed = _e34;
    let _e36 = aL;
    let _e39 = uOjo;
    let _e42 = instanceMatrix[3];
    let _e47 = transformed;
    let _e51 = instanceMatrix[1];
    vL = vec2<f32>((_e36 * smoothstep(10f, 38f, distance(_e39, _e42.xyz))), ((_e47.y * _e51.y) - 4.2f));
    let _e57 = viewMatrix;
    let _e58 = modelMatrix;
    let _e60 = transformed;
    mvPosition = ((_e57 * _e58) * vec4<f32>(_e60.x, _e60.y, _e60.z, 1f));
    let _e68 = transformed;
    PosM = _e68;
    return;
}

fn main_1() {
    vert_main();
    let _e30 = PosM;
    gl_Position = vec4<f32>(_e30.x, _e30.y, _e30.z, 1f);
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
struct Ent {
  @builtin(instance_index) ii: u32,
  @location(0) a_aL: f32,
  @location(1) a_aC: vec4<f32>,
  @location(2) a_aD: vec2<f32>,
  @location(3) a_position: vec3<f32>,
  @location(4) a_normal: vec3<f32>,
  @location(5) a_uv: vec2<f32>,
  @location(6) a_color: vec4<f32>,
}
@vertex
fn vertex(v: Ent) -> Sal {
  var o: Sal;
  let m = mesh_functions::get_world_from_local(v.ii);
  let mudanza = global.U_DE[3].xyz;
  var mp = m; mp[3] = vec4<f32>(m[3].xyz - mudanza, m[3].w);
  var vp = view.view_from_world; vp[3] = view.view_from_world * vec4<f32>(mudanza, 1.0);
  let uno = mat4x4<f32>(vec4<f32>(1.0,0.0,0.0,0.0), vec4<f32>(0.0,1.0,0.0,0.0), vec4<f32>(0.0,0.0,1.0,0.0), vec4<f32>(0.0,0.0,0.0,1.0));
  modelMatrix = uno;
  instanceMatrix = mp;
  viewMatrix = vp;
  projectionMatrix = view.clip_from_view;
  normalMatrix = mat3x3<f32>(vp[0].xyz, vp[1].xyz, vp[2].xyz);
  cameraPosition = (view.world_position - mudanza);
  uOjo = (view.world_position - mudanza);
  uTime = globals.time;
  aL = v.a_aL;
  aC = v.a_aC;
  aD = v.a_aD;
  position = v.a_position;
  normal = v.a_normal;
  uv = v.a_uv;
  color = v.a_color.xyz;
  let ficha = unpack4x8unorm(mesh_functions::get_tag(v.ii));
  color = color * ficha.rgb * 1.3;
  aL = ficha.a;
  if (view.clip_from_view[3][3] == 1.0) { uOjo = mp[3].xyz + vec3<f32>(0.0, select(0.0, global.U_DE[4].x, view.clip_from_view[0][0] < 0.02), 0.0); }
  vert_main();
  o.wp = m * vec4<f32>(PosM, 1.0);
  @if(MOTION_VECTOR_PREPASS) { uTime = globals.time - globals.delta_time; vert_main(); o.wa = m * vec4<f32>(PosM, 1.0); }
  o.wn = mesh_functions::mesh_normal_local_to_world(v.a_normal.xyz, v.ii);
  o.pos = position_world_to_clip(o.wp.xyz);
  o.vL = vL;
  o.vU = vU;
  o.vD = vD;
  o.vColor = vColor;
  return o;
}
