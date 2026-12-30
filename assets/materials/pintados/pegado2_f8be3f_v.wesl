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
var tx_tAt: texture_2d<f32>;
@group(3) @binding(6) 
var tx_tAtN: texture_2d<f32>;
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
var<private> vU: vec4<f32>;
var<private> vC: vec4<f32>;
var<private> vT: vec2<f32>;
var<private> vNw: vec3<f32>;
var<private> aU: vec4<f32>;
var<private> aC: vec4<f32>;
var<private> aT: vec2<f32>;
var<private> position: vec3<f32>;
var<private> normal: vec3<f32>;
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
    var mvPosition: vec4<f32>;
    var d: f32;
    var q: vec4<f32>;

    let _e28 = normal;
    objectNormal = _e28;
    let _e30 = position;
    transformed = _e30;
    let _e32 = modelMatrix;
    let _e33 = transformed;
    vW = (_e32 * vec4<f32>(_e33.x, _e33.y, _e33.z, 1f)).xyz;
    let _e41 = aU;
    vU = _e41;
    let _e42 = aC;
    vC = _e42;
    let _e43 = aT;
    vT = _e43;
    let _e44 = normal;
    vNw = _e44;
    let _e45 = viewMatrix;
    let _e46 = modelMatrix;
    let _e48 = transformed;
    mvPosition = ((_e45 * _e46) * vec4<f32>(_e48.x, _e48.y, _e48.z, 1f));
    let _e56 = transformed;
    PosM = _e56;
    {
        let _e57 = mvPosition;
        d = length(_e57.xyz);
        let _e61 = mvPosition;
        q = _e61;
        let _e63 = q;
        let _e65 = q;
        let _e71 = d;
        let _e76 = (_e65.xyz * (1f - min(0.5f, (0.0035f + (0.014f / _e71)))));
        q.x = _e76.x;
        q.y = _e76.y;
        q.z = _e76.z;
        let _e83 = projectionMatrix;
        let _e84 = q;
        PosP = (_e83 * _e84);
        return;
    }
}

fn main_1() {
    vert_main();
    let _e29 = PosM;
    gl_Position = vec4<f32>(_e29.x, _e29.y, _e29.z, 1f);
    return;
}


struct Sal {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec4<f32>,
  @location(1) wn: vec3<f32>,
  @location(2) vW: vec3<f32>,
  @location(3) vU: vec4<f32>,
  @location(4) vC: vec4<f32>,
  @location(5) vT: vec2<f32>,
  @location(6) vNw: vec3<f32>,
}
struct Ent {
  @builtin(instance_index) ii: u32,
  @location(0) a_aU: vec4<f32>,
  @location(1) a_aC: vec4<f32>,
  @location(2) a_aT: vec4<f32>,
  @location(3) a_position: vec3<f32>,
  @location(4) a_normal: vec3<f32>,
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
  aU = v.a_aU;
  aC = v.a_aC;
  aT = v.a_aT.xy;
  position = v.a_position;
  normal = v.a_normal;
  vert_main();
  o.wp = m * vec4<f32>(PosM, 1.0);
  o.wn = mesh_functions::mesh_normal_local_to_world(v.a_normal.xyz, v.ii);
  o.pos = position_world_to_clip(o.wp.xyz);
  if (view.clip_from_view[3][3] == 0.0 && PosP.w != 0.0) { o.pos = PosP; }
  o.vW = vW;
  o.vU = vU;
  o.vC = vC;
  o.vT = vT;
  o.vNw = vNw;
  return o;
}
