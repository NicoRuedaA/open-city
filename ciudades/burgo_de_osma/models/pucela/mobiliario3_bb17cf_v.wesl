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
var tx_tNoise: texture_2d<f32>;
var<private> PosM: vec3<f32>;
var<private> modelMatrix: mat4x4<f32>;
var<private> viewMatrix: mat4x4<f32>;
var<private> instanceMatrix: mat4x4<f32>;
var<private> projectionMatrix: mat4x4<f32>;
var<private> PosP: vec4<f32>;
var<private> normalMatrix: mat3x3<f32>;
var<private> cameraPosition: vec3<f32>;
var<private> vM: vec2<f32>;
var<private> vP: vec3<f32>;
var<private> vQ: vec3<f32>;
var<private> vH: f32;
var<private> vMapUv: vec2<f32>;
var<private> vColor: vec3<f32>;
var<private> aM: vec2<f32>;
var<private> position: vec3<f32>;
var<private> normal: vec3<f32>;
var<private> uv: vec2<f32>;
var<private> color: vec3<f32>;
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
    var w: vec4<f32>;
    var mvPosition: vec4<f32>;

    let _e28 = global.U_DE[6];
    let _e29 = _e28.xyz;
    let _e32 = global.U_DE[7];
    let _e33 = _e32.xyz;
    let _e36 = global.U_DE[8];
    let _e37 = _e36.xyz;
    let _e51 = uv;
    vMapUv = (mat3x3<f32>(vec3<f32>(_e29.x, _e29.y, _e29.z), vec3<f32>(_e33.x, _e33.y, _e33.z), vec3<f32>(_e37.x, _e37.y, _e37.z)) * vec3<f32>(_e51.x, _e51.y, 1f)).xy;
    let _e58 = color;
    vColor = _e58;
    let _e59 = normal;
    objectNormal = _e59;
    let _e61 = position;
    transformed = _e61;
    let _e63 = aM;
    vM = _e63;
    let _e64 = position;
    vQ = _e64;
    vH = 0.5f;
    {
        let _e66 = transformed;
        w = vec4<f32>(_e66.x, _e66.y, _e66.z, 1f);
        let _e73 = instanceMatrix;
        let _e74 = w;
        w = (_e73 * _e74);
        let _e76 = modelMatrix;
        let _e77 = w;
        vP = (_e76 * _e77).xyz;
    }
    let _e80 = viewMatrix;
    let _e81 = modelMatrix;
    let _e83 = transformed;
    mvPosition = ((_e80 * _e81) * vec4<f32>(_e83.x, _e83.y, _e83.z, 1f));
    let _e91 = transformed;
    PosM = _e91;
    return;
}

fn main_1() {
    vert_main();
    let _e27 = PosM;
    gl_Position = vec4<f32>(_e27.x, _e27.y, _e27.z, 1f);
    return;
}


struct Sal {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec4<f32>,
  @location(1) wn: vec3<f32>,
  @location(2) vM: vec2<f32>,
  @location(3) vP: vec3<f32>,
  @location(4) vQ: vec3<f32>,
  @location(5) vH: f32,
  @location(6) vMapUv: vec2<f32>,
  @location(7) vColor: vec3<f32>,
}
struct Ent {
  @builtin(instance_index) ii: u32,
  @location(0) a_aM: vec2<f32>,
  @location(1) a_position: vec3<f32>,
  @location(2) a_normal: vec3<f32>,
  @location(3) a_uv: vec2<f32>,
  @location(4) a_color: vec4<f32>,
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
  aM = v.a_aM;
  position = v.a_position;
  normal = v.a_normal;
  uv = v.a_uv;
  color = v.a_color.xyz;
  vert_main();
  o.wp = m * vec4<f32>(PosM, 1.0);
  o.wn = mesh_functions::mesh_normal_local_to_world(v.a_normal.xyz, v.ii);
  o.pos = position_world_to_clip(o.wp.xyz);
  o.vM = vM;
  o.vP = vP;
  o.vQ = vQ;
  o.vH = vH;
  o.vMapUv = vMapUv;
  o.vColor = vColor;
  return o;
}
