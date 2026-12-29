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
var tx_tRo: texture_2d<f32>;
@group(3) @binding(18) 
var tx_tInt: texture_2d_array<f32>;
@group(3) @binding(19) 
var tx_tCol: texture_2d_array<f32>;
@group(3) @binding(20) 
var tx_tNrm: texture_2d_array<f32>;
@group(3) @binding(21) 
var tx_bCol: texture_2d_array<f32>;
@group(3) @binding(22) 
var tx_bNrm: texture_2d_array<f32>;
var<private> PosM: vec3<f32>;
var<private> modelMatrix: mat4x4<f32>;
var<private> viewMatrix: mat4x4<f32>;
var<private> instanceMatrix: mat4x4<f32>;
var<private> projectionMatrix: mat4x4<f32>;
var<private> PosP: vec4<f32>;
var<private> normalMatrix: mat3x3<f32>;
var<private> cameraPosition: vec3<f32>;
var<private> vM: f32;
var<private> vU: vec2<f32>;
var<private> vP: vec3<f32>;
var<private> vT: vec3<f32>;
var<private> vB: vec3<f32>;
var<private> vH: f32;
var<private> vColor: vec3<f32>;
var<private> mt: f32;
var<private> position: vec3<f32>;
var<private> normal: vec3<f32>;
var<private> uv: vec2<f32>;
var<private> color: vec3<f32>;
var<private> gl_Position: vec4<f32>;

fn pow2_(x: f32) -> f32 {
    var x_1: f32;

    x_1 = x;
    let _e14 = x_1;
    let _e15 = x_1;
    return (_e14 * _e15);
}

fn inverseTransformDirection(dir: vec3<f32>, m: mat4x4<f32>) -> vec3<f32> {
    var dir_1: vec3<f32>;
    var m_1: mat4x4<f32>;

    dir_1 = dir;
    m_1 = m;
    let _e16 = dir_1;
    let _e22 = m_1;
    return normalize((vec4<f32>(_e16.x, _e16.y, _e16.z, 0f) * _e22).xyz);
}

fn vert_main() {
    var objectNormal: vec3<f32>;
    var transformed: vec3<f32>;
    var local: vec3<f32>;
    var tt: vec3<f32>;
    var mvPosition: vec4<f32>;

    let _e31 = color;
    vColor = _e31;
    let _e32 = normal;
    objectNormal = _e32;
    let _e34 = position;
    transformed = _e34;
    let _e36 = uv;
    vU = _e36;
    let _e37 = mt;
    vM = _e37;
    let _e38 = normal;
    vH = abs(_e38.y);
    let _e41 = position;
    vP = _e41;
    let _e42 = normal;
    if (abs(_e42.y) > 0.98f) {
        local = vec3<f32>(1f, 0f, 0f);
    } else {
        let _e55 = normal;
        local = normalize(cross(vec3<f32>(0f, 1f, 0f), _e55));
    }
    let _e59 = local;
    tt = _e59;
    let _e61 = normalMatrix;
    let _e62 = tt;
    vT = (_e61 * _e62);
    let _e64 = normalMatrix;
    let _e65 = normal;
    let _e66 = tt;
    vB = (_e64 * cross(_e65, _e66));
    let _e69 = viewMatrix;
    let _e70 = modelMatrix;
    let _e72 = transformed;
    mvPosition = ((_e69 * _e70) * vec4<f32>(_e72.x, _e72.y, _e72.z, 1f));
    let _e80 = transformed;
    PosM = _e80;
    return;
}

fn main_1() {
    vert_main();
    let _e32 = PosM;
    gl_Position = vec4<f32>(_e32.x, _e32.y, _e32.z, 1f);
    return;
}


struct Sal {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec4<f32>,
  @location(1) wn: vec3<f32>,
  @location(2) @interpolate(flat) vM: f32,
  @location(3) vU: vec2<f32>,
  @location(4) vP: vec3<f32>,
  @location(5) vT: vec3<f32>,
  @location(6) vB: vec3<f32>,
  @location(7) vH: f32,
  @location(8) vColor: vec3<f32>,
}
struct Ent {
  @builtin(instance_index) ii: u32,
  @location(0) a_mt: f32,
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
  modelMatrix = mp;
  instanceMatrix = uno;
  viewMatrix = vp;
  projectionMatrix = view.clip_from_view;
  normalMatrix = mat3x3<f32>(vp[0].xyz, vp[1].xyz, vp[2].xyz) * mat3x3<f32>(mp[0].xyz, mp[1].xyz, mp[2].xyz);
  cameraPosition = (view.world_position - mudanza);
  mt = v.a_mt;
  position = v.a_position;
  normal = v.a_normal;
  uv = v.a_uv;
  color = v.a_color.xyz;
  vert_main();
  o.wp = m * vec4<f32>(PosM, 1.0);
  o.wn = mesh_functions::mesh_normal_local_to_world(v.a_normal.xyz, v.ii);
  o.pos = position_world_to_clip(o.wp.xyz);
  o.vM = vM;
  o.vU = vU;
  o.vP = vP;
  o.vT = vT;
  o.vB = vB;
  o.vH = vH;
  o.vColor = vColor;
  return o;
}
