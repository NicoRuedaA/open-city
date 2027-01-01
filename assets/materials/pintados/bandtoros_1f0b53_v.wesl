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
var<private> PosM: vec3<f32>;
var<private> modelMatrix: mat4x4<f32>;
var<private> viewMatrix: mat4x4<f32>;
var<private> instanceMatrix: mat4x4<f32>;
var<private> projectionMatrix: mat4x4<f32>;
var<private> PosP: vec4<f32>;
var<private> normalMatrix: mat3x3<f32>;
var<private> cameraPosition: vec3<f32>;
var<private> uTime: f32;
var<private> vMapUv: vec2<f32>;
var<private> position: vec3<f32>;
var<private> normal: vec3<f32>;
var<private> uv: vec2<f32>;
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
    var k: f32;
    var mvPosition: vec4<f32>;

    let _e21 = global.U_DE[4];
    let _e22 = _e21.xyz;
    let _e25 = global.U_DE[5];
    let _e26 = _e25.xyz;
    let _e29 = global.U_DE[6];
    let _e30 = _e29.xyz;
    let _e44 = uv;
    vMapUv = (mat3x3<f32>(vec3<f32>(_e22.x, _e22.y, _e22.z), vec3<f32>(_e26.x, _e26.y, _e26.z), vec3<f32>(_e30.x, _e30.y, _e30.z)) * vec3<f32>(_e44.x, _e44.y, 1f)).xy;
    let _e51 = normal;
    objectNormal = _e51;
    let _e53 = position;
    transformed = _e53;
    {
        let _e56 = position;
        k = clamp(((6.1f - _e56.y) * 0.55f), 0f, 1f);
        let _e65 = transformed;
        let _e66 = uTime;
        let _e69 = position;
        let _e76 = uTime;
        let _e79 = position;
        let _e88 = k;
        transformed = (_e65 + ((vec3<f32>(sin(((_e66 * 1.7f) + (_e69.x * 2f))), 0f, cos(((_e76 * 1.3f) + (_e79.x * 3f)))) * 0.05f) * _e88));
    }
    let _e91 = viewMatrix;
    let _e92 = modelMatrix;
    let _e94 = transformed;
    mvPosition = ((_e91 * _e92) * vec4<f32>(_e94.x, _e94.y, _e94.z, 1f));
    let _e102 = transformed;
    PosM = _e102;
    return;
}

fn main_1() {
    vert_main();
    let _e20 = PosM;
    gl_Position = vec4<f32>(_e20.x, _e20.y, _e20.z, 1f);
    return;
}


struct Sal {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec4<f32>,
  @if(MOTION_VECTOR_PREPASS)
  @location(14) wa: vec4<f32>,
  @location(1) wn: vec3<f32>,
  @location(2) vMapUv: vec2<f32>,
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
  uTime = globals.time;
  position = v.a_position;
  normal = v.a_normal;
  uv = v.a_uv;
  vert_main();
  o.wp = m * vec4<f32>(PosM, 1.0);
  @if(MOTION_VECTOR_PREPASS) { uTime = globals.time - globals.delta_time; vert_main(); o.wa = m * vec4<f32>(PosM, 1.0); }
  o.wn = mesh_functions::mesh_normal_local_to_world(v.a_normal.xyz, v.ii);
  o.pos = position_world_to_clip(o.wp.xyz);
  o.vMapUv = vMapUv;
  return o;
}
