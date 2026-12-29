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
var tx_tCamC: texture_2d<f32>;
@group(3) @binding(9) 
var tx_tCamM: texture_2d<f32>;
@group(3) @binding(10) 
var tx_tRoca: texture_2d<f32>;
@group(3) @binding(11) 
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
    let _e18 = x_1;
    let _e19 = x_1;
    return (_e18 * _e19);
}

fn inverseTransformDirection(dir: vec3<f32>, m: mat4x4<f32>) -> vec3<f32> {
    var dir_1: vec3<f32>;
    var m_1: mat4x4<f32>;

    dir_1 = dir;
    m_1 = m;
    let _e20 = dir_1;
    let _e26 = m_1;
    return normalize((vec4<f32>(_e20.x, _e20.y, _e20.z, 0f) * _e26).xyz);
}

fn vert_main() {
    var objectNormal: vec3<f32>;
    var transformed: vec3<f32>;
    var mvPosition: vec4<f32>;

    let _e32 = global.U_DE[7];
    let _e33 = _e32.xyz;
    let _e36 = global.U_DE[8];
    let _e37 = _e36.xyz;
    let _e40 = global.U_DE[9];
    let _e41 = _e40.xyz;
    let _e55 = uv;
    vMapUv = (mat3x3<f32>(vec3<f32>(_e33.x, _e33.y, _e33.z), vec3<f32>(_e37.x, _e37.y, _e37.z), vec3<f32>(_e41.x, _e41.y, _e41.z)) * vec3<f32>(_e55.x, _e55.y, 1f)).xy;
    let _e62 = normal;
    objectNormal = _e62;
    let _e64 = position;
    transformed = _e64;
    let _e66 = modelMatrix;
    let _e67 = transformed;
    vW = (_e66 * vec4<f32>(_e67.x, _e67.y, _e67.z, 1f)).xyz;
    let _e75 = normal;
    vN = _e75;
    let _e76 = vW;
    let _e80 = global.U_DE[4];
    let _e86 = global.U_DE[4];
    let _e94 = global.U_DE[4];
    let _e102 = textureSampleLevel(tx_tTono, SC, (((_e76.xz - _e80.xy) * _e86.zw) + ((vec2(0.5f) * _e94.zw) * 4f)), 0f);
    vTo = (_e102.x * 2.55f);
    let _e106 = viewMatrix;
    let _e107 = modelMatrix;
    let _e109 = transformed;
    mvPosition = ((_e106 * _e107) * vec4<f32>(_e109.x, _e109.y, _e109.z, 1f));
    let _e117 = transformed;
    PosM = _e117;
    return;
}

fn main_1() {
    vert_main();
    let _e31 = PosM;
    gl_Position = vec4<f32>(_e31.x, _e31.y, _e31.z, 1f);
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
