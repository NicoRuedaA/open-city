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
var tx_tH: texture_2d<f32>;
@group(3) @binding(5) 
var tx_tN: texture_2d<f32>;
var<private> PosM: vec3<f32>;
var<private> modelMatrix: mat4x4<f32>;
var<private> viewMatrix: mat4x4<f32>;
var<private> instanceMatrix: mat4x4<f32>;
var<private> projectionMatrix: mat4x4<f32>;
var<private> PosP: vec4<f32>;
var<private> normalMatrix: mat3x3<f32>;
var<private> cameraPosition: vec3<f32>;
var<private> uOjo: vec3<f32>;
var<private> uTime: f32;
var<private> iA: vec4<f32>;
var<private> iB: vec4<f32>;
var<private> iC: vec2<f32>;
var<private> normal: vec3<f32>;
var<private> uv: vec2<f32>;
var<private> vU: vec2<f32>;
var<private> vL: vec3<f32>;
var<private> vG: f32;
var<private> vF: f32;
var<private> position: vec3<f32>;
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

fn planta(p: vec3<f32>, n: ptr<function, vec3<f32>>) -> vec3<f32> {
    var p_1: vec3<f32>;
    var d: f32;
    var local: f32;
    var R: f32;
    var s: f32;
    var c: f32;
    var k: f32;
    var ve: vec2<f32>;
    var ra: vec2<f32>;
    var ho: vec2<f32>;
    var vi: vec3<f32>;
    var local_1: f32;
    var a: f32;

    p_1 = p;
    let _e33 = iB;
    let _e38 = iB;
    if ((true && (_e33.y > 3.5f)) && (_e38.y < 5.5f)) {
        {
            let _e43 = p_1;
            let _e45 = p_1;
            let _e47 = normal;
            let _e53 = normal;
            let _e56 = uv;
            let _e61 = (_e45.xz + (((normalize((_e47.xz + vec2(0.00001f))) * _e53.y) * _e56.y) * 0.8f));
            p_1.x = _e61.x;
            p_1.z = _e61.y;
            let _e67 = uv;
            p_1.y = _e67.y;
        }
    }
    let _e69 = uOjo;
    let _e70 = iA;
    d = distance(_e69, _e70.xyz);
    if true {
        let _e79 = global.U_DE[4];
        local = _e79.y;
    } else {
        let _e84 = global.U_DE[4];
        local = _e84.x;
    }
    let _e88 = local;
    R = _e88;
    let _e90 = iA;
    let _e95 = d;
    let _e96 = R;
    s = (_e90.w * (1f - smoothstep(0.72f, 1f, (_e95 / _e96))));
    let _e102 = iB;
    c = cos(_e102.x);
    let _e106 = iB;
    k = sin(_e106.x);
    let _e111 = p_1;
    let _e113 = iB;
    p_1.y = (_e111.y * _e113.z);
    let _e116 = p_1;
    let _e117 = s;
    p_1 = (_e116 * _e117);
    let _e119 = c;
    let _e120 = p_1;
    let _e123 = k;
    let _e124 = p_1;
    let _e128 = p_1;
    let _e130 = k;
    let _e132 = p_1;
    let _e135 = c;
    let _e136 = p_1;
    p_1 = vec3<f32>(((_e119 * _e120.x) + (_e123 * _e124.z)), _e128.y, ((-(_e130) * _e132.x) + (_e135 * _e136.z)));
    let _e142 = p_1;
    let _e144 = p_1;
    let _e146 = iC;
    p_1.y = (_e142.y + dot(_e144.xz, _e146));
    let _e149 = uOjo;
    let _e151 = iA;
    ve = normalize(((_e149.xz - _e151.xz) + vec2(0.0001f)));
    let _e159 = p_1;
    let _e161 = s;
    ra = (((_e159.xz / vec2(max(_e161, 0.01f))) * 1.1f) * 1f);
    let _e171 = c;
    let _e172 = normal;
    let _e175 = k;
    let _e176 = normal;
    let _e180 = k;
    let _e182 = normal;
    let _e185 = c;
    let _e186 = normal;
    ho = vec2<f32>(((_e171 * _e172.x) + (_e175 * _e176.z)), ((-(_e180) * _e182.x) + (_e185 * _e186.z)));
    let _e192 = uOjo;
    let _e193 = iA;
    let _e197 = s;
    vi = normalize(((_e192 - _e193.xyz) - vec3<f32>(0f, (_e197 * 0.4f), 0f)));
    let _e205 = ra;
    let _e206 = ve;
    let _e208 = ra;
    let _e209 = ve;
    ra = (_e205 - (_e206 * min(0f, dot(_e208, _e209))));
    if true {
        let _e217 = ho;
        let _e219 = normal;
        let _e221 = ho;
        let _e224 = vi;
        local_1 = abs(dot(vec3<f32>(_e217.x, _e219.y, _e221.y), _e224));
    } else {
        local_1 = 1f;
    }
    let _e229 = local_1;
    vF = _e229;
    let _e230 = iC;
    let _e234 = iC;
    let _e238 = ra;
    let _e241 = ra;
    (*n) = normalize((vec3<f32>(-(_e230.x), 1f, -(_e234.y)) + vec3<f32>(_e238.x, 0f, _e241.y)));
    let _e246 = uv;
    let _e248 = uv;
    let _e251 = s;
    a = (((_e246.y * _e248.y) * _e251) * 1f);
    let _e256 = p_1;
    let _e258 = p_1;
    let _e260 = a;
    let _e263 = uTime;
    let _e266 = iA;
    let _e271 = iA;
    let _e277 = uTime;
    let _e280 = iA;
    let _e288 = (_e258.xz + ((_e260 * 0.045f) * vec2<f32>(sin((((_e263 * 1.7f) + (_e266.x * 0.6f)) + (_e271.z * 0.3f))), cos(((_e277 * 1.3f) + (_e280.z * 0.7f))))));
    p_1.x = _e288.x;
    p_1.z = _e288.y;
    let _e293 = iB;
    let _e302 = uv;
    let _e310 = iB;
    let _e321 = uv;
    vU = vec2<f32>(((((_e293.y - (floor((_e293.y / 4f)) * 4f)) + 0.006f) + (_e302.x * 0.988f)) * 0.25f), ((1f - ((floor((_e310.y / 4f)) + 1f) * 0.5f)) + ((0.006f + (_e321.y * 0.988f)) * 0.5f)));
    let _e330 = iB;
    let _e332 = uv;
    vL = vec3<f32>(_e330.w, _e332.y, 0f);
    let _e336 = d;
    let _e337 = R;
    vG = (_e336 / _e337);
    let _e339 = iA;
    let _e341 = p_1;
    return (_e339.xyz + _e341);
}

fn vert_main() {
    var objectNormal: vec3<f32>;
    var plP: vec3<f32>;
    var transformed: vec3<f32>;
    var mvPosition: vec4<f32>;

    let _e28 = position;
    let _e31 = planta(_e28, (&objectNormal));
    plP = _e31;
    let _e33 = plP;
    transformed = _e33;
    let _e35 = viewMatrix;
    let _e36 = modelMatrix;
    let _e38 = transformed;
    mvPosition = ((_e35 * _e36) * vec4<f32>(_e38.x, _e38.y, _e38.z, 1f));
    let _e46 = transformed;
    PosM = _e46;
    return;
}

fn main_1() {
    vert_main();
    let _e28 = PosM;
    gl_Position = vec4<f32>(_e28.x, _e28.y, _e28.z, 1f);
    return;
}


struct Sal {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec4<f32>,
  @if(MOTION_VECTOR_PREPASS)
  @location(14) wa: vec4<f32>,
  @location(1) wn: vec3<f32>,
  @location(2) vU: vec2<f32>,
  @location(3) vL: vec3<f32>,
  @location(4) vG: f32,
  @location(5) vF: f32,
}
struct Ent {
  @builtin(instance_index) ii: u32,
  @location(0) a_position: vec3<f32>,
  @location(1) a_normal: vec3<f32>,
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
  uOjo = (view.world_position - mudanza);
  uTime = globals.time;
  let n1 = u32(v.a_normal.x); let n2 = u32(v.a_normal.y); let esq = n1 & 31u;
  position = global.U_DE[20u + esq].xyz;
  uv = vec2<f32>(f32(esq & 1u), f32((esq >> 1u) & 1u));
  normal = global.U_DE[52u + esq / 4u].xyz;
  iA = vec4<f32>(v.a_position, v.a_normal.z / 63.75);
  iB = vec4<f32>(f32((n1 >> 8u) & 255u) * 0.0245436926, f32((n1 >> 5u) & 7u), f32(n2 >> 16u) / 127.5, f32(n1 >> 16u) / 100.0);
  iC = vec2<f32>(f32(n2 & 255u), f32((n2 >> 8u) & 255u)) / 63.75 - 2.0;
  if (view.clip_from_view[3][3] == 1.0) { uOjo = iA.xyz + vec3<f32>(0.0, 1.0, 0.0); }
  vert_main();
  o.wp = m * vec4<f32>(PosM, 1.0);
  @if(MOTION_VECTOR_PREPASS) { uTime = globals.time - globals.delta_time; vert_main(); o.wa = m * vec4<f32>(PosM, 1.0); }
  o.wn = vec3<f32>(0.0, 1.0, 0.0);
  o.pos = position_world_to_clip(o.wp.xyz);
  o.vU = vU;
  o.vL = vL;
  o.vG = vG;
  o.vF = vF;
  return o;
}
