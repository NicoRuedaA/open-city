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
@group(3) @binding(18) 
var tx_tCol: texture_2d_array<f32>;
@group(3) @binding(19) 
var tx_tNrm: texture_2d_array<f32>;
@group(3) @binding(20) 
var tx_bCol: texture_2d_array<f32>;
@group(3) @binding(21) 
var tx_bNrm: texture_2d_array<f32>;
var<private> PosM: vec3<f32>;
var<private> modelMatrix: mat4x4<f32>;
var<private> viewMatrix: mat4x4<f32>;
var<private> instanceMatrix: mat4x4<f32>;
var<private> projectionMatrix: mat4x4<f32>;
var<private> PosP: vec4<f32>;
var<private> normalMatrix: mat3x3<f32>;
var<private> cameraPosition: vec3<f32>;
var<private> vU: vec2<f32>;
var<private> vP: vec3<f32>;
var<private> vT: vec3<f32>;
var<private> vB: vec3<f32>;
var<private> vW: vec3<f32>;
var<private> vK: vec3<f32>;
var<private> vH: f32;
var<private> vColor: vec3<f32>;
var<private> position: vec3<f32>;
var<private> normal: vec3<f32>;
var<private> uv: vec2<f32>;
var<private> color: vec3<f32>;
var<private> gl_Position: vec4<f32>;

fn pow2_(x: f32) -> f32 {
    var x_1: f32;

    x_1 = x;
    let _e13 = x_1;
    let _e14 = x_1;
    return (_e13 * _e14);
}

fn inverseTransformDirection(dir: vec3<f32>, m: mat4x4<f32>) -> vec3<f32> {
    var dir_1: vec3<f32>;
    var m_1: mat4x4<f32>;

    dir_1 = dir;
    m_1 = m;
    let _e15 = dir_1;
    let _e21 = m_1;
    return normalize((vec4<f32>(_e15.x, _e15.y, _e15.z, 0f) * _e21).xyz);
}

fn vert_main() {
    var objectNormal: vec3<f32>;
    var transformed: vec3<f32>;
    var local: vec3<f32>;
    var tt: vec3<f32>;
    var mvPosition: vec4<f32>;

    let _e30 = color;
    vColor = _e30;
    let _e31 = normal;
    objectNormal = _e31;
    let _e33 = position;
    transformed = _e33;
    let _e35 = uv;
    vU = _e35;
    let _e36 = normal;
    vH = abs(_e36.y);
    let _e39 = position;
    vP = _e39;
    let _e40 = modelMatrix;
    let _e41 = position;
    vW = (_e40 * vec4<f32>(_e41.x, _e41.y, _e41.z, 1f)).xyz;
    let _e49 = modelMatrix;
    let _e59 = normal;
    vK = (mat3x3<f32>(_e49[0].xyz, _e49[1].xyz, _e49[2].xyz) * _e59);
    let _e61 = normal;
    if (abs(_e61.y) > 0.98f) {
        local = vec3<f32>(1f, 0f, 0f);
    } else {
        let _e74 = normal;
        local = normalize(cross(vec3<f32>(0f, 1f, 0f), _e74));
    }
    let _e78 = local;
    tt = _e78;
    let _e80 = normalMatrix;
    let _e81 = tt;
    vT = (_e80 * _e81);
    let _e83 = normalMatrix;
    let _e84 = normal;
    let _e85 = tt;
    vB = (_e83 * cross(_e84, _e85));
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
    let _e31 = PosM;
    gl_Position = vec4<f32>(_e31.x, _e31.y, _e31.z, 1f);
    return;
}


struct Sal {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec4<f32>,
  @location(1) wn: vec3<f32>,
  @location(2) vU: vec2<f32>,
  @location(3) vP: vec3<f32>,
  @location(4) vT: vec3<f32>,
  @location(5) vB: vec3<f32>,
  @location(6) vW: vec3<f32>,
  @location(7) vK: vec3<f32>,
  @location(8) vH: f32,
  @location(9) vColor: vec3<f32>,
}
struct Ent {
  @builtin(instance_index) ii: u32,
  @location(0) a_position: vec3<f32>,
  @location(1) a_normal: vec3<f32>,
  @location(2) a_uv: vec2<f32>,
  @location(3) a_color: vec4<f32>,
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
  color = v.a_color.xyz;
  vert_main();
  o.wp = m * vec4<f32>(PosM, 1.0);
  o.wn = mesh_functions::mesh_normal_local_to_world(v.a_normal.xyz, v.ii);
  o.pos = position_world_to_clip(o.wp.xyz);
  o.vU = vU;
  o.vP = vP;
  o.vT = vT;
  o.vB = vB;
  o.vW = vW;
  o.vK = vK;
  o.vH = vH;
  o.vColor = vColor;
  return o;
}
