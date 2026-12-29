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

// Out-of-focus lights: a disc in some cells of a grid.
float bokeh(vec2 p, float radius, float share) {
  vec2 id = floor(p);
  vec2 center = 0.5 + 0.3 * (vec2(hash21(id + 3.7), hash21(id + 9.1)) - 0.5);
  float disc = 1.0 - smoothstep(radius * 0.8, radius, length(fract(p) - center));
  return disc * step(hash21(id + 17.3), share) * (0.4 + 0.6 * hash21(id + 5.5));
}
vec3 stadium(vec2 p, float up) {
  vec3 stands = mix(vec3(0.012, 0.014, 0.022), vec3(0.004, 0.006, 0.014), smoothstep(0.45, 1.0, up));
  float seats = smoothstep(0.3, 0.38, up) * (1.0 - smoothstep(0.62, 0.72, up));
  float crowd = noise2(p * vec2(34.0, 40.0)) * noise2(p * vec2(13.0, 17.0) + 4.0);
  stands += seats * crowd * vec3(0.07, 0.065, 0.075);
  stands += seats * bokeh(p * 15.0, 0.3, 0.12) * vec3(0.1, 0.09, 0.08);
  // Rows of floodlights over the roof, with their glow.
  vec2 lamp = vec2(p.x, up - 0.83) * 17.0;
  float bank = smoothstep(0.35, 0.65, noise2(vec2(floor(p.x * 1.4) * 7.0, 1.0)));
  stands += step(0.83, up) * step(up, 0.83 + 3.0 / 17.0) * bokeh(lamp, 0.4, 0.85) * bank * vec3(2.6, 2.8, 3.2);
  stands += exp(-pow((up - 0.88) / 0.16, 2.0)) * bank * vec3(0.05, 0.06, 0.085);
  vec3 grass = vec3(0.026, 0.046, 0.02) * (0.8 + 0.4 * smoothstep(-0.2, 0.2, sin(p.x * 6.0)));
  return mix(grass, stands, smoothstep(0.26, 0.34, up));
}
vec3 landscape(vec2 p, float up, vec3 zenith, vec3 horizon, vec3 ground, vec3 cloud, float clouds) {
  vec3 sky = mix(horizon, zenith, smoothstep(0.3, 1.15, up));
  vec2 q = p * vec2(1.6, 3.6);
  float cover = noise2(q * 1.5) * 0.6 + noise2(q * 3.7) * 0.28 + noise2(q * 8.0) * 0.12;
  sky = mix(sky, cloud, smoothstep(0.5, 0.78, cover) * clouds * smoothstep(0.36, 0.6, up));
  float hills = 0.31 + 0.08 * noise2(vec2(p.x * 3.0, 2.0)) + 0.03 * noise2(vec2(p.x * 11.0, 7.0));
  vec3 trees = ground * (0.55 + 0.9 * noise2(p * 15.0));
  vec3 lawn = ground * 1.7 * (0.85 + 0.3 * noise2(p * vec2(5.0, 20.0)));
  vec3 land = mix(lawn, trees, smoothstep(0.17, 0.24, up));
  return mix(land, sky, smoothstep(hills - 0.028, hills + 0.028, up));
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
    vec2 local = vec2(dot(off, ahead) / uFeet[i].z, dot(off, vec2(ahead.y, -ahead.x)) / 0.045);
    float outside = max(length(local) - 1.0, 0.0) * min(uFeet[i].z, 0.045);
    float near = exp(-uFeetWays[i].z / 0.035);
    open *= 1.0 - 0.72 * near * exp(-outside / 0.022) - 0.16 * exp(-length(off) / 0.22);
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
  return (uDirect * lit + (1.0 - uDirect)) * open;
}
void backdrop() {
  scattered = vec4(0.0);
  // There is no free photograph of a stadium at night: that one stays drawn.
  if (uPlace > 2 && uPlaceMap.x > 0.5) {
    vec2 q = (vScreen * 2.0 - 1.0) * uHalfView * vec2(uAspect, 1.0);
    float c = cos(uPan.y), s = sin(uPan.y);
    vec3 direction = normalize(vec3(q.x, q.y * c + s, -c + q.y * s));
    vec2 at = placeAt(direction) - vec2(uPan.x / 6.2831853, 0.0);
    // The lens blurs it further away than the head: a disc of samples.
    vec3 sum = vec3(0.0);
    for (int i = 0; i < 24; ++i) {
      float radius = sqrt((float(i) + 0.5) / 24.0) * 0.0042;
      float angle = float(i) * 2.39996323;
      sum += textureLod(uPlacePicture, at + vec2(cos(angle), 2.0 * sin(angle)) * radius, 1.0).rgb;
    }
    color = vec4(sum / 24.0 * uPlaceMap.y, 1.0);
    return;
  }
  if (uPlace > 0) {
    vec2 q = vec2(vScreen.x * uAspect - uPan.x * 2.2, vScreen.y + uPan.y * 1.8);
    vec3 place;
    if (uPlace == 1) place = vec3(0.46, 0.47, 0.485) * mix(0.82, 1.06, exp(-dot(vScreen - vec2(0.45, 0.6), vScreen - vec2(0.45, 0.6)) * 2.2));
    else if (uPlace == 2) place = stadium(q, q.y);
    else if (uPlace == 3) place = landscape(q, q.y, vec3(0.13, 0.29, 0.62), vec3(0.5, 0.62, 0.74), vec3(0.06, 0.085, 0.04), vec3(0.85, 0.87, 0.9), 0.75);
    else if (uPlace == 4) place = landscape(q, q.y, vec3(0.38, 0.41, 0.46), vec3(0.52, 0.54, 0.57), vec3(0.05, 0.068, 0.04), vec3(0.6, 0.62, 0.65), 0.6);
    else place = landscape(q, q.y, vec3(0.1, 0.1, 0.24), vec3(0.95, 0.42, 0.17), vec3(0.03, 0.026, 0.02), vec3(0.62, 0.25, 0.2), 0.8);
    color = vec4(place, 1.0);
    return;
  }
  vec2 p = (vScreen - vec2(0.52, 0.6)) * vec2(uAspect, 1.0);
  float pool = exp(-dot(p / vec2(0.6, 0.52), p / vec2(0.6, 0.52)) * 1.4);
  float spill = 0.22 * (1.0 - smoothstep(-0.1, 1.1, vScreen.x));
  float sweep = mix(0.72, 1.0, smoothstep(0.0, 0.6, vScreen.y));
  float mottle = 1.0 + 0.014 * (noise2(vScreen * vec2(uAspect, 1.0) * 5.0) - 0.5) + 0.008 * (noise2(vScreen * vec2(uAspect, 1.0) * 17.0) - 0.5);
  vec3 radiance = uPaper * (0.36 + 1.3 * pool + spill) * sweep * mottle;
  color = vec4(radiance, 1.0);
}

void main() {
  backdrop();
  if (uFloor.x > 0.5) color.rgb *= floorShade();
}
