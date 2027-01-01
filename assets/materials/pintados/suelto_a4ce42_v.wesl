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
var<private> PosM: vec3<f32>;
var<private> modelMatrix: mat4x4<f32>;
var<private> viewMatrix: mat4x4<f32>;
var<private> instanceMatrix: mat4x4<f32>;
var<private> projectionMatrix: mat4x4<f32>;
var<private> PosP: vec4<f32>;
var<private> normalMatrix: mat3x3<f32>;
var<private> cameraPosition: vec3<f32>;
var<private> uTime: f32;
var<private> u: vec2<f32>;
var<private> s: f32;
var<private> position: vec3<f32>;
var<private> normal: vec3<f32>;
var<private> uv: vec2<f32>;
var<private> gl_Position: vec4<f32>;

fn pow2_(x: f32) -> f32 {
    var x_1: f32;

    x_1 = x;
    let _e8 = x_1;
    let _e9 = x_1;
    return (_e8 * _e9);
}

fn inverseTransformDirection(dir: vec3<f32>, m: mat4x4<f32>) -> vec3<f32> {
    var dir_1: vec3<f32>;
    var m_1: mat4x4<f32>;

    dir_1 = dir;
    m_1 = m;
    let _e10 = dir_1;
    let _e16 = m_1;
    return normalize((vec4<f32>(_e10.x, _e10.y, _e10.z, 0f) * _e16).xyz);
}

fn vert_main() {
    var p: vec3<f32>;

    let _e19 = uv;
    u = _e19;
    let _e20 = position;
    s = fract((sin(dot(floor((_e20.xz * 2f)), vec2<f32>(12.9f, 78.2f))) * 43758.5f));
    let _e33 = position;
    let _e34 = normal;
    let _e37 = uv;
    let _e40 = uv;
    let _e47 = uTime;
    let _e50 = position;
    let _e59 = uTime;
    let _e62 = position;
    let _e70 = uv;
    p = ((_e33 + (_e34 * (0.012f + ((0.05f * _e37.x) * _e40.x)))) + (vec3<f32>((0.03f * sin(((_e47 * 5f) + (_e50.x * 3f)))), 0f, (0.03f * cos(((_e59 * 4f) + (_e62.z * 3f))))) * _e70.x));
    let _e75 = projectionMatrix;
    let _e76 = viewMatrix;
    let _e77 = modelMatrix;
    let _e80 = p;
    PosP = ((_e75 * (_e76 * _e77)) * vec4<f32>(_e80.x, _e80.y, _e80.z, 1f));
    let _e87 = position;
    PosM = _e87;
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
  @location(2) u: vec2<f32>,
  @location(3) s: f32,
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
  o.pos = PosP;
  o.u = u;
  o.s = s;
  return o;
}
