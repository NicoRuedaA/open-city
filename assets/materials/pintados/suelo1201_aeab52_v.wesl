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
var tx_tBal: texture_2d<f32>;
@group(3) @binding(11) 
var tx_tBaN: texture_2d<f32>;
@group(3) @binding(12) 
var tx_tCamC: texture_2d<f32>;
@group(3) @binding(13) 
var tx_tCamM: texture_2d<f32>;
@group(3) @binding(14) 
var tx_tRoca: texture_2d<f32>;
@group(3) @binding(15) 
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
var<private> vD: vec3<f32>;
var<private> vK: f32;
var<private> vR: vec2<f32>;
var<private> vMapUv: vec2<f32>;
var<private> aD: vec4<f32>;
var<private> aR: vec3<f32>;
var<private> position: vec3<f32>;
var<private> normal: vec3<f32>;
var<private> uv: vec2<f32>;
var<private> gl_Position: vec4<f32>;

fn pow2_(x: f32) -> f32 {
    var x_1: f32;

    x_1 = x;
    let _e22 = x_1;
    let _e23 = x_1;
    return (_e22 * _e23);
}

fn inverseTransformDirection(dir: vec3<f32>, m: mat4x4<f32>) -> vec3<f32> {
    var dir_1: vec3<f32>;
    var m_1: mat4x4<f32>;

    dir_1 = dir;
    m_1 = m;
    let _e24 = dir_1;
    let _e30 = m_1;
    return normalize((vec4<f32>(_e24.x, _e24.y, _e24.z, 0f) * _e30).xyz);
}

fn vert_main() {
    var objectNormal: vec3<f32>;
    var transformed: vec3<f32>;
    var mvPosition: vec4<f32>;

    let _e41 = global.U_DE[7];
    let _e42 = _e41.xyz;
    let _e45 = global.U_DE[8];
    let _e46 = _e45.xyz;
    let _e49 = global.U_DE[9];
    let _e50 = _e49.xyz;
    let _e64 = uv;
    vMapUv = (mat3x3<f32>(vec3<f32>(_e42.x, _e42.y, _e42.z), vec3<f32>(_e46.x, _e46.y, _e46.z), vec3<f32>(_e50.x, _e50.y, _e50.z)) * vec3<f32>(_e64.x, _e64.y, 1f)).xy;
    let _e71 = normal;
    objectNormal = _e71;
    let _e73 = position;
    transformed = _e73;
    let _e75 = modelMatrix;
    let _e76 = transformed;
    vW = (_e75 * vec4<f32>(_e76.x, _e76.y, _e76.z, 1f)).xyz;
    let _e84 = normal;
    vN = _e84;
    let _e85 = vW;
    let _e89 = global.U_DE[4];
    let _e95 = global.U_DE[4];
    let _e103 = global.U_DE[4];
    let _e111 = textureSampleLevel(tx_tTono, SC, (((_e85.xz - _e89.xy) * _e95.zw) + ((vec2(0.5f) * _e103.zw) * 4f)), 0f);
    vTo = (_e111.x * 2.55f);
    let _e115 = aD;
    vD = _e115.xyz;
    let _e117 = aR;
    vR = _e117.xy;
    let _e119 = aR;
    vK = _e119.z;
    let _e121 = viewMatrix;
    let _e122 = modelMatrix;
    let _e124 = transformed;
    mvPosition = ((_e121 * _e122) * vec4<f32>(_e124.x, _e124.y, _e124.z, 1f));
    let _e132 = transformed;
    PosM = _e132;
    return;
}

fn main_1() {
    vert_main();
    let _e40 = PosM;
    gl_Position = vec4<f32>(_e40.x, _e40.y, _e40.z, 1f);
    return;
}


struct Sal {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec4<f32>,
  @location(1) wn: vec3<f32>,
  @location(2) vTo: f32,
  @location(3) vW: vec3<f32>,
  @location(4) vN: vec3<f32>,
  @location(5) vD: vec3<f32>,
  @location(6) vK: f32,
  @location(7) @interpolate(flat) vR: vec2<f32>,
  @location(8) vMapUv: vec2<f32>,
}
struct Ent {
  @builtin(instance_index) ii: u32,
  @location(0) a_aD: vec4<f32>,
  @location(1) a_aR: vec3<f32>,
  @location(2) a_position: vec3<f32>,
  @location(3) a_normal: vec3<f32>,
  @location(4) a_uv: vec2<f32>,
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
  aD = v.a_aD;
  aR = v.a_aR;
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
  o.vD = vD;
  o.vK = vK;
  o.vR = vR;
  o.vMapUv = vMapUv;
  return o;
}
