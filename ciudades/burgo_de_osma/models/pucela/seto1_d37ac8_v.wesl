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
var tx_tSc: texture_2d<f32>;
@group(3) @binding(5) 
var tx_tSn: texture_2d<f32>;
var<private> PosM: vec3<f32>;
var<private> modelMatrix: mat4x4<f32>;
var<private> viewMatrix: mat4x4<f32>;
var<private> instanceMatrix: mat4x4<f32>;
var<private> projectionMatrix: mat4x4<f32>;
var<private> PosP: vec4<f32>;
var<private> normalMatrix: mat3x3<f32>;
var<private> cameraPosition: vec3<f32>;
var<private> uv: vec2<f32>;
var<private> vP: vec3<f32>;
var<private> vNo: vec3<f32>;
var<private> vK: vec3<f32>;
var<private> aK: vec2<f32>;
var<private> position: vec3<f32>;
var<private> normal: vec3<f32>;
var<private> gl_Position: vec4<f32>;

fn pow2_(x: f32) -> f32 {
    var x_1: f32;

    x_1 = x;
    let _e10 = x_1;
    let _e11 = x_1;
    return (_e10 * _e11);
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

fn vert_main() {
    var objectNormal: vec3<f32>;
    var es: vec3<f32>;
    var transformed: vec3<f32>;
    var mvPosition: vec4<f32>;

    let _e22 = normal;
    objectNormal = _e22;
    let _e26 = instanceMatrix[0];
    let _e31 = instanceMatrix[1];
    let _e36 = instanceMatrix[2];
    es = vec3<f32>(length(_e26.xyz), length(_e31.xyz), length(_e36.xyz));
    let _e41 = position;
    let _e42 = normal;
    let _e43 = aK;
    let _e46 = es;
    let _e51 = position;
    let _e55 = position;
    transformed = ((_e41 + ((_e42 * _e43.y) / _e46)) + vec3<f32>(0f, 0f, (_e51.z * (0.08f - (0.1f * _e55.y)))));
    let _e63 = instanceMatrix;
    let _e64 = transformed;
    vP = (_e63 * vec4<f32>(_e64.x, _e64.y, _e64.z, 1f)).xyz;
    let _e72 = normal;
    vNo = _e72;
    let _e73 = aK;
    let _e75 = position;
    let _e77 = aK;
    vK = vec3<f32>(_e73.x, _e75.y, _e77.y);
    let _e80 = vP;
    let _e83 = instanceMatrix[0];
    let _e87 = vP;
    let _e89 = vP;
    let _e92 = instanceMatrix[2];
    vP = vec3<f32>(dot(_e80, normalize(_e83.xyz)), _e87.y, dot(_e89, normalize(_e92.xyz)));
    let _e97 = viewMatrix;
    let _e98 = modelMatrix;
    let _e100 = transformed;
    mvPosition = ((_e97 * _e98) * vec4<f32>(_e100.x, _e100.y, _e100.z, 1f));
    let _e108 = transformed;
    PosM = _e108;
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
  @location(2) vP: vec3<f32>,
  @location(3) vNo: vec3<f32>,
  @location(4) vK: vec3<f32>,
}
struct Ent {
  @builtin(instance_index) ii: u32,
  @location(0) a_aK: vec2<f32>,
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
  modelMatrix = uno;
  instanceMatrix = mp;
  viewMatrix = vp;
  projectionMatrix = view.clip_from_view;
  normalMatrix = mat3x3<f32>(vp[0].xyz, vp[1].xyz, vp[2].xyz);
  cameraPosition = (view.world_position - mudanza);
  aK = v.a_aK;
  position = v.a_position;
  normal = v.a_normal;
  vert_main();
  o.wp = m * vec4<f32>(PosM, 1.0);
  o.wn = mesh_functions::mesh_normal_local_to_world(v.a_normal.xyz, v.ii);
  o.pos = position_world_to_clip(o.wp.xyz);
  o.vP = vP;
  o.vNo = vNo;
  o.vK = vK;
  return o;
}
