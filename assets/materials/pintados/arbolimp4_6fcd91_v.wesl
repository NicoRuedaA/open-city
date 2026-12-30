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
var tx_tImp: texture_2d<f32>;
@group(3) @binding(5) 
var tx_tImn: texture_2d<f32>;
var<private> PosM: vec3<f32>;
var<private> modelMatrix: mat4x4<f32>;
var<private> viewMatrix: mat4x4<f32>;
var<private> instanceMatrix: mat4x4<f32>;
var<private> projectionMatrix: mat4x4<f32>;
var<private> PosP: vec4<f32>;
var<private> normalMatrix: mat3x3<f32>;
var<private> cameraPosition: vec3<f32>;
var<private> uOjo: vec3<f32>;
var<private> normal: vec3<f32>;
var<private> vF: f32;
var<private> vL: vec2<f32>;
var<private> vI: vec4<f32>;
var<private> vK: vec3<f32>;
var<private> vG: vec2<f32>;
var<private> vT: vec3<f32>;
var<private> vB: f32;
var<private> iPos: vec4<f32>;
var<private> iDat: vec4<f32>;
var<private> iCol: vec3<f32>;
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

fn impPos(q: vec2<f32>, sol: bool, dirSol: vec3<f32>, fuera: ptr<function, f32>) -> vec3<f32> {
    var q_1: vec2<f32>;
    var sol_1: bool;
    var dirSol_1: vec3<f32>;
    var s: f32;
    var sy: f32;
    var B: vec4<f32>;
    var hw: f32;
    var yc: f32;
    var hy: f32;
    var c: vec3<f32>;
    var local: vec3<f32>;
    var D: vec3<f32>;
    var cs: f32;
    var sn: f32;
    var d: vec3<f32>;
    var el: f32;
    var local_1: i32;
    var local_2: i32;
    var e: i32;
    var local_3: f32;
    var local_4: f32;
    var ev: f32;
    var az: f32;
    var fa: f32;
    var a0_: f32;
    var w: f32;
    var ce: f32;
    var se: f32;
    var hh: f32;
    var r: vec3<f32>;
    var u: vec3<f32>;
    var p: vec3<f32>;
    var b: f32;
    var f0_: f32;
    var f1_: f32;

    q_1 = q;
    sol_1 = sol;
    dirSol_1 = dirSol;
    let _e35 = iPos;
    s = _e35.w;
    let _e38 = iDat;
    sy = _e38.x;
    let _e42 = iDat;
    let _e49 = global.U_DE[(6i + i32((_e42.z + 0.5f)))];
    B = _e49;
    let _e51 = B;
    vB = _e51.w;
    let _e53 = B;
    hw = _e53.x;
    let _e56 = B;
    let _e58 = B;
    yc = ((_e56.y + _e58.z) * 0.5f);
    let _e64 = B;
    let _e66 = B;
    hy = ((_e64.z - _e66.y) * 0.5f);
    let _e72 = iPos;
    let _e75 = yc;
    let _e76 = sy;
    c = (_e72.xyz + vec3<f32>(0f, (_e75 * _e76), 0f));
    let _e82 = sol_1;
    if _e82 {
        let _e83 = dirSol_1;
        local = _e83;
    } else {
        let _e84 = uOjo;
        let _e85 = c;
        local = normalize((_e84 - _e85));
    }
    let _e89 = local;
    D = _e89;
    let _e91 = iDat;
    cs = cos(_e91.y);
    let _e95 = iDat;
    sn = sin(_e95.y);
    let _e99 = cs;
    let _e100 = D;
    let _e103 = sn;
    let _e104 = D;
    let _e108 = D;
    let _e110 = sn;
    let _e111 = D;
    let _e114 = cs;
    let _e115 = D;
    d = vec3<f32>(((_e99 * _e100.x) - (_e103 * _e104.z)), _e108.y, ((_e110 * _e111.x) + (_e114 * _e115.z)));
    let _e121 = d;
    el = asin(clamp(_e121.y, -1f, 1f));
    let _e129 = el;
    if (_e129 < 0.3f) {
        local_2 = 0i;
    } else {
        let _e133 = el;
        if (_e133 < 0.82f) {
            local_1 = 1i;
        } else {
            local_1 = 2i;
        }
        let _e139 = local_1;
        local_2 = _e139;
    }
    let _e141 = local_2;
    e = _e141;
    let _e143 = e;
    if (_e143 == 0i) {
        local_4 = 0.0524f;
    } else {
        let _e147 = e;
        if (_e147 == 1i) {
            local_3 = 0.5585f;
        } else {
            local_3 = 1.0821f;
        }
        let _e153 = local_3;
        local_4 = _e153;
    }
    let _e155 = local_4;
    ev = _e155;
    let _e157 = d;
    let _e159 = d;
    az = atan2(_e157.x, _e159.z);
    let _e163 = az;
    fa = (fract(((_e163 / 6.2831855f) + 1f)) * 8f);
    let _e172 = fa;
    a0_ = floor(_e172);
    let _e177 = fa;
    let _e178 = a0_;
    w = smoothstep(0.36f, 0.64f, (_e177 - _e178));
    let _e182 = ev;
    ce = cos(_e182);
    let _e185 = ev;
    se = sin(_e185);
    let _e188 = hy;
    let _e189 = ce;
    let _e191 = hw;
    let _e192 = se;
    hh = ((_e188 * _e189) + (_e191 * _e192));
    let _e196 = az;
    let _e199 = az;
    r = vec3<f32>(cos(_e196), 0f, -(sin(_e199)));
    let _e204 = az;
    let _e207 = se;
    let _e209 = ce;
    let _e210 = az;
    let _e213 = se;
    u = vec3<f32>((-(sin(_e204)) * _e207), _e209, (-(cos(_e210)) * _e213));
    let _e217 = r;
    let _e218 = q_1;
    let _e221 = hw;
    let _e223 = u;
    let _e224 = q_1;
    let _e227 = hh;
    p = (((_e217 * _e218.x) * _e221) + ((_e223 * _e224.y) * _e227));
    let _e231 = cs;
    let _e232 = p;
    let _e235 = sn;
    let _e236 = p;
    let _e240 = p;
    let _e242 = sn;
    let _e244 = p;
    let _e247 = cs;
    let _e248 = p;
    let _e253 = s;
    let _e254 = sy;
    let _e255 = s;
    p = (vec3<f32>(((_e231 * _e232.x) + (_e235 * _e236.z)), _e240.y, ((-(_e242) * _e244.x) + (_e247 * _e248.z))) * vec3<f32>(_e253, _e254, _e255));
    let _e258 = iDat;
    let _e262 = e;
    b = ((_e258.z * 24f) + (f32(_e262) * 8f));
    let _e268 = b;
    let _e269 = a0_;
    f0_ = (_e268 + _e269);
    let _e272 = b;
    let _e273 = a0_;
    let _e275 = (_e273 + 1f);
    f1_ = (_e272 + (_e275 - (floor((_e275 / 8f)) * 8f)));
    let _e283 = f0_;
    let _e289 = f0_;
    let _e293 = f1_;
    let _e299 = f1_;
    vI = vec4<f32>((_e283 - (floor((_e283 / 16f)) * 16f)), floor((_e289 / 16f)), (_e293 - (floor((_e293 / 16f)) * 16f)), floor((_e299 / 16f)));
    let _e304 = q_1;
    let _e309 = ((_e304 * 0.5f) + vec2(0.5f));
    let _e310 = w;
    vK = vec3<f32>(_e309.x, _e309.y, _e310);
    let _e314 = cs;
    let _e315 = sn;
    vG = vec2<f32>(_e314, _e315);
    let _e317 = iCol;
    vT = _e317;
    let _e318 = uOjo;
    let _e319 = iPos;
    (*fuera) = distance(_e318, _e319.xyz);
    let _e322 = c;
    let _e323 = p;
    return (_e322 + _e323);
}

fn vert_main() {
    var objectNormal: vec3<f32>;
    var dd: f32;
    var transformed: vec3<f32>;
    var mvPosition: vec4<f32>;

    let _e28 = normal;
    objectNormal = _e28;
    let _e31 = position;
    let _e36 = global.U_DE[4];
    let _e40 = impPos(_e31.xy, false, _e36.xyz, (&dd));
    transformed = _e40;
    let _e44 = global.U_DE[5];
    let _e51 = global.U_DE[5];
    let _e54 = dd;
    vF = smoothstep((_e44.y * 0.86f), _e51.y, _e54);
    let _e56 = iDat;
    let _e58 = transformed;
    let _e60 = iPos;
    vL = vec2<f32>(_e56.w, ((_e58.y - _e60.y) - 4.2f));
    let _e66 = viewMatrix;
    let _e67 = modelMatrix;
    let _e69 = transformed;
    mvPosition = ((_e66 * _e67) * vec4<f32>(_e69.x, _e69.y, _e69.z, 1f));
    let _e77 = transformed;
    PosM = _e77;
    let _e78 = vF;
    if (_e78 <= 0f) {
        PosP = vec4<f32>(2f, 2f, 2f, 1f);
        return;
    } else {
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
  @location(2) vF: f32,
  @location(3) vL: vec2<f32>,
  @location(4) vI: vec4<f32>,
  @location(5) vK: vec3<f32>,
  @location(6) vG: vec2<f32>,
  @location(7) vT: vec3<f32>,
  @location(8) vB: f32,
}
struct Ent {
  @builtin(instance_index) ii: u32,
  @location(0) a_iPos: vec4<f32>,
  @location(1) a_iDat: vec4<f32>,
  @location(2) a_iCol: vec3<f32>,
  @location(3) a_position: vec3<f32>,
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
  iPos = v.a_iPos;
  iDat = v.a_iDat;
  iCol = v.a_iCol;
  position = v.a_position;
  vert_main();
  o.wp = m * vec4<f32>(PosM, 1.0);
  o.wn = vec3<f32>(0.0, 1.0, 0.0);
  o.pos = position_world_to_clip(o.wp.xyz);
  o.vF = vF;
  o.vL = vL;
  o.vI = vI;
  o.vK = vK;
  o.vG = vG;
  o.vT = vT;
  o.vB = vB;
  return o;
}
