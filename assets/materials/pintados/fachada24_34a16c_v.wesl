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
@group(3) @binding(7) 
var tx_tMur: texture_2d<f32>;
@group(3) @binding(18) 
var tx_tCol: texture_2d_array<f32>;
@group(3) @binding(19) 
var tx_tNrm: texture_2d_array<f32>;
@group(3) @binding(20) 
var tx_tInt: texture_2d_array<f32>;
var<private> PosM: vec3<f32>;
var<private> modelMatrix: mat4x4<f32>;
var<private> viewMatrix: mat4x4<f32>;
var<private> instanceMatrix: mat4x4<f32>;
var<private> projectionMatrix: mat4x4<f32>;
var<private> PosP: vec4<f32>;
var<private> normalMatrix: mat3x3<f32>;
var<private> cameraPosition: vec3<f32>;
var<private> vM: vec2<f32>;
var<private> vW: vec3<f32>;
var<private> vNw: vec3<f32>;
var<private> vA: vec4<f32>;
var<private> vB: vec4<f32>;
var<private> vC: vec4<f32>;
var<private> vD: vec4<f32>;
var<private> vE: vec4<f32>;
var<private> vDim: vec2<f32>;
var<private> aA: vec4<f32>;
var<private> aB: vec4<f32>;
var<private> aC: vec4<f32>;
var<private> aD: vec4<f32>;
var<private> aE: vec4<f32>;
var<private> aDim: vec2<f32>;
var<private> position: vec3<f32>;
var<private> normal: vec3<f32>;
var<private> uv: vec2<f32>;
var<private> gl_Position: vec4<f32>;

fn pow2_(x: f32) -> f32 {
    var x_1: f32;

    x_1 = x;
    let _e15 = x_1;
    let _e16 = x_1;
    return (_e15 * _e16);
}

fn inverseTransformDirection(dir: vec3<f32>, m: mat4x4<f32>) -> vec3<f32> {
    var dir_1: vec3<f32>;
    var m_1: mat4x4<f32>;

    dir_1 = dir;
    m_1 = m;
    let _e17 = dir_1;
    let _e23 = m_1;
    return normalize((vec4<f32>(_e17.x, _e17.y, _e17.z, 0f) * _e23).xyz);
}

fn vert_main() {
    var objectNormal: vec3<f32>;
    var transformed: vec3<f32>;
    var mvPosition: vec4<f32>;

    let _e38 = normal;
    objectNormal = _e38;
    let _e40 = position;
    transformed = _e40;
    let _e42 = uv;
    vM = _e42;
    let _e43 = aA;
    vA = _e43;
    let _e44 = aB;
    vB = _e44;
    let _e45 = aC;
    vC = _e45;
    let _e46 = aD;
    vD = _e46;
    let _e47 = aE;
    vE = _e47;
    let _e48 = aDim;
    vDim = _e48;
    let _e49 = modelMatrix;
    let _e50 = transformed;
    vW = (_e49 * vec4<f32>(_e50.x, _e50.y, _e50.z, 1f)).xyz;
    let _e58 = normal;
    vNw = normalize(_e58);
    let _e60 = viewMatrix;
    let _e61 = modelMatrix;
    let _e63 = transformed;
    mvPosition = ((_e60 * _e61) * vec4<f32>(_e63.x, _e63.y, _e63.z, 1f));
    let _e71 = transformed;
    PosM = _e71;
    return;
}

fn main_1() {
    vert_main();
    let _e39 = PosM;
    gl_Position = vec4<f32>(_e39.x, _e39.y, _e39.z, 1f);
    return;
}


struct Sal {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec4<f32>,
  @location(1) wn: vec3<f32>,
  @location(2) vM: vec2<f32>,
  @location(3) vW: vec3<f32>,
  @location(4) @interpolate(flat) vNw: vec3<f32>,
  @location(5) @interpolate(flat) vA: vec4<f32>,
  @location(6) @interpolate(flat) vB: vec4<f32>,
  @location(7) @interpolate(flat) vC: vec4<f32>,
  @location(8) @interpolate(flat) vD: vec4<f32>,
  @location(9) @interpolate(flat) vE: vec4<f32>,
  @location(10) @interpolate(flat) vDim: vec2<f32>,
}
struct Ent {
  @builtin(instance_index) ii: u32,
  @location(0) a_aA: vec4<u32>,
  @location(1) a_aB: vec4<u32>,
  @location(2) a_aC: vec4<u32>,
  @location(3) a_aD: vec4<u32>,
  @location(4) a_aE: vec4<u32>,
  @location(5) a_aDim: vec2<f32>,
  @location(6) a_position: vec3<f32>,
  @location(7) a_normal: vec3<f32>,
  @location(8) a_uv: vec2<f32>,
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
  aA = vec4<f32>(v.a_aA);
  aB = vec4<f32>(v.a_aB);
  aC = vec4<f32>(v.a_aC);
  aD = vec4<f32>(v.a_aD);
  aE = vec4<f32>(v.a_aE);
  aDim = v.a_aDim;
  position = v.a_position;
  normal = v.a_normal;
  uv = v.a_uv;
  vert_main();
  o.wp = m * vec4<f32>(PosM, 1.0);
  o.wn = mesh_functions::mesh_normal_local_to_world(v.a_normal.xyz, v.ii);
  o.pos = position_world_to_clip(o.wp.xyz);
  o.vM = vM;
  o.vW = vW;
  o.vNw = vNw;
  o.vA = vA;
  o.vB = vB;
  o.vC = vC;
  o.vD = vD;
  o.vE = vE;
  o.vDim = vDim;
  return o;
}
