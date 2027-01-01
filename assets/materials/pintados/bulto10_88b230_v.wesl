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
var tx_tNoise: texture_2d<f32>;
@group(3) @binding(5) 
var tx_tRot: texture_2d<f32>;
@group(3) @binding(6) 
var tx_tVid: texture_2d<f32>;
@group(3) @binding(18) 
var tx_tCol: texture_2d_array<f32>;
@group(3) @binding(19) 
var tx_tNrm: texture_2d_array<f32>;
var<private> PosM: vec3<f32>;
var<private> modelMatrix: mat4x4<f32>;
var<private> viewMatrix: mat4x4<f32>;
var<private> instanceMatrix: mat4x4<f32>;
var<private> projectionMatrix: mat4x4<f32>;
var<private> PosP: vec4<f32>;
var<private> normalMatrix: mat3x3<f32>;
var<private> cameraPosition: vec3<f32>;
var<private> uv: vec2<f32>;
var<private> vM: vec2<f32>;
var<private> vW: vec3<f32>;
var<private> vNw: vec3<f32>;
var<private> vK: vec4<f32>;
var<private> aK: vec4<f32>;
var<private> position: vec3<f32>;
var<private> normal: vec3<f32>;
var<private> gl_Position: vec4<f32>;

fn pow2_(x: f32) -> f32 {
    var x_1: f32;

    x_1 = x;
    let _e13 = x_1;
    let _e14 = x_1;
    return (_e13 * _e14);
}

fn inverseTransformDirection(dir: vec3<f32>, m: mat4x4<f32>) -> vec3<f32> {
    var dir_1: vec3<f32>;
    var m_1: mat4x4<f32>;

    dir_1 = dir;
    m_1 = m;
    let _e15 = dir_1;
    let _e21 = m_1;
    return normalize((vec4<f32>(_e15.x, _e15.y, _e15.z, 0f) * _e21).xyz);
}

fn vert_main() {
    var objectNormal: vec3<f32>;
    var transformed: vec3<f32>;
    var mvPosition: vec4<f32>;

    let _e26 = normal;
    objectNormal = _e26;
    let _e28 = position;
    transformed = _e28;
    let _e30 = uv;
    vM = _e30;
    let _e31 = aK;
    vK = _e31;
    let _e32 = modelMatrix;
    let _e33 = transformed;
    vW = (_e32 * vec4<f32>(_e33.x, _e33.y, _e33.z, 1f)).xyz;
    let _e41 = normal;
    vNw = normalize(_e41);
    let _e43 = viewMatrix;
    let _e44 = modelMatrix;
    let _e46 = transformed;
    mvPosition = ((_e43 * _e44) * vec4<f32>(_e46.x, _e46.y, _e46.z, 1f));
    let _e54 = transformed;
    PosM = _e54;
    return;
}

fn main_1() {
    vert_main();
    let _e27 = PosM;
    gl_Position = vec4<f32>(_e27.x, _e27.y, _e27.z, 1f);
    return;
}


struct Sal {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec4<f32>,
  @location(1) wn: vec3<f32>,
  @location(2) vM: vec2<f32>,
  @location(3) vW: vec3<f32>,
  @location(4) @interpolate(flat) vNw: vec3<f32>,
  @location(5) @interpolate(flat) vK: vec4<f32>,
}
struct Ent {
  @builtin(instance_index) ii: u32,
  @location(0) a_aK: vec4<u32>,
  @location(1) a_position: vec3<f32>,
  @location(2) a_normal: vec3<f32>,
}
fn suelta(v: f32) -> vec3<f32> {
  let w = u32(round(v)); let e = vec2<f32>(f32(w & 4095u), f32(w >> 12u)) / 2047.5 - 1.0; var n = vec3<f32>(e, 1.0 - abs(e.x) - abs(e.y));
  if (n.z < 0.0) { n = vec3<f32>((1.0 - abs(e.yx)) * select(vec2<f32>(-1.0), vec2<f32>(1.0), e >= vec2<f32>(0.0)), n.z); }
  return normalize(n);
}
@vertex
fn vertex(v: Ent) -> Sal {
  var o: Sal;
  let m = mesh_functions::get_world_from_local(v.ii);
  let mudanza = global.U_DE[3].xyz;
  var mp = m; mp[3] = vec4<f32>(m[3].xyz - mudanza, m[3].w);
  var vp = view.view_from_world; vp[3] = view.view_from_world * vec4<f32>(mudanza, 1.0);
  let uno = mat4x4<f32>(vec4<f32>(1.0,0.0,0.0,0.0), vec4<f32>(0.0,1.0,0.0,0.0), vec4<f32>(0.0,0.0,1.0,0.0), vec4<f32>(0.0,0.0,0.0,1.0));
  modelMatrix = mp;
  instanceMatrix = uno;
  viewMatrix = vp;
  projectionMatrix = view.clip_from_view;
  normalMatrix = mat3x3<f32>(vp[0].xyz, vp[1].xyz, vp[2].xyz) * mat3x3<f32>(mp[0].xyz, mp[1].xyz, mp[2].xyz);
  cameraPosition = (view.world_position - mudanza);
  aK = vec4<f32>(v.a_aK);
  position = v.a_position;
  normal = v.a_normal;
  uv = v.a_normal.xy;
  normal = suelta(v.a_normal.z);
  vert_main();
  o.wp = m * vec4<f32>(PosM, 1.0);
  o.wn = mesh_functions::mesh_normal_local_to_world(suelta(v.a_normal.z), v.ii);
  o.pos = position_world_to_clip(o.wp.xyz);
  o.vM = vM;
  o.vW = vW;
  o.vNw = vNw;
  o.vK = vK;
  return o;
}
