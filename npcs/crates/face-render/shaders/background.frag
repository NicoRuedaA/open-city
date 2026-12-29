layout(location = 0) in vec2 vScreen;
layout(location = 0) out vec4 color;
layout(location = 1) out vec4 scattered;
float hash21(vec2 p) {
  vec3 q = fract(vec3(p.xyx) * vec3(0.1031, 0.103, 0.0973));
  q += dot(q, q.yzx + 33.33);
  return fract((q.x + q.y) * q.z);
}
float noise2(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash21(i), hash21(i + vec2(1.0, 0.0)), f.x), mix(hash21(i + vec2(0.0, 1.0)), hash21(i + 1.0), f.x), f.y);
}

// The photographed ground is out of focus, but where the player stands the lens
// sees every blade: short grass, or bare earth with some of it, that keeps the
// color of the photograph. Compared with that, so 1 on average.
vec3 groundDetail(float ahead, float turn) {
  vec2 q = (vScreen * 2.0 - 1.0) * uHalfView * vec2(uAspect, 1.0);
  vec3 direction = uRight * q.x + uUp * q.y - uBack;
  if (direction.y > -1e-3) return vec3(1.0);
  bool field = uPlace == 5;
  float high = field ? 0.022 : 0.030;
  float way = (uFloor.y - uEye.y) / direction.y;
  vec3 place = uEye + direction * way;
  vec2 feet = 0.5 * (uFeet[0].xy + uFeet[1].xy);
  // Out of focus little by little, in front of the feet and behind them.
  float focus = length(vec3(feet.x, uFloor.y, feet.y) - uEye);
  float off = 1.0 - focus / (way * length(direction));
  off = off > 0.0 ? off : -0.5 * off;
  float sharp = 1.0 - smoothstep(0.03, 0.26, off);
  place.z += ahead;
  float clumps = noise2(place.xz * 9.0) * 0.5 + noise2(place.xz * 23.0 + 3.0) * 0.5 - 0.5;
  float coarse = 1.0 - smoothstep(0.10, 0.55, off);
  vec3 result = vec3(1.0 + clumps * 0.55 * coarse);
  if (sharp <= 0.0) return result;
  // Down through the grass until a blade is in the way.
  const int LAYERS = 26;
  float start = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715))) + turn);
  vec3 earth = vec3(0.42, 0.36, 0.30) * (0.7 + 0.6 * noise2(place.xz * 160.0));
  if (field) earth = vec3(1.0) * (0.62 + 0.75 * noise2(place.xz * 70.0) * noise2(place.xz * 210.0 + 5.0) + 0.35 * noise2(place.xz * 28.0));
  vec3 seen = earth;
  for (int i = 0; i < LAYERS; ++i) {
    float share = 1.0 - (float(i) + start) / float(LAYERS);
    float t = (uFloor.y + high * share - uEye.y) / direction.y;
    vec2 at = uEye.xz + direction.xz * t + vec2(0.0, ahead);
    // Blades lean, each patch its own way.
    vec2 lean = vec2(noise2(at * 31.0), noise2(at * 31.0 + 17.0)) - 0.5;
    at += lean * share * share * 0.030;
    vec2 cell = floor(at / 0.0052);
    float kind = hash21(cell), size = hash21(cell + 71.0);
    if (field && kind > 0.30) continue;
    float tall = mix(0.35, 1.0, size) * (1.0 + clumps * 0.5);
    if (share > tall) continue;
    vec2 middle = vec2(hash21(cell + 13.0), hash21(cell + 37.0)) * 0.5 + 0.25;
    float wide = 0.34 * (1.0 - 0.75 * share / tall);
    if (length((at / 0.0052 - cell - middle) * vec2(1.0, 0.7)) > wide) continue;
    // Dark between the others, light and yellower at the tips.
    float light = mix(0.40, 1.42, share) * mix(0.72, 1.28, hash21(cell + 91.0));
    vec3 dry = mix(vec3(1.0), vec3(1.22, 1.06, 0.80), step(0.86, hash21(cell + 53.0)));
    seen = light * dry * mix(vec3(0.94, 1.0, 0.92), vec3(1.08, 1.03, 0.90), share) * 1.18;
    break;
  }
  return mix(result, seen * (1.0 + clumps * 0.35), sharp);
}
// Light that reaches the floor beside a player, compared with an empty place.
vec3 floorShade() {
  vec2 q = (vScreen * 2.0 - 1.0) * uHalfView * vec2(uAspect, 1.0);
  vec3 direction = uRight * q.x + uUp * q.y - uBack;
  if (direction.y > -1e-3) return vec3(1.0);
  float way = (uFloor.y - uEye.y) / direction.y;
  vec3 place = uEye + direction * way;
  // The shoes keep the light of the surroundings away.
  float open = 1.0;
  for (int i = 0; i < 2; ++i) {
    vec2 off = place.xz - uFeet[i].xy;
    vec2 ahead = uFeetWays[i].xy;
    vec2 local = vec2(dot(off, ahead) / uFeet[i].z, dot(off, vec2(ahead.y, -ahead.x)) / 0.050);
    float outside = max(length(local) - 1.0, 0.0) * min(uFeet[i].z, 0.050);
    float near = exp(-uFeetWays[i].z / 0.035);
    // Dark where the sole meets the floor, a little farther out half of it.
    open *= 1.0 - near * (0.55 * exp(-outside / 0.010) + 0.33 * exp(-outside / 0.045)) - 0.15 * exp(-length(off) / 0.26);
  }
  // The body in front of the lamp, softer the higher it is.
  vec3 coord = (uFloorLight * vec4(place, 1.0)).xyz * 0.5 + 0.5;
  float lit = 1.0;
  if (all(greaterThan(coord.xy, vec2(0.002))) && all(lessThan(coord.xy, vec2(0.998)))) {
    float receiver = min(coord.z, 0.9999) - uFloorShadow.x * 2.0;
    float angle = fract(52.9829189 * fract(dot(floor(gl_FragCoord.xy), vec2(0.06711056, 0.00583715)))) * 6.2831853;
    float blockers = 0.0, count = 0.0;
    for (int i = 0; i < 16; ++i) {
      float radius = sqrt((float(i) + 0.5) / 16.0) * 0.12 / uFloorShadow.z, turn = float(i) * 2.39996323 + angle;
      float depth = textureLod(uShadowDepth, coord.xy + radius * vec2(cos(turn), sin(turn)), 0.0).r;
      if (depth < receiver) { blockers += depth; count += 1.0; }
    }
    if (count > 0.5) {
      float wide = clamp((receiver - blockers / count) * uFloorShadow.y * 1.6, uFloorShadow.x * 2.0, 0.14 / uFloorShadow.z);
      lit = 0.0;
      for (int i = 0; i < 32; ++i) {
        float radius = sqrt((float(i) + 0.5) / 32.0) * wide, turn = float(i) * 2.39996323 + angle;
        lit += textureLod(uShadowMap, vec3(coord.xy + radius * vec2(cos(turn), sin(turn)), receiver), 0.0);
      }
      lit /= 32.0;
    }
  }
  // Paper of a studio: brightest around the player, with a fine grain that
  // is as large on the floor as it is far away.
  float around = length(place.xz - 0.5 * (uFeet[0].xy + uFeet[1].xy));
  float pixel = max(length(dFdx(place.xz)), length(dFdy(place.xz)));
  vec2 paper = place.xz + vec2(7.0, 7.0 + uAhead.x);
  float grain = (noise2(paper * 420.0) - 0.5) * (1.0 - smoothstep(0.001, 0.003, pixel)) + (noise2(paper * 60.0) - 0.5) * 0.6 * (1.0 - smoothstep(0.006, 0.02, pixel));
  float ground = 1.0 + 0.045 * grain + 0.20 * exp(-around * around * 1.4);
  if (uPlace > 1) ground = 1.0;
  return (uDirect * lit + (1.0 - uDirect)) * open * ground;
}
void backdrop() {
  scattered = vec4(0.0);
  if (uPlace > 1 && uPlaceMap.x > 0.5) {
    vec2 q = (vScreen * 2.0 - 1.0) * uHalfView * vec2(uAspect, 1.0);
    float c = cos(uPan.y), s = sin(uPan.y);
    vec3 direction = normalize(vec3(q.x, q.y * c + s, -c + q.y * s));
    float steeper = 1.0;
    if (uFloor.x > 0.5) {
      // Goals and boards stand far behind the player: the ground around the
      // feet is what lies nearer to the camera in the photograph.
      steeper = 1.0 + 1.1 * smoothstep(0.0, 0.14, -direction.y);
      direction = normalize(direction * vec3(1.0, steeper, 1.0));
    }
    vec2 at = placeAt(direction) - vec2(uPan.x / 6.2831853, 0.0);
    // The lens blurs it further away than the head: a disc of samples, from a
    // coarser copy of the picture where they lie far apart.
    float level = smoothstep(0.0016, 0.0032, uPlaceMap.w);
    vec3 sum = vec3(0.0);
    for (int i = 0; i < 24; ++i) {
      float radius = sqrt((float(i) + 0.5) / 24.0) * uPlaceMap.w;
      float angle = float(i) * 2.39996323;
      sum += textureLod(uPlacePicture, at + vec2(cos(angle), 2.0 * steeper * sin(angle)) * radius, level).rgb;
    }
    color = vec4(sum / 24.0 * uPlaceMap.y, 1.0);
    return;
  }
  if (uPlace > 0) {
    // A pale wall, lit from one side.
    vec2 off = vScreen - vec2(0.45, 0.6);
    color = vec4(vec3(0.46, 0.47, 0.485) * mix(0.82, 1.06, exp(-dot(off, off) * 2.2)), 1.0);
    return;
  }
  vec2 p = (vScreen - vec2(0.52, 0.6)) * vec2(uAspect, 1.0);
  float pool = exp(-dot(p / vec2(0.6, 0.52), p / vec2(0.6, 0.52)) * 1.4);
  float spill = 0.22 * (1.0 - smoothstep(-0.1, 1.1, vScreen.x));
  float sweep = mix(0.72, 1.0, smoothstep(0.0, 0.6, vScreen.y));
  if (uFloor.x > 0.5) {
    // The lamp that lights a whole player lights the paper under the feet too:
    // a wide pool on the floor, and another one on the paper behind.
    vec2 low = (vScreen - vec2(0.50, 0.24)) * vec2(uAspect, 1.0) / vec2(0.62, 0.30);
    pool = max(pool, 0.0) + 0.42 * exp(-dot(low, low) * 1.3);
    sweep = mix(0.88, 1.0, smoothstep(0.0, 0.5, vScreen.y));
  }
  float mottle = 1.0 + 0.014 * (noise2(vScreen * vec2(uAspect, 1.0) * 5.0) - 0.5) + 0.008 * (noise2(vScreen * vec2(uAspect, 1.0) * 17.0) - 0.5);
  vec3 radiance = uPaper * (0.36 + 1.3 * pool + spill) * sweep * mottle;
  color = vec4(radiance, 1.0);
}

void main() {
  backdrop();
  if (uFloor.x > 0.5) color.rgb *= floorShade();
  if (uFloor.x > 0.5 && uPlace > 1 && uPlaceMap.x > 0.5) {
    const int TIMES = 8;
    bool moves = uAhead.y - uAhead.x > 0.001;
    vec3 detail = groundDetail(uAhead.x, 0.0);
    for (int i = 1; moves && i < TIMES; ++i) {
      float share = float(i) / float(TIMES);
      detail += groundDetail(mix(uAhead.x, uAhead.y, share), share);
    }
    color.rgb *= moves ? detail / float(TIMES) : detail;
  }
}
