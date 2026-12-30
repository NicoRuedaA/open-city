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
var tx_emissiveMap: texture_2d<f32>;
var<private> PosM: vec3<f32>;
var<private> modelMatrix: mat4x4<f32>;
var<private> viewMatrix: mat4x4<f32>;
var<private> instanceMatrix: mat4x4<f32>;
var<private> projectionMatrix: mat4x4<f32>;
var<private> PosP: vec4<f32>;
var<private> normalMatrix: mat3x3<f32>;
var<private> cameraPosition: vec3<f32>;
var<private> vMapUv: vec2<f32>;
var<private> vEmissiveMapUv: vec2<f32>;
var<private> position: vec3<f32>;
var<private> normal: vec3<f32>;
var<private> uv: vec2<f32>;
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
    var transformed: vec3<f32>;
    var mvPosition: vec4<f32>;

    let _e22 = global.U_DE[4];
    let _e23 = _e22.xyz;
    let _e26 = global.U_DE[5];
    let _e27 = _e26.xyz;
    let _e30 = global.U_DE[6];
    let _e31 = _e30.xyz;
    let _e45 = uv;
    vMapUv = (mat3x3<f32>(vec3<f32>(_e23.x, _e23.y, _e23.z), vec3<f32>(_e27.x, _e27.y, _e27.z), vec3<f32>(_e31.x, _e31.y, _e31.z)) * vec3<f32>(_e45.x, _e45.y, 1f)).xy;
    let _e54 = global.U_DE[4];
    let _e55 = _e54.xyz;
    let _e58 = global.U_DE[5];
    let _e59 = _e58.xyz;
    let _e62 = global.U_DE[6];
    let _e63 = _e62.xyz;
    let _e77 = uv;
    vEmissiveMapUv = (mat3x3<f32>(vec3<f32>(_e55.x, _e55.y, _e55.z), vec3<f32>(_e59.x, _e59.y, _e59.z), vec3<f32>(_e63.x, _e63.y, _e63.z)) * vec3<f32>(_e77.x, _e77.y, 1f)).xy;
    let _e84 = normal;
    objectNormal = _e84;
    let _e86 = position;
    transformed = _e86;
    let _e88 = viewMatrix;
    let _e89 = modelMatrix;
    let _e91 = transformed;
    mvPosition = ((_e88 * _e89) * vec4<f32>(_e91.x, _e91.y, _e91.z, 1f));
    let _e99 = transformed;
    PosM = _e99;
    return;
}

fn main_1() {
    vert_main();
    let _e21 = PosM;
    gl_Position = vec4<f32>(_e21.x, _e21.y, _e21.z, 1f);
    return;
}


struct Sal {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec4<f32>,
  @location(1) wn: vec3<f32>,
  @location(2) vMapUv: vec2<f32>,
  @location(3) vEmissiveMapUv: vec2<f32>,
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
  o.vMapUv = vMapUv;
  o.vEmissiveMapUv = vEmissiveMapUv;
  return o;
}
