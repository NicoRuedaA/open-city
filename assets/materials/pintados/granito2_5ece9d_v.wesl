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
var<private> vW: vec3<f32>;
var<private> vS: vec2<f32>;
var<private> vNw: vec3<f32>;
var<private> position: vec3<f32>;
var<private> normal: vec3<f32>;
var<private> uv: vec2<f32>;
var<private> gl_Position: vec4<f32>;

fn pow2_(x: f32) -> f32 {
    var x_1: f32;

    x_1 = x;
    let _e11 = x_1;
    let _e12 = x_1;
    return (_e11 * _e12);
}

fn inverseTransformDirection(dir: vec3<f32>, m: mat4x4<f32>) -> vec3<f32> {
    var dir_1: vec3<f32>;
    var m_1: mat4x4<f32>;

    dir_1 = dir;
    m_1 = m;
    let _e13 = dir_1;
    let _e19 = m_1;
    return normalize((vec4<f32>(_e13.x, _e13.y, _e13.z, 0f) * _e19).xyz);
}

fn vert_main() {
    var objectNormal: vec3<f32>;
    var transformed: vec3<f32>;
    var mvPosition: vec4<f32>;
    var d: f32;
    var q: vec4<f32>;

    let _e22 = normal;
    objectNormal = _e22;
    let _e24 = position;
    transformed = _e24;
    let _e26 = modelMatrix;
    let _e27 = transformed;
    vW = (_e26 * vec4<f32>(_e27.x, _e27.y, _e27.z, 1f)).xyz;
    let _e35 = uv;
    vS = _e35;
    let _e36 = normal;
    vNw = _e36;
    let _e37 = viewMatrix;
    let _e38 = modelMatrix;
    let _e40 = transformed;
    mvPosition = ((_e37 * _e38) * vec4<f32>(_e40.x, _e40.y, _e40.z, 1f));
    let _e48 = transformed;
    PosM = _e48;
    let _e49 = uv;
    if (_e49.y < -0.001f) {
        {
            let _e54 = mvPosition;
            d = length(_e54.xyz);
            let _e58 = mvPosition;
            q = _e58;
            let _e60 = q;
            let _e62 = q;
            let _e68 = d;
            let _e73 = (_e62.xyz * (1f - min(0.25f, (0.0018f + (0.007f / _e68)))));
            q.x = _e73.x;
            q.y = _e73.y;
            q.z = _e73.z;
            let _e80 = projectionMatrix;
            let _e81 = q;
            PosP = (_e80 * _e81);
            return;
        }
    } else {
        return;
    }
}

fn main_1() {
    vert_main();
    let _e23 = PosM;
    gl_Position = vec4<f32>(_e23.x, _e23.y, _e23.z, 1f);
    return;
}


struct Sal {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec4<f32>,
  @location(1) wn: vec3<f32>,
  @location(2) vW: vec3<f32>,
  @location(3) vS: vec2<f32>,
  @location(4) vNw: vec3<f32>,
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
  if (view.clip_from_view[3][3] == 0.0 && PosP.w != 0.0) { o.pos = PosP; }
  o.vW = vW;
  o.vS = vS;
  o.vNw = vNw;
  return o;
}
