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
var tx_tRoca: texture_2d<f32>;
var<private> PosM: vec3<f32>;
var<private> modelMatrix: mat4x4<f32>;
var<private> viewMatrix: mat4x4<f32>;
var<private> instanceMatrix: mat4x4<f32>;
var<private> projectionMatrix: mat4x4<f32>;
var<private> PosP: vec4<f32>;
var<private> normalMatrix: mat3x3<f32>;
var<private> cameraPosition: vec3<f32>;
var<private> uv: vec2<f32>;
var<private> color: vec3<f32>;
var<private> vO: vec3<f32>;
var<private> vQ: vec3<f32>;
var<private> vS: f32;
var<private> vColor: vec3<f32>;
var<private> position: vec3<f32>;
var<private> normal: vec3<f32>;
var<private> gl_Position: vec4<f32>;

fn pow2_(x: f32) -> f32 {
    var x_1: f32;

    x_1 = x;
    let _e9 = x_1;
    let _e10 = x_1;
    return (_e9 * _e10);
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

fn vert_main() {
    var objectNormal: vec3<f32>;
    var transformed: vec3<f32>;
    var mvPosition: vec4<f32>;

    let _e22 = color;
    vColor = _e22;
    let _e23 = normal;
    objectNormal = _e23;
    let _e25 = position;
    transformed = _e25;
    let _e29 = instanceMatrix[0];
    vS = length(_e29.xyz);
    let _e32 = position;
    let _e33 = vS;
    let _e37 = instanceMatrix[3];
    vO = ((_e32 * _e33) + (_e37.xyz * 0.37f));
    let _e42 = normal;
    vQ = _e42;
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
    let _e23 = PosM;
    gl_Position = vec4<f32>(_e23.x, _e23.y, _e23.z, 1f);
    return;
}


struct Sal {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec4<f32>,
  @location(1) wn: vec3<f32>,
  @location(2) vO: vec3<f32>,
  @location(3) vQ: vec3<f32>,
  @location(4) vS: f32,
  @location(5) vColor: vec3<f32>,
}
struct Ent {
  @builtin(instance_index) ii: u32,
  @location(0) a_position: vec3<f32>,
  @location(1) a_normal: vec3<f32>,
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
  position = v.a_position;
  normal = v.a_normal;
  let ficha = unpack4x8unorm(mesh_functions::get_tag(v.ii));
  color = ficha.rgb * ficha.rgb * 1.5;
  vert_main();
  o.wp = m * vec4<f32>(PosM, 1.0);
  o.wn = mesh_functions::mesh_normal_local_to_world(v.a_normal.xyz, v.ii);
  o.pos = position_world_to_clip(o.wp.xyz);
  o.vO = vO;
  o.vQ = vQ;
  o.vS = vS;
  o.vColor = vColor;
  return o;
}
