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
var tx_map: texture_2d<f32>;
@group(3) @binding(5) 
var tx_tTono: texture_2d<f32>;
@group(3) @binding(6) 
var tx_tNoise: texture_2d<f32>;
@group(3) @binding(7) 
var tx_tHave: texture_2d<f32>;
@group(3) @binding(8) 
var tx_tCaI: texture_2d<f32>;
@group(3) @binding(9) 
var tx_tCaS: texture_2d<f32>;
@group(3) @binding(10) 
var tx_tCamC: texture_2d<f32>;
@group(3) @binding(11) 
var tx_tCamM: texture_2d<f32>;
@group(3) @binding(12) 
var tx_tRoca: texture_2d<f32>;
@group(3) @binding(13) 
var tx_tCanto: texture_2d<f32>;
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
var<private> vTo: f32;
var<private> vW: vec3<f32>;
var<private> vN: vec3<f32>;
var<private> vMapUv: vec2<f32>;
var<private> position: vec3<f32>;
var<private> normal: vec3<f32>;
var<private> uv: vec2<f32>;
var<private> gl_Position: vec4<f32>;

fn pow2_(x: f32) -> f32 {
    var x_1: f32;

    x_1 = x;
    let _e20 = x_1;
    let _e21 = x_1;
    return (_e20 * _e21);
}

fn inverseTransformDirection(dir: vec3<f32>, m: mat4x4<f32>) -> vec3<f32> {
    var dir_1: vec3<f32>;
    var m_1: mat4x4<f32>;

    dir_1 = dir;
    m_1 = m;
    let _e22 = dir_1;
    let _e28 = m_1;
    return normalize((vec4<f32>(_e22.x, _e22.y, _e22.z, 0f) * _e28).xyz);
}

fn vert_main() {
    var objectNormal: vec3<f32>;
    var transformed: vec3<f32>;
    var mvPosition: vec4<f32>;

    let _e34 = global.U_DE[7];
    let _e35 = _e34.xyz;
    let _e38 = global.U_DE[8];
    let _e39 = _e38.xyz;
    let _e42 = global.U_DE[9];
    let _e43 = _e42.xyz;
    let _e57 = uv;
    vMapUv = (mat3x3<f32>(vec3<f32>(_e35.x, _e35.y, _e35.z), vec3<f32>(_e39.x, _e39.y, _e39.z), vec3<f32>(_e43.x, _e43.y, _e43.z)) * vec3<f32>(_e57.x, _e57.y, 1f)).xy;
    let _e64 = normal;
    objectNormal = _e64;
    let _e66 = position;
    transformed = _e66;
    let _e68 = modelMatrix;
    let _e69 = transformed;
    vW = (_e68 * vec4<f32>(_e69.x, _e69.y, _e69.z, 1f)).xyz;
    let _e77 = normal;
    vN = _e77;
    let _e78 = vW;
    let _e82 = global.U_DE[4];
    let _e88 = global.U_DE[4];
    let _e96 = global.U_DE[4];
    let _e104 = textureSampleLevel(tx_tTono, SC, (((_e78.xz - _e82.xy) * _e88.zw) + ((vec2(0.5f) * _e96.zw) * 4f)), 0f);
    vTo = (_e104.x * 2.55f);
    let _e108 = viewMatrix;
    let _e109 = modelMatrix;
    let _e111 = transformed;
    mvPosition = ((_e108 * _e109) * vec4<f32>(_e111.x, _e111.y, _e111.z, 1f));
    let _e119 = transformed;
    PosM = _e119;
    return;
}

fn main_1() {
    vert_main();
    let _e33 = PosM;
    gl_Position = vec4<f32>(_e33.x, _e33.y, _e33.z, 1f);
    return;
}


struct Sal {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec4<f32>,
  @location(1) wn: vec3<f32>,
  @location(2) vTo: f32,
  @location(3) vW: vec3<f32>,
  @location(4) vN: vec3<f32>,
  @location(5) vMapUv: vec2<f32>,
}
struct Ent {
  @builtin(instance_index) ii: u32,
  @location(0) a_position: vec3<f32>,
  @location(1) a_normal: vec3<f32>,
  @location(2) a_uv: vec2<f32>,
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
  position = v.a_position;
  normal = v.a_normal;
  uv = v.a_uv;
  vert_main();
  o.wp = m * vec4<f32>(PosM, 1.0);
  o.wn = mesh_functions::mesh_normal_local_to_world(v.a_normal.xyz, v.ii);
  o.pos = position_world_to_clip(o.wp.xyz);
  o.vTo = vTo;
  o.vW = vW;
  o.vN = vN;
  o.vMapUv = vMapUv;
  return o;
}
