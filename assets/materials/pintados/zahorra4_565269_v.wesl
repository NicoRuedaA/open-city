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
var<private> vK: f32;
var<private> vQ: vec3<f32>;
var<private> vN0_: vec3<f32>;
var<private> aK: f32;
var<private> position: vec3<f32>;
var<private> normal: vec3<f32>;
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

fn vert_main() {
    var objectNormal: vec3<f32>;
    var transformed: vec3<f32>;
    var mvPosition: vec4<f32>;

    let _e22 = normal;
    objectNormal = _e22;
    let _e24 = position;
    transformed = _e24;
    let _e26 = aK;
    vK = _e26;
    let _e27 = position;
    vQ = _e27;
    let _e28 = normal;
    vN0_ = _e28;
    let _e29 = viewMatrix;
    let _e30 = modelMatrix;
    let _e32 = transformed;
    mvPosition = ((_e29 * _e30) * vec4<f32>(_e32.x, _e32.y, _e32.z, 1f));
    let _e40 = transformed;
    PosM = _e40;
    return;
}

fn main_1() {
    vert_main();
    let _e23 = PosM;
    gl_Position = vec4<f32>(_e23.x, _e23.y, _e23.z, 1f);
    return;
}


struct Sal {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec4<f32>,
  @location(1) wn: vec3<f32>,
  @location(2) vK: f32,
  @location(3) vQ: vec3<f32>,
  @location(4) vN0: vec3<f32>,
}
struct Ent {
  @builtin(instance_index) ii: u32,
  @location(0) a_aK: f32,
  @location(1) a_position: vec3<f32>,
  @location(2) a_normal: vec3<f32>,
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
  aK = v.a_aK;
  position = v.a_position;
  normal = v.a_normal;
  vert_main();
  o.wp = m * vec4<f32>(PosM, 1.0);
  o.wn = mesh_functions::mesh_normal_local_to_world(v.a_normal.xyz, v.ii);
  o.pos = position_world_to_clip(o.wp.xyz);
  o.vK = vK;
  o.vQ = vQ;
  o.vN0 = vN0_;
  return o;
}
