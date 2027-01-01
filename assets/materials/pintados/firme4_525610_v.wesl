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
var<private> vV: vec4<f32>;
var<private> vW4_: vec4<f32>;
var<private> vX: vec4<f32>;
var<private> vP: vec3<f32>;
var<private> vNw: vec3<f32>;
var<private> aV: vec4<f32>;
var<private> aW: vec4<f32>;
var<private> aX: vec4<f32>;
var<private> position: vec3<f32>;
var<private> normal: vec3<f32>;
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
    var d: f32;
    var mvPosition: vec4<f32>;
    var d_1: f32;
    var q: vec4<f32>;

    let _e26 = normal;
    objectNormal = _e26;
    let _e28 = position;
    transformed = _e28;
    let _e30 = aV;
    vV = _e30;
    let _e31 = aW;
    vW4_ = _e31;
    let _e32 = aX;
    vX = _e32;
    let _e33 = normal;
    vNw = _e33;
    {
        let _e34 = transformed;
        let _e36 = cameraPosition;
        d = distance(_e34.xz, _e36.xz);
        let _e41 = transformed;
        let _e45 = d;
        let _e50 = aX;
        transformed.y = (_e41.y + ((smoothstep(420f, 900f, _e45) * 1.3f) * (1f - _e50.w)));
    }
    let _e55 = transformed;
    vP = _e55;
    let _e56 = viewMatrix;
    let _e57 = modelMatrix;
    let _e59 = transformed;
    mvPosition = ((_e56 * _e57) * vec4<f32>(_e59.x, _e59.y, _e59.z, 1f));
    let _e67 = transformed;
    PosM = _e67;
    {
        let _e68 = mvPosition;
        d_1 = length(_e68.xyz);
        let _e72 = mvPosition;
        q = _e72;
        let _e74 = q;
        let _e76 = q;
        let _e83 = aW;
        let _e89 = aW;
        let _e94 = aW;
        let _e102 = d_1;
        let _e108 = d_1;
        let _e114 = (_e76.xyz * (1f - min(0.5f, (((((0.0018f + (0.00012f * (8f - _e83.z))) + (0.006f * _e89.y)) + (0.007f * fract((_e94.w * 7.3f)))) + (0.008f / _e102)) + (0.012f * smoothstep(300f, 900f, _e108))))));
        q.x = _e114.x;
        q.y = _e114.y;
        q.z = _e114.z;
        let _e121 = projectionMatrix;
        let _e122 = q;
        PosP = (_e121 * _e122);
        return;
    }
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
  @location(2) vV: vec4<f32>,
  @location(3) vW4: vec4<f32>,
  @location(4) vX: vec4<f32>,
  @location(5) vP: vec3<f32>,
  @location(6) vNw: vec3<f32>,
}
struct Ent {
  @builtin(instance_index) ii: u32,
  @location(0) a_aV: vec4<f32>,
  @location(1) a_aW: vec4<f32>,
  @location(2) a_aX: vec4<f32>,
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
  aV = v.a_aV;
  aW = v.a_aW;
  aX = v.a_aX;
  position = v.a_position;
  normal = v.a_normal;
  vert_main();
  o.wp = m * vec4<f32>(PosM, 1.0);
  o.wn = mesh_functions::mesh_normal_local_to_world(v.a_normal.xyz, v.ii);
  o.pos = position_world_to_clip(o.wp.xyz);
  if (view.clip_from_view[3][3] == 0.0 && PosP.w != 0.0) { o.pos = PosP; }
  o.vV = vV;
  o.vW4 = vW4_;
  o.vX = vX;
  o.vP = vP;
  o.vNw = vNw;
  return o;
}
