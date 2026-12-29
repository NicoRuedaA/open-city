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
var tx_tRel: texture_2d<f32>;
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
var<private> vL: vec3<f32>;
var<private> vW: vec3<f32>;
var<private> vK: vec3<f32>;
var<private> vM: mat3x3<f32>;
var<private> vMapUv: vec2<f32>;
var<private> position: vec3<f32>;
var<private> normal: vec3<f32>;
var<private> uv: vec2<f32>;
var<private> gl_Position: vec4<f32>;

fn pow2_(x: f32) -> f32 {
    var x_1: f32;

    x_1 = x;
    let _e12 = x_1;
    let _e13 = x_1;
    return (_e12 * _e13);
}

fn inverseTransformDirection(dir: vec3<f32>, m: mat4x4<f32>) -> vec3<f32> {
    var dir_1: vec3<f32>;
    var m_1: mat4x4<f32>;

    dir_1 = dir;
    m_1 = m;
    let _e14 = dir_1;
    let _e20 = m_1;
    return normalize((vec4<f32>(_e14.x, _e14.y, _e14.z, 0f) * _e20).xyz);
}

fn vert_main() {
    var objectNormal: vec3<f32>;
    var transformed: vec3<f32>;
    var t: f32;
    var r: f32;
    var C: f32;
    var S: f32;
    var mvPosition: vec4<f32>;

    let _e27 = global.U_DE[8];
    let _e28 = _e27.xyz;
    let _e31 = global.U_DE[9];
    let _e32 = _e31.xyz;
    let _e35 = global.U_DE[10];
    let _e36 = _e35.xyz;
    let _e50 = uv;
    vMapUv = (mat3x3<f32>(vec3<f32>(_e28.x, _e28.y, _e28.z), vec3<f32>(_e32.x, _e32.y, _e32.z), vec3<f32>(_e36.x, _e36.y, _e36.z)) * vec3<f32>(_e50.x, _e50.y, 1f)).xy;
    let _e57 = normal;
    objectNormal = _e57;
    let _e59 = position;
    transformed = _e59;
    let _e61 = position;
    vL = _e61;
    let _e62 = modelMatrix;
    let _e63 = instanceMatrix;
    let _e65 = position;
    vW = ((_e62 * _e63) * vec4<f32>(_e65.x, _e65.y, _e65.z, 1f)).xyz;
    let _e73 = modelMatrix;
    let _e85 = instanceMatrix[2];
    vK = (mat3x3<f32>(_e73[0].xyz, _e73[1].xyz, _e73[2].xyz) * _e85.xyz);
    let _e88 = normalMatrix;
    let _e91 = instanceMatrix[0];
    let _e93 = normalize(_e91.xyz);
    let _e96 = instanceMatrix[1];
    let _e98 = normalize(_e96.xyz);
    let _e101 = instanceMatrix[2];
    let _e103 = normalize(_e101.xyz);
    vM = (_e88 * mat3x3<f32>(vec3<f32>(_e93.x, _e93.y, _e93.z), vec3<f32>(_e98.x, _e98.y, _e98.z), vec3<f32>(_e103.x, _e103.y, _e103.z)));
    {
        let _e118 = transformed;
        t = (_e118.x / 1.31f);
        let _e124 = transformed;
        r = (1.31f + _e124.z);
        let _e128 = t;
        C = cos(_e128);
        let _e131 = t;
        S = sin(_e131);
        let _e135 = S;
        let _e136 = r;
        transformed.x = (_e135 * _e136);
        let _e139 = C;
        let _e140 = r;
        transformed.z = ((_e139 * _e140) - 1.31f);
        let _e144 = vM;
        let _e145 = C;
        let _e147 = S;
        let _e152 = S;
        let _e154 = C;
        vM = (_e144 * mat3x3<f32>(vec3<f32>(_e145, 0f, -(_e147)), vec3<f32>(0f, 1f, 0f), vec3<f32>(_e152, 0f, _e154)));
    }
    let _e160 = viewMatrix;
    let _e161 = modelMatrix;
    let _e163 = transformed;
    mvPosition = ((_e160 * _e161) * vec4<f32>(_e163.x, _e163.y, _e163.z, 1f));
    let _e171 = transformed;
    PosM = _e171;
    return;
}

fn main_1() {
    vert_main();
    let _e26 = PosM;
    gl_Position = vec4<f32>(_e26.x, _e26.y, _e26.z, 1f);
    return;
}


struct Sal {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec4<f32>,
  @location(1) wn: vec3<f32>,
  @location(2) vL: vec3<f32>,
  @location(3) vW: vec3<f32>,
  @location(4) vK: vec3<f32>,
  @location(5) vM_0: vec3<f32>,
  @location(6) vM_1: vec3<f32>,
  @location(7) vM_2: vec3<f32>,
  @location(8) vMapUv: vec2<f32>,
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
  modelMatrix = uno;
  instanceMatrix = mp;
  viewMatrix = vp;
  projectionMatrix = view.clip_from_view;
  normalMatrix = mat3x3<f32>(vp[0].xyz, vp[1].xyz, vp[2].xyz);
  cameraPosition = (view.world_position - mudanza);
  position = v.a_position;
  normal = v.a_normal;
  uv = v.a_uv;
  vert_main();
  o.wp = m * vec4<f32>(PosM, 1.0);
  o.wn = mesh_functions::mesh_normal_local_to_world(v.a_normal.xyz, v.ii);
  o.pos = position_world_to_clip(o.wp.xyz);
  o.vL = vL;
  o.vW = vW;
  o.vK = vK;
  o.vM_0 = vM[0];
  o.vM_1 = vM[1];
  o.vM_2 = vM[2];
  o.vMapUv = vMapUv;
  return o;
}
