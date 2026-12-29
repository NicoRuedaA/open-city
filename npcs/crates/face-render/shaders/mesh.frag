layout(location = 0) in vec3 vViewPosition;
layout(location = 1) in vec3 vViewNormal;
layout(location = 2) in vec3 vObject;
layout(location = 3) in vec3 vWorldNormal;
layout(location = 4) in vec3 vTemplate;
layout(location = 5) in vec2 vUv;
layout(location = 6) in vec4 vA; // lip, mouthSock, teeth, cornea
layout(location = 7) in vec4 vB; // irisAngle(deg), freckleZone, ear, eyeSocket
layout(location = 8) in vec4 vC; // scalpHeight(mm), scalpFront(cos azimuth), neckHeight(mm), scarDist(mm)
layout(location = 9) in vec4 vD; // browT, browD(mm), blushZone, faceMask
layout(location = 10) in vec4 vE; // beardUpper(mm), beardLower(mm), mouthDX(mm), mouthDY(mm)
layout(location = 11) in vec4 vSurface; // cavity, |curvature| (1/mm), baked ambient occlusion (vertex texel fetch), unused
layout(location = 12) in vec2 vEyeMask; // skin: lash line, wet margin; strands: coverage, per-strand random
layout(location = 13) in vec2 vFacialHair; // skin: beard and brow root density of the strands drawn over it
layout(location = 0) out vec4 color;
layout(location = 1) out vec4 scattered; // light on the skin times the luminance of its color, and that luminance

#ifdef BAKE
layout(location = 14) in vec4 vTangent;
#endif
const float PI = 3.14159265;
// Scatter scale: the physical profile is very narrow at portrait scale, so its
// distances are scaled (Penner's curvature scale); the result stays subtle.
const float SCATTER_SCALE = 3.5;
// Minimum key-shadow kernel radius (texels) on the eyeball, cornea and tear line.
const float EYE_SHADOW_TEXELS = 2.6;
// Fraction of the corneal refraction offset applied to the iris pattern.
const float IRIS_PARALLAX = 0.85;
// Fill softbox catchlight: radiance relative to the broad fill lobe of the
// environment (lobe 0), placed inside that lobe where the pre-v2 secondary
// corneal highlight sat, so it reads over the pupil rather than the limbus.
const float FILL_CATCHLIGHT = 0.7;
const vec3 FILL_CATCHLIGHT_AXIS = vec3(0.5549, 0.2018, 0.8071);
const vec2 VOGEL8[8] = vec2[8](vec2(0.25, 0.0), vec2(-0.3193, 0.2925), vec2(0.0489, -0.5569), vec2(0.4024, 0.5249), vec2(-0.7385, -0.1306), vec2(0.6996, -0.445), vec2(-0.234, 0.8705), vec2(-0.4463, -0.8593));
const vec2 VOGEL16[16] = vec2[16](vec2(0.1768, 0.0), vec2(-0.2258, 0.2068), vec2(0.0346, -0.3938), vec2(0.2846, 0.3712), vec2(-0.5222, -0.0924), vec2(0.4947, -0.3147), vec2(-0.1655, 0.6155), vec2(-0.3156, -0.6076), vec2(0.6846, 0.25), vec2(-0.7123, 0.294), vec2(0.3434, -0.7337), vec2(0.2537, 0.8089), vec2(-0.7647, -0.4432), vec2(0.8971, -0.1972), vec2(-0.5475, 0.7788), vec2(-0.1265, -0.9761));

float hash31(vec3 p) {
  p = fract(p * vec3(0.1031, 0.1030, 0.0973));
  p += dot(p, p.yxz + 33.33);
  return fract((p.x + p.y) * p.z);
}
float noise3(vec3 p) {
  vec3 i = floor(p);
  vec3 f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  float n000 = hash31(i), n100 = hash31(i + vec3(1,0,0)), n010 = hash31(i + vec3(0,1,0)), n110 = hash31(i + vec3(1,1,0));
  float n001 = hash31(i + vec3(0,0,1)), n101 = hash31(i + vec3(1,0,1)), n011 = hash31(i + vec3(0,1,1)), n111 = hash31(i + vec3(1,1,1));
  return mix(mix(mix(n000, n100, f.x), mix(n010, n110, f.x), f.y), mix(mix(n001, n101, f.x), mix(n011, n111, f.x), f.y), f.z);
}
vec3 safeNormalize(vec3 value, vec3 fallback) {
  float lengthSquared = dot(value, value);
  return lengthSquared > 1e-12 ? value * inversesqrt(lengthSquared) : fallback;
}
float hairThreshold(float front) {
  float frontWeight = smoothstep(0.15, 0.85, front);
  float backWeight = smoothstep(0.05, 0.75, -front);
  return uHairStyle.x * frontWeight + uHairStyle.y * backWeight;
}
// How far (mm) a place of the average head is inside of the hairline around the
// ear. Must match beside_ear in scalp.rs.
float besideEar(vec3 place, float sideburn) {
  vec2 at = place.zy * 1000.0;
  if (abs(at.x) > 70.0 || at.y < 228.0 || at.y > 350.0) return -100.0;
  vec2 line[14] = vec2[14](vec2(57.0, 322.0), vec2(53.0, sideburn), vec2(38.0, sideburn), vec2(35.0, 296.0),
    vec2(30.0, 303.0), vec2(10.0, 305.0), vec2(3.0, 300.0), vec2(-1.0, 288.0), vec2(-5.0, 270.0),
    vec2(-9.0, 252.0), vec2(-22.0, 244.0), vec2(-62.0, 241.0), vec2(-62.0, 348.0), vec2(57.0, 348.0));
  float least = 1e6;
  bool inside = false;
  vec2 last = line[13];
  for (int k = 0; k < 14; k++) {
    vec2 way = line[k] - last, from = at - last;
    least = min(least, length(from - way * clamp(dot(from, way) / dot(way, way), 0.0, 1.0)));
    if ((last.y > at.y) != (line[k].y > at.y) && from.x < way.x * from.y / way.y) inside = !inside;
    last = line[k];
  }
  return inside ? least : -least;
}
float hairCoverage(float scalp, float front) {
  float threshold = hairThreshold(front);
  if (uSkinDetail2.z > 0.5) {
    // The strands draw the hairline; the painted roots only fill in behind
    // it, in uneven streaks along the comb.
    vec3 p = vTemplate;
    float forehead = smoothstep(0.02, 0.06, p.z) * smoothstep(0.30, 0.33, p.y);
    float side = (abs(p.x) - 0.045) / 0.017, middle = p.x / 0.012;
    float shape = (uHairlineShape.x * exp(-side * side) - uHairlineShape.y * exp(-middle * middle)) * forehead;
    float above = scalp - threshold - shape;
    float ear = besideEar(p, uHairlineShape.z) - 60.0 * smoothstep(0.15, 0.4, vB.z);
    float near = max(1.0 - abs(above - ear) / 24.0, 0.0);
    above = max(above, ear) + 6.0 * near * near;
    float facing = max(smoothstep(0.55, 0.85, front), smoothstep(0.15, 0.55, -front));
    float upward = noise3(p * vec3(1700.0, 130.0, front < 0.0 ? 1700.0 : 130.0)), backward = noise3(p * vec3(400.0, 1700.0, 130.0));
    float streak = mix(backward, upward, facing) - 0.5;
    float wander = noise3(p * 95.0) - 0.5;
    above += streak * (uHairPart.x > 0.5 ? 5.0 : 9.0) + wander * 7.0;
    // Fades end in a shadow of stubble, and that in bare skin.
    float shaved = 1.0 - uHairStyle.z * (1.0 - smoothstep(0.15, 0.85, front)) * (1.0 - smoothstep(-2.0, 32.0, scalp - threshold));
#ifdef STYLED
    if (uBareCrown > 0.0) {
      // Must match HairStyle::crown.
      float gap = distance(p, vec3(0.0, 0.392, -0.034)) + wander * 0.006;
      shaved *= mix(0.06, 1.0, smoothstep(uBareCrown - 0.016, uBareCrown + 0.024, gap));
    }
#endif
    return smoothstep(0.5, min(8.0 * uHairlineSoftness, 21.0), above) * shaved;
  }
  float jitter = (noise3(vObject * 380.0) - 0.5) * 2.4 + (noise3(vObject * 1500.0) - 0.5) * 0.8;
  float fade = 1.0 - uHairStyle.z * (1.0 - smoothstep(0.15, 0.85, front)) * (1.0 - smoothstep(0.0, 45.0, scalp - threshold));
  return smoothstep(threshold - 2.2 * uHairlineSoftness, threshold + 1.6 * uHairlineSoftness, scalp + jitter) * fade;
}
// Anisotropic random fibers, filtered only when smaller than a screen pixel.
float hairStrandNoise(vec3 p) {
  float footprint = length(fwidth(p));
  return mix(noise3(p), 0.5, smoothstep(0.9, 2.2, footprint));
}
vec3 hairFlowDirection() {
  return uHairStyle2.z > 3.5
    ? vec3(vObject.x < 0.026 + vObject.z * 0.045 ? -1.0 : 0.8, -0.25, -0.45)
    : vec3(0.0, -0.45, -1.0);
}
vec3 hairAlbedo(out float grain, out float fine, out float clumps) {
  if (uHairStyle2.z > 3.5) {
    // Surface angles avoid slicing a curved scalp with parallel world planes.
    vec2 radial = vec2(vObject.x, vObject.z + 0.015);
    float azimuth = atan(radial.x, radial.y);
    float elevation = atan(vObject.y - 0.315, length(radial));
    vec3 strands = vec3(elevation * 0.07 + azimuth * azimuth * 0.012, azimuth * 0.07, 0.0);
    grain = hairStrandNoise(strands * vec3(1500.0, 60.0, 1.0));
    fine = hairStrandNoise(strands * vec3(3200.0, 110.0, 1.0));
    clumps = 0.5;
    return uHair * (0.40 + 0.32 * grain + 0.16 * fine);
  }
  grain = noise3(vec3((vObject.x + vObject.y * 0.4) * 3600.0, vObject.y * 240.0, vObject.z * 650.0));
  fine = noise3(vObject * vec3(7000.0, 420.0, 1200.0));
  clumps = noise3(vObject * 420.0);
  float pattern = 1.0;
  if (uHairStyle2.z > 0.5 && uHairStyle2.z < 1.5) pattern = 0.7 + 0.5 * smoothstep(0.3, 0.85, noise3(vObject * 950.0));
  return uHair * (0.36 + 0.22 * grain + 0.14 * fine + 0.14 * clumps) * pattern;
}
#ifdef WHOLE_BODY
// Fly, pockets and waistband of trousers, from the place across the body and
// over the ground (m): distances to the nearest seam and to the nearest row of
// stitches, and where another layer of cloth lies on top.
vec4 trouserSeams() {
  float across = abs(-1.5 - vUv.x), height = vUv.y;
  float side = vEyeMask.x; // to the front from the seam at the side
  float band = height - 0.962;
  float seam = abs(band);
  float stitch = abs(band + 0.004);
  float layer = smoothstep(0.0, 0.001, band);
  if (band < 0.0) {
    // The seam in the middle, from the waist down between the legs.
    seam = min(seam, across);
    if (side > 0.0) {
      // The fly bends to the middle at its end.
      float bend = max(0.885 - height, 0.0) / 0.035;
      float edge = 0.034 * sqrt(max(1.0 - bend * bend, 0.0));
      float shown = step(-1.5 - vUv.x, 0.0) * step(bend, 1.0);
      stitch = min(stitch, mix(1.0, abs(across - edge), shown));
      layer = max(layer, shown * (1.0 - smoothstep(edge, edge + 0.001, across)));
      // The mouths of the front pockets.
      float mouth = abs(length(vec2(side * 1.15, band * 0.95)) - 0.088);
      seam = min(seam, across > 0.05 ? mouth : 1.0);
      stitch = min(stitch, across > 0.05 ? abs(mouth - 0.004) : 1.0);
    } else {
      // Pockets sewn on behind, with a point at the bottom.
      vec2 at = vec2(across - 0.088, height - 0.872);
      float low = -0.062 + 0.012 * abs(at.x) / 0.058;
      float inside = min(0.058 - abs(at.x), min(at.y - low, 0.052 - at.y));
      seam = min(seam, abs(inside));
      stitch = min(stitch, inside > 0.0 ? min(abs(inside - 0.004), abs(inside - 0.010)) : 1.0);
      layer = max(layer, smoothstep(0.0, 0.001, inside));
    }
  }
  return vec4(seam, stitch, layer, 0.0);
}
// What wear and washing do to denim.
vec3 washed(vec3 dyed, vec3 rest, float height, float footprint) {
  vec3 own = uSkinMottleOffset;
  float much = mix(0.35, 1.0, fract(own.x * 7.31 + own.y * 3.17));
  // Its yarns are uneven: pale and dark streaks run down the legs.
  // Along the cloth, not through the air: around the leg.
  float size = clamp((vEyeMask.y + 0.01) / max(height - vSurface.y + 0.01, 0.01), 0.4, 1.4);
  vec2 leg = vec2(abs(rest.x) - (0.097 + 0.097 * (0.872 - height)) * size, vEyeMask.x);
  vec3 at = vec3(atan(leg.x, leg.y) * 0.085, height, rest.x > 0.0 ? 0.5 : 0.0) + vec3(0.0, own.yz * 0.1);
  float slub = (noise3(at * vec3(1700.0, 34.0, 97.0)) - 0.5) * (1.0 - smoothstep(0.0004, 0.0011, footprint));
  slub += 0.55 * (noise3(at * vec3(760.0, 13.0, 53.0) + 7.0) - 0.5) * (1.0 - smoothstep(0.0008, 0.0021, footprint));
  vec3 color = dyed * exp(0.45 * slub);
  // Pale in front of the thighs and knees, and where people sit.
  float side = vEyeMask.x, across = abs(-1.5 - vUv.x);
  float patches = 0.55 + 0.9 * noise3(rest * vec3(24.0, 12.0, 24.0) + own);
  float ahead = (side - 0.112) / 0.056, behind = (side + 0.125) / 0.070;
  float pale = exp(-ahead * ahead) * smoothstep(0.30, 0.56, height) * (1.0 - smoothstep(0.74, 0.90, height));
  pale += 0.7 * exp(-behind * behind) * smoothstep(0.74, 0.82, height) * (1.0 - smoothstep(0.84, 0.92, height));
  pale *= patches;
  // Creases of sitting fan out from between the legs.
  float fan = 0.0;
  for (int i = 0; i < 5; ++i) {
    float k = float(i);
    float line = 0.800 + 0.017 * k + (0.10 + 0.13 * k) * across + 0.010 * (noise3(vec3(across * 26.0, k * 5.0, own.z)) - 0.5);
    float wide = 0.0034 + 0.0016 * noise3(vec3(across * 40.0, k * 3.0 + 9.0, own.y));
    float off = (height - line) / wide;
    float from = 0.022 + 0.010 * fract(k * 0.618 + own.x);
    fan += exp(-off * off) * smoothstep(from, from + 0.030, across) * (1.0 - smoothstep(0.105, 0.155, across)) * (0.5 + 0.5 * fract(k * 0.382 + own.z));
  }
  pale += 0.75 * fan * smoothstep(0.03, 0.06, side);
  vec3 thread = mix(vec3(dot(dyed, vec3(0.2126, 0.7152, 0.0722))), dyed, 0.75) * 1.35 + vec3(0.075, 0.085, 0.095);
  // Yarns that stand out lose their dye first.
  return mix(color, thread, clamp(pale * much * (0.55 + 0.9 * slub), 0.0, 0.75));
}
#endif
#ifdef WHOLE_BODY
// Creases that cloth keeps from being worn, finer than the folds of the mesh:
// ridges that run into each other, `size` (m) apart. Height from 0 to 1.
float creases(vec3 p, float size) {
  vec3 seed = uSkinMottleOffset;
  vec3 bent = p + (vec3(noise3(p * 13.0 + seed), noise3(p * 13.0 + seed + 19.0), noise3(p * 13.0 + seed + 41.0)) - 0.5) * 0.045;
  // They lean one way here and another way there.
  vec3 q = vec3(bent.x * 0.8 + bent.y * 0.6, (bent.y * 0.8 - bent.x * 0.6) * 0.45, bent.z * 0.7) / size + seed;
  vec3 r = vec3(bent.x * 0.7 - bent.y * 0.7, (bent.y * 0.7 + bent.x * 0.7) * 0.45, bent.z * 0.7) / size + seed + 7.0;
  vec4 off = 2.0 * vec4(noise3(q * 0.55), noise3(r * 0.55), noise3(q * 1.2 + 9.0), noise3(r * 1.2 + 9.0)) - 1.0;
  // Round on top: cloth is no paper.
  vec4 far = 1.14 - sqrt(off * off + 0.02);
  float way = smoothstep(0.35, 0.65, noise3(p * 9.0 + seed + 5.0));
  float broad = mix(far.x, far.y, way), fine = mix(far.z, far.w, way);
  broad *= broad;
  return broad * broad * 0.7 + fine * fine * fine * 0.3 * smoothstep(0.1, 0.6, broad);
}
// A fold where a noise crosses its middle: round, and steeper on one side.
float foldAt(float noise, float sharp) {
  float off = (noise - 0.5) * sharp;
  off *= off > 0.0 ? 0.7 : 1.5;
  return exp(-off * off);
}
// Folds that run away from a point where cloth is held: some `many` of them in
// a radian, that wander a little and end at different distances.
float fan(vec2 way, float many, float seed) {
  float far = length(way);
  float turn = atan(way.y, way.x) * many;
  float wander = noise3(vec3(way * 20.0, seed)) - 0.5;
  float fold = foldAt(noise3(vec3(turn + wander * 0.9, far * 4.0, seed + 3.0)), 6.5);
  float length_ = 0.05 + 0.09 * noise3(vec3(turn * 0.7, 2.0, seed + 11.0));
  return fold * smoothstep(0.010, 0.040, far) * (1.0 - smoothstep(length_, length_ * 2.2, far));
}
// How the cloth of tops hangs on somebody: folds from under the arms over the
// chest, from the tips of the shoulders down, and around the sleeves. `at` is
// the way to the left, up from the neckline and to the front (m), `turn` that
// around the arm. Height from 0 to about 1.
float hanging(vec3 at, float along, float turn) {
  float side = uSkinMottleOffset.x * 7.0 + (at.x > 0.0 ? 0.0 : 31.0);
  // Others behind than in front, and no jump between them.
  float seed = side + at.z * 9.0;
  vec2 p = vec2(abs(at.x), at.y);
  float under = fan((p - vec2(0.185, -0.150)) * vec2(-1.0, 1.0), 2.6, seed);
  float over = fan((p - vec2(0.172, -0.012)) * vec2(-1.0, -1.0), 2.8, seed + 17.0);
  // Below the chest the rest falls straight down, all the way across.
  float all = uSkinMottleOffset.y * 5.0;
  float down = foldAt(noise3(vec3(at.x * 13.0 + 1.2 * noise3(vec3(at.xy * 7.0, all)), at.y * 2.4, all + 23.0 + at.z * 9.0)), 4.5);
  down *= smoothstep(-0.06, -0.22, at.y);
  float held = smoothstep(0.02, 0.06, p.x);
  float trunk = 1.0 - (1.0 - under * held) * (1.0 - 0.8 * over * held) * (1.0 - 0.55 * down);
  float sleeve = along * 24.0 + 1.1 * sin(turn + side) + 1.2 * noise3(vec3(along * 9.0, cos(turn), side));
  sleeve = foldAt(noise3(vec3(sleeve, cos(turn) * 1.1, sin(turn) * 1.1 + side)), 4.5);
  return mix(trunk, sleeve, smoothstep(-0.01, 0.03, along));
}
// Broad folds of tops where they rest: from the sides of the neck over the
// collarbones, and slack cloth across the chest. The same place, 0 to 1.
float resting(vec3 at) {
  float all = uSkinMottleOffset.y * 5.0 + at.z * 6.0;
  vec2 p = vec2(abs(at.x), at.y);
  float neck = fan((p - vec2(0.060, 0.022)) * vec2(1.0, -1.0), 2.2, all + (at.x > 0.0 ? 47.0 : 71.0));
  neck *= smoothstep(0.004, 0.045, p.x);
  vec2 bent = at.xy + 0.07 * (vec2(noise3(vec3(at.xy * 9.0, all + 3.0)), noise3(vec3(at.xy * 9.0, all + 13.0))) - 0.5);
  // They sag: lower in the middle than below the shoulders.
  float sag = bent.y + 1.3 * bent.x * bent.x * (1.0 - 6.0 * bent.x * bent.x);
  float slack = foldAt(noise3(vec3(bent.x * 5.0, (bent.y * 1.5 - sag * 0.5) * 15.0, all + 61.0)), 4.2);
  slack *= smoothstep(-0.015, -0.060, at.y) * (1.0 - smoothstep(0.12, 0.19, p.x)) * smoothstep(0.25, 0.6, noise3(vec3(at.xy * 6.0, all + 29.0)));
  return 1.0 - (1.0 - 0.8 * neck) * (1.0 - slack);
}
#endif
// Height (m) over the line of the collar, which rises to the sides and the back
// of the neck on new faces. Must match `Bust::above_collar`.
float overCollar(vec3 p) {
  vec2 off = p.xz - uCollarTurn.zw;
  p.xz = uCollarTurn.zw + vec2(off.x * uCollarTurn.y - off.y * uCollarTurn.x, off.y * uCollarTurn.y + off.x * uCollarTurn.x);
  float height = p.y + 0.12 * (p.z - uCollarPlane.y);
  if (uSkinDetail2.z > 0.5) height -= 4.0 * p.x * p.x + 0.12 * max(uCollarPlane.y - p.z, 0.0);
  return height - uCollarPlane.x;
}
// Parting channel of the painted scalp (template space, like the strand roots).
float hairPartMask() {
  if (uHairPart.x < 0.5) return 1.0;
  vec3 p = vTemplate;
  float along = uHairPart.x < 1.5
    ? smoothstep(-0.03, 0.0, p.z) * smoothstep(0.33, 0.36, p.y)
    : smoothstep(-0.02, 0.02, p.z) * smoothstep(0.34, 0.375, p.y);
  // A slightly wandering, uneven line rather than a ruled one; the strands
  // part along the same bends.
  float phase = uHairPart.y * 9000.0;
  float bend = uSkinDetail2.z > 0.5
    ? 0.0006 * sin(p.z * 85.0 + phase) + 0.00015 * sin(p.z * 260.0 + 1.7 * phase)
    : 0.0009 * sin(p.z * 190.0 + phase) + 0.0005 * sin(p.z * 470.0 + 1.7 * phase);
  float distance_ = abs(p.x - (uHairPart.y + uHairPart.z * p.z) - bend + (noise3(p * 160.0) - 0.5) * 0.0009);
  float wide = 0.0009 + 0.0005 * noise3(p * 70.0 + 3.1);
  if (uSkinDetail2.z > 0.5) {
    // The hair lies down on the scalp over some millimeters.
    float uneven = 0.6 * noise3(p * vec3(200.0, 200.0, 420.0)) + 0.4 * noise3(p * vec3(300.0, 300.0, 1100.0) + 5.0);
    float bare = smoothstep(-0.0005, 0.0015, distance_ + 0.0017 * (uneven - 0.36));
    return mix(1.0, bare, along * 0.9);
  }
  return mix(1.0, smoothstep(0.0002, wide, distance_), along * 0.9);
}
// Key-light visibility from the fixed-volume depth map: blocker search, then a
// contact-hardening PCF kernel (PCSS). Near the terminator a larger bias leaves
// self-shadowing to the N.L / pre-integrated falloff instead of the map. The
// four pixels of each 2x2 quad use complementary kernel rotations; the caller
// averages them (quadAverage), i.e. 64 hardware-bilinear taps per quad. Eye
// receivers pass a wider minimum kernel: eyelashes are thinner than their
// penumbra, so their stochastic shadow-map coverage must average into soft
// partial streaks.
#ifdef WHOLE_BODY
// Body and clothes stand by the same light as the face.
float skinSoftness() { return uSkinDetail2.z; }
#else
float skinSoftness() { return uComponent == 0 ? uSkinDetail2.z : 0.0; }
#endif
float keyShadow(vec3 worldNormal, float nl, float wrap, float minPenumbraTexels, float selfBias) {
  if (uShadowParams.x < 0.5) return 1.0;
  // Facing away beyond the diffuse wrap: no light reaches it, skip the map.
  if (nl < -wrap - 0.05) return 0.0;
  float texel = uShadowParams.y;
  float diameter = uShadowParams.w;
  float grazing = 1.0 - clamp(nl, 0.0, 1.0);
  // selfBias 1: normal-offset and slope bias against self-shadowing; 0 for
  // eye receivers, which never cast into the key map (a normal offset would
  // push their lookup into the overhanging lid right at the lid junction).
  vec3 position = vObject + worldNormal * (texel * diameter) * (1.0 + 2.0 * grazing) * selfBias;
  vec3 coord = (uKeyLightMatrix * vec4(position, 1.0)).xyz * 0.5 + 0.5;
  if (coord.x < 0.001 || coord.y < 0.001 || coord.x > 0.999 || coord.y > 0.999 || coord.z >= 1.0) return 1.0;
  float receiver = coord.z - texel * 1.5 - mix(0.0006, 0.005, smoothstep(0.3, -0.05, nl)) / diameter * selfBias;
  // New faces stand by a larger softbox.
  float soft = skinSoftness();
  float search = mix(0.009, 0.015, soft) / diameter;
  float blockerSum = 0.0;
  float blockerCount = 0.0;
  for (int i = 0; i < 8; ++i) {
    float depth = texture(uShadowDepth, coord.xy + VOGEL8[i] * search).r;
    if (depth < receiver) { blockerSum += depth; blockerCount += 1.0; }
  }
#ifdef WHOLE_BODY
  // So few looks miss what is just at their rim, which would draw a line.
  float found = 1.0;
  if (soft > 0.5) {
    for (int i = 0; i < 16; ++i) {
      float depth = texture(uShadowDepth, coord.xy + VOGEL16[i].yx * search * 1.25).r;
      if (depth < receiver) { blockerSum += depth; blockerCount += 1.0; }
    }
    found = min(blockerCount / 3.0, 1.0);
  }
#endif
  if (blockerCount < 0.5) return 1.0;
  float penumbra = clamp((receiver - blockerSum / blockerCount) * uShadowParams.z * mix(1.0, 2.0, soft), texel * minPenumbraTexels, mix(0.007, 0.014, soft) / diameter);
  vec2 pixel = floor(gl_FragCoord.xy);
  vec2 parity = mod(pixel, 2.0);
  float angle = (interleavedNoise(floor(pixel * 0.5)) + (parity.x + 2.0 * parity.y) * 0.25) * 6.2831853;
  // The takes differ by quarter turns, like the pixels of a square already do.
  angle += uTake.y * 0.25 * 6.2831853;
  mat2 rotation = mat2(cos(angle), sin(angle), -sin(angle), cos(angle));
  float lit = 0.0;
  if (penumbra < texel * 4.0) {
    for (int i = 0; i < 16; ++i) lit += texture(uShadowMap, vec3(coord.xy + rotation * VOGEL16[i] * penumbra, receiver));
    return lit / 16.0;
  }
  // Wide penumbrae get a denser 32-tap Vogel spiral.
  for (int i = 0; i < 32; ++i) {
    float radius = sqrt((float(i) + 0.5) / 32.0) * penumbra;
    float theta = float(i) * 2.39996323;
    lit += texture(uShadowMap, vec3(coord.xy + rotation * vec2(cos(theta), sin(theta)) * radius, receiver));
  }
#ifdef WHOLE_BODY
  return mix(1.0, lit / 32.0, found);
#else
  return lit / 32.0;
#endif
}
// Key-light visibility for thin strands (eyelashes): a fixed 4-tap bilinear
// PCF around a lookup pushed towards the light, without a blocker search.
float strandShadow(vec3 worldNormal) {
  if (uShadowParams.x < 0.5) return 1.0;
  float texel = uShadowParams.y;
  vec3 coord = (uKeyLightMatrix * vec4(vObject + worldNormal * texel * uShadowParams.w, 1.0)).xyz * 0.5 + 0.5;
  if (coord.x < 0.001 || coord.y < 0.001 || coord.x > 0.999 || coord.y > 0.999 || coord.z >= 1.0) return 1.0;
  float receiver = coord.z - texel * 2.0;
  return 0.25 * (texture(uShadowMap, vec3(coord.xy + vec2(-0.7, -0.7) * texel, receiver)) + texture(uShadowMap, vec3(coord.xy + vec2(0.7, -0.7) * texel, receiver))
    + texture(uShadowMap, vec3(coord.xy + vec2(-0.7, 0.7) * texel, receiver)) + texture(uShadowMap, vec3(coord.xy + vec2(0.7, 0.7) * texel, receiver)));
}
// Rim light (behind the subject) visibility: a lower-resolution map with a
// fixed 4-tap bilinear PCF, so the rim only lights what can see it.
float rimShadow(vec3 worldNormal, float nl, float wrap) {
  if (uRimShadowParams.x < 0.5) return 1.0;
  if (nl < -wrap - 0.05) return 0.0;
  float texel = uRimShadowParams.y;
  float diameter = uRimShadowParams.w;
  vec3 position = vObject + worldNormal * (texel * diameter) * (1.5 + 2.0 * (1.0 - clamp(nl, 0.0, 1.0)));
  vec3 coord = (uRimLightMatrix * vec4(position, 1.0)).xyz * 0.5 + 0.5;
  if (coord.x < 0.002 || coord.y < 0.002 || coord.x > 0.998 || coord.y > 0.998 || coord.z >= 1.0) return 1.0;
  float receiver = coord.z - texel * 2.0 - mix(0.001, 0.006, smoothstep(0.3, -0.05, nl)) / diameter;
  float lit = texture(uRimShadowMap, vec3(coord.xy + vec2(-1.5, -0.5) * texel, receiver))
    + texture(uRimShadowMap, vec3(coord.xy + vec2(0.5, -1.5) * texel, receiver))
    + texture(uRimShadowMap, vec3(coord.xy + vec2(1.5, 0.5) * texel, receiver))
    + texture(uRimShadowMap, vec3(coord.xy + vec2(-0.5, 1.5) * texel, receiver));
  return lit * 0.25;
}
// Average of the 2x2 pixel quad from screen-space derivatives (uniform control flow only).
float quadAverage(float value) {
  vec2 parity = mod(floor(gl_FragCoord.xy), 2.0);
  float row = value + dFdx(value) * (0.5 - parity.x);
  return clamp(row + dFdy(row) * (0.5 - parity.y), 0.0, 1.0);
}
// Mirror lookup of the procedural studio (glass).
vec3 environmentRadiance(vec3 direction, float level) {
  if (uPlaceMap.x > 0.5) return textureLod(uPlacePicture, placeAt(direction), level).rgb * uPlaceMap.y;
  vec3 value = uEnvAmbient;
  for (int i = 0; i < 5; ++i) value += uEnvLobeColors[i] * exp(uEnvLobes[i].w * (dot(uEnvLobes[i].xyz, direction) - 1.0));
  return value;
}
// Studio radiance pre-filtered by a GGX-shaped spherical Gaussian around the
// reflection vector: the analytic inner product of two spherical Gaussians.
vec3 environmentSpecular(vec3 reflected, float roughness, float nv) {
  if (uPlaceMap.x > 0.5) {
    // The smallest level is the roughest; each one before halves the lobe.
    float level = uPlaceMap.z - 1.0 + log2(clamp(roughness * roughness * 1.3, 0.02, 1.0));
    return textureLod(uPlacePicture, placeAt(reflected), max(level, 0.0)).rgb * uPlaceMap.y;
  }
  float alpha = max(roughness * roughness, 0.004);
  float lambda = 0.5 / (alpha * alpha * max(nv, 0.1));
  float normalization = lambda / (1.0 - exp(-2.0 * lambda));
  vec3 value = uEnvAmbient;
  for (int i = 0; i < 5; ++i) {
    float sharpness = uEnvLobes[i].w;
    float mixed = length(sharpness * uEnvLobes[i].xyz + lambda * reflected);
    value += uEnvLobeColors[i] * normalization * exp(mixed - sharpness - lambda) * (1.0 - exp(-2.0 * mixed)) / max(mixed, 1e-4);
  }
  return value;
}
// Split-sum environment BRDF, analytic fit (Karis 2014).
vec2 environmentBrdf(float roughness, float nv) {
  vec4 r = roughness * vec4(-1.0, -0.0275, -0.572, 0.022) + vec4(1.0, 0.0425, 1.04, -0.04);
  float a004 = min(r.x * r.x, exp2(-9.28 * nv)) * r.x + r.y;
  return vec2(-1.04, 1.04) * a004 + r.zw;
}
// Multi-bounce occlusion (Jimenez et al. 2016): high albedo keeps occluded
// skin warm instead of grey.
vec3 multiBounce(float visibility, vec3 albedo) {
  vec3 a = 2.0404 * albedo - 0.3324;
  vec3 b = -4.7951 * albedo + 0.6417;
  vec3 c = 2.7552 * albedo + 0.6903;
  return max(vec3(visibility), ((visibility * a + b) * visibility + c) * visibility);
}
// Specular occlusion from ambient visibility (Lagarde & de Rousiers 2014).
float specularOcclusion(float nv, float visibility, float roughness) {
  return clamp(pow(nv + visibility, exp2(-16.0 * roughness - 1.0)) - 1.0 + visibility, 0.0, 1.0);
}
// GGX distribution times the Schlick-GGX visibility term.
float ggxLobe(float nh, float nl, float nv, float roughness) {
  float alpha = max(roughness * roughness, 0.002);
  float alpha2 = alpha * alpha;
  float denominator = nh * nh * (alpha2 - 1.0) + 1.0;
  float k = alpha * 0.5;
  return alpha2 / (PI * denominator * denominator) * 0.25 / ((nl * (1.0 - k) + k) * (nv * (1.0 - k) + k));
}
// Short fibres that stand up from a surface (Estevez & Kulla 2017, with the
// visibility of Neubelt & Pettineo): brightest at the edges.
float charlieSheen(vec3 n, vec3 l, vec3 v, float roughness) {
  float nl = clamp(dot(n, l), 0.0, 1.0), nv = clamp(dot(n, v), 1e-3, 1.0);
  float nh = clamp(dot(n, normalize(l + v)), 0.0, 1.0);
  float inverse = 1.0 / max(roughness * roughness, 0.01);
  float spread = (2.0 + inverse) * pow(max(1.0 - nh * nh, 1e-4), inverse * 0.5) / (2.0 * PI);
  return PI * spread * nl / (4.0 * (nl + nv - nl * nv) + 1e-3);
}
// Photographed cloth on whatever way the surface looks: the slope of its
// threads as a way in the space of the figure.
vec3 clothSides(vec3 place) {
  vec3 facing = abs(normalize(cross(dFdx(place), dFdy(place))));
  vec3 share = pow(facing + 1e-3, vec3(6.0));
  return share / (share.x + share.y + share.z);
}
vec4 clothWeave(vec3 place, float layer, float size) {
  vec3 share = clothSides(place);
  vec3 p = place / size;
  vec2 x = texture(uFabrics, vec3(p.z, -p.y, layer)).rg - 128.0 / 255.0;
  vec2 y = texture(uFabrics, vec3(p.x, -p.z, layer)).rg - 128.0 / 255.0;
  vec2 z = texture(uFabrics, vec3(p.x, -p.y, layer)).rg - 128.0 / 255.0;
  return vec4(2.0 * (vec3(0.0, x.y, x.x) * share.x + vec3(y.x, 0.0, y.y) * share.y + vec3(z.xy, 0.0) * share.z), 0.0);
}
#ifdef WHOLE_BODY
// A way along a surface before the pose, after it: `rest` is the place of the
// pixel before.
vec3 posedWay(vec3 way, vec3 rest) {
  vec3 rx = dFdx(rest), ry = dFdy(rest);
  float a = dot(rx, rx), b = dot(rx, ry), c = dot(ry, ry);
  float area = a * c - b * b;
  if (area < 1e-6 * a * c) return vec3(0.0);
  float u = dot(way, rx), v = dot(way, ry);
  vec3 moved = (dFdx(vObject) * (u * c - v * b) + dFdy(vObject) * (v * a - u * b)) / area;
  // Cloth that hangs far from its pattern is no coarser for that.
  return moved * min(1.0, length(way) / max(length(moved), 1e-9));
}
#endif
// Its tone (a logarithm) and roughness, relative to their mean.
vec4 clothTone(vec3 place, float layer, float size) {
  vec3 share = clothSides(place);
  vec3 p = place / size;
  vec2 tone = texture(uFabrics, vec3(p.z, -p.y, layer)).ba * share.x;
  tone += texture(uFabrics, vec3(p.x, -p.z, layer)).ba * share.y;
  tone += texture(uFabrics, vec3(p.x, -p.y, layer)).ba * share.z;
  return vec4((tone - 128.0 / 255.0) * 2.0, 0.0, 0.0);
}
#ifdef STYLED
// Distance that the outlines of the marks reach, for a half side of 1. Must
// match tools/build_marks.py.
const float MARK_REACH = 0.125;
// Way to the outline (inside is positive) and shading of a drawing at a place
// in its square, from -1 to 1 with y up. `pixel` is how much of it a pixel covers.
vec2 markAt(float layer, vec2 at, float pixel) {
  vec2 read = textureLod(uMarks, vec3(at.x * 0.5 + 0.5, 0.5 - at.y * 0.5, layer), max(log2(pixel * 128.0), 0.0)).rg;
  float inside = step(max(abs(at.x), abs(at.y)), 1.0);
  return mix(vec2(-MARK_REACH, 0.0), vec2((read.x * 2.0 - 1.0) * MARK_REACH, read.y), inside);
}
float covering(float way, float pixel) { return clamp(way / max(pixel, 1e-6) + 0.5, 0.0, 1.0); }
// Share of the second color at a place of a shirt (m, from the middle of the
// neckline), `depth` in front of the middle of the trunk. `arm` is the way
// around a sleeve, and `along` it.
float shirtPattern(vec2 at, float depth, float along, vec2 arm, float pixel) {
  int design = int(uStrip.x + 0.5);
  bool sleeve = along > 0.0;
  float turn = atan(arm.y, arm.x);
  float way = -1.0;
  if (design == 1) {
    float x = sleeve ? turn * 0.14 / 2.0944 : at.x + 0.035;
    way = 0.035 - abs(mod(x, 0.14) - 0.035);
  } else if (design == 2) {
    float x = sleeve ? turn * 0.036 / 0.62832 : at.x + 0.018;
    way = 0.0024 - abs(mod(x, 0.036) - 0.018);
  } else if (design == 3) {
    float y = sleeve ? along + 0.02 : at.y;
    way = 0.0325 - abs(mod(y + 0.02, 0.13) - 0.0325);
  } else if (design == 4) {
    way = sleeve ? -1.0 : 0.058 - abs(at.x * 0.70 - (at.y + 0.20) * 0.71);
  } else if (design == 5) {
    way = sleeve ? -1.0 : at.x;
  } else if (design == 6) {
    way = sleeve ? -1.0 : min(abs(at.x), abs(at.y + 0.23)) * sign(at.x * (at.y + 0.23)) * -1.0;
  } else if (design == 7) {
    way = sleeve ? -1.0 : 0.062 - abs(at.x);
  } else if (design == 8) {
    // From side to side of the chest; the back is for the number.
    way = sleeve ? -1.0 : min(0.058 - abs(at.y + 0.215), depth);
  } else if (design == 9) {
    vec2 cell = sleeve ? vec2(turn * 0.18 / 2.0944, along + 0.02) : at + vec2(0.045, 0.02);
    vec2 to = 0.045 - abs(mod(cell, 0.18) - 0.045);
    way = min(abs(to.x), abs(to.y)) * sign(to.x * to.y);
  } else if (design == 10) {
    way = along;
  } else if (design == 11) {
    // Down from the neck over the shoulders, and along the sleeves.
    way = sleeve ? cos(turn) * 0.05 - 0.022 : at.y + 0.034 + 0.10 * abs(at.x);
  }
  // Stripes that are thinner than a pixel turn into a mixture.
  float share = design == 2 ? 0.133 : 0.5;
  float even = design == 2 ? smoothstep(0.012, 0.03, pixel) : smoothstep(0.05, 0.12, pixel);
  return mix(covering(way, pixel), share, design > 0 && design < 4 || design == 9 ? even : 0.0);
}
// How much of a number covers a place, with 1.7 as its height.
float numberAt(vec2 at, float pixel) {
  float way = markAt(uNumber.y, at - vec2(uNumber.z, 0.0), pixel).x;
  if (uNumber.x > -0.5) way = max(way, markAt(uNumber.x, at + vec2(uNumber.z, 0.0), pixel).x);
  return covering(way, pixel);
}
// Color of the patch behind a number and share of it; then the number itself.
void printNumber(inout vec3 cloth, inout float printed, vec2 at, float height, float pixel) {
  vec2 place = at / height * 1.7;
  float fine = pixel / height * 1.7;
  if (max(abs(place.x) - 0.95, abs(place.y)) > 1.15) return;
  if (uNumberInk.w > 0.5) {
    vec2 out_ = abs(place) - vec2(uNumber.z + 0.40, 0.88);
    float patched = covering(0.12 - length(max(out_, 0.0)) - min(max(out_.x, out_.y), 0.0), fine);
    cloth = mix(cloth, uNumberPatch, patched);
  }
  float ink = numberAt(place, fine);
  cloth = mix(cloth, uNumberInk.rgb, ink);
  printed = max(printed, ink);
}
// The crest: its color, and its share.
vec4 crestAt(vec2 at, float pixel) {
  vec2 p = at / uCrest.w;
  float fine = pixel / uCrest.w;
  float way = markAt(10.0 + uCrest.x, p, fine).x;
  if (way <= -MARK_REACH * 0.98) return vec4(0.0);
  int parts = int(uCrest.y + 0.5);
  float second = 0.0;
  if (parts == 1) second = covering(p.x, fine);
  else if (parts == 2) second = covering(min(abs(p.x), abs(p.y)) * sign(p.x * p.y), fine);
  else if (parts == 3) second = covering(0.30 - abs(p.y), fine);
  else if (parts == 4) second = covering(0.24 - abs(p.x - p.y) * 0.7071, fine);
  else if (parts == 5) second = covering(0.13 - abs(mod(p.x + 0.13, 0.52) - 0.13), fine);
  vec3 color = mix(uCrestColors[0], uCrestColors[1], second);
  // The symbol stands on a round field of one color.
  float symbol = markAt(19.0 + uCrest.z, p / 0.50, fine / 0.50).x;
  if (parts > 0) {
    float field = 0.56 - length(p);
    color = mix(color, uCrestInk, covering(field + 0.05, fine));
    color = mix(color, uCrestColors[0], covering(field, fine));
  }
  color = mix(color, uCrestInk, covering(symbol, fine / 0.50));
  color = mix(uCrestInk, color, covering(way - 0.075, fine));
  color = mix(uCrestColors[1], color, covering(way - 0.022, fine));
  return vec4(color, covering(way, fine));
}
// A shirt with its pattern, number and crest.
vec3 shirtColor(vec2 at, float depth, float along, vec2 arm, float pixel, out float printed) {
  printed = 0.0;
  vec3 cloth = mix(uKitPrimary, uKitSecondary, shirtPattern(at, depth, along, arm, pixel));
  if (along > 0.0) {
    // The armband of a captain, around the left sleeve.
    if (uArmband.w > 0.5 && at.x > 0.0) {
      float band = covering(0.031 - abs(along - 0.128), pixel);
      vec2 place = vec2(-atan(arm.y, arm.x) * 0.055, 0.128 - along) / 0.021;
      float letter = covering(markAt(10.0, place, pixel / 0.021).x, pixel / 0.021);
      float light = dot(uArmband.rgb, vec3(0.2126, 0.7152, 0.0722));
      cloth = mix(cloth, mix(uArmband.rgb, vec3(light > 0.2 ? 0.02 : 0.75), letter), band);
      printed = band * 0.5;
    }
    return cloth;
  }
  if (depth > 0.0) {
    if (uNumber.w > 0.5) printNumber(cloth, printed, at + vec2(0.0, 0.215), uNumberSize.y, pixel);
    if (uCrest.x > 0.5) {
      vec4 crest = crestAt(at - vec2(0.093, -0.083), pixel);
      cloth = mix(cloth, crest.rgb, crest.a);
      printed = max(printed, crest.a * 0.6);
    }
  } else if (uNumber.w > 0.5) {
    printNumber(cloth, printed, vec2(-at.x, at.y + 0.055 + uNumberSize.x * 0.5), uNumberSize.x, pixel);
  }
  return cloth;
}
// Share of a stripe `half_` wide in a pattern that repeats at whole numbers.
float striped(float way, float half_, float pixel) {
  float off = abs(fract(way) - 0.5);
  float soft = clamp(pixel, 0.004, 0.5);
  return smoothstep(0.5 - half_ - soft, 0.5 - half_ + soft, off);
}
// Tape that throws the light back.
const vec3 TAPE = vec3(0.56, 0.57, 0.58);
// What the uniforms of some trades have on them; the numbers are those of
// `Print` in face-core. The arguments are those of `garmentColor`.
vec3 uniformColor(vec3 base, int print, float turn, float radius, float down, float along, float pixel) {
  vec3 trim = uGarmentTrim.rgb;
  bool sleeve = along > 0.05;
  if (print == 1) {
    // Two rows of squares around the chest.
    vec2 at = vec2(turn * 44.0, (down - 0.205) / 0.021);
    if (sleeve || at.y < 0.0 || at.y > 2.0) return base;
    float fine = pixel / 0.021;
    float odd = sin(at.x * 3.14159265) * sin(at.y * 3.14159265);
    vec3 other = mix(base, vec3(0.07, 0.20, 0.52), 0.8);
    return mix(other, trim, smoothstep(-fine, fine, odd));
  }
  if (print == 2 || print == 3) {
    vec3 cloth = base;
    if (print == 3) {
      // The vest ends at the shoulders, and is open at the front.
      float inside = min(-0.004 - along, down - 0.012);
      if (abs(turn) < 0.25) inside = min(inside, radius * abs(sin(turn * 6.2831853)) - 0.006);
      if (along > -0.004) inside = -0.004 - along;
      cloth = mix(base, trim, covering(inside, pixel));
      if (inside < 0.0) return cloth;
    }
    float tape = 1.0;
    if (sleeve) tape = abs(along - 0.135) - 0.025;
    else tape = min(abs(down - 0.300), abs(down - 0.425)) - 0.025;
    if (!sleeve && down < 0.300) {
      // Over the shoulders, too.
      tape = min(tape, abs(radius * abs(sin(turn * 6.2831853)) - 0.085) - 0.025);
    }
    // A line of the other color along both edges.
    if (print == 2) cloth = mix(cloth, trim, covering(0.012 - tape, pixel));
    return mix(cloth, TAPE, covering(-tape, pixel));
  }
  if (print == 4) {
    if (sleeve || abs(turn) > 0.25) return base;
    float across = abs(radius * sin(turn * 6.2831853)) - 0.052;
    float row = (down - 0.075) / 0.082;
    vec2 at = vec2(across, (fract(row) - 0.5) * 0.082);
    float button = covering(0.0068 - length(at), pixel) * step(0.0, row) * step(row, 4.0);
    return mix(base, trim, button);
  }
  // Shoulders and the top of the sleeves.
  return mix(base, trim, covering(sleeve ? 0.045 - along : 0.115 - down - 0.10 * radius, pixel));
}
// Way (m) down from the neckline over the cloth of a top. The shoulders are
// flat: by height alone, a pattern would be as broad as they are.
float laid(float aside, float front, float down) {
  const float ROUND = 0.07;
  float top = uShoulders.x + uShoulders.y * (sqrt(pow(aside - 0.07, 2.0) + 0.0004) + aside - 0.07) * 0.5;
  float below = max(down - top, 0.0);
  if (below >= ROUND) return down + ROUND * 0.5708;
  return top + ROUND * atan(abs(front - uShoulders.z) + 1e-5, ROUND - below);
}
// Colors of street tops: `turn` goes once around the trunk, `radius` is the way
// from its middle and `down` that from the collar (m); `along` and `around` are
// the same on the sleeves.
vec3 garmentColor(float turn, float radius, float down, float along, float around, float pixel) {
  vec3 base = uGarment.rgb;
  int print = int(uGarmentTrim.w + 0.5);
  if (print > 0) return uniformColor(base, print, turn, radius, down, along, pixel);
  if (uGarment.w < 0.5) return base;
  bool sleeve = along > 0.0;
  // Cloth is cut from flat pieces: its threads go straight up from the hem to
  // the shoulders, and only at the sides, under the arms, around the trunk.
  float across = radius * abs(sin(turn * 6.2831853));
  float side = min(abs(turn), 0.5 - abs(turn)) * 6.2831853 * 0.15;
  vec2 at = sleeve ? vec2(around * 0.42, along) : vec2(mix(across, side, smoothstep(0.08, 0.17, across) * smoothstep(0.17, 0.27, down)), laid(across, radius * cos(turn * 6.2831853), down));
  if (uGarment.w < 1.5) {
    // Shirts have thin stripes that go down, the others broad ones around.
    if (vSurface.x > 14.5 && vSurface.x < 15.5) {
      return mix(base, uGarmentTrim.rgb, striped(at.x / 0.019 + 0.5, 0.09, pixel / 0.019) * 0.85);
    }
    return mix(base, uGarmentTrim.rgb, striped(at.y / 0.034, 0.17, pixel / 0.034));
  }
  // Checks: broad bands in both directions and a thin line between them.
  const float EVERY = 0.062;
  vec2 way = at / EVERY;
  float fine = pixel / EVERY;
  vec2 broad = vec2(striped(way.x, 0.21, fine), striped(way.y, 0.21, fine));
  vec2 thin = vec2(striped(way.x + 0.5, 0.025, fine), striped(way.y + 0.5, 0.025, fine));
  vec3 color = mix(base, uGarmentTrim.rgb, (broad.x + broad.y) * 0.42);
  return mix(color, mix(base, uGarmentTrim.rgb, 0.9), max(thin.x, thin.y) * 0.55);
}
// How much of a scar there is, measured from the front as its ends are.
float scarAt(vec3 p) {
  if (uScar[0].w <= 0.0 || p.z < 0.03) return 0.0;
  vec2 way = uScar[1].xy - uScar[0].xy;
  float t = clamp(dot(p.xy - uScar[0].xy, way) / dot(way, way), 0.0, 1.0);
  vec2 off = p.xy - uScar[0].xy - way * t;
  float wander = (noise3(p * 260.0) - 0.5) * 0.0011 + (noise3(p * 900.0) - 0.5) * 0.0005;
  float wide = uScar[0].w * (1.0 - 0.75 * pow(abs(2.0 * t - 1.0), 3.0)) * (0.75 + 0.6 * noise3(p * 420.0));
  return 1.0 - smoothstep(0.55, 1.5, abs(length(off) + wander) / wide);
}
vec3 scarred(vec3 skin, float scar) {
  // Old ones: paler than the skin around them, a little rosy on fair skin.
  vec3 healed = mix(skin * vec3(1.42, 1.28, 1.26) + vec3(0.030, 0.018, 0.016), skin * vec3(1.05, 0.93, 0.93) + vec3(0.040, 0.026, 0.026), uSkinLightness);
  return mix(skin, healed, scar * 0.85);
}
// Skin without pigment. `region` is how likely it is at the place, and `p` is
// the same on both sides of the body.
vec3 unpigmented(vec3 skin, vec3 p, float region) {
  if (uWorn.y < 0.5) return skin;
  vec3 q = p + uWorn.w * 0.37;
  float edge = noise3(q * 42.0) * 0.55 + noise3(q * 105.0) * 0.3 + noise3(q * 320.0) * 0.15;
  float amount = region + (edge - 0.5) * 1.5 - mix(0.78, 0.30, (uWorn.y - 1.0) * 0.5);
  float bare = smoothstep(0.0, 0.045, amount);
  // Islands of color around the pores.
  bare *= 1.0 - 0.8 * smoothstep(0.62, 0.74, noise3(q * 260.0)) * (1.0 - smoothstep(0.05, 0.3, amount));
  float light = dot(skin / max(uSkin, vec3(0.01)), vec3(0.3333));
  return mix(skin, vec3(0.64, 0.43, 0.345) * clamp(light, 0.4, 1.3), bare);
}
// Ink in the skin: `way` and `shade` as in markAt, `pixel` in the same units.
vec3 inked(vec3 skin, vec2 read, float pixel, vec3 hue) {
  // It spreads a little over the years.
  float ink = covering(read.x, max(pixel, 0.014)) * 0.94;
  vec3 dark = skin * vec3(0.10, 0.115, 0.13) + vec3(0.004, 0.006, 0.008);
  float wash = read.y * (1.0 - ink);
  vec3 washed = uWorn.x > 0.5 ? skin * hue : mix(skin, dark, 0.62);
  return mix(mix(skin, washed, wash), dark, ink);
}
// Colors of ink; its hue changes from one drawing to the next.
vec3 inkHue(float pick) {
  int which = int(mod(pick, 5.0));
  if (which == 0) return vec3(0.85, 0.12, 0.10);
  if (which == 1) return vec3(0.13, 0.42, 0.24);
  if (which == 2) return vec3(0.12, 0.30, 0.62);
  if (which == 3) return vec3(0.95, 0.52, 0.10);
  return vec3(0.42, 0.18, 0.50);
}
// One drawing with its middle at 0, as large as `size` (m) in each direction.
vec3 tattooed(vec3 skin, float kind, vec2 at, float size, float pixel) {
  return inked(skin, markAt(34.0 + kind, at / size, pixel / size), pixel / size, inkHue(kind + uWorn.w));
}
const float FLOWERS[5] = float[5](9.0, 12.0, 10.0, 18.0, 11.0);
const float FORMS[5] = float[5](4.0, 5.0, 3.0, 7.0, 6.0);
const float WATER[5] = float[5](16.0, 20.0, 8.0, 12.0, 16.0);
const float MIXED[8] = float[8](9.0, 15.0, 17.0, 22.0, 19.0, 23.0, 21.0, 24.0);
// A sleeve of drawings from the shoulder to the wrist. `turn` is the way around
// the arm (rad) and `along` the way down (m).
vec3 sleeveOfInk(vec3 skin, int kind, float turn, float along, float side, float pixel) {
  const float ROW = 0.082;
  float radius = mix(0.050, 0.030, smoothstep(0.05, 0.45, along));
  float covers = smoothstep(0.462, 0.460, along) * smoothstep(0.02, 0.06, along);
  if (covers <= 0.0) return skin;
  float row = floor(along / ROW);
  float around = turn / 6.2831853 * 3.0 + 0.5 * mod(row, 2.0) + side * 0.37;
  float column = floor(around);
  float cell = mod(column, 3.0) + 3.0 * row + 31.0 * side + uWorn.w;
  vec2 at = vec2((fract(around) - 0.5) * 2.0943951 * radius, (0.5 - fract(along / ROW)) * ROW);
  float lean = (hash31(vec3(cell, 5.0, 1.0)) - 0.5) * 1.1;
  at = vec2(at.x * cos(lean) - at.y * sin(lean), at.x * sin(lean) + at.y * cos(lean));
  float pick = hash31(vec3(cell, 2.0, 9.0));
  float drawing = MIXED[int(pick * 7.99)];
  if (kind == 0) drawing = FLOWERS[int(pick * 4.99)];
  if (kind == 1) drawing = FORMS[int(pick * 4.99)];
  if (kind == 2) drawing = WATER[int(pick * 4.99)];
  float size = 0.040;
  vec2 read = markAt(34.0 + drawing, at / size, pixel / size);
  // Between them, smoke that leaves a line of skin around each.
  vec3 q = vec3(cos(turn) * 2.2, sin(turn) * 2.2, along * 34.0) + side * 9.0 + uWorn.w;
  float smoke = smoothstep(0.35, 0.75, noise3(q * 1.6) * 0.65 + noise3(q * 4.0) * 0.35);
  float grain = 0.75 + 0.5 * noise3(vec3(turn * 40.0, along * 1400.0, 3.0));
  smoke = mix(0.30, 0.95, smoke) * grain * smoothstep(-0.055, -0.105, read.x);
  vec3 dark = skin * vec3(0.10, 0.115, 0.13) + vec3(0.004, 0.006, 0.008);
  vec3 filled = mix(skin, uWorn.x > 0.5 && kind == 2 ? skin * vec3(0.12, 0.30, 0.55) : dark, clamp(smoke, 0.0, 0.9) * 0.8);
  vec3 drawn = inked(filled, read, pixel / size, inkHue(cell));
  return mix(skin, drawn, covers);
}
// Tattoos on arms and legs. `limb` is 1 and 2 for the right and left arm, 3 and
// 4 for the legs, and `way` goes around it as in body-core's `go_around`.
vec3 limbInk(vec3 skin, int limb, vec2 way, float along, float height, float pixel) {
  bool left = limb == 2 || limb == 4;
  if (limb <= 2) {
    float kind = left ? uTattoos.y : uTattoos.x;
    if (kind < 0.5) return skin;
    vec2 place = left ? uTattooPlaces.zw : uTattooPlaces.xy;
    float turn = atan(way.y, way.x);
    if (kind > 24.5) return sleeveOfInk(skin, int(kind - 24.5), turn, along, left ? 1.0 : 0.0, pixel);
    // Seen from the outside, the front is on the right of the right arm.
    float mirror = left ? -1.0 : 1.0;
    if (kind < 2.5 || kind > 19.5 && kind < 20.5) {
      // These go around the arm: two drawings meet on both sides.
      vec2 at = vec2(fract(turn / 3.14159265 + 0.5) * 2.0 - 1.0, (place.y - along) / 0.060);
      return inked(skin, markAt(34.0 + kind, at, pixel / 0.060), pixel / 0.060, inkHue(kind + uWorn.w));
    }
    float off = turn - place.x;
    off -= 6.2831853 * floor(off / 6.2831853 + 0.5);
    return tattooed(skin, kind, vec2(off * 0.040 * mirror, place.y - along), 0.056, pixel);
  }
  // Odd ones are on the right calf.
  if (uTattoos.z < 0.5 || (mod(uTattoos.z, 2.0) > 0.5) == left) return skin;
  float turn = atan(way.y, way.x) - 0.55;
  if (uTattoos.z < 2.5) {
    vec2 at = vec2(fract(turn / 2.0943951) * 2.0 - 1.0, (height - 0.33) / 0.062);
    return inked(skin, markAt(34.0 + uTattoos.z, at, pixel / 0.062), pixel / 0.062, inkHue(uTattoos.z + uWorn.w));
  }
  return tattooed(skin, uTattoos.z, vec2(turn * 0.058 * (left ? -1.0 : 1.0), height - 0.33), 0.072, pixel);
}
#endif
// Pre-integrated skin diffusion (Penner & Borshukov): red follows the smooth
// geometric normal, green/blue the detailed normal (cheap normal blurring).
vec3 skinDiffuse(float nlGeometric, float nlDetail, float curvature) {
  vec2 size = vec2(textureSize(uSkinLut, 0));
  vec2 scale = (size - 1.0) / size;
  vec2 offset = 0.5 / size;
  float v = clamp(curvature / uSkinLutCurvature, 0.0, 1.0) * scale.y + offset.y;
  vec3 broad = texture(uSkinLut, vec2(clamp(nlGeometric * 0.5 + 0.5, 0.0, 1.0) * scale.x + offset.x, v)).rgb;
  vec3 detail = texture(uSkinLut, vec2(clamp(nlDetail * 0.5 + 0.5, 0.0, 1.0) * scale.x + offset.x, v)).rgb;
  vec3 falloff = vec3(broad.r, detail.g, detail.b);
  return falloff * falloff;
}
// Scattered light bleeds red into the key-light penumbra.
vec3 skinShadow(float visibility, float hair) {
  if (uSkinDetail2.z > 0.5) {
    // Red travels furthest: its shadow starts later and ends softer.
    // Not between the roots of the hair, where many small ones add up.
    vec3 reach = mix(vec3(0.68, 0.84, 0.92), vec3(0.88, 0.88, 0.88), hair);
    return pow(vec3(clamp(visibility, 0.0, 1.0)), reach);
  }
  return clamp(vec3(visibility) + vec3(0.62, 0.16, 0.04) * visibility * (1.0 - visibility), 0.0, 1.0);
}
float gaussian3(vec3 p, vec3 center, vec3 radius) { vec3 d = (p - center) / radius; return exp(-dot(d, d)); }
// Surface-attached regional masks (template space + official fields):
// x redness (nose, cheeks, ears, perioral), y under-eye, z T-zone, w cheeks.
vec4 skinRegionMasks() {
  vec3 t = vTemplate;
  float front = smoothstep(0.35, 0.75, vC.y);
  float lipFree = 1.0 - smoothstep(0.05, 0.5, vA.x);
  float nose = max(gaussian3(t, uRegionAnchors[0], vec3(0.011, 0.012, 0.014)), 0.85 * max(gaussian3(t, uRegionAnchors[1], vec3(0.0075, 0.007, 0.01)), gaussian3(t, uRegionAnchors[2], vec3(0.0075, 0.007, 0.01))));
  float perioral = gaussian3(t, uRegionAnchors[5] + vec3(0.0, 0.002, 0.0), vec3(0.03, 0.021, 0.03)) * lipFree * front;
  vec3 cheekOffset = vec3(0.0105, -0.03, -0.012);
  float cheekApples = max(gaussian3(t, uRegionAnchors[3] + cheekOffset * vec3(-1.0, 1.0, 1.0), vec3(0.021, 0.019, 0.05)),
                          gaussian3(t, uRegionAnchors[4] + cheekOffset, vec3(0.021, 0.019, 0.05)));
  float cheeks = cheekApples * smoothstep(0.05, 0.6, vD.z) * lipFree;
  float redness = clamp(0.62 * nose + 0.58 * cheeks + mix(0.75, 0.3, uSkinDetail2.z) * vB.z + 0.3 * perioral, 0.0, 1.0);
  vec3 lidOffset = vec3(0.0, -0.0088, 0.0015);
  float underEye = max(gaussian3(t, uRegionAnchors[3] + lidOffset + vec3(0.003, 0.0, 0.0), vec3(0.015, 0.0075, 0.012)),
                       gaussian3(t, uRegionAnchors[4] + lidOffset - vec3(0.003, 0.0, 0.0), vec3(0.015, 0.0075, 0.012)));
  underEye *= (1.0 - vB.w) * front;
  float forehead = gaussian3(t, uRegionAnchors[7] + vec3(0.0, 0.034, -0.006), vec3(0.034, 0.024, 0.05)) * (1.0 - smoothstep(-10.0, 0.0, vC.x)) * front;
  float chin = gaussian3(t, uRegionAnchors[6] + vec3(0.0, 0.009, 0.004), vec3(0.016, 0.012, 0.02));
  float tzone = clamp(max(max(forehead, nose), chin * lipFree), 0.0, 1.0);
  return vec4(redness, underEye, tzone, cheeks);
}
// Shaved-beard shadow region from the beard fields, independent of the beard control.
float beardShadowMask() {
  float full = (1.0 - smoothstep(-12.0, 3.0, vE.x + 6.0)) * smoothstep(-10.0, 6.0, vE.y) * smoothstep(0.2, 0.65, vC.y);
  float dx = abs(vE.z);
  float dy = vE.w;
  float upperLip = (1.0 - smoothstep(16.0, 26.0, dx + max(dy - 6.0, 0.0) * 0.6)) * smoothstep(1.0, 4.5, dy) * (1.0 - smoothstep(10.0, 15.0, dy + dx * 0.08)) * smoothstep(0.55, 0.8, vC.y);
  return clamp(max(full, upperLip), 0.0, 1.0) * (1.0 - smoothstep(0.05, 0.4, vA.x)) * (1.0 - vA.y) * (1.0 - vB.z);
}

// Finer skin detail of faces with continuous traits (uSkinDetail2.z).
vec3 skinPlace() { return vTemplate + uSkinMottleOffset * 0.1; }
float skinPits(vec3 p, float footprint) {
  return smoothstep(0.52, 0.86, noise3(p * 1400.0)) * (1.0 - smoothstep(0.0003, 0.0009, footprint));
}
// Relief (m): soft unevenness of the skin, and pores where it is oily.
float skinRelief(vec3 p, float footprint, float pores, float lip) {
  float soft = (noise3(p * 340.0) - 0.5) * 0.0002 * (1.0 - smoothstep(0.0012, 0.003, footprint));
  float middle = (noise3(p * 820.0) - 0.5) * 0.00018 * (1.0 - smoothstep(0.0005, 0.0013, footprint));
  float pits = skinPits(p, footprint) * 0.00017;
  // Vertical lines on the lips.
  float lines = noise3(p * vec3(1100.0, 160.0, 200.0)) * 0.00028 * (1.0 - smoothstep(0.0004, 0.0011, footprint));
  return mix(soft * (0.5 + pores) + middle * (0.35 + pores) - pits * pores, lines, lip);
}
// Place in the scanned skin, and how much of it there is (xy, weight).
const vec3 SCAN_REGION = vec3(0.25, 0.33, 0.5);
vec3 scanPlace() {
  vec2 uv = (vUv - SCAN_REGION.xy) / SCAN_REGION.z;
  // The sides of the face are stretched in the layout.
  vec2 edge = smoothstep(vec2(0.1, 0.05), vec2(0.28, 0.2), uv) * (1.0 - smoothstep(vec2(0.72, 0.85), vec2(0.9, 1.0), uv));
  uv.x = uSkinScan.x < 0.0 ? 1.0 - uv.x : uv.x;
  // The features stay in place, the pores between them are different on everyone.
  vec3 at = vTemplate * 21.0 + vec3(uSkinOwn.zw, 0.0);
  vec2 moved = vec2(noise3(at), noise3(at + 13.0)) - 0.5;
  return vec3(uv + moved * 0.03, edge.x * edge.y);
}
// Folds of the skin where muscles press it together: height (valleys below
// zero) of all of them at their present depth, twice.
vec2 wrinkleHeight(vec2 uv, vec2 dx, vec2 dy) {
  vec2 at = (uv - SCAN_REGION.xy) / SCAN_REGION.z;
  float height = dot((textureGrad(uWrinkleMap, vec3(at, 0.0), dx, dy) - 128.0 / 255.0) * 2.0, uWrinkles);
  if (uWrinklesAge.y <= 0.0) return vec2(height);
  // The second picture has what comes with the years. Those lines are too
  // shallow to be as dark: the last value is for the color.
  vec4 fine = (textureGrad(uWrinkleMap, vec3(at, 1.0), dx, dy) - 128.0 / 255.0) * 2.0 * uWrinklesAge;
  return height + vec2(dot(fine, vec4(1.0)), dot(fine, vec4(0.70, 0.42, 0.55, 0.75)));
}
// Fine relief of the skin, -1..1: shares of forehead, cheek, nose and chin, 4 cm a tile.
const vec2 MICRO_TILES = vec2(13.3, 12.2);
vec4 microLevel(vec2 at, vec2 dx, vec2 dy) {
  vec4 level = mix(textureGrad(uSkinMicro, vec3(at, uSkinMicroAge.x), dx, dy), textureGrad(uSkinMicro, vec3(at, uSkinMicroAge.y), dx, dy), uSkinMicroAge.z);
  return (level - 128.0 / 255.0) * 3.0 * uSkinMicroAge.w;
}
float microRelief(vec2 at, vec2 dx, vec2 dy, vec4 shares) {
  // Those of the ages have lips there; their chin is like the cheeks.
  vec4 level = microLevel(at, dx, dy).rgbg * uSkinPerson.y;
  if (uSkinPerson.z > 0.0) level += (textureGrad(uSkinMicro, vec3(at, uSkinPerson.x), dx, dy) - 128.0 / 255.0) * 3.0 * uSkinPerson.z;
  return dot(level, shares);
}
#ifdef WHOLE_BODY
// The same on arms, hands and legs, on whatever way they look.
vec4 bodyMicro(vec3 place) {
  vec3 facing = abs(normalize(cross(dFdx(place), dFdy(place))));
  vec3 share = pow(facing + 1e-3, vec3(6.0));
  share /= share.x + share.y + share.z;
  vec3 p = place / 0.045;
  vec3 kinds = vec3(0.25, 0.75, 0.0);
  float height = dot(microLevel(p.zy, dFdx(p.zy), dFdy(p.zy)).rgb, kinds) * share.x;
  height += dot(microLevel(p.xz, dFdx(p.xz), dFdy(p.xz)).rgb, kinds) * share.y;
  height += dot(microLevel(p.xy, dFdx(p.xy), dFdy(p.xy)).rgb, kinds) * share.z;
  return vec4(height);
}
#endif
// Place in the relief of the lips; must match `tools/build_skin_micro.py`.
vec2 lipPlace(vec3 p) { return vec2(p.x / 0.056, (0.2322 - p.y) / 0.028) + 0.5; }
// Relative color of a face in the 18 pictures of `tSkinAges`, 5 in a row.
vec3 ageTile(float index, vec2 uv, vec2 dx, vec2 dy) {
  const float TILE = 400.0 / 2048.0;
  vec2 corner = vec2(mod(index, 5.0), floor(index / 5.0));
  // Nothing from the neighbor, not even in the reduced copies.
  vec2 at = (corner + clamp(uv, 0.02, 0.98)) * TILE;
  return textureGrad(uSkinAges, at, dx * TILE, dy * TILE).rgb - 128.0 / 255.0;
}
vec3 ageTone(vec2 uv, vec2 dx, vec2 dy) {
  float young = min(floor(uSkinAge.z), 1.0), older = uSkinAge.z - young;
  vec3 light = mix(ageTile(uSkinAge.x + young, uv, dx, dy), ageTile(uSkinAge.x + young + 1.0, uv, dx, dy), older);
  vec3 dark = mix(ageTile(uSkinAge.y + young, uv, dx, dy), ageTile(uSkinAge.y + young + 1.0, uv, dx, dy), older);
  return exp(mix(dark, light, smoothstep(0.3, 0.6, uSkinLightness)) * 1.2 * uSkinAge.w);
}
// Normal of a surface with a relief of its own (m).
vec3 raised(vec3 normal, float height) {
  vec3 px = dFdx(vViewPosition), py = dFdy(vViewPosition);
  vec3 rx = cross(py, normal), ry = cross(normal, px);
  float area = dot(px, rx);
  // Divided by the size of the pixel: products of small ones vanish.
  vec3 slope = (dFdx(height) * rx + dFdy(height) * ry) / (abs(area) < 1e-14 ? 1e-14 : area);
  return safeNormalize(normal - slope * min(1.0, 1.2 / max(length(slope), 1e-4)), normal);
}
// Scattered round spots: at most one per cell of a grid, sliced by the skin.
float skinSpots(vec3 p, float cell, float chance, vec2 radii, float softness, float footprint) {
  vec3 q = p / cell;
  vec3 id = floor(q);
  if (hash31(id + 3.0) > chance) return 0.0;
  vec3 center = 0.3 + 0.4 * vec3(hash31(id + 11.0), hash31(id + 23.0), hash31(id + 41.0));
  float radius = mix(radii.x, radii.y, pow(hash31(id + 59.0), 2.0));
  float distance_ = length(fract(q) - center) * cell + (noise3(p * 700.0) - 0.5) * radius * 0.6;
  float edge = max(radius * softness, footprint);
  return (1.0 - smoothstep(radius - edge, radius + edge, distance_)) * min(1.0, radius / footprint);
}

// Freckles: like skinSpots, but crowded in places and of uneven strength.
float freckles(vec3 p, float cell, float chance, vec2 radii, float footprint) {
  vec3 q = p / cell;
  vec3 id = floor(q);
  float crowd = smoothstep(0.2, 0.65, noise3(id * cell * 110.0 + 4.0));
  if (hash31(id + 5.0) > chance * crowd) return 0.0;
  vec3 center = 0.25 + 0.5 * vec3(hash31(id + 13.0), hash31(id + 29.0), hash31(id + 43.0));
  float radius = mix(radii.x, radii.y, pow(hash31(id + 61.0), 2.5));
  float distance_ = length(fract(q) - center) * cell + (noise3(p * 1500.0) - 0.5) * radius * 1.1;
  float edge = max(radius * 0.55, footprint);
  return (1.0 - smoothstep(radius - edge, radius + edge, distance_)) * min(1.0, radius / footprint) * (0.3 + 0.7 * hash31(id + 71.0));
}
// Inside of the nostrils (template space), 0..1.
float nostrilMask() {
  vec3 d = vec3(abs(vTemplate.x), vTemplate.yz) - vec3(0.0074, 0.2615, 0.1333);
  const vec2 LONG = vec2(-0.346, 0.938);
  float along = dot(d.xz, LONG);
  float across = dot(d.xz, vec2(LONG.y, -LONG.x));
  return 1.0 - smoothstep(0.55, 1.2, length(vec3(along / 0.0072, across / 0.0036, d.y / 0.0052)));
}
// The border of the upper lip dips in the middle between two peaks.
float lipBow() {
  float across = abs(vTemplate.x);
  float dip = exp(-pow(across / 0.0036, 2.0)), peak = exp(-pow((across - 0.0068) / 0.0036, 2.0));
  return uFlags.w * (0.2 * peak - 0.32 * dip) * smoothstep(0.2345, 0.2375, vTemplate.y) * smoothstep(0.02, 0.2, vA.x);
}
// Shade where the lips meet, 0..1 (template space).
float lipSeam() {
  float side = clamp(pow(vTemplate.x / 0.0255, 2.0), 0.0, 1.0);
  float upper = mix(0.2345, 0.2307, side), lower = mix(0.2299, 0.2307, side);
  if (uSkinDetail2.z > 0.5) {
    upper -= 0.0008 * (1.0 - side);
    lower += 0.0005 * (1.0 - side);
  }
  return 1.0 - smoothstep(-0.0004, 0.0016 - 0.0003 * uSkinDetail2.z, max(vTemplate.y - upper, lower - vTemplate.y));
}

int nearestEye(vec3 p) { return distance(p, uEyeCenters[0].xyz) <= distance(p, uEyeCenters[1].xyz) ? 0 : 1; }
// Polar angle of the lid/eyeball contact line at an azimuth (periodic table).
float lidContactAngle(int eye, float azimuth) {
  float x = (azimuth + PI) / (2.0 * PI) * 32.0 - 0.5;
  float cell = floor(x);
  int a = int(mod(cell, 32.0));
  int b = int(mod(cell + 1.0, 32.0));
  return mix(uLidContact[eye * 8 + a / 4][a % 4], uLidContact[eye * 8 + b / 4][b % 4], x - cell);
}
// Distance (m) over the eyeball from p to the lid contact line (> 0 inside
// the eye opening) and the sine of p's azimuth (1 under the upper lid).
vec2 lidDistance(int eye, vec3 p) {
  vec3 axis = uEyeAxes[eye].xyz;
  vec3 up = uEyeUps[eye];
  vec3 d = normalize(p - uEyeCenters[eye].xyz);
  float polar = acos(clamp(dot(d, axis), -1.0, 1.0));
  float azimuth = atan(dot(d, up), dot(d, cross(up, axis)));
  return vec2((lidContactAngle(eye, azimuth) - polar) * uEyeCenters[eye].w, sin(azimuth));
}
// Signed distance (m) from p to the eyeball's outer envelope: the scleral
// sphere or the corneal dome, whichever is further out (mirrors the rig).
float eyeEnvelopeGap(int eye, vec3 p) {
  vec3 offset = p - uEyeCenters[eye].xyz;
  float distance_ = length(offset);
  vec3 direction = offset / max(distance_, 1e-6);
  vec3 toCornea = uEyeCenters[eye].xyz - uCorneas[eye].xyz;
  float b = dot(direction, toCornea);
  float discriminant = b * b - (dot(toCornea, toCornea) - uCorneas[eye].w * uCorneas[eye].w);
  return distance_ - max(uEyeCenters[eye].w, discriminant >= 0.0 ? -b + sqrt(discriminant) : 0.0);
}
// Fold of the upper lid: how deep in the groove (x) and how far up the skin
// that hangs over it (y), 0..1.
vec2 lidCrease() {
  // On the average head, so that it stays when the eye turns.
  vec2 p = vec2(abs(vTemplate.x), vTemplate.y);
  float u = (p.x - 0.01835) / 0.0255;
  if (uLidCrease.y <= 0.0 || u < -0.1 || u > 1.3 || abs(p.y - 0.305) > 0.014 || vTemplate.z < 0.09) return vec2(0.0);
  float inside = clamp(u, 0.0, 1.0);
  float edge = 0.2989 + 0.00105 * u + 0.0144 * pow(max(inside * (1.0 - inside), 1e-5), 0.6);
  float height = uLidCrease.x * mix(uLidCrease.z, 1.0, smoothstep(0.0, 0.45, u)) * mix(1.0, 0.8, smoothstep(0.6, 1.1, u));
  float along = smoothstep(0.0, 0.22, u) * (1.0 - smoothstep(0.85, 1.2, u));
  float offset = p.y - edge - height + (noise3(vTemplate * 420.0) - 0.5) * 0.0003;
  float groove = exp(-pow(offset / (offset > 0.0 ? 0.0005 : 0.0009), 2.0));
  float roll = smoothstep(0.0, 0.0008, offset) * (1.0 - smoothstep(0.0014, 0.0048, offset));
  return vec2(groove, roll) * along * (1.0 - vB.w);
}
// Eye occlusion: lid thickness, lashes and the tear meniscus shade a band of
// the eyeball along the contact line, wider and darker under the upper lid.
float eyeOcclusion(int eye, vec3 p) {
  vec2 lid = lidDistance(eye, p);
  float upper = smoothstep(-0.25, 0.35, lid.y);
  return mix(mix(0.52, 0.34, upper), 1.0, smoothstep(0.0, mix(0.0011, 0.0027, upper), lid.x));
}
// Iris point seen through the cornea: when the view ray enters the corneal
// cap (the dome inside the limbus), it refracts (air to aqueous humour,
// n = 1.336) and meets the iris plane. Every eyeball fragment behind the cap
// uses it, including sclera seen past the limbus at grazing views, so the
// iris gets its depth, parallax and magnification without a seam.
bool refractedIrisPoint(int eye, vec3 p, out vec3 irisPoint) {
  irisPoint = p;
  vec3 axis = uIrisNormals[eye].xyz;
  vec3 irisCenter = uIrisCenters[eye];
  vec3 ray = normalize(p - uCameraPosition);
  vec3 oc = uCameraPosition - uCorneas[eye].xyz;
  float b = dot(ray, oc);
  float h = b * b - (dot(oc, oc) - uCorneas[eye].w * uCorneas[eye].w);
  if (h <= 0.0) return false;
  vec3 hit = uCameraPosition + ray * (-b - sqrt(h));
  vec3 fromIris = hit - irisCenter;
  float height = dot(fromIris, axis);
  // Outside the cap: behind the iris plane or beyond the limbus radius.
  if (height <= 0.0 || length(fromIris - axis * height) > uIrisNormals[eye].w * 1.04) return false;
  vec3 bent = refract(ray, normalize(hit - uCorneas[eye].xyz), 1.0 / 1.336);
  float along = dot(bent, axis);
  if (along > -1e-3) return false;
  irisPoint = hit + bent * (-height / along);
  return true;
}
// Procedural iris stroma. u: 0 at the pupil edge .. 1 at the limbus; angle
// in radians; pixelAngle is the angle a pixel spans at this radius, so each
// fibre octave fades out before it would alias. Structure (radial fibres,
// crypts, collarette, pupillary ruff, limbal ring) mixes in greyer and darker
// tones, so the catalogue pigment reads less saturated.
vec3 irisStroma(float u, float angle, float pixelAngle) {
  vec3 base = uIris;
  float luma = dot(base, vec3(0.2126, 0.7152, 0.0722));
  // Lighter stromal fibres keep most of the pigment's hue (warm for brown
  // and hazel); the darker ground between them keeps the iris from glowing.
  vec3 fibreColor = mix(vec3(luma), base, 0.72) * 1.45 + vec3(0.012, 0.008, 0.004);
  vec2 ring = vec2(cos(angle), sin(angle));
  vec2 swirl = vec2(cos(angle + 0.22 * u), sin(angle + 0.22 * u));
  // Three radial octaves, each faded out before it would alias: broad
  // trabecular bundles, coarse fibres and fine fibres.
  float bundles = mix(0.5, noise3(vec3(swirl * 15.0 + uIrisOffset * 0.5, u * 1.7)), 1.0 - smoothstep(0.35, 0.8, pixelAngle / 0.066));
  float coarse = mix(0.5, noise3(vec3(swirl * 38.0 + uIrisOffset, u * 2.4)), 1.0 - smoothstep(0.35, 0.8, pixelAngle / 0.026));
  float fine = mix(0.5, noise3(vec3(swirl * 86.0 + uIrisOffset * 1.7, u * 4.5)), 1.0 - smoothstep(0.35, 0.8, pixelAngle / 0.0116));
  float fibres = bundles * 0.35 + coarse * 0.4 + fine * 0.25;
  // Crypts: radially elongated openings between the collarette and mid-iris.
  float crypts = smoothstep(0.66, 0.84, noise3(vec3(ring * 13.0 - uIrisOffset, u * 3.2))) * (1.0 - smoothstep(0.5, 0.85, u)) * uIrisDetail.w * (1.0 - smoothstep(0.35, 0.8, pixelAngle / 0.08));
  // The collarette zig-zags with the bundles, so the pupillary zone never
  // reads as a flat painted ring.
  float collaretteRadius = uIrisDetail.y + 0.07 * (noise3(vec3(ring * 4.5 + uIrisOffset, 0.5)) - 0.5) + 0.12 * (bundles - 0.5);
  float collarette = exp(-pow((u - collaretteRadius) / 0.06, 2.0)) * smoothstep(0.25, 0.75, coarse);
  float pupillaryZone = 1.0 - smoothstep(collaretteRadius - 0.08, collaretteRadius + 0.05, u);
  vec3 stroma = mix(base * 0.56, fibreColor, smoothstep(0.28, 0.82, fibres) * uIrisDetail.z * 0.7);
  // Central heterochromia: an amber pupillary zone on some seeds.
  vec3 amber = vec3(0.3, 0.16, 0.05) * clamp(luma * 4.0, 0.35, 1.2);
  stroma = mix(stroma, amber * (0.6 + 0.8 * fibres), pupillaryZone * uIrisDetail2.y);
  stroma = mix(stroma, fibreColor * 0.9, collarette * 0.2);
  stroma *= 1.0 - 0.35 * crypts;
  // Darker limbal ring, softened so it never reads as an outline.
  stroma = mix(stroma, base * 0.32, smoothstep(0.7, 1.0, u + 0.08 * (bundles - 0.5)) * uIrisDetail2.x * 0.8);
  if (uSkinDetail2.z > 0.5) {
    // A photographed iris in the color of this one: brightness and warmth
    // relative to its mean.
    float level = clamp(log2(max(pixelAngle * 85.0, 1.0)), 0.0, 4.0);
    float margin = 0.5 * exp2(ceil(level)) / 128.0;
    vec2 at = vec2(angle / 6.2831853 + uIrisOffset.x / 64.0, (uIrisDetail2.w + clamp(u, margin, 1.0 - margin)) / 4.0);
    vec2 pattern = (textureLod(uIrises, at, level).rg - 128.0 / 255.0) * 3.2;
#ifdef STYLED
    if (uIrisDetail2.w > 3.5) {
      at.y = (uIrisDetail2.w - 4.0 + clamp(u, margin, 1.0 - margin)) / 4.0;
      pattern = (textureLod(uMoreIrises, at, level).rg - 128.0 / 255.0) * 3.2;
    }
#endif
    stroma = mix(vec3(luma), base, 0.6) * 0.82 * exp(clamp(pattern.x, -1.5, 0.9) * 0.65);
    // Less blue and more amber next to the pupil, on some more than on others.
    stroma *= exp(vec3(0.5, 0.05, -0.5) * max(pattern.y, -0.1) * mix(0.25, 0.8, uIrisDetail2.y));
    stroma *= mix(1.0, 0.4, smoothstep(0.76, 1.0, u));
  }
  return mix(stroma, vec3(0.04, 0.026, 0.017), (1.0 - smoothstep(0.0, 0.07, u)) * 0.85);
}
// Off-white sclera with a warm tint, pinker towards the canthi, darker away
// from the cornea, with faint vessels (ridged noise, faded when sub-pixel).
vec3 scleraAlbedo(int eye, vec3 d, float polar, float footprint) {
  vec3 axis = uEyeAxes[eye].xyz;
  vec3 up = uEyeUps[eye];
  float horizontal = abs(dot(d, cross(up, axis)));
  vec3 sclera = vec3(0.42, 0.39, 0.35) * mix(1.0, 0.78, smoothstep(0.5, 1.2, polar));
  float corners = smoothstep(0.35, 0.85, horizontal) * smoothstep(0.45, 0.95, polar);
  if (uSkinDetail2.z > 0.5) {
    // Never paper white: a little red everywhere, and more pigment in the
    // eyes of darker skin.
    sclera *= mix(vec3(0.84, 0.72, 0.60), vec3(1.05, 0.96, 0.89), uSkinLightness);
    sclera *= 1.0 + vec3(0.03, -0.1, -0.1) * (noise3(d * 5.0 + uIrisOffset.xyx) - 0.3);
  }
  sclera = mix(sclera, sclera * vec3(1.06, 0.8, 0.76), corners * 0.6);
  vec3 q = d * 9.0 + vec3(uIrisOffset * 0.37, float(eye) * 7.0);
  float veins = pow(1.0 - abs(2.0 * noise3(q) - 1.0), 12.0) + 0.6 * pow(1.0 - abs(2.0 * noise3(q * 2.7 + 5.0) - 1.0), 16.0);
  veins *= smoothstep(0.42, 0.95, polar) * (0.3 + 0.7 * corners) * uIrisDetail2.z * (1.0 - smoothstep(0.00022, 0.0006, footprint));
  if (uSkinDetail2.z > 0.5) {
    // Winding vessels that run from the corners towards the iris and thin out.
    vec3 w = vec3(dot(d, cross(up, axis)) * 7.0, dot(d, up) * 26.0, 3.0 * float(eye)) + uIrisOffset.xyx;
    w.y += 5.0 * (noise3(w * vec3(1.1, 0.25, 1.0) + 4.0) - 0.5);
    float thick = pow(1.0 - abs(2.0 * noise3(w) - 1.0), 14.0);
    float thin = pow(1.0 - abs(2.0 * noise3(w * vec3(2.3, 2.1, 1.0) + 9.0) - 1.0), 11.0);
    float seen = 1.0 - smoothstep(0.00018, 0.0005, footprint);
    veins = max(veins, (thick + thin * 0.7) * seen * smoothstep(0.34, 0.6, polar) * mix(0.6, 1.0, corners) * mix(0.9, 1.4, uIrisDetail2.z));
    // Smaller ones melt into a pink haze.
    sclera *= mix(vec3(1.0), vec3(1.0, 0.86, 0.84), smoothstep(0.45, 1.1, polar) * 0.6);
  }
  return mix(sclera, vec3(0.34, 0.05, 0.045), clamp(veins, 0.0, 1.0) * mix(0.5, 0.52, uSkinDetail2.z));
}
// A studio softbox seen in a mirror direction (view space): a rounded
// rectangle of angular half-size halfSize (tangents) around axis, with a
// slightly brighter centre, as radiance per unit irradiance (a softbox that
// delivers irradiance E has radiance E / solid angle). Uniform control flow.
float softbox(vec3 direction, vec3 axis, vec2 halfSize) {
  float facing = dot(direction, axis);
  vec3 right = normalize(cross(vec3(0.0, 1.0, 0.0), axis));
  vec3 up = cross(axis, right);
  // Tangent-plane coordinates stay bounded away from the light, so the
  // anti-aliasing width (fwidth) never explodes across the reflection.
  vec2 q = vec2(dot(direction, right), dot(direction, up)) / max(facing, 0.5);
  float radius = mix(0.3, 0.8, uSkinDetail2.z) * min(halfSize.x, halfSize.y);
  vec2 corner = abs(q) - halfSize + radius;
  float sdf = length(max(corner, 0.0)) + min(max(corner.x, corner.y), 0.0) - radius;
  float edge = max(clamp(fwidth(sdf), 0.002, 0.03), 0.12 * uSkinDetail2.z * radius);
  float shape = (1.0 - smoothstep(-edge, edge, sdf)) * smoothstep(0.8, 0.9, facing);
  return shape * (1.1 - 0.35 * dot(q / halfSize, q / halfSize)) * PI / (4.0 * halfSize.x * halfSize.y);
}
void main() {
  scattered = vec4(0.0);
#ifdef BAKE
  // Every place is seen straight on, from right before it.
  vec3 viewDirection = safeNormalize(vViewNormal, vec3(0.0, 0.0, 1.0));
#else
  vec3 viewDirection = safeNormalize(-vViewPosition, vec3(0.0, 0.0, 1.0));
#endif
  vec3 normal = safeNormalize(vViewNormal, viewDirection);
  float facing = dot(normal, viewDirection) > 0.0 ? 1.0 : -1.0;
  normal = faceforward(normal, -viewDirection, normal);
  vec3 geometricNormal = normal;
  vec3 worldNormal = safeNormalize(vWorldNormal * facing, vec3(0.0, 1.0, 0.0));
  vec3 albedo = uSkin;
  float roughness = 0.57;
  float f0 = 0.024;
  float metal = 0.0;
  vec3 metalColor = vec3(0.0);
  float wrap = 0.22;
  float occlusion = 1.0;
  float sheen = 0.0;
  float cavity = 0.0;
  float specularWeight = 1.0;
  float lipCreases = 0.0;
  vec3 pits = vec3(0.0); // slope of the pores, felt twice by the mirror reflection
  float aoFloor = 0.0;
  float lipInside = 0.0; // where closed lips meet
  float nostrilShade = 0.0;
  float upperLid = 0.0;
  vec4 regions = vec4(0.0);
  vec2 clothSheen = vec2(0.0, 0.5);
#ifdef WHOLE_BODY
  bool bareBody = false;
#endif
  if (uComponent == 13) {
    // Eyelash strands: fibre shading around the tangent, root-to-tip pigment,
    // key-light shadows from the (stochastic) lash casters, coverage alpha
    // resolved by alpha-to-coverage.
    vec3 tangent = safeNormalize(vViewNormal, vec3(0.0, 1.0, 0.0));
    vec3 fibreNormal = safeNormalize(viewDirection - tangent * dot(viewDirection, tangent), viewDirection);
    vec3 fibreWorld = safeNormalize(transpose(mat3(uView)) * fibreNormal, vec3(0.0, 0.0, 1.0));
    vec3 fibre = mix(uLashRoot, uLashTip, smoothstep(0.35, 1.0, vUv.y)) * (0.85 + 0.3 * vEyeMask.y);
    // Lower lashes are finer and lighter (vSurface.x: lower-lid flag).
    if (uSkinDetail2.z > 0.5) {
      // Lashes are darker than the hair of the head, whatever its color.
      float fair = dot(fibre, vec3(0.2126, 0.7152, 0.0722));
      fibre *= mix(0.7, 0.32, smoothstep(0.004, 0.05, fair));
      fibre = mix(fibre, fibre * 1.2, vSurface.x * 0.6);
    } else
    fibre = mix(fibre, fibre * 1.35 + vec3(0.01, 0.008, 0.006), vSurface.x * 0.6);
    float lit = strandShadow(fibreWorld);
    float keyCosine = dot(tangent, uKeyDirection);
    float keySine = sqrt(max(1.0 - keyCosine * keyCosine, 0.0));
    float rimCosine = dot(tangent, uRimDirection);
    vec3 halfKey = safeNormalize(uKeyDirection + viewDirection, fibreNormal);
    float halfCosine = dot(tangent, halfKey);
    float highlight = pow(sqrt(max(1.0 - halfCosine * halfCosine, 0.0)), 80.0) * mix(1.0, 0.15, uSkinDetail2.z);
    float ambient = clamp(vSurface.z, 0.0, 1.0);
    vec3 radiance = fibre * (uKeyColor * (0.25 + 0.55 * keySine) * lit + uRimColor * 0.4 * sqrt(max(1.0 - rimCosine * rimCosine, 0.0)) + shDiffuse(fibreNormal) * ambient)
      + uKeyColor * highlight * lit * 0.05 * (0.35 + fibre);
    if (any(isnan(radiance)) || any(isinf(radiance))) radiance = fibre * 0.3;
    float covered = vEyeMask.x;
    // Thin ones that lie over each other would fill the same samples.
    if (uSkinDetail2.z > 0.5) covered = clamp(covered + (fract(interleavedNoise(floor(gl_FragCoord.xy)) + vEyeMask.y * 17.13) - 0.5) * 0.4 * step(0.02, covered), 0.0, 1.0);
    color = vec4(max(radiance, vec3(0.0)), sampleCoverage(covered));
    return;
  }
  if (uComponent == 0) {
#ifndef BAKE
    if (overCollar(vObject) < (uSkinDetail2.z > 0.5 ? -0.004 : -0.001)) discard;
#endif
    float variation = noise3(vObject * 900.0) * 0.6 + noise3(vObject * 180.0) * 0.4;
    // Subpixel pore detail fades out rather than sparkling in gallery thumbnails.
    float footprint = max(length(dFdx(vObject)), length(dFdy(vObject)));
    float poreDetail = 1.0 - smoothstep(0.0003, 0.0011, footprint);
    float pores = noise3(vObject * 1800.0);
    float height = (pores - 0.5) * 0.000018 * poreDetail * (1.0 - vA.x);
    vec2 crease = lidCrease();
    // The mesh has the fold itself; this is only the fine line in it.
    height += (crease.y * mix(0.15, 0.35, uLidCrease.w) - crease.x) * 0.00034 * uLidCrease.y;
    vec3 dpdx = dFdx(vViewPosition), dpdy = dFdy(vViewPosition);
    vec3 r1 = cross(dpdy, normal), r2 = cross(normal, dpdx);
    float determinant = dot(dpdx, r1);
    vec3 gradient = sign(determinant) * (dFdx(height) * r1 + dFdy(height) * r2);
    normal = safeNormalize(abs(determinant) * normal - gradient, normal);
    roughness += (pores - 0.5) * 0.07 * poreDetail;
    cavity = clamp(vSurface.x, 0.0, 1.0);
    albedo *= 0.965 + 0.07 * variation;
    // Seed-stable regional variation: hemoglobin, periorbital, shaved-beard
    // shadow and sebum (T-zone vs cheeks), scaled per tone/profile on the CPU.
    regions = skinRegionMasks();
    // The fold is in its own shade, warm from the light under the skin.
    albedo *= mix(vec3(1.0), vec3(0.6, 0.47, 0.44), crease.x * uLidCrease.y * 0.5);
    // Low-frequency blood-flow mottling keeps fair skin from reading as
    // porcelain; template space + a per-seed offset keeps it surface-attached.
    vec3 mottleCoordinate = vTemplate + uSkinMottleOffset;
    float mottling = (noise3(mottleCoordinate * 55.0) * 0.65 + noise3(mottleCoordinate * 150.0) * 0.35 - 0.5) * 0.5 * smoothstep(0.3, 0.7, vC.y);
    albedo *= mix(vec3(1.0), vec3(1.08, 0.76, 0.78), clamp((regions.x + mottling) * uSkinRegions.x * mix(1.0, 1.35, uSkinLightness), 0.0, 1.3) * 0.8);
    albedo *= mix(vec3(1.0), mix(vec3(0.8, 0.75, 0.74), vec3(0.87, 0.82, 0.9), uSkinLightness), regions.y * uSkinRegions.y * 0.7);
    albedo *= mix(vec3(1.0), vec3(0.86, 0.87, 0.9), beardShadowMask() * uSkinRegions.z * mix(0.3, 0.75, uSkinLightness));
    // Oil makes the middle of the face shine; cheeks, jaw and lids are dry.
    float oil = regions.z * mix(0.6, 1.25, uSkinRegions.w);
    roughness += 0.07 * regions.w + 0.05 * regions.y + 0.05 * (1.0 - regions.z) - 0.10 * oil;
    albedo = mix(albedo, albedo * vec3(0.94, 0.74, 0.74), vB.w * 0.65);
    float wrinkled = 0.0;
    if (uSkinDetail2.z > 0.5) {
      vec3 p = skinPlace();
      float open = (1.0 - vA.x) * (1.0 - vA.y) * (1.0 - vB.w) * (1.0 - clamp(vEyeMask.y, 0.0, 1.0));
      float front = smoothstep(0.1, 0.6, vC.y);
      float bare = open * (1.0 - smoothstep(-6.0, 4.0, vC.x));
      // Pores open up on the nose, the inner cheeks and the forehead.
      float oily = clamp(0.45 + 0.9 * regions.z + 0.5 * regions.w, 0.0, 1.5) * uSkinDetail.x;
      float lip = smoothstep(0.3, 0.8, vA.x);
      vec3 along = dFdx(p), down = dFdy(p);
      vec3 scan = scanPlace();
      vec2 scanX = dFdx(vUv) / SCAN_REGION.z * vec2(uSkinScan.x, 1.0), scanY = dFdy(vUv) / SCAN_REGION.z * vec2(uSkinScan.x, 1.0);
      scan.z *= open + vA.x * (1.0 - vA.y);
      // The man of the scan had shaved; his stubble stays off other chins.
      float shaved = max(1.0 - smoothstep(0.212, 0.226, vTemplate.y), smoothstep(0.232, 0.236, vTemplate.y) * (1.0 - smoothstep(0.246, 0.252, vTemplate.y)) * (1.0 - smoothstep(0.022, 0.034, abs(vTemplate.x))));
      float scanned = scan.z;
      scan.z *= 1.0 - 0.9 * shaved * (1.0 - vA.x);
      // From afar the pores are too small to see but still spread the shine.
      roughness += 0.1 * smoothstep(0.00025, 0.0009, footprint) * (1.0 - lip);
      float base = skinRelief(p, footprint, oily, lip);
      float dx = skinRelief(p + along, footprint, oily, lip) - base;
      float dy = skinRelief(p + down, footprint, oily, lip) - base;
      // The scan replaces most of the made-up relief where there is one.
      dx *= 1.0 - 0.7 * scan.z;
      dy *= 1.0 - 0.7 * scan.z;
      float scanBase = textureGrad(uSkinRelief, scan.xy, scanX, scanY).r;
      float relief = 1.55 * uSkinScan.y * uSkinPerson.w * scan.z * mix(1.0, 0.2, lip);
      dx += (textureGrad(uSkinRelief, scan.xy + scanX, scanX, scanY).r - scanBase) * relief;
      dy += (textureGrad(uSkinRelief, scan.xy + scanY, scanX, scanY).r - scanBase) * relief;
      // Pores and creases that the scan is too coarse for.
      float brow = smoothstep(0.312, 0.328, vTemplate.y);
      float nose = (1.0 - smoothstep(0.013, 0.021, abs(vTemplate.x))) * smoothstep(0.248, 0.256, vTemplate.y) * (1.0 - smoothstep(0.284, 0.3, vTemplate.y));
      float chin = (1.0 - smoothstep(0.214, 0.224, vTemplate.y)) * (1.0 - smoothstep(0.018, 0.034, abs(vTemplate.x)));
      vec4 shares = vec4(brow, (1.0 - brow) * (1.0 - nose) * (1.0 - chin), nose, chin) * open * mix(0.45, 1.0, front);
      vec2 microAt = vUv * MICRO_TILES + uSkinOwn.xy, microX = dFdx(vUv) * MICRO_TILES, microY = dFdy(vUv) * MICRO_TILES;
      float micro = microRelief(microAt, microX, microY, shares);
      float pore = 0.13 * uSkinScan.y;
      dx += (microRelief(microAt + microX, microX, microY, shares) - micro) * pore;
      dy += (microRelief(microAt + microY, microX, microY, shares) - micro) * pore;
      float lipLine = 0.0;
      if (vA.x > 0.01) {
        vec2 at = lipPlace(vTemplate), atX = lipPlace(vTemplate + dFdx(vTemplate)) - at, atY = lipPlace(vTemplate + dFdy(vTemplate)) - at;
        float share = lip * (1.0 - vA.y);
        lipLine = microLevel(at, atX, atY).a * share;
        dx += (microLevel(at + atX, atX, atY).a * share - lipLine) * 0.0010;
        dy += (microLevel(at + atY, atX, atY).a * share - lipLine) * 0.0010;
      }
      lipCreases = clamp(lipLine, -0.9, 0.4);
      vec2 foldX = dFdx(vUv) / SCAN_REGION.z, foldY = dFdy(vUv) / SCAN_REGION.z;
      vec2 folds = wrinkleHeight(vUv, foldX, foldY);
      dx += (wrinkleHeight(vUv + dFdx(vUv), foldX, foldY).x - folds.x) * 0.00055;
      dy += (wrinkleHeight(vUv + dFdy(vUv), foldX, foldY).x - folds.x) * 0.00055;
      wrinkled = clamp(-folds.y, 0.0, 1.0) * open;
      vec3 tone = (textureGrad(uSkinTone, scan.xy, scanX, scanY).rgb - 128.0 / 255.0) * 2.0 * scan.z;
      vec3 slope = sign(determinant) * (dx * r1 + dy * r2);
      float smooth_ = 1.0 - clamp(vEyeMask.y + vB.w, 0.0, 1.0);
      normal = safeNormalize(abs(determinant) * normal - slope * smooth_, normal);
      // The film of oil lies on the ridges between the pores, not in them.
      specularWeight *= 1.0 + clamp((scanBase - 128.0 / 255.0) * 5.0, -0.75, 0.15) * scan.z * open;
      specularWeight *= 1.0 + clamp(micro * 1.4, -0.7, 0.2) + clamp(lipLine * 1.2, -0.7, 0.2);
      // Patchy sebum breaks up the highlights.
      float patches = noise3(p * 230.0) * 0.6 + noise3(p * 620.0) * 0.4 - 0.5;
      // At a glancing angle the same patches would look like scars.
      float frontal = smoothstep(0.25, 0.75, dot(geometricNormal, viewDirection));
      roughness += patches * 0.13 * open * frontal - 0.05 * lip;
      // Thin skin around the eyes is drier, and its creases finer.
      pits = slope * smooth_ * open * frontal * (1.0 - 0.6 * clamp(regions.y, 0.0, 1.0)) / max(abs(determinant), 1e-12);
      // Broad tone changes: ruddier, sallower and darker areas.
      float broad = noise3(p * 34.0) - 0.5;
      float middle = noise3(p * 95.0 + 5.0) - 0.5;
      albedo *= 1.0 + vec3(0.10, -0.06, -0.12) * broad * open;
      albedo *= 1.0 + vec3(0.13, 0.17, 0.18) * middle * open;
      // The forehead is sallower, the middle of the face has more blood and
      // the jaw is greyer; dark skin is darker around the face than in it.
      float high = smoothstep(0.315, 0.345, vTemplate.y) * front;
      float low = (1.0 - smoothstep(0.205, 0.245, vTemplate.y)) * front;
      albedo *= mix(vec3(1.0), vec3(1.0, 0.985, 0.91), high * open);
      albedo *= mix(vec3(1.0), vec3(0.93, 0.965, 0.975), low * open);
      float around = clamp(max(high, low) + 0.8 * (1.0 - front), 0.0, 1.0);
      albedo *= mix(1.0, 0.84, around * (1.0 - uSkinLightness) * open);
      // Brightness, redness and shine of the scanned skin.
      albedo *= exp((vec3(0.35) * tone.r + vec3(0.12, -0.16, -0.12) * tone.g) * uSkinScan.z);
      // Spread of the color over the face at that age.
      albedo *= mix(vec3(1.0), ageTone(scan.xy, scanX, scanY), scanned);
      // Folds keep the light out, and their bottom has more blood.
      albedo *= mix(vec3(1.0), vec3(0.74, 0.62, 0.6), wrinkled * 0.55);
      cavity = max(cavity, wrinkled * 0.5);
      specularWeight *= 1.0 - 0.6 * wrinkled;
      // Pores collect shade and pigment.
      albedo *= 1.0 + vec3(0.7, 1.0, 1.0) * clamp((scanBase - 128.0 / 255.0) * 2.0, -0.6, 0.3) * 0.3 * scan.z * uSkinScan.z;
      albedo *= 1.0 + vec3(0.16, 0.24, 0.26) * mix(1.0, 0.4, uSkinMicroAge.x * uSkinMicroAge.z) * clamp(micro, -0.9, 0.3);
      roughness -= tone.b * 0.22 * uSkinScan.w;
      // Uneven pigment and dark pores up close.
      float speckle = (noise3(p * 760.0 + 2.0) - 0.5) * (1.0 - smoothstep(0.0006, 0.0016, footprint));
      albedo *= 1.0 + vec3(0.1, 0.13, 0.13) * speckle * open;
      albedo *= 1.0 - vec3(0.16, 0.24, 0.26) * skinPits(p, footprint) * min(oily, 1.0) * open;
      // Around the mouth and on the forehead skin is a little sallower.
      albedo *= mix(vec3(1.0), vec3(0.98, 0.965, 0.945), (1.0 - regions.x) * open * front * 0.5);
      // Fine broken veins next to the nose and on the cheeks.
      float vessel = pow(1.0 - abs(2.0 * noise3(p * 300.0) - 1.0), 9.0) * 0.7 + pow(1.0 - abs(2.0 * noise3(p * 560.0 + 9.0) - 1.0), 9.0) * 0.5;
      vessel *= 1.0 - smoothstep(0.0005, 0.0015, footprint);
      float flushed = clamp(regions.x * 1.3 + 0.12 * front, 0.0, 1.0) * uSkinDetail.w * open;
      float fair = mix(0.35, 1.0, uSkinLightness);
      albedo *= mix(vec3(1.0), vec3(0.98, 0.7, 0.72), clamp(flushed * (0.35 + vessel + 1.2 * middle), 0.0, 1.0) * fair);
      // Tired eyes: thin, bluish skin.
      vec3 tired = mix(vec3(0.66, 0.6, 0.6), vec3(0.74, 0.65, 0.76), uSkinLightness);
      albedo *= mix(vec3(1.0), tired, clamp(regions.y * uSkinDetail2.y * (0.9 + 0.5 * middle), 0.0, 1.0));
      // Blemishes: soft red bumps, some with a pale tip.
      float blemish = skinSpots(p + 3.1, 0.011, uSkinDetail.y * 0.5, vec2(0.0007, 0.0019), 0.95, footprint) * bare * front;
      float swollen = blemish * blemish;
      albedo *= mix(vec3(1.0), mix(vec3(0.8, 0.62, 0.58), vec3(0.96, 0.66, 0.64), uSkinLightness), blemish * (0.55 + 0.35 * noise3(p * 1300.0)));
      albedo *= mix(vec3(1.0), vec3(0.94, 0.8, 0.76), smoothstep(0.6, 0.95, blemish) * 0.6);
      normal = raised(normal, swollen * 0.00022);
      // Moles: small, dark and sharp.
      float mole = skinSpots(p, 0.015, uSkinDetail.z * 0.55, vec2(0.0005, 0.0015), 0.3, footprint) * bare;
      albedo = mix(albedo, albedo * vec3(0.38, 0.27, 0.22), mole * 0.85);
      // Broad brown spots of older, fair skin.
      float sun = skinSpots(p + 7.7, 0.013, uSkinDetail2.x * 0.7, vec2(0.0012, 0.0034), 0.45, footprint) * bare;
      albedo *= mix(vec3(1.0), vec3(0.8, 0.68, 0.56), sun * 0.7 * fair);
    }
#ifdef STYLED
    float scarHere = 0.0;
    if (uStrip.w > 0.5) {
      if (uWorn.y > 0.5) {
        vec3 p = vec3(abs(vTemplate.x), vTemplate.yz);
        float eye = 1.0 - smoothstep(0.008, 0.036, distance(p, vec3(abs(uRegionAnchors[4].x), uRegionAnchors[4].y + 0.006, uRegionAnchors[4].z)));
        float mouth = 1.0 - smoothstep(0.012, 0.044, distance(p * vec3(0.75, 1.0, 1.0), uRegionAnchors[5]));
        albedo = unpigmented(albedo, p, 0.85 * max(eye, mouth));
      }
      if (uTattoos.w > 0.5) {
        // On one side of the neck, under the ear.
        float side = mod(uTattoos.w, 2.0) > 0.5 ? -1.0 : 1.0;
        float turn = atan(vTemplate.x * side, vTemplate.z + 0.005) - 1.45;
        vec2 at = vec2(-turn * side * 0.058, vTemplate.y - 0.186);
        float whole = max(length(dFdx(vObject)), length(dFdy(vObject)));
        if (abs(turn) < 1.2) albedo = tattooed(albedo, uTattoos.w, at, 0.030, whole);
      }
      scarHere = scarAt(vObject);
      if (scarHere > 0.0) {
        albedo = scarred(albedo, scarHere);
        normal = raised(normal, scarHere * 0.00022);
        roughness = mix(roughness, 0.42, scarHere * 0.6);
      }
    }
#endif
    // Wet posterior lid margin and caruncle (inner canthus): moist pink
    // mucosa with a slightly lumpy caruncle and a sharp wet highlight.
    float wet = clamp(vEyeMask.y, 0.0, 1.0);
    // The socket lining rolls under the eyeball envelope: seen edge-on next
    // to the recessed eyeball (behind the corneal shell) it would read as a
    // dark crevice. It is cut just outside the envelope, so the lid edge
    // meets the eye at the contact line, where the tear meniscus sits.
    if (wet > 0.0 || vB.w > 0.25) {
      int eye = nearestEye(vObject);
      float gap = eyeEnvelopeGap(eye, vObject);
#ifndef BAKE
      if (gap < 0.00008) discard;
#endif
      // In the concave lid/eye corner the tear meniscus fills the crevice:
      // near the eyeball the lining takes the meniscus orientation (out of
      // the eye opening) instead of its rolled, light-facing-away normal,
      // and the coarse per-vertex occlusion is floored.
      // The upper lid's posterior rim stays mostly hidden and shadowed.
      upperLid = smoothstep(0.1, 0.5, lidDistance(eye, vObject).y);
      float corner = (1.0 - smoothstep(0.0002, 0.0009, gap)) * (1.0 - 0.7 * upperLid);
      vec3 radial = normalize(vObject - uEyeCenters[eye].xyz);
      vec3 meniscusView = normalize(mat3(uView) * radial);
      normal = safeNormalize(mix(normal, meniscusView, corner), normal);
      geometricNormal = safeNormalize(mix(geometricNormal, meniscusView, corner), geometricNormal);
      worldNormal = safeNormalize(mix(worldNormal, radial, corner), worldNormal);
      aoFloor = max(aoFloor, 0.7 * corner);
      wet = max(wet, corner);
    }
    if (wet > 0.0) {
      float canthus = min(distance(vObject, uInnerCanthi[0]), distance(vObject, uInnerCanthi[1]));
      float caruncle = wet * (1.0 - smoothstep(0.0022, 0.0052, canthus));
      vec3 mucosa = mix(vec3(0.42, 0.17, 0.16), vec3(0.56, 0.2, 0.2), caruncle);
      mucosa = mix(mucosa, albedo, 0.5 * (1.0 - uSkinLightness));
      albedo = mix(albedo, mucosa * (0.92 + 0.16 * noise3(vObject * 3200.0)), wet * 0.85 * (1.0 - 0.55 * upperLid));
      normal = safeNormalize(normal + (vec3(noise3(vObject * 2600.0), noise3(vObject * 2600.0 + 17.0), noise3(vObject * 2600.0 + 31.0)) - 0.5) * 0.5 * caruncle, normal);
#ifndef BAKE
      roughness = mix(roughness, 0.2, wet);
#else
      // Engines do not shade it by the lids: it would shine all around the eye.
      roughness = mix(roughness, 0.76, wet);
#endif
      cavity *= 1.0 - wet;
      // The visible waterline faces the opening: the coarse per-vertex bake
      // over-darkens it next to the eyeball.
      aoFloor = max(aoFloor, wet * 0.6);
    }
    // Lash line: dense lash roots darken the anterior lid margin.
    albedo = mix(albedo, albedo * 0.42 + uLashRoot * 0.3, clamp(vEyeMask.x, 0.0, 1.0) * mix(0.6, 0.9, uSkinDetail2.z));
    // Real lips end in a line, not in a blur.
    float vermilion = smoothstep(0.15, 0.85, vA.x);
    if (uSkinDetail2.z > 0.5) vermilion = smoothstep(0.26, 0.66, vA.x + 0.04 * (noise3(vTemplate * 900.0) - 0.5) + lipBow());
    albedo = mix(albedo, uLip, vermilion);
    roughness = mix(roughness, 0.44, vA.x);
    albedo = mix(albedo, vec3(0.28, 0.07, 0.07), vA.y);
    if (uSkinDetail2.z > 0.5) {
      float lip = vermilion;
      // Paler skin along the upper lip catches the light.
      albedo *= 1.0 + 0.1 * smoothstep(0.03, 0.2, vA.x) * (1.0 - smoothstep(0.25, 0.42, vA.x)) * step(0.2322, vTemplate.y);
      // Dark lips are darker above and pinker below.
      float below = smoothstep(0.0015, -0.0015, vTemplate.y - 0.2322);
      vec3 pair = mix(vec3(0.72, 0.68, 0.7), vec3(1.22, 1.06, 1.06), below);
      albedo *= mix(vec3(1.0), pair, lip * (1.0 - uSkinLightness) * 0.8);
      albedo *= 1.0 + 0.16 * (noise3(vTemplate * vec3(900.0, 260.0, 300.0)) - 0.5) * lip;
      albedo *= 1.0 + vec3(0.3, 0.42, 0.42) * lipCreases;
      float seam = lipSeam() * lip;
      specularWeight *= 1.0 - seam;
      // The wet edge next to the line would shine in the shape of an M.
      specularWeight *= mix(1.0, smoothstep(0.0006, 0.0042, abs(vTemplate.y - 0.2322)), 0.75 * lip);
      albedo *= mix(vec3(1.0), vec3(0.5, 0.36, 0.36), seam);
      roughness = mix(roughness, 0.4 + 0.1 * (noise3(vTemplate * 700.0) - 0.5), lip);
      // The cheeks behind the corners of the mouth, not a black gap.
      albedo = mix(albedo, vec3(0.36, 0.105, 0.095), vA.y);
      aoFloor = max(aoFloor, 0.4 * vA.y);
      specularWeight *= 1.0 - vA.y;
      if (uSkinDetail2.w > 0.0) {
        // Closed lips meet in a soft dark line, whatever lies behind it.
        float inside = max(smoothstep(0.05, 0.5, vA.y), seam) * uSkinDetail2.w;
        lipInside = inside;
        // The deeper, the darker: a soft shade instead of a drawn line.
        float deep = 1.0 - smoothstep(0.0, 0.0017, abs(vTemplate.y - mix(0.2320, 0.2307, clamp(pow(vTemplate.x / 0.0255, 2.0), 0.0, 1.0))));
        albedo = mix(albedo, uLip * mix(vec3(0.62, 0.5, 0.5), vec3(0.2, 0.12, 0.13), max(deep, smoothstep(0.4, 0.9, vA.y))), inside);
        aoFloor = max(aoFloor, 0.6 * inside);
        specularWeight *= 1.0 - inside;
      }
      float nostril = nostrilMask();
      nostrilShade = nostril;
      albedo = mix(albedo, albedo * vec3(0.16, 0.08, 0.07), nostril);
      occlusion *= 1.0 - 0.6 * nostril;
      specularWeight *= 1.0 - nostril;
    }
    if (uFlags.x > 0.5 && uSkinDetail2.z > 0.5) {
      vec3 p = skinPlace();
      float footprint = max(length(dFdx(vObject)), length(dFdy(vObject)));
      float open = (1.0 - vA.x) * (1.0 - vA.y) * (1.0 - vB.w) * (1.0 - clamp(vEyeMask.y, 0.0, 1.0)) * (1.0 - smoothstep(-6.0, 4.0, vC.x));
      float zone = open * mix(0.22, 1.0, smoothstep(0.1, 0.6, vB.y) * smoothstep(4.0, 24.0, vE.w) * (1.0 - smoothstep(50.0, 80.0, vE.w))) * smoothstep(0.1, 0.5, vC.y);
      float small = freckles(p, 0.0013, 0.8, vec2(0.0002, 0.0005), footprint);
      float middle = freckles(p + 1.7, 0.0023, 0.75, vec2(0.0004, 0.00095), footprint);
      float large = freckles(p + 5.3, 0.005, 0.5, vec2(0.0008, 0.0018), footprint) * 0.6;
      float spots = clamp(1.0 - (1.0 - small * 0.8) * (1.0 - middle) * (1.0 - large), 0.0, 1.0);
      vec3 pigment = mix(vec3(0.66, 0.45, 0.31), vec3(0.5, 0.33, 0.24), noise3(p * 260.0));
      albedo *= mix(vec3(1.0), pigment, spots * zone * 0.85);
    } else if (uFlags.x > 0.5) {
      // Sparse, individually resolved pigment spots; never a whole-skin tint.
      vec2 cell = floor(vObject.xy * 530.0);
      vec2 local = fract(vObject.xy * 530.0);
      float pick = hash31(vec3(cell, 7.0));
      vec2 center = vec2(hash31(vec3(cell, 11.0)), hash31(vec3(cell, 23.0))) * 0.5 + 0.25;
      float radius = 0.10 + hash31(vec3(cell, 41.0)) * 0.13;
      float aa = max(fwidth(length(local - center)), 0.025);
      float spots = (1.0 - smoothstep(radius - aa, radius + aa, length(local - center))) * step(0.64, pick) * smoothstep(0.15, 0.60, vB.y) * smoothstep(8.0, 24.0, vE.w) * (1.0 - smoothstep(54.0, 76.0, vE.w));
      albedo = mix(albedo, albedo * vec3(0.50, 0.35, 0.25), spots * 0.78);
    }
    if (uFlags.y > 0.5) {
      float scar = (1.0 - smoothstep(0.6, 1.3, vC.w)) * (1.0 - vB.w);
      albedo = mix(albedo, albedo * vec3(1.12, 0.93, 0.93) + vec3(0.03), scar * 0.8);
    }
    albedo *= mix(1.0, 0.93, uFlags.z * vD.w * (1.0 - vA.x));
    // Beard and brows are strands (drawn after the skin). Under them the skin
    // takes a faint root tint, and stubble a follicle darkening, graded by
    // the same per-vertex density as the strand roots: it never extends
    // past the hair and fades with it (no painted patch or stencil edge).
#ifndef STYLED
    vec2 facialHair = clamp(vFacialHair, 0.0, 1.0);
#else
    vec2 facialHair = clamp(vFacialHair, 0.0, 1.0) * (1.0 - scarHere);
#endif
    if (facialHair.x + facialHair.y > 0.0) {
      float footprint = max(length(dFdx(vObject)), length(dFdy(vObject)));
      // Fine follicle dots (~0.15 mm), faded out before they would alias.
      float follicles = mix(noise3(vTemplate * 6400.0) * 0.75 + noise3(vTemplate * 2200.0) * 0.25, 0.5, smoothstep(0.00012, 0.0004, footprint));
      float darkening = facialHair.x * uFacialUnderlay.y * mix(0.6, 1.4, follicles);
      albedo *= mix(vec3(1.0), mix(vec3(0.78, 0.79, 0.83), vec3(0.72, 0.72, 0.75), 1.0 - uSkinLightness), clamp(darkening, 0.0, 1.0));
      // The root tint only darkens (light blond or grey roots never lighten the skin).
      albedo = mix(albedo, min(albedo, uBeardRoot), clamp(facialHair.x * uFacialUnderlay.x * mix(0.75, 1.25, follicles), 0.0, 1.0));
      albedo = mix(albedo, min(albedo, uBrowRoot), clamp(facialHair.y * uFacialUnderlay.z * mix(0.75, 1.25, follicles), 0.0, 1.0));
      roughness = mix(roughness, 0.62, clamp(max(facialHair.x * uFacialUnderlay.x, facialHair.y * uFacialUnderlay.z) * 2.0, 0.0, 1.0));
    }
    if (uHairStyle2.w > 0.5) {
      // Scalp under the strands: hair roots tint the skin by their density
      // (soft hairline, graded fades, the parting), with fine follicle dots
      // that fade out before they would alias. Buzz cuts and fades show it.
      float coverage = hairCoverage(vC.x, vC.y);
      float part = hairPartMask();
      vec3 skinUnder = albedo;
      float density = coverage * part;
      float footprint = max(length(dFdx(vObject)), length(dFdy(vObject)));
      float follicles = mix(noise3(vObject * 2600.0) * 0.7 + noise3(vObject * 900.0) * 0.3, 0.5, smoothstep(0.00022, 0.0007, footprint));
      // Roots are darker than sunlit or bleached lengths.
      float light = uSkinDetail2.z * smoothstep(0.006, 0.06, uHair.g);
      vec3 roots = uHair * mix(0.62, mix(1.25, 0.85, smoothstep(0.06, 0.25, uHair.g)), light);
      // Where the hair is dense (not on buzz cuts) no skin shows between the roots.
      float dense = smoothstep(mix(0.75, 0.42, uSkinDetail2.z * uHairStyle.z), 1.0, density) * step(0.7, uHairPart.w);
      // The sides of a mohawk are a buzz cut.
      float clipped = uHairlineShape.w > 0.0 ? smoothstep(0.8, 1.2, abs(vTemplate.x) / uHairlineShape.w) : 0.0;
      dense *= 1.0 - clipped;
      // Clippers leave a dot for each hair.
      float cut = uSkinDetail2.z * max(uHairStyle.z, 0.55 * clipped) * (1.0 - dense) * (1.0 - smoothstep(0.00022, 0.0007, footprint));
      follicles = mix(follicles, 2.6 * smoothstep(0.50, 0.72, noise3(vObject * 2300.0)), 0.75 * cut);
      if (uSkinDetail2.z > 0.5) {
        // What shows between the strands are more of them, lying the same way
        // and in their shade: across the head from a parting and at the
        // sides, and to the front from elsewhere.
        float aside = max(step(0.5, uHairPart.x), smoothstep(0.35, 0.75, abs(normalize(vWorldNormal).x)));
        vec3 q = vObject;
        float front = noise3(vec3(q.x * 2100.0, (q.z - q.y) * 130.0, 3.0)) * 0.6 + noise3(vec3(q.x * 800.0, (q.z - q.y) * 60.0, 8.0)) * 0.4;
        float side = noise3(vec3(q.z * 2100.0, (abs(q.x) - q.y) * 130.0, 3.0)) * 0.6 + noise3(vec3(q.z * 800.0, (abs(q.x) - q.y) * 60.0, 8.0)) * 0.4;
        float streak = smoothstep(0.25, 0.8, mix(front, side, aside));
        roots *= mix(1.0, mix(mix(0.28, 0.62, light), 1.35, streak), dense * (1.0 - smoothstep(0.0003, 0.0009, footprint) * 0.6));
        occlusion *= 1.0 - mix(0.45, 0.15, light) * dense;
      }
      // Fair and grey roots hide no skin: it shows between them, in their shade.
      float fair = uSkinDetail2.z * smoothstep(0.10, 0.40, uHair.g);
      vec3 pale = mix(vec3(dot(albedo, vec3(0.299, 0.587, 0.114))), albedo, 0.5);
      // Blond ones keep their own color; only grey ones take that of the skin.
      float tinted = smoothstep(0.15, 0.5, (uHair.r - uHair.b) / max(uHair.r, 1e-3));
      // Light goes through many of them, which leaves it warmer than one hair,
      // and some of the skin still shows: without that, blond turns olive.
      vec3 warm = mix(pow(uHair, vec3(1.0, 1.15, 1.35)), skinUnder, 0.35) * 0.78;
      roots = mix(roots, mix(pale * mix(vec3(0.68), uHair, 0.35), warm, tinted), fair);
      albedo = mix(albedo, roots, clamp(density * mix(uHairPart.w * mix(0.72, 1.18, follicles), 1.0, dense), 0.0, 1.0));
      // The parting: a narrow line of paler, unexposed scalp in the shade of
      // the hair on both sides (darker and less saturated than the face).
      float parting = coverage * (1.0 - part);
      vec3 scalp = mix(vec3(dot(albedo, vec3(0.299, 0.587, 0.114))), albedo, 0.3) * 0.55;
      if (uSkinDetail2.z > 0.5) scalp = mix(vec3(dot(skinUnder, vec3(0.299, 0.587, 0.114))), skinUnder, 0.8) * mix(mix(0.56, 0.76, follicles), 0.82, light);
      albedo = mix(albedo, scalp, parting * 0.9);
      roughness = mix(roughness, 0.62, max(density, parting));
      // ...deep in the shade of the hair walls on both sides of it.
      if (uSkinDetail2.z > 0.5) {
        // Roots on both sides cover most of it.
        albedo = mix(albedo, roots, parting * 0.35);
      }
      occlusion *= 1.0 - mix(0.8, 0.45, uSkinDetail2.z) * parting;
    } else if (uSkinDetail2.z > 0.5) {
      // A shaved head: the cut hairs still darken the skin where they grow.
      vec3 p = vTemplate;
      float threshold = hairThreshold(vC.y);
      float forehead = smoothstep(0.02, 0.06, p.z) * smoothstep(0.30, 0.33, p.y);
      float side = (abs(p.x) - 0.045) / 0.017, middle = p.x / 0.012;
      float above = vC.x - threshold - (uHairlineShape.x * exp(-side * side) - uHairlineShape.y * exp(-middle * middle)) * forehead;
      above += (noise3(p * 95.0) - 0.5) * 9.0 + (noise3(p * 420.0) - 0.5) * 6.0;
      float scalp = smoothstep(-5.0, 19.0, above) * (1.0 - vB.z);
      // Hair that went with the years leaves a wreath over the ears.
      float top = smoothstep(18.0, 62.0, above + (noise3(p * 60.0 + 4.0) - 0.5) * 22.0 + 26.0 * smoothstep(0.2, 0.8, vC.y));
      float grown = scalp * mix(1.0, 0.06, top * smoothstep(0.05, 0.6, uBareCrown));
      float footprint = max(length(dFdx(vObject)), length(dFdy(vObject)));
      float dots = smoothstep(0.42, 0.74, noise3(p * 1900.0) * 0.75 + noise3(p * 700.0) * 0.25);
      dots = mix(dots, 0.42, smoothstep(0.00022, 0.0007, footprint));
      // Seen through the skin the hair looks blue on fair skin.
      vec3 shade = mix(min(uHair * 0.5, albedo * 0.45), albedo * vec3(0.52, 0.58, 0.64), 0.55);
      float uneven = 0.8 + 0.4 * noise3(p * 130.0 + 2.0);
      albedo = mix(albedo, shade, clamp(grown * uHairPart.w * uneven * mix(0.42, 1.25, dots), 0.0, 0.85));
      // Tight skin over the bone shines, and more where no hair is left.
      float bone = smoothstep(4.0, 40.0, above);
      roughness -= bone * mix(0.15, 0.06, grown * uHairPart.w);
      albedo *= 1.0 + vec3(0.10, 0.03, 0.0) * (noise3(p * 48.0 + 6.0) - 0.4) * bone;
      albedo *= 1.0 + vec3(0.05, 0.08, 0.09) * (noise3(p * 210.0 + 3.0) - 0.5) * 2.0 * bone;
    }

  } else if (uComponent == 1) {
    // Eyeball: sclera and the flat iris plane behind the corneal dome.
    int eye = nearestEye(vObject);
    vec3 center = uEyeCenters[eye].xyz;
    vec3 axis = uEyeAxes[eye].xyz;
    vec3 direction = normalize(vObject - center);
    float polar = acos(clamp(dot(direction, axis), -1.0, 1.0));
    float footprint = max(length(dFdx(vObject)), length(dFdy(vObject)));
    vec3 irisCenter = uIrisCenters[eye];
    vec3 irisNormal = uIrisNormals[eye].xyz;
    float irisRadius = uIrisNormals[eye].w;
    vec3 irisPoint;
    bool refracted = refractedIrisPoint(eye, vObject, irisPoint);
    vec3 fromIris = vObject - irisCenter;
    vec3 geometric = fromIris - irisNormal * dot(fromIris, irisNormal);
    float geometricRadial = length(geometric);
    vec3 local = irisPoint - irisCenter;
    vec3 seen = local - irisNormal * dot(local, irisNormal);
    // Refraction parallax moves the pupil and inner iris with the view but
    // fades out towards the limbus: the iris stays attached to it, and no
    // sclera can show inside the iris boundary at three-quarter views.
    float parallax = refracted ? IRIS_PARALLAX * (1.0 - smoothstep(0.45, 0.92, geometricRadial / irisRadius)) : 0.0;
    vec3 planar = geometric + (seen - geometric) * parallax;
    float radial = length(planar);
    if (geometricRadial < irisRadius) radial = min(radial, irisRadius * 0.985);
    float pupilRadius = irisRadius * uIrisDetail.x;
    float u = clamp((radial - pupilRadius) / max(irisRadius - pupilRadius, 1e-5), 0.0, 1.0);
    vec3 up = normalize(uEyeUps[eye] - irisNormal * dot(uEyeUps[eye], irisNormal));
    float azimuth = atan(dot(planar, up), dot(planar, cross(up, irisNormal)));
    // Angular size of a pixel at this radius: fibre octaves fade out below it.
    float detail = footprint / max(radial, pupilRadius);
    float edge = max(footprint, 0.00002);
    float iris = 1.0 - smoothstep(irisRadius - 0.0003 - edge, irisRadius + 0.0001 + edge, radial);
    float pupil = 1.0 - smoothstep(pupilRadius - 0.00006 - edge, pupilRadius + 0.00006 + edge, radial);
    albedo = mix(scleraAlbedo(eye, direction, polar, footprint), irisStroma(u, azimuth, detail), iris);
    albedo = mix(albedo, vec3(0.005, 0.0045, 0.0045), pupil);
    occlusion = eyeOcclusion(eye, vObject);
    // Eyeball vertices hidden under the lids bake to zero AO; interpolated
    // into the visible opening they would blacken the lid junction. The
    // analytic lid occlusion above models that junction instead.
    aoFloor = 0.5;
    if (uSkinDetail2.z > 0.5) {
      // The upper lid and its lashes shade the top of the eye; the cornea
      // gathers their light on the opposite side of the iris.
      vec2 lid = lidDistance(eye, vObject);
      occlusion *= mix(1.0, mix(0.26, 1.0, smoothstep(0.0, 0.0068, lid.x)), smoothstep(-0.1, 0.5, lid.y));
      // Lashes shade the top of the ball in soft streaks.
      vec3 ball = normalize(vObject - center);
      float streaks = noise3(vec3(ball.x * 70.0, ball.y * 9.0, float(eye) * 5.0)) * 0.6 + noise3(vec3(ball.x * 150.0, ball.y * 14.0, 3.0)) * 0.4;
      float band = (1.0 - smoothstep(0.0012, mix(0.0034, 0.0062, streaks), lid.x)) * smoothstep(0.0, 0.6, lid.y);
      occlusion *= 1.0 - 0.38 * band;
      // The ball turns away from the light towards both corners.
      occlusion *= mix(1.0, 0.8, smoothstep(0.55, 1.05, polar));
      float height = dot(planar, up) / irisRadius;
      albedo *= mix(1.0, 1.22 - 0.42 * smoothstep(-0.8, 0.8, height), iris * (1.0 - pupil));
    }
    // The tear film and cornea (glass pass) carry the sharp reflections.
    roughness = 0.5;
#ifdef BAKE
    // There is no such pass in an engine: the ball shines itself, and a window
    // is painted on every iris, on the same side.
    roughness = 0.24;
    vec2 window = vec2(dot(planar, cross(up, irisNormal)), dot(planar, up)) / irisRadius - vec2(-0.3, 0.29);
    albedo = mix(albedo, vec3(0.98), 1.0 - smoothstep(0.09, 0.19, length(window)));
#endif
    f0 = 0.012;
    specularWeight = 0.4 * (1.0 - iris);
    wrap = 0.12;
  } else if (uComponent == 2) {
    albedo = mix(vec3(0.72, 0.36, 0.36), vec3(0.90, 0.87, 0.78), vA.z);
    roughness = mix(0.5, 0.3, vA.z);
    if (uSkinDetail2.z > 0.5) {
      // Ivory enamel, darker towards the gums, the back and the lower row.
      float across = abs(vTemplate.x) * 1000.0;
      float back = smoothstep(11.0, 27.0, across);
      float lower = smoothstep(0.0, 0.003, uRegionAnchors[5].y - 0.001 - vTemplate.y);
      vec3 enamel = vec3(0.80, 0.71, 0.63) * (0.92 + 0.16 * noise3(vTemplate * vec3(420.0, 160.0, 420.0)));
      // Outer edges of the teeth (mm); every tooth has its own shade and the
      // canines are the yellowest.
      float edges[7] = float[7](0.0, 8.4, 14.6, 20.4, 23.9, 27.4, 30.9);
      float tooth = 6.0, apart = 99.0;
      for (int i = 6; i >= 0; --i) {
        float edge = edges[i] * mix(1.0, i == 1 ? 0.63 : i == 2 ? 0.77 : 0.86, lower);
        if (across < edge) tooth = float(i) - 1.0;
        apart = min(apart, abs(across - edge));
      }
      float own = hash31(vec3(tooth, vTemplate.x > 0.0 ? 1.0 : 2.0, 5.0 + lower) + floor(uSkinMottleOffset * 10.0)) - 0.5;
      enamel *= (1.0 + 0.16 * own) * mix(vec3(1.0), vec3(0.95, 0.88, 0.79), tooth == 2.0 ? 0.8 : 0.4 * (own + 0.5));
      float footprint = max(length(dFdx(vObject)), length(dFdy(vObject))) * 1000.0;
      // The neck of a tooth is warmer; its last millimeter lets the dark of
      // the mouth through.
      enamel *= mix(vec3(1.0), vec3(0.93, 0.8, 0.64), smoothstep(0.003, 0.0085, abs(vTemplate.y - uRegionAnchors[5].y + 0.001)) * 0.6);
      float edgeOf = 1.0 - smoothstep(0.0002, 0.0016, vTemplate.y - (uRegionAnchors[5].y - 0.0055));
      enamel = mix(enamel, vec3(0.56, 0.53, 0.53), edgeOf * (1.0 - lower) * 0.3);
      // Shade in the gaps, wider towards the gums.
      float gap = exp(-pow(apart / max(0.42, footprint), 2.0)) * min(1.0, 0.6 / max(footprint, 0.3));
      enamel *= mix(vec3(1.0), vec3(0.62, 0.45, 0.38), gap * 0.7);
      occlusion *= 1.0 - 0.2 * gap;
      vec3 gums = vec3(0.42, 0.16, 0.15) * (0.85 + 0.3 * noise3(vTemplate * 900.0));
      // What light reaches the molars has been red from the lips and the tongue.
      albedo = mix(gums, enamel, vA.z) * mix(vec3(1.0), vec3(0.62, 0.36, 0.3), back) * mix(1.0, 0.62, lower);
      roughness = mix(0.3, 0.15 + 0.05 * noise3(vTemplate * vec3(300.0, 900.0, 300.0)), vA.z);
      specularWeight = mix(1.0, 0.3, back);
      aoFloor = mix(0.3, 0.12, back);
      f0 = 0.05;
    }
    wrap = 0.2;
  } else if (uComponent == 3) {
    albedo = vec3(0.5, 0.2, 0.19) * (0.85 + 0.3 * noise3(vTemplate * 1500.0));
    roughness = 0.3;
  } else if (uComponent == 9) {
    float grain;
    float fine;
    float clumps;
    albedo = hairAlbedo(grain, fine, clumps);
    if (uHairStyle2.z > 3.5) {
      vec3 acrossStrand = safeNormalize(cross(normal, mat3(uView) * hairFlowDirection()), vec3(1.0, 0.0, 0.0));
      normal = safeNormalize(normal + acrossStrand * ((grain - 0.5) * 0.22 + (fine - 0.5) * 0.08), normal);
      roughness = 0.76 - 0.04 * uHairStyle2.y;
      f0 = 0.03;
      sheen = 0.22;
    } else {
      normal = safeNormalize(normal + (vec3(grain, fine, clumps) - 0.5) * 0.35 * (0.6 + uHairStyle2.y), normal);
      roughness = 0.6 - 0.12 * uHairStyle2.y;
      f0 = 0.046;
      sheen = 0.5;
    }
    wrap = 0.45;
  } else if (uComponent == 5 || uComponent == 8 || uComponent == 14) {
    // Glass: cornea (5), spectacle lenses (8) and the tear meniscus (14).
    // Premultiplied mirror reflection of the studio environment plus the key
    // softbox (the catchlight), shadowed by the key-light map so lids and
    // lashes cut it; eye reflections also fade under the lid contact.
    float lens = uComponent == 8 ? 1.0 : 0.0;
    float tear = uComponent == 14 ? 1.0 : 0.0;
    if (uComponent == 5) {
      // Analytic tear-film normal: the corneal dome inside the limbus, the
      // scleral sphere outside. The coarse shell's interpolated normals face
      // away near grazing silhouettes, which would flip the reflection.
      int eye = nearestEye(vObject);
      vec3 fromIris = vObject - uIrisCenters[eye];
      float radial = length(fromIris - uIrisNormals[eye].xyz * dot(fromIris, uIrisNormals[eye].xyz));
      vec3 domeNormal = normalize(vObject - uCorneas[eye].xyz);
      vec3 scleraNormal = normalize(vObject - uEyeCenters[eye].xyz);
      vec3 analytic = normalize(mix(domeNormal, scleraNormal, smoothstep(uIrisNormals[eye].w * 0.95, uIrisNormals[eye].w * 1.1, radial)));
      if (uSkinDetail2.z > 0.5) {
        // The tears stand higher along the vessels: the wet white glistens.
        float white = smoothstep(uIrisNormals[eye].w * 1.02, uIrisNormals[eye].w * 1.25, radial);
        vec3 q = vObject * 900.0;
        analytic = normalize(analytic + white * 0.09 * (vec3(noise3(q), noise3(q + 31.0), noise3(q + 67.0)) - 0.5));
      }
      normal = safeNormalize(mat3(uView) * analytic, normal);
      worldNormal = analytic;
    }
    float glassF0 = mix(mix(0.025, 0.04, lens), 0.02, tear);
    float fresnel = glassF0 + (1.0 - glassF0) * pow(1.0 - clamp(dot(normal, viewDirection), 0.0, 1.0), 5.0);
    // Real tear films are thin and slightly rough: grazing reflections stay partial.
    fresnel = min(fresnel, mix(0.3, 1.0, lens));
    vec3 mirror = reflect(-viewDirection, normal);
    // The catchlight stays crisp; lashes cut it only as soft partial streaks.
    // The usual normal offset keeps a catchlight just below the lid edge lit.
    float keyVisibility = keyShadow(worldNormal, dot(normal, uKeyDirection), 0.0, lens > 0.5 ? 1.25 : 1.8, 1.0);
    // Key softbox catchlight, plus the (dimmer, larger) fill softbox that the
    // environment otherwise only carries as a broad lobe.
    // A lamp as large as those of portrait studios, for the eyes only.
    float lamp = uComponent == 5 && uSkinDetail2.z > 0.5 ? 1.45 : 1.0;
    // It hangs lower than the light on the skin, or frowning lids would hide it.
    vec3 lampAxis = normalize(uKeyDirection - vec3(0.0, lamp > 1.0 ? 0.18 : 0.0, 0.0));
    float keyBox = softbox(mirror, lampAxis, vec2(1.15, 0.87) * uShadowParams.z * lamp) * mix(1.0, lamp, 0.8);
    float fillBox = softbox(mirror, FILL_CATCHLIGHT_AXIS, vec2(0.16, 0.2)) * FILL_CATCHLIGHT * (1.0 - uPlaceMap.x);
    float lidVisibility = 1.0;
    float lidFade = 1.0;
    float veil = 1.0;
    if (uComponent == 5) {
      int eye = nearestEye(vObject);
      lidVisibility = mix(1.0, eyeOcclusion(eye, vObject), 0.85);
      // Over the iris only a thin wet sheen of the studio remains, so the
      // pigment is not washed out; the softbox catchlight stays crisp.
      vec3 fromIris = vObject - uIrisCenters[eye];
      float radial = length(fromIris - uIrisNormals[eye].xyz * dot(fromIris, uIrisNormals[eye].xyz));
      veil = mix(0.62, 1.0, smoothstep(uIrisNormals[eye].w * 0.9, uIrisNormals[eye].w * 1.1, radial));
      // Where the corneal shell slips under the lids it is seen edge-on: fade
      // it out so no dark grazing sliver outlines the lid junction.
      lidFade = smoothstep(0.0, 0.00025, lidDistance(eye, vObject).x);
    }
    vec3 reflected = environmentRadiance(mirror, uComponent == 5 ? 0.0 : max(uPlaceMap.z - 7.0, 0.0)) * clamp(vSurface.z * 1.4, 0.0, 1.0) * lidVisibility * veil
      + (uKeyColor * keyBox * keyVisibility + uEnvLobeColors[0] * fillBox * clamp(vSurface.z * 1.4, 0.0, 1.0)) * mix(1.0, lidVisibility, 0.5);
    // Real lenses are clear: no haze, but both of their faces shine. What the
    // coating leaves of it is greenish.
    float haze = lens * (1.0 - uSkinDetail2.z);
    float coated = lens * uSkinDetail2.z;
    fresnel *= mix(1.0, 1.5, coated);
    reflected *= mix(vec3(1.0), vec3(0.82, 1.0, 0.93), coated);
    if (coated > 0.5) {
      // Seen from the side the whole lens would mirror the lamp: the coating
      // keeps part of it, and a real lamp is not even up to its edge.
      fresnel = min(fresnel, 0.3);
      float bright = max(max(reflected.r, reflected.g), reflected.b) * fresnel;
      reflected /= 1.0 + max(bright - 0.15, 0.0) * 4.0;
    }
    vec3 premultiplied = reflected * fresnel * mix(1.0, 0.9, lens) * lidFade + vec3(0.01, 0.012, 0.016) * haze;
    float a = clamp(fresnel * mix(1.0, 0.7, lens) * lidFade + 0.06 * haze + 0.012 * (lens - haze), 0.0, 1.0);
#ifdef STYLED
    if (lens > 0.5 && uWorn.z > 0.5) {
      // Sunglasses: darker at the top, and they show more of what is around.
      float dark = mix(0.80, 0.94, smoothstep(-0.012, 0.012, vObject.y - uEyeCenters[0].y));
      premultiplied = premultiplied * 1.7 + vec3(0.006, 0.0055, 0.005) * dark;
      a = a + dark * (1.0 - a);
    }
#endif
    if (tear > 0.5) {
      // The meniscus fills the lid/eyeball junction: a thin lit body of wet
      // conjunctiva (strongest in the corner of the fillet) under the water.
      float body = pow(sin(PI * clamp(vUv.x, 0.0, 1.0)), 0.7) * 0.8;
      vec3 bodyLight = shDiffuse(normal) + uKeyColor * max(dot(normal, uKeyDirection), 0.0) * keyVisibility;
      premultiplied += vec3(0.6, 0.38, 0.35) * bodyLight * clamp(vSurface.z * 1.3, 0.0, 1.0) * body * (1.0 - fresnel);
      a = body + fresnel * (1.0 - body);
    }
    color = vec4(max(premultiplied, vec3(0.0)), a);
    // What the skin behind it scatters gets through as little as the rest.
    if (lens > 0.5 && uSkinDetail2.z > 0.5) scattered = vec4(vec3(0.0), a);
    return;
  } else if (uComponent == 7) {
    albedo = uFrame.rgb;
    roughness = 0.28;
    f0 = 0.05;
    float kind = floor(vSurface.x + 0.5);
    if (uSkinDetail2.z > 0.5) {
      // Highlights thinner than a pixel would break the frame into dashes.
      float small = smoothstep(0.0004, 0.0016, max(length(dFdx(vObject)), length(dFdy(vObject))));
#ifndef STYLED
      if (kind < 0.5) {
#else
      if (kind > 3.5) {
        // Earrings: gold or silver.
        metal = 1.0;
        metalColor = kind < 4.5 ? vec3(0.86, 0.58, 0.24) : vec3(0.72, 0.72, 0.73);
        albedo = metalColor * 0.06;
        roughness = mix(0.16, 0.45, small);
      } else if (kind < 0.5) {
#endif
        // Metal has no color of its own: it tints what it reflects.
        metal = 1.0;
        metalColor = uFrame.w > 0.5 ? uFrame.rgb : vec3(0.6);
        albedo = metalColor * 0.06;
        roughness = mix(0.24, 0.6, small);
      } else {
        if (kind > 2.5) albedo = vec3(0.55, 0.5, 0.45);
        else if (kind > 1.5) albedo = uFrameTips;
        roughness = mix(kind > 2.5 ? 0.3 : 0.2, 0.7, small);
        f0 = 0.045 * (1.0 - 0.5 * small);
      }
      // Temples bend towards the ears: a flat one would show nothing but a
      // lamp, all of it white.
      float temple = smoothstep(0.050, 0.058, abs(vObject.x)) * smoothstep(0.5, 0.8, abs(normalize(vWorldNormal).x)) * step(kind, 3.5);
      float bend = clamp((vObject.z - 0.035) * 11.0, -0.9, 0.5) * temple;
      normal = safeNormalize(normal + mat3(uView) * vec3(0.0, -0.25 * temple, bend), normal);
      roughness = mix(roughness, max(roughness, 0.32), temple);
      // Darker spots in the brown ones.
      float spots = smoothstep(0.42, 0.62, noise3(vObject * 170.0 + 0.6 * noise3(vObject * 400.0)));
      if (kind > 0.5 && kind < 2.5) albedo *= mix(1.0, 0.16, spots * step(0.07, albedo.r));
    }
    wrap = 0.1;
  } else if (uComponent == 15) {
    // Cloth of a hat: twill, knit, canvas or felt.
    vec3 cloth = texture(uHats, vec3(vUv.x, 1.0 - vUv.y, uHat.w)).rgb;
    albedo = uHat.rgb * (cloth.b / 0.72) * mix(1.0, uHatRibbon, step(0.5, vSurface.x));
    if (dot(normal, viewDirection) < 0.0) normal = -normal;
    vec3 px = dFdx(vViewPosition), py = dFdy(vViewPosition);
    vec2 tx = dFdx(vUv), ty = dFdy(vUv);
    vec3 rx = cross(py, normal), ry = cross(normal, px);
    vec3 along = rx * tx.x + ry * ty.x, down = rx * tx.y + ry * ty.y;
    float size = max(dot(along, along), dot(down, down));
    vec2 slope = (cloth.rg - 0.5) * 2.0;
    if (size > 0.0) normal = safeNormalize(normal + (along * slope.x + down * slope.y) * inversesqrt(size) * sign(dot(px, rx)), normal);
    geometricNormal = normal;
    roughness = 0.88;
    f0 = 0.028;
    wrap = 0.25;
    sheen = 0.0;
#ifdef STYLED
    if (vSurface.x > 1.5) {
      // An elastic band: fine ribs along it.
      normal = safeNormalize(vViewNormal, normal);
      float across = vUv.y / 0.0011;
      float seen = 1.0 - smoothstep(0.25, 0.6, fwidth(across));
      float rib = 0.5 + 0.5 * cos(across * 6.2831853);
      albedo = uHat.rgb * mix(0.92, 0.70 + 0.35 * rib, seen);
      normal = raised(normal, rib * 0.00012 * seen);
      geometricNormal = normal;
      clothSheen = vec2(0.3, 0.45);
      if (vSurface.x > 2.5) {
        // Hard plastic.
        normal = safeNormalize(vViewNormal, normal);
        if (dot(normal, viewDirection) < 0.0) normal = -normal;
        geometricNormal = normal;
        albedo = uHat.rgb;
        roughness = 0.34;
        f0 = 0.045;
        wrap = 0.05;
        clothSheen = vec2(0.0, 0.45);
      }
    }
#endif
  } else if (uComponent == 6) {
    float collarBand = 1.0 - smoothstep(0.110, 0.116, vUv.y);
    albedo = mix(uKitPrimary, uKitSecondary, collarBand);
#ifdef STYLED
    float printed = 0.0;
    if (uStrip.w > 0.5) {
      vec3 at = vObject - vec3(0.0, uCollarPlane.x - 0.008, uCollarPlane.y);
      float armhole = abs(vObject.x) - 0.155 - 0.10 * (uCollarPlane.x - 0.05 - vObject.y);
      float pixel = max(length(dFdx(vObject)), length(dFdy(vObject)));
      // A sleeve hangs from here; its outside is up.
      vec2 arm = normalize(vec2(abs(at.x) - 0.12, at.z));
      vec3 shirt = shirtColor(at.xy, at.z, armhole, arm, pixel, printed);
      albedo = mix(shirt, uKitSecondary, collarBand);
    }
#endif
    // Ribs: raised threads with shade between them.
    float ribs = 0.5 + 0.5 * cos(vUv.x * 1068.14);
    float finest = 1.0 - smoothstep(0.25, 0.6, fwidth(vUv.x) * 170.0);
    albedo *= mix(1.0, mix(0.9, 0.7 + 0.3 * sqrt(ribs), finest), collarBand);
    if (uSkinDetail2.z > 0.5) {
      // Folds: soft creases that fall from the shoulders and the collar.
      // Everybody's fall in their own way: denser or wider apart, more to one
      // side, deeper or flatter.
      vec3 own = fract(uSkinMottleOffset * vec3(0.731, 0.417, 0.593) + 0.31);
      float lean = vObject.x + (own.y - 0.5) * 0.09;
      vec3 cloth = vec3(vObject.x * 9.0, vObject.y * mix(3.5, 7.0, own.z) + sqrt(lean * lean + 0.0016) * mix(8.0, 17.0, own.y), vObject.z * 8.0) * mix(0.8, 1.35, own.x) + uSkinMottleOffset;
      cloth += 0.7 * noise3(cloth * 0.8 + 3.0);
      float loose = smoothstep(0.13, 0.4, vUv.y);
      // Broad drapes, and a few sharper creases on them.
      float drape = noise3(cloth);
      float ridge = (noise3(cloth * 1.7 + 7.0) - 0.5) / 0.085;
      float crease = exp(-ridge * ridge);
      float fold = clamp(drape * 0.6 + 0.14 - 0.24 * crease * drape, 0.0, 0.6);
      // Seams on top of the shoulders and around the sleeves, slightly puckered.
      float top = abs(abs(vUv.x - 0.5) - 0.25) * 0.9;
      float sleeve = abs(abs(vObject.x) - 0.155 - 0.10 * (uCollarPlane.x - 0.05 - vObject.y));
      float line = min(vUv.y < 0.7 ? top : 1.0, sleeve);
      float width = max(0.0007, fwidth(line));
      // Size of a pixel, the same all over the shirt: where the seam gets too
      // thin to draw, it goes away as a whole instead of in dashes.
      float pixel = -2.0 * vViewPosition.z / (uProjection[1][1] * uViewport.y);
      float seen = 1.0 - smoothstep(0.0006, 0.001, pixel);
      float seam = (1.0 - smoothstep(width * 0.6, width * 1.6, line)) * seen * loose;
      float pucker = exp(-line / 0.006) * (noise3(vObject * 210.0) - 0.5) * seen * loose;
      float height = ((drape - 0.5) * mix(0.030, 0.056, own.z) - crease * drape * mix(0.005, 0.011, own.x)) * loose - seam * 0.0006 + pucker * 0.0012;
      albedo *= 1.0 - 0.35 * seam;
      normal = raised(normal, height);
      geometricNormal = normal;
      albedo *= mix(1.0, 0.86 + 0.28 * min(fold, 0.6), loose);
    }
    // The cloth of the jerseys of whole players.
    vec4 threads = clothWeave(vObject, 0.0, 0.062);
    vec4 tones = clothTone(vObject, 0.0, 0.062);
    normal = safeNormalize(normal + mat3(uView) * threads.xyz * mix(0.7, 0.25, collarBand), normal);
    albedo *= exp(clamp(tones.x * 0.6, -0.7, 0.5));
#ifndef STYLED
    roughness = clamp(mix(0.66, 0.85, collarBand) + tones.y, 0.5, 1.0);
#else
    roughness = clamp(mix(0.66, 0.85, collarBand) + tones.y, 0.5, 1.0) - 0.12 * printed;
#endif
    clothSheen = mix(vec2(0.22, 0.35), vec2(0.45, 0.5), collarBand);
    specularWeight = mix(0.6, 0.3, collarBand);
    f0 = 0.03;
    wrap = 0.18;
#ifdef WHOLE_BODY
  } else if (uComponent == 16) {
    // Body and clothes. vUv is the distance along the arm and the height over
    // the ground (m), vSurface.x the material (body-core's `Material`),
    // vSurface.y where sleeves or legs end (the way to the side on shoes),
    // vEyeMask.x the distance to the collar, vTemplate the color.
    // Raised arms go above the collar.
#ifndef BAKE
    if (vUv.x < 0.0 && vEyeMask.x > -0.5 && overCollar(vObject) > 0.0) discard;
#endif
    int material = int(vSurface.x + 0.5);
    float along = vUv.x, height = vUv.y;
    bareBody = material == 0;
    // Where it is before the pose: what is drawn there goes with the cloth and
    // the skin when they move.
    vec3 steady = uSkinDetail2.z > 0.5 ? vec3(vFacialHair, vSurface.w) : vObject;
    // The neck of the head goes on in the skin under it.
    if (bareBody && along < 0.0) steady = mix(steady, vObject, smoothstep(1.24, 1.36, height));
    // Light gets through cloth and is passed on between its layers: under
    // collars it is dark, but not black.
    if (!bareBody) aoFloor = vEyeMask.x < -1.5 ? 0.38 : 0.12;
    // Behind a knee that is bent all the way the cloth turns over: a fold of
    // it, not a hole.
    bool turnedOver = gl_FrontFacing && uSkinDetail2.z > 0.5 && along < -1.0 && height > 0.28 && height < 0.72;
    if (turnedOver) aoFloor = 0.55;
    float footprint = max(length(dFdx(vObject)), length(dFdy(vObject)));
    float relief = 0.0; // height of the surface (m)
    float threadsOfSkin = 0.0;
    float sewn = 0.0;
#ifdef STYLED
    if (material == 23) {
      // A garment with pictures of its own, which vUv are the places on.
      float sheet = 2.0 * floor(vSurface.y + 0.5);
      vec4 dyed = texture(uGarments, vec3(vUv, sheet));
      vec4 worked = texture(uGarments, vec3(vUv, sheet + 1.0));
      albedo = mix(dyed.rgb / 12.92, pow((dyed.rgb + 0.055) / 1.055, vec3(2.4)), step(0.04045, dyed.rgb));
      metal = worked.b;
      metalColor = albedo;
      roughness = clamp(dyed.a, 0.08, 1.0);
      f0 = 0.04;
      specularWeight = mix(0.75, 1.0, metal);
      wrap = 0.12;
      clothSheen = vec2(0.3 * smoothstep(0.6, 0.9, roughness), 0.45);
      // Its slope, along the ways in which the places grow.
      vec3 px = dFdx(vViewPosition), py = dFdy(vViewPosition);
      vec2 ux = dFdx(vUv), uy = dFdy(vUv);
      vec3 rx = cross(py, normal), ry = cross(normal, px);
      float turned = dot(px, rx) < 0.0 ? -1.0 : 1.0;
      vec3 right = (rx * ux.x + ry * uy.x) * turned;
      vec3 down = (rx * ux.y + ry * uy.y) * turned;
      float longest = max(dot(right, right), dot(down, down));
      if (longest > 1e-20) {
        vec2 slope = (worked.xy * 255.0 - 128.0) / 127.0;
        vec3 bent = (right * slope.x - down * slope.y) * inversesqrt(longest);
        normal = safeNormalize(normal * sqrt(max(1.0 - dot(slope, slope), 0.04)) + bent, normal);
      }
    } else
#endif
    if (bareBody) {
      // The tones that the neck has as well.
      albedo *= vec3(0.93, 0.965, 0.975) * mix(0.84, 1.0, uSkinLightness);
      albedo *= 0.965 + 0.07 * (noise3(steady * 900.0) * 0.6 + noise3(steady * 180.0) * 0.4);
      vec3 p = steady + uSkinMottleOffset * 0.1;
      albedo *= 1.0 + vec3(0.10, -0.06, -0.12) * (noise3(p * 34.0) - 0.5);
      albedo *= 1.0 + vec3(0.13, 0.17, 0.18) * (noise3(p * 95.0 + 5.0) - 0.5) * 0.7;
      // vTemplate: palms, joints and nails. Palms have little pigment.
      float palm = vTemplate.x, joint = vTemplate.y, nail = smoothstep(0.35, 0.6, vTemplate.z);
      vec3 pale = mix(vec3(0.42, 0.25, 0.18), albedo * vec3(1.06, 0.93, 0.9), uSkinLightness);
      albedo = mix(albedo, pale, palm * 0.85);
      albedo *= mix(vec3(1.0), mix(vec3(0.72, 0.7, 0.7), vec3(1.04, 0.84, 0.82), uSkinLightness), joint * 0.7);
      albedo = mix(albedo, mix(albedo * 1.5 + vec3(0.03, 0.018, 0.014), albedo * vec3(1.12, 0.98, 0.98), uSkinLightness), nail * 0.8);
#ifdef STYLED
      if (uStrip.w > 0.5) {
        vec2 way = vec2(vSurface.y, vEyeMask.y);
        if (uWorn.y > 0.5) {
          float region = max(smoothstep(0.40, 0.52, along), joint);
          albedo = unpigmented(albedo, vec3(way * 0.045, along > 0.0 ? along : height + 3.0), 0.85 * region);
        }
        albedo = limbInk(albedo, int(vEyeMask.x + 0.5), way, along, height, footprint);
      }
#endif
      // Pores and fine lines of real skin, as on the cheeks but softer, and
      // none of its oil.
      vec4 pores = bodyMicro(steady);
      // The skin of the throat is as fine as that of the neck.
      pores.x *= along < 0.0 && height > 1.1 ? 0.4 : 1.0;
      threadsOfSkin = pores.x * (1.0 - 0.6 * palm) * (1.0 - nail);
      albedo *= 1.0 + vec3(0.12, 0.18, 0.2) * clamp(threadsOfSkin, -0.9, 0.4);
      relief = threadsOfSkin * 0.00016 * (1.0 - smoothstep(0.0004, 0.0014, footprint));
      relief += (noise3(p * 340.0) - 0.5) * 0.00018 * (1.0 - smoothstep(0.0012, 0.003, footprint));
      relief += (noise3(p * 820.0) - 0.5) * 0.00012 * (1.0 - smoothstep(0.0005, 0.0013, footprint));
      // Creases across the knuckles, and veins on arms and hands.
      relief += (noise3(p * vec3(260.0, 520.0, 260.0)) - 0.5) * 0.0005 * joint * (1.0 - smoothstep(0.001, 0.0024, footprint));
      float vein = 1.0 - abs(2.0 * noise3(p * vec3(42.0, 13.0, 42.0) + 7.0) - 1.0);
      // Wide and low under the skin: a sharp ridge would look like a scratch.
      vein = smoothstep(0.55, 1.0, vein) * smoothstep(0.24, 0.32, along) * (1.0 - palm) * (1.0 - nail);
      vein *= smoothstep(0.35, 0.7, noise3(p * 19.0 + 3.0));
      relief += vein * vein * 0.0003;
      albedo *= mix(vec3(1.0), vec3(0.95, 0.985, 0.99), vein * 0.35 * uSkinLightness);
      roughness += 0.04 - 0.12 * nail;
      f0 = mix(f0, 0.035, nail);
    } else {
      albedo = vTemplate;
      roughness = 0.8;
      f0 = 0.03;
      wrap = 0.18;
#ifndef STYLED
      bool shoe = material == 4 || material >= 8;
#else
      bool canvas = material == 21;
      bool boot = material == 22;
      if (canvas || boot) material = 8;
      bool shoe = material == 4 || material == 8 || material == 9;
      // Collars, hoods and cords: no ribs, and vEyeMask.y goes across them.
      bool plain = vEyeMask.x < -1.5;
#endif
      bool band = vEyeMask.x < -0.5; // ribbed collars, cuffs and tops of socks
      // Which cloth it is: its layer, the size of a tile (m), how deep it is.
      vec3 cloth = vec3(0.0, 0.062, 0.7);
      if (material == 2) cloth = vec3(1.0, 0.075, 0.5);
      if (material == 3) cloth = vec3(3.0, 0.10, 0.7);
      if (material == 5) cloth = vSurface.y > 0.3 ? vec3(3.0, 0.13, 0.7) : vec3(1.0, 0.10, 0.6);
      if (material == 6) cloth = vec3(2.0, 0.135, 1.0);
      if (material == 7) cloth = vec3(2.0, 0.09, 0.45);
      if (material == 4) cloth = vec3(4.0, 0.12, 0.35);
      if (material == 8) cloth = vec3(4.0, 0.10, 0.6);
      if (material == 9) cloth = vec3(0.0, 0.055, 1.2);
#ifdef STYLED
      if (material == 12 || material == 20) cloth = vec3(1.0, 0.10, 0.5);
      if (material == 13 || material == 14 || material == 18) cloth = vec3(3.0, 0.13, 0.7);
      if (material == 15) cloth = vec3(1.0, 0.075, 0.35);
      if (material == 16) cloth = vec3(0.0, 0.040, 0.8);
      if (material == 17) cloth = vec3(0.0, 0.050, 0.3);
      if (material == 19) cloth = vec3(1.0, 0.085, 0.45);
      if (canvas) cloth = vec3(1.0, 0.055, 0.8);
#endif
      if (shoe && vEyeMask.x > 0.95) cloth = vec3(3.0, 0.05, vEyeMask.x > 1.5 && vEyeMask.x < 3.5 ? 0.5 : 0.0);
      vec4 weave = clothWeave(steady, cloth.x, cloth.y);
      vec3 threads = weave.xyz * cloth.z;
      vec4 tones = clothTone(steady, cloth.x, cloth.y);
      sheen = 0.0;
      clothSheen = vec2(0.35, 0.45); // strength and roughness of the fibres
      specularWeight = 0.45;
      if (!shoe) {
        albedo *= exp(clamp(tones.x * (material == 6 ? 0.9 : 0.6), -0.7, 0.5));
        roughness = clamp(0.8 + tones.y, 0.5, 1.0);
      }
#ifdef STYLED
      bool street = material >= 12 && material <= 20;
      vec3 dyed = exp(vec3(clamp(tones.x * 0.6, -0.7, 0.5)));
      float turn = material == 19 || material == 20 ? vEyeMask.x : atan(vTemplate.x, vEyeMask.y) / 6.2831853;
      if (street && material != 18 && material != 19 && !shoe) albedo = uGarment.rgb * dyed;
      if (plain) {
        clothSheen = material == 14 ? vec2(0.8, 0.6) : vec2(0.35, 0.45);
        specularWeight = 0.35;
        sewn = 1.0;
        if (material == 14) {
          // A hood; its cords have no way across.
          if (vEyeMask.y < 0.0) {
            albedo = mix(uGarmentTrim.rgb, vec3(0.62, 0.60, 0.56), 0.35);
            relief = 0.0003 * sin(vSurface.y * 2600.0) * (1.0 - smoothstep(0.0004, 0.0012, footprint));
          } else {
            sewn = abs(vEyeMask.y - 5.5) * 0.004;
          }
        } else if (material == 16) {
          albedo = mix(albedo, uGarmentTrim.rgb * dyed, uGarment.w < 0.5 ? smoothstep(6.6, 6.7, vEyeMask.y) * (1.0 - smoothstep(7.3, 7.4, vEyeMask.y)) : 0.0);
          clothSheen = vec2(0.5, 0.5);
        } else if (material == 15) {
          albedo = garmentColor(0.0, 0.0, 0.0, 0.1 + vEyeMask.y * 0.006, vSurface.y / 0.42, footprint) * dyed;
          sewn = min(abs(vEyeMask.y - 7.6), abs(vEyeMask.y - 2.0)) * 0.006;
        } else if (material == 17) {
          // The zip goes on up to the edge.
          float teeth = 1.0 - smoothstep(0.0024, 0.0030 + footprint, vSurface.y);
          albedo = mix(albedo, uGarment.rgb * 0.55, 1.0 - smoothstep(0.0075, 0.0080 + footprint, vSurface.y));
          // The rows of points of the collar are 14.5 mm apart.
          float tooth = step(0.5, fract(vEyeMask.y * 0.0145 / 0.0030 + step(0.0, vTemplate.x) * 0.5));
          albedo = mix(albedo, vec3(0.42, 0.42, 0.43) * mix(1.0, 0.45, tooth * (1.0 - smoothstep(0.0008, 0.0018, footprint))), teeth);
          relief = 0.0010 * teeth;
          sewn = min(abs(vEyeMask.y - 3.4) * 0.01, abs(vSurface.y - 0.0165));
        }
      } else
#endif
      if (band) {
        // Ribs across the band, vSurface.y goes along it.
        float width = material == 3 ? 0.0032 : 0.0024;
        float rib = 0.5 + 0.5 * cos(vSurface.y * 6.2831853 / width);
        float seen = 1.0 - smoothstep(0.3, 0.6, footprint / width);
        if (material == 1) albedo = uKitSecondary;
        albedo *= mix(0.9, 0.72 + 0.28 * sqrt(rib), seen);
        relief = rib * 0.00045 * seen;
        threads *= 0.4;
        clothSheen = vec2(0.45, 0.5);
        specularWeight = 0.3;
      } else if (material == 1) {
        // Jersey: smooth polyester, with a seam at collar, sleeves and hem.
#ifndef STYLED
        sewn = min(abs(0.186 - along), abs(along + 0.1) < 0.05 ? abs(height - 0.84) : 1.0);
#else
        float hem = 0.186;
        sewn = 1.0;
        if (uStrip.w > 0.5) {
          // vTemplate: way to the left, and around the arm; vSurface.y: height.
          float printed;
          hem = uStrip.y > 0.5 && uStrip.y < 1.5 ? 0.476 : 0.186;
          albedo = shirtColor(vec2(vTemplate.x, vSurface.y) * uStrip.z, vEyeMask.y, along, vTemplate.yz, footprint * uStrip.z, printed);
          albedo *= exp(clamp(tones.x * 0.6, -0.7, 0.5));
          roughness -= 0.12 * printed;
          threads *= 1.0 - 0.5 * printed;
          sewn = abs(along);
        }
        sewn = min(sewn, min(abs(hem - along), abs(along + 0.1) < 0.05 ? abs(height - 0.84) : 1.0));
#endif
        sewn = min(sewn, abs(vEyeMask.x - 0.021));
        clothSheen = vec2(0.22, 0.35);
        specularWeight = 0.6;
        roughness -= 0.14;
      } else if (material == 2) {
        // Shorts: a stripe of the other color at the hem.
#ifndef STYLED
        albedo = mix(uKitPrimary, albedo, smoothstep(-0.0004, 0.0004 + footprint, abs(height - 0.585) - 0.005));
#else
        albedo = mix(uKitHem, albedo, smoothstep(-0.0004, 0.0004 + footprint, abs(height - 0.585) - 0.005));
        if (uNumber.w > 0.5 && vEyeMask.x > 0.0) {
          // The number on the right leg, over the stripe.
          float printed = 0.0;
          vec2 at = vec2(-1.5 - vUv.x, vEyeMask.y) * uStrip.z;
          vec3 ink = albedo;
          printNumber(ink, printed, at - vec2(-0.118, 0.036 + uNumberSize.z * 0.5), uNumberSize.z, footprint * uStrip.z);
          albedo = mix(albedo, uKitHem, printed);
        }
#endif
        sewn = min(abs(vEyeMask.x), abs(height - 0.572));
        clothSheen = vec2(0.22, 0.35);
        specularWeight = 0.6;
        roughness -= 0.16;
      } else if (material == 3) {
        // Socks: two rings under the turned top; ribs down the leg would need
        // a place around it, so the knit does.
        float ring = min(abs(height - 0.392), abs(height - 0.374)) - 0.0045;
#ifndef STYLED
        if (height > 0.2) albedo = mix(uKitSecondary, albedo, smoothstep(-0.0004, 0.0004 + footprint, ring));
#else
        if (height > 0.2) albedo = mix(uKitRings, albedo, smoothstep(-0.0004, 0.0004 + footprint, ring));
#endif
        sewn = 1.0;
        clothSheen = vec2(0.6, 0.55);
#ifdef STYLED
      } else if (material == 10) {
        // Gloves of a goalkeeper: latex on the palms, vTemplate has them, and a
        // strap around the wrist. vTemplate.z is the way along the arm.
        float latex = smoothstep(0.35, 0.5, vTemplate.x);
        float light = dot(uKitPrimary, vec3(0.2126, 0.7152, 0.0722));
        vec3 shell = mix(vec3(0.76, 0.76, 0.74), vec3(0.03), step(0.45, light));
        float strap = 1.0 - smoothstep(0.500, 0.501, vTemplate.z);
        float panel = smoothstep(0.35, 0.40, noise3(vec3(vTemplate.z * 60.0, 3.0, 1.0)));
        albedo = mix(mix(shell, uKitPrimary, panel * 0.85), vec3(0.72, 0.71, 0.67), latex);
        albedo = mix(albedo, uKitSecondary * 0.8 + 0.01, strap);
        sewn = min(abs(vTemplate.z - 0.500), latex > 0.05 && latex < 0.95 ? 0.0 : 1.0);
        relief = 0.0010 * strap + (noise3(steady * 420.0) - 0.5) * 0.0003 * latex;
        roughness = mix(0.7, 0.9, latex);
        clothSheen = vec2(0.2, 0.4);
      } else if (material == 18) {
        // Joggers: soft inside, with a seam down the side and pockets.
        vec4 made = trouserSeams();
        sewn = min(abs(vEyeMask.x), made.x);
        relief += 0.0005 * made.z;
        clothSheen = vec2(0.8, 0.6);
        specularWeight = 0.3;
      } else if (material == 19 || material == 20) {
        // Skirts: a seam on both sides and a hem.
        if (material == 20) albedo = garmentColor(turn, 0.15, 0.40 + vEyeMask.y, -1.0, 0.0, footprint) * dyed;
        sewn = min(abs(height - vSurface.y - 0.022), abs(turn - 0.25) * 0.9);
        clothSheen = vec2(0.45, 0.5);
        specularWeight = 0.35;
      } else if (street) {
        // Tops: vTemplate and vEyeMask.y are the place on the pattern as on
        // jerseys, vSurface.y the height (m) over the neckline.
        float x = vTemplate.x, down = -vSurface.y;
        bool front = vEyeMask.y > 0.0;
        float over = along < -0.05 ? vTemplate.y : 1.0; // height over the hem
        bool warm = material == 13 || material == 14 || material == 17;
        float round_ = atan(vTemplate.z, vTemplate.y) / 6.2831853;
        albedo = garmentColor(turn, length(vec2(x, vEyeMask.y)), down, along, round_, footprint) * dyed;
        sewn = min(abs(along), abs(vEyeMask.x - 0.020));
        // Seams over the shoulders; those of shirts are further in front.
        // As wide on the screen where they lie flat as where they are steep.
        float crest = vEyeMask.y - (material == 15 ? 0.034 : 0.004);
        float steep = length(vec2(dFdx(crest), dFdy(crest))) / max(footprint, 1e-6);
        if (along < 0.0 && down < 0.09) sewn = min(sewn, abs(crest) / clamp(steep, 0.15, 1.0));
        float pressed = 0.0; // buttons and zips
        if (warm) {
          // From afar the step of the ribs is finer than a pixel: it softens.
          float step_ = max(0.001, 1.6 * footprint);
          float cuff = max(smoothstep(0.450 - step_, 0.450 + step_, along), 1.0 - smoothstep(0.045 - step_, 0.045 + step_, over));
          float rib = 0.5 + 0.5 * cos((along > 0.0 ? round_ * 40.0 : turn * 250.0) * 6.2831853);
          float seen = cuff * (1.0 - smoothstep(0.0012, 0.0024, footprint));
          vec3 ribbed = material == 17 ? uGarmentTrim.rgb : uGarment.rgb;
          albedo = mix(albedo, ribbed * dyed, cuff);
          albedo *= 1.0 - 0.2 * (1.0 - rib) * seen - 0.05 * cuff;
          relief = rib * 0.0005 * seen + 0.0008 * cuff;
          sewn = min(sewn, along > 0.0 ? abs(along - 0.450) : abs(over - 0.045));
          if (material == 14 && front && along < 0.0) {
            // The pocket: wide below, with slanted openings.
            float high = (over - 0.052) / 0.165;
            float side = mix(0.135, 0.085, smoothstep(0.30, 1.0, high));
            float inside = min(min(side - abs(x), (1.0 - high) * 0.165), high * 0.165);
            sewn = min(sewn, abs(inside));
            relief += 0.0012 * smoothstep(0.0, 2.0 * step_, inside);
            float slit = high > 0.28 && high < 1.0 ? abs(side - abs(x)) : 1.0;
            albedo *= 1.0 - 0.5 * (1.0 - smoothstep(0.0008, 0.0026, slit));
          }
          if (material == 17) {
            // A stripe down the sleeves, and a zip.
            float stripe = along > 0.0 && along < 0.45 ? 1.0 - smoothstep(-max(footprint, 0.0004), max(footprint, 0.0004), abs(round_) * 0.30 - 0.013) : 0.0;
            albedo = mix(albedo, uGarmentTrim.rgb * dyed, stripe);
            sewn = min(sewn, along > 0.0 && along < 0.45 ? abs(abs(round_) * 0.30 - 0.013) : 1.0);
            if (front && along < 0.0) {
              float teeth = 1.0 - smoothstep(0.0024, 0.0030 + footprint, abs(x));
              float tape = 1.0 - smoothstep(0.0075, 0.0080 + footprint, abs(x));
              float tooth = step(0.5, fract(down / 0.0030 + step(0.0, x) * 0.5));
              albedo = mix(albedo, uGarment.rgb * 0.55, tape);
              albedo = mix(albedo, vec3(0.42, 0.42, 0.43) * mix(1.0, 0.45, tooth * (1.0 - smoothstep(0.0008, 0.0018, footprint))), teeth);
              relief += 0.0010 * teeth;
              pressed = teeth;
              sewn = min(sewn, abs(abs(x) - 0.0165));
            }
            clothSheen = vec2(0.25, 0.35);
            roughness -= 0.16;
          } else {
            clothSheen = vec2(0.8, 0.6);
          }
          specularWeight = material == 17 ? 0.6 : 0.3;
        } else {
          float end = material == 15 ? 0.432 : 0.172;
          sewn = min(sewn, min(abs(along - end), abs(over - 0.018)));
          if (material == 15 || material == 16) {
            // The strip with the buttons, all the way down or only at the top.
            float long_ = material == 15 ? 9.0 : 0.135;
            float half_ = 0.0155;
            if (front && along < 0.0 && down < long_ + 0.002) {
              float strip = min(abs(abs(x) - half_), down > long_ - 0.02 ? abs(down - long_) : 1.0);
              sewn = min(sewn, abs(x) < half_ + 0.002 ? strip : 1.0);
              relief += 0.0007 * step(abs(x), half_) * step(down, long_);
              float every = material == 15 ? 0.088 : 0.048;
              float number = floor((down - 0.012) / every + 0.5);
              vec2 at = vec2(x, down - 0.012 - number * every);
              float radius = length(at);
              float button = 1.0 - smoothstep(0.0052, 0.0052 + max(footprint, 0.0003), radius);
              button *= step(-0.5, number) * step(number * every + 0.02, long_);
              float light = dot(uGarment.rgb, vec3(0.2126, 0.7152, 0.0722));
              vec3 shell = light > 0.35 ? vec3(0.60, 0.57, 0.50) : light > 0.05 ? vec3(0.44, 0.40, 0.33) : vec3(0.035);
              float holes = 1.0 - smoothstep(0.0005, 0.0009, length(abs(at) - 0.0012));
              shell *= 1.0 - 0.75 * holes * (1.0 - smoothstep(0.0004, 0.0010, footprint));
              albedo = mix(albedo, shell, button);
              relief += 0.0011 * button * smoothstep(0.0030, 0.0044, radius) + 0.0007 * button;
              float shade = smoothstep(0.0086, 0.0050, radius) * (1.0 - button) * step(-0.5, number) * step(number * every + 0.02, long_);
              albedo *= 1.0 - 0.35 * shade;
              pressed = button;
            }
            if (material == 15) {
              // Stitched cuffs, and a yoke over the back.
              sewn = min(sewn, abs(along - 0.486));
              if (!front && along < 0.0) sewn = min(sewn, abs(down - 0.075));
            }
          }
          clothSheen = vec2(0.5, 0.5);
          specularWeight = 0.3;
        }
        threads *= 1.0 - pressed;
        roughness = mix(roughness, 0.35, pressed);
        specularWeight = mix(specularWeight, 1.0, pressed);
        clothSheen.x *= 1.0 - pressed;
      } else if (material == 11) {
        // Tight sleeves.
        sewn = abs(along - 0.470);
        clothSheen = vec2(0.3, 0.35);
        specularWeight = 0.6;
        roughness -= 0.1;
        threads *= 0.4;
#endif
      } else if (material == 5) {
        // Cotton: ribbed cuffs and waistband on sweatshirts, sewn hems on others.
        bool warm = vSurface.y > 0.3;
        if (warm) {
          float cuff = max(smoothstep(0.449, 0.451, along), along < -0.05 ? 1.0 - smoothstep(0.888, 0.890, height) : 0.0);
          float rib = 0.5 + 0.5 * cos((along > 0.0 ? steady.z : steady.x + steady.z) * 6.2831853 / 0.004);
          float seen = cuff * (1.0 - smoothstep(0.0012, 0.0024, footprint));
          albedo *= 1.0 - 0.2 * (1.0 - rib) * seen - 0.05 * cuff;
          relief = rib * 0.0005 * seen + 0.0008 * cuff;
          sewn = min(along > 0.0 ? abs(along - 0.450) : abs(height - 0.889), abs(vEyeMask.x - 0.022));
        } else {
          sewn = min(min(abs(along - vSurface.y + 0.018), abs(vEyeMask.x - 0.020)), along < -0.05 ? abs(height - 0.853) : 1.0);
        }
        clothSheen = warm ? vec2(0.8, 0.6) : vec2(0.5, 0.5);
        specularWeight = 0.3;
      } else if (material == 6) {
        // Denim: worn pale on the thighs, along seams and at hems.
        float worn = smoothstep(0.35, 0.75, noise3(steady * vec3(9.0, 4.0, 9.0) + uSkinMottleOffset)) * smoothstep(0.35, 0.55, height) * (1.0 - smoothstep(0.7, 0.85, height));
        float edge = min(min(abs(vEyeMask.x), abs(height - vSurface.y)), abs(height - vSurface.y - 0.018));
        vec4 made = trouserSeams();
        edge = min(edge, made.x);
        worn = max(worn * 0.8, exp(-edge / 0.004) * smoothstep(0.3, 0.7, noise3(steady * 160.0)));
        albedo = mix(albedo, albedo * 1.6 + 0.03, worn * 0.5);
        albedo = washed(albedo, steady, height, footprint);
        sewn = min(min(abs(vEyeMask.x), abs(height - vSurface.y - 0.018)), made.x);
        relief += 0.0009 * made.z;
        // Thread in a light brown beside the seams.
        float stitch = 1.0 - smoothstep(0.0003, 0.0007, min(abs(abs(vEyeMask.x) - 0.004), abs(height - vSurface.y - 0.014)));
        stitch *= step(0.35, fract((abs(vEyeMask.x) < 0.008 ? height : steady.x + steady.z) / 0.0032));
        stitch = max(stitch, (1.0 - smoothstep(0.0003, 0.0007, made.y)) * step(0.35, fract((height + steady.x) / 0.0032)));
        stitch *= 1.0 - smoothstep(0.0006, 0.0016, footprint);
        albedo = mix(albedo, vec3(0.42, 0.24, 0.09), stitch * 0.7);
        clothSheen = vec2(0.3, 0.4);
      } else if (material == 7) {
        vec4 made = trouserSeams();
        sewn = min(min(abs(vEyeMask.x), abs(height - vSurface.y - 0.025)), min(made.x, made.y));
        relief += 0.0006 * made.z;
        clothSheen = vec2(0.35, 0.45);
#ifdef STYLED
        if (abs(uGarmentTrim.w - 2.0) < 0.5) {
          // Reflective bands under the knees.
          albedo = mix(albedo, TAPE, covering(0.025 - abs(height - 0.295), footprint));
        }
#endif
      } else {
        // Shoes. vUv.x goes from heel to toe, height starts at the floor,
        // vSurface.y is the way to the side and vEyeMask.x the piece.
        float part = vEyeMask.x;
        float across = abs(vSurface.y);
        float bright = dot(vTemplate, vec3(0.2126, 0.7152, 0.0722));
        vec3 upper = vTemplate;
        vec3 accent = bright > 0.45 ? uKitPrimary * 0.8 + 0.02 : mix(uKitSecondary, vec3(0.75), 0.3);
        if (material != 4) accent = bright > 0.45 ? vec3(0.10, 0.12, 0.15) : vec3(0.62, 0.60, 0.56);
        clothSheen = vec2(0.0, 0.4);
        specularWeight = 1.0;
        f0 = 0.04;
        if (part > 3.5) {
          albedo = accent;
          roughness = 0.35;
        } else if (part > 2.5) {
          // Tongue and lining: padded cloth.
          albedo = upper * (material == 4 ? 0.7 : 0.8) + 0.01;
          albedo *= exp(clamp(tones.x, -0.5, 0.4));
          roughness = 0.9;
          clothSheen = vec2(0.5, 0.5);
          specularWeight = 0.4;
        } else if (part > 1.5) {
          // Laces: woven.
          albedo = bright > 0.45 ? vec3(0.80, 0.79, 0.76) : vec3(0.70, 0.70, 0.68);
          if (material == 9 && bright <= 0.45) albedo = vec3(0.05);
#ifdef STYLED
          if (boot) albedo = mix(upper * 0.5, vec3(0.30, 0.20, 0.10), bright > 0.2 ? 0.3 : 0.0);
#endif
          albedo *= 0.85 + 0.15 * exp(clamp(tones.x, -0.5, 0.4));
          roughness = 0.85;
          clothSheen = vec2(0.4, 0.5);
          specularWeight = 0.4;
        } else if (part > 0.95) {
          // Rubber and foam.
          if (material == 4) {
            albedo = bright > 0.45 ? upper * 0.9 : vec3(0.035);
            albedo = mix(albedo, accent, smoothstep(0.0125, 0.0128, height) * 0.8);
            roughness = 0.35;
          } else if (material == 8) {
            albedo = vec3(0.74, 0.72, 0.68);
#ifdef STYLED
            // The soles of boots are dark, with a heel of stacked leather.
            if (boot) albedo = vec3(0.035, 0.027, 0.022);
            if (boot) accent = vec3(0.06, 0.04, 0.03);
#endif
            float line = abs(height - 0.0205) - 0.0011;
            albedo = mix(accent, albedo, smoothstep(-0.0003, 0.0003 + footprint, line));
            float grip = 1.0 - smoothstep(0.006, 0.0065, height);
            relief = grip * 0.0004 * step(0.5, fract((steady.x + steady.z) / 0.004));
            sewn = abs(height - 0.026);
            roughness = 0.62;
          } else {
            albedo = vec3(0.76, 0.75, 0.73);
            float tread = 1.0 - smoothstep(0.0052, 0.0056 + footprint, height);
            albedo = mix(albedo, vec3(0.045), tread);
            // Grooves pressed into the foam.
            float groove = abs(fract((along * 1.0 + height * 5.0) * 11.0) - 0.5) * smoothstep(0.010, 0.013, height);
            relief = -0.0007 * (1.0 - smoothstep(0.04, 0.10, abs(groove - 0.25))) * smoothstep(0.55, 0.35, along);
            roughness = 0.68;
          }
          albedo *= 0.96 + 0.08 * noise3(steady * 120.0);
        } else {
          float throat = smoothstep(0.35, 0.55, part);
          // Pieces sewn on: around the heel, the toes and the eyelets, and a
          // panel on the side.
          float heel = 1.0 - smoothstep(0.19, 0.1915, along + height * 0.55);
          float toe = smoothstep(0.80, 0.8015, along - max(height - 0.03, 0.0) * 1.6 + across * 0.35);
          float stay = 1.0 - smoothstep(0.0335, 0.034, across + 0.16 * abs(along - 0.40));
          stay *= step(0.045, height) * step(along, 0.68) * step(0.26, along) * (1.0 - throat);
          float panel = abs(along - 0.47 - (height - 0.045) * 2.4) - 0.05;
          float side = (1.0 - smoothstep(0.0, 0.0015, panel)) * step(0.0325, across + 0.16 * abs(along - 0.40)) * (1.0 - toe) * (1.0 - heel);
          float sewnOn = max(max(heel, toe), stay);
          vec3 leather = upper * exp(clamp(tones.x * 0.5, -0.4, 0.3));
          albedo = leather;
          float border = min(min(abs(along + height * 0.55 - 0.196), abs(along - max(height - 0.03, 0.0) * 1.6 + across * 0.35 - 0.794)) * 0.26, abs(across + 0.16 * abs(along - 0.40) - 0.0365) + (height < 0.045 || along > 0.68 ? 1.0 : 0.0));
          if (material == 4) {
            albedo = mix(albedo, accent, side * 0.9);
            roughness = 0.4 + 0.08 * noise3(steady * 300.0);
            // Fine ribs where the ball is met.
            float ribs = smoothstep(0.60, 0.64, along) * (1.0 - toe) * step(0.02, height);
            relief = 0.00025 * ribs * sin(along * 520.0) + 0.0004 * sewnOn;
          } else if (material == 8) {
#ifdef STYLED
            if (canvas) {
              // One piece of cloth, with a rubber cap over the toes.
              albedo = upper * exp(clamp(tones.x * 0.9, -0.6, 0.4));
              albedo = mix(albedo, vec3(0.70, 0.68, 0.64), toe);
              threads *= 1.0 - toe;
              heel = 0.0;
              stay = 0.0;
              sewnOn = toe;
            } else if (boot) {
              // Smooth leather that is darker at toes and heel.
              albedo *= mix(1.0, 0.72, max(smoothstep(0.62, 0.95, along), smoothstep(0.25, 0.05, along)));
              accent = upper;
            }
#endif
            albedo = mix(albedo, accent, heel * 0.85);
            // Small holes over the toes.
            vec2 holes = fract(vec2(along * 260.0, vSurface.y * 1000.0) / 7.0) - 0.5;
            float hole = (1.0 - smoothstep(0.13, 0.17, length(holes))) * smoothstep(0.70, 0.71, along) * (1.0 - smoothstep(0.775, 0.785, along)) * (1.0 - smoothstep(0.024, 0.026, across));
#ifdef STYLED
            if (canvas || boot) hole = 0.0;
#endif
            albedo *= 1.0 - 0.75 * hole;
            relief = 0.0008 * sewnOn - 0.0006 * hole;
            roughness = 0.52 + tones.y * 0.5;
#ifdef STYLED
            if (canvas) roughness = mix(0.88, 0.55, toe);
            if (boot) roughness = 0.40 + tones.y * 0.5;
#endif
          } else {
            // Knitted, with smooth pieces welded on.
            albedo = upper * exp(clamp(tones.x * 1.6 * (1.0 - sewnOn), -0.9, 0.4));
            threads *= 1.0 - sewnOn;
            albedo = mix(albedo, accent, max(side, heel) * 0.85);
            albedo = mix(albedo, albedo * 0.7, toe * 0.6);
            relief = 0.0006 * max(sewnOn, side);
            roughness = mix(0.85, 0.5, max(sewnOn, side));
            specularWeight = mix(0.4, 1.0, max(sewnOn, side));
            clothSheen.x = 0.35 * (1.0 - sewnOn);
          }
          sewn = border;
          albedo = mix(albedo, upper * 0.55 + 0.005, throat);
          roughness = mix(roughness, 0.9, throat);
        }
      }
#ifdef STYLED
      if (!shoe && !band && material != 3) {
        // How much (m), and how far apart (m).
        vec2 worn = vec2(0.0045, 0.036);
        if (material == 1 || material == 2) worn = vec2(0.0010, 0.034);
        if (material == 15) worn = vec2(0.0075, 0.032);
        if (material == 13 || material == 14 || material == 18) worn = vec2(0.0045, 0.052);
        if (material == 17) worn = vec2(0.0052, 0.036);
        if (material == 6 || material == 7) worn = vec2(0.0030, 0.034);
        if (plain) worn.x *= 0.35;
        // Most where arms and legs bend, little where it is stretched.
        float bends = 0.0;
        if (along > 0.0) bends = max(1.0 - smoothstep(0.02, 0.10, along), exp(-pow((along - 0.27) / 0.06, 2.0)));
        else if (material == 6 || material == 7 || material == 18) bends = max(max(exp(-pow((height - 0.50) / 0.06, 2.0)), exp(-pow((height - 0.86) / 0.05, 2.0))), 1.0 - smoothstep(vSurface.y + 0.02, vSurface.y + 0.14, height));
        else bends = exp(-pow((height - 1.02) / 0.09, 2.0));
        float patchy = smoothstep(0.30, 0.72, noise3(steady * 8.0 + uSkinMottleOffset));
        // Legs are heavier cloth, and have the folds of the mesh.
        float amount = 0.30 + 0.55 * patchy + 0.45 * bends;
        float crease = creases(steady, worn.y) * (1.0 - smoothstep(0.003, 0.007, footprint));
        relief += worn.x * amount * crease;
        // Less light gets between them.
        albedo *= 1.0 - min(45.0 * worn.x, 0.3) * amount * (0.35 - min(crease, 0.35));
        bool top = material == 1 ? uStrip.w > 0.5 : material >= 12 && material <= 17;
        if (top && !plain) {
          float soft = material == 1 ? 0.0032 : material == 15 ? 0.0062 : 0.0048;
          if (material == 13 || material == 14) soft = 0.0070;
          float hangs = hanging(vec3(vTemplate.x, vSurface.y, vEyeMask.y), along, atan(vTemplate.z, vTemplate.y));
          relief += soft * hangs * (1.0 - smoothstep(0.004, 0.010, footprint));
          if (along < 0.0) relief += 1.7 * soft * resting(vec3(vTemplate.x, vSurface.y, vEyeMask.y)) * (1.0 - smoothstep(0.004, 0.010, footprint)) * smoothstep(0.0, -0.04, along);
          // Next to a fold there is less light.
          albedo *= 1.0 - 60.0 * soft * hangs * (1.0 - hangs) * 0.8;
        }
        // Washed cotton sends back some 70 % of the light: with more, white
        // clothes burn out and lose their folds.
        albedo *= mix(1.0, 0.72, smoothstep(0.30, 0.85, dot(albedo, vec3(0.2126, 0.7152, 0.0722))));
      }
#endif
      float seen = 1.0 - smoothstep(0.0008, 0.0016, footprint);
      if (!band && (!shoe || vEyeMask.x < 0.95 || material == 8)) {
        // Seams: a shallow groove, puckered cloth beside it.
        float seam = (1.0 - smoothstep(0.0005, 0.0014, sewn)) * seen;
        albedo *= 1.0 - 0.3 * seam;
        relief -= 0.0005 * seam;
        if (!shoe) relief += exp(-sewn / 0.005) * (noise3(steady * 210.0) - 0.5) * 0.0007 * seen;
      }
      normal = safeNormalize(normal + mat3(uView) * (uSkinDetail2.z > 0.5 ? posedWay(threads, steady) : threads), normal);
    }
    normal = raised(normal, relief);
#endif
  }
#ifdef WHOLE_BODY
  bool skin = uComponent == 0 || bareBody;
#else
  bool skin = uComponent == 0;
#endif
  if (lipInside > 0.0) {
    // The skin rolls in there; its own normals, creases and shade would draw
    // the triangles of the mesh along the line.
    // Both lips roll towards the line between them.
    float roll = clamp((vTemplate.y - 0.2318) / 0.0022, -1.0, 1.0);
    vec3 outwards = normalize(mat3(uView) * vec3(vTemplate.x * 12.0, -0.5 * roll * (1.0 - 0.5 * roll * roll), 1.0));
    normal = safeNormalize(mix(normal, outwards, lipInside), normal);
    geometricNormal = safeNormalize(mix(geometricNormal, outwards, lipInside), geometricNormal);
    cavity *= 1.0 - lipInside;
  }
  if (skin && uSkinDetail2.z > 0.5) {
    // The mesh turns into the mouth already before the line between the lips,
    // the most at the corners, and would be black there.
    vec2 fold = vec2(max(abs(vTemplate.x) - 0.021, 0.0) / 0.014, (vTemplate.y - 0.2325) / 0.0075);
    float turned = (1.0 - smoothstep(0.25, 1.0, length(fold))) * (1.0 - vA.y) * (1.0 - lipInside) * smoothstep(0.1, 0.5, vC.y);
    turned *= mix(0.45, 0.8, smoothstep(0.012, 0.024, abs(vTemplate.x)));
    vec3 open = normalize(mat3(uView) * vec3(vTemplate.x * 18.0, -0.12, 1.0));
    normal = safeNormalize(mix(normal, open, turned), normal);
    geometricNormal = safeNormalize(mix(geometricNormal, open, turned), geometricNormal);
  }
#ifdef BAKE
  // Always so: the compiler wants a way to the rest.
  if (uComponent >= 0) {
    // Closed lips let no light in, but engines would draw a line of shine
    // where the skin rolls inwards, and teeth as bright as in the open.
    if (uComponent == 0) roughness = mix(roughness, 0.83, clamp(vA.x + vA.y + lipInside, 0.0, 1.0));
    if (uComponent == 2 || uComponent == 3) {
      albedo *= 0.45;
      roughness = max(roughness, 0.55);
    }
    vec3 own = mix(albedo, metalColor, metal) * occlusion;
    if (any(isnan(own)) || any(isinf(own))) own = uSkin;
    vec3 across = cross(vViewNormal, vTangent.xyz) * vTangent.w;
    vec3 turned = vec3(dot(normal, vTangent.xyz), dot(normal, across), dot(normal, vViewNormal));
    if (any(isnan(turned)) || any(isinf(turned))) turned = vec3(0.0, 0.0, 1.0);
    turned = safeNormalize(turned, vec3(0.0, 0.0, 1.0));
    float shade = clamp(max(vSurface.z, aoFloor), 0.0, 1.0) * (1.0 - cavity * 0.4);
    // Covered places have an alpha from one on.
    color = vec4(clamp(own, 0.0, 1.0), 1.0 + clamp(metal, 0.0, 1.0));
    scattered = vec4(turned.xy, clamp(roughness, 0.03, 1.0), shade);
    return;
  }
#endif
  vec3 mirrorNormal = safeNormalize(normal - pits * 0.5, normal);
  float nv = max(dot(normal, viewDirection), 1e-3);
  if (uSkinDetail2.z > 0.5 && uComponent == 0) {
    // The points of the neck behind a collar see nothing, and would darken it
    // well above the cloth: next to it, half of the light is left.
    float up = overCollar(vObject);
    aoFloor = max(aoFloor, 0.46 * smoothstep(-0.004, 0.004, up) * (1.0 - smoothstep(0.035, 0.070, up)));
  }
  float bakedOcclusion = mix(max(clamp(vSurface.z, 0.0, 1.0), aoFloor), 0.6, lipInside);
  // Baked AO carries hair/ears/jaw/collar occlusion; the cavity adds creases
  // finer than the bake and a little micro-shadowing of direct light.
  float ambientVisibility = bakedOcclusion * (1.0 - cavity * 0.56);
  // Deeper shade under the nose, the lips and the chin.
  // Dark skin would lose them altogether: there it is what bounces between
  // the folds, the shirt and the hair that is left.
  if (skin && uSkinDetail2.z > 0.5) ambientVisibility = max(pow(ambientVisibility, mix(0.8, 1.2, uSkinLightness)), mix(0.34, 0.08, smoothstep(0.0, 0.7, uSkinLightness)) * (1.0 - nostrilShade));
  float microShadow = 1.0 - cavity * 0.3;
  float nlKeyGeometric = dot(geometricNormal, uKeyDirection);
  float nlKey = dot(normal, uKeyDirection);
  // Pre-integrated skin still receives light slightly past the terminator.
  bool eyeball = uComponent == 1;
  // Under beard and brow strands the skin filters their stochastic key-map
  // coverage over a wider kernel (still the 16-tap path): millimetres below
  // its blockers the penumbra is tiny and the dither would show as blotches.
  float strandCover = skin && uComponent == 0 ? clamp(max(vFacialHair.x, vFacialHair.y) * 2.0, 0.0, 1.0) : 0.0;
  float penumbraTexels = eyeball ? EYE_SHADOW_TEXELS : uComponent == 2 && uSkinDetail2.z > 0.5 ? 3.9 : mix(1.25, 3.9, strandCover);
#ifdef WHOLE_BODY
  // The map of a whole player is coarser, and its grid shows on plain cloth.
  penumbraTexels = max(penumbraTexels, 2.6);
#endif
  // Strands of a fringe are thinner than the texels of the map, whose grid
  // would show on the forehead.
  if (uComponent == 0 && uSkinDetail2.z > 0.5) penumbraTexels = mix(penumbraTexels, 9.0, uHairStyle2.w * smoothstep(-45.0, -20.0, vC.x) * (1.0 - vB.z));
  float rawShadow = keyShadow(worldNormal, nlKeyGeometric, skin ? 0.3 : wrap, penumbraTexels, eyeball ? 0.0 : 1.0);
  float shadow = quadAverage(rawShadow);
  // Squares of pixels would show as steps on the teeth; the takes smooth them.
  if ((uComponent == 2 || uComponent == 3) && uTake.x >= 0.0) shadow = rawShadow;
  // At the lid junction a 2x2 quad straddles the lid edge: its hidden pixels
  // (lid skin rolling into the socket, eyeball under the lid) lie in shadow
  // and would stamp dark dashes along the junction. Use the pixel's own
  // kernel there; the analytic lid occlusion covers that band.
  if (uComponent == 1 && uSkinDetail2.z > 0.5 && uTake.x >= 0.0) shadow = rawShadow;
  else if (uComponent == 1) shadow = mix(rawShadow, shadow, smoothstep(0.0002, 0.0007, lidDistance(nearestEye(vObject), vObject).x));
  if (skin) shadow = mix(shadow, rawShadow, clamp(vEyeMask.y, 0.0, 1.0));
  shadow = mix(shadow, 0.5, lipInside);
  // The rim light has its own shadow map; baked visibility softens crevices.
  float rimVisibility = rimShadow(worldNormal, dot(geometricNormal, uRimDirection), skin ? 0.3 : wrap) * mix(1.0, bakedOcclusion, 0.5);
  // From behind, the light would draw a white line along the jaw and the nose.
  float rimShine = 1.0;
  float glancing = 1.0;
  if (skin && uSkinDetail2.z > 0.5) {
    float hollow = smoothstep(0.45, 0.85, clamp(vSurface.z, 0.0, 1.0));
    float face = smoothstep(0.1, 0.5, vC.y) * (1.0 - vB.z);
    vec3 wing = vec3(0.012, 0.013, 0.018);
    face = max(face, smoothstep(0.1, 0.5, max(gaussian3(vTemplate, uRegionAnchors[1], wing), gaussian3(vTemplate, uRegionAnchors[2], wing))));
    rimVisibility *= mix(1.0, 0.5 * hollow, face);
    rimShine = mix(0.6, 0.25, face);
    glancing = 1.0 - 0.85 * face * pow(1.0 - nv, 2.0);
    // The cheek stands behind the wing of the nose, not the bright studio.
    float side = smoothstep(0.1, 0.5, max(gaussian3(vTemplate, uRegionAnchors[1], wing), gaussian3(vTemplate, uRegionAnchors[2], wing)));
    glancing *= 1.0 - 0.85 * side * smoothstep(0.9, 0.5, nv);
  }
  // Nor a dotted one along the frame of the glasses.
  if (uComponent == 7 && uSkinDetail2.z > 0.5) rimShine = 0.25;
  vec3 diffuseLight;
  if (skin) {
    float curvature = vSurface.y * mix(SCATTER_SCALE, 5.5, uSkinDetail2.z) + 0.12 * uSkinDetail2.z;
    diffuseLight = uKeyColor * skinDiffuse(nlKeyGeometric, nlKey, curvature) * skinShadow(shadow, uHairStyle2.w * smoothstep(-36.0, -12.0, vC.x)) * microShadow
      + uRimColor * skinDiffuse(dot(geometricNormal, uRimDirection), dot(normal, uRimDirection), curvature) * rimVisibility;
    // Thin ears transmit the rim light from behind as a red glow.
    if (uComponent == 0) {
      // Blood takes the blue and the green out of it on the way.
      vec3 through = exp(-max(vSurface.w, 0.001) * 1000.0 * vec3(0.3, 0.85, 1.25)) * (1.0 - vA.y);
      // The edge of the lips is thin as well, but the mouth lies behind it.
      if (uSkinDetail2.z > 0.5) through *= (1.0 - clamp(vA.y * 4.0, 0.0, 1.0)) * (1.0 - clamp(vA.x * 2.0, 0.0, 1.0));
      vec2 behind = clamp(vec2(-dot(geometricNormal, uRimDirection), -nlKeyGeometric) * 0.8 + 0.2, 0.0, 1.0);
      diffuseLight += through * bakedOcclusion * (uRimColor * behind.x * 0.8 + uKeyColor * behind.y * mix(0.15, 0.7, vB.z));
    }
  } else {
    diffuseLight = uKeyColor * clamp((nlKey + wrap) / (1.0 + wrap), 0.0, 1.0) * shadow
      + uRimColor * clamp((dot(normal, uRimDirection) + wrap) / (1.0 + wrap), 0.0, 1.0) * rimVisibility;
  }
  if (uSkinDetail2.z > 0.5) {
    // Triangles seen from the side carry values from beyond their corners, and
    // from afar they are as large as a pixel.
    albedo = clamp(albedo, vec3(0.0), vec3(1.0));
    ambientVisibility = clamp(ambientVisibility, 0.0, 1.0);
    if (uComponent == 0) diffuseLight = min(diffuseLight, (uKeyColor + uRimColor) * 1.1);
  }
  vec3 ambientLight = shDiffuse(normal);
  // Under the skin the soft light spreads over the pores too, red the most.
  if (skin && uSkinDetail2.z > 0.5) ambientLight = mix(ambientLight, shDiffuse(geometricNormal), vec3(0.85, 0.45, 0.25));
  if ((uComponent == 2 || uComponent == 3) && uSkinDetail2.z > 0.5) {
    // Light bounces about between the lips, the tongue and the teeth: what is
    // behind them is a warm dark, never black.
    float deep = 1.0 - smoothstep(0.1, 0.55, ambientVisibility);
    ambientLight = mix(ambientLight, max(ambientLight, shDiffuse(vec3(0.0, 0.0, 1.0)) * vec3(0.62, 0.42, 0.38)), deep);
    ambientVisibility = max(ambientVisibility, uComponent == 3 ? 0.4 : 0.3);
  }
  if (uComponent == 0 && uSkinDetail2.z > 0.5) {
    // The lining of an open mouth looks backwards; what light it gets comes in
    // between the lips.
    float inside = smoothstep(0.3, 0.8, vA.y) * (1.0 - uSkinDetail2.w);
    ambientLight = mix(ambientLight, shDiffuse(vec3(0.0, 0.0, 1.0)) * 0.55, inside);
    ambientVisibility = mix(ambientVisibility, 0.45, inside);
  }
  float mouthShade = 1.0;
  if (uSkinDetail2.z > 0.5 && uComponent != 1) {
    // Light falls off on its way in between the lips, and what the camera lets
    // in for a dark face does not make a mouth any brighter.
    float within = uComponent == 0 ? smoothstep(0.3, 0.8, vA.y) * (1.0 - uSkinDetail2.w) : uComponent == 2 || uComponent == 3 ? 1.0 : 0.0;
    float depth = uRegionAnchors[5].z - vTemplate.z;
    float most = uComponent == 2 ? 0.45 : 0.16;
    mouthShade = mix(1.0, most, smoothstep(uComponent == 2 ? 0.012 : 0.006, 0.036, depth));
    mouthShade = mix(1.0, mouthShade * mix(uComponent == 2 ? 0.62 : 0.6, 1.0, uSkinLightness), within);
  }
  vec3 diffuse = albedo * (diffuseLight + ambientLight * multiBounce(ambientVisibility, albedo));
  // Skin: dual GGX lobes (sharp 25% / broad 75%); other materials keep one
  // lobe at their previous strength.
  vec2 lobeRoughness = skin ? vec2(roughness * 0.72, min(roughness * 1.3, 1.0)) : vec2(roughness);
  // On dark skin little light comes from below, so the same film of oil
  // stands out more: there most of it is the broad shine of the skin itself.
  float broadWeight = skin ? mix(0.80, 0.8, uSkinLightness) - 0.08 * clamp(regions.z * uSkinRegions.w, 0.0, 1.0) : 1.0;
  float specularScale = skin ? mix(1.02, 0.98, smoothstep(0.1, 0.7, uSkinLightness)) : mix(0.55, 1.0, metal);
  vec3 f0Color = mix(vec3(f0), metalColor, metal);
  vec3 lightDirections[2] = vec3[2](uKeyDirection, uRimDirection);
  vec3 lightColors[2] = vec3[2](uKeyColor * shadow * microShadow, uRimColor * rimVisibility * rimShine);
  // The key softbox's angular size widens its highlight (alpha' = alpha + size / 2).
  float widening[2] = float[2](0.5 * uShadowParams.z, 0.0);
  vec3 specular = vec3(0.0);
  for (int index = 0; index < 2; index += 1) {
    vec3 lightDirection = lightDirections[index];
    float nl = clamp(dot(mirrorNormal, lightDirection), 0.0, 1.0);
    if (nl <= 0.0) continue;
    vec3 halfVector = safeNormalize(lightDirection + viewDirection, normal);
    float nh = max(dot(mirrorNormal, halfVector), 0.0);
    vec3 fresnel = f0Color + (1.0 - f0Color) * pow(1.0 - max(dot(halfVector, viewDirection), 0.0), 5.0);
    vec2 widened = sqrt(lobeRoughness * lobeRoughness + widening[index]);
    float lobe = mix(ggxLobe(nh, nl, nv, widened.x), ggxLobe(nh, nl, nv, widened.y), broadWeight);
    specular += lightColors[index] * fresnel * (PI * lobe * nl);
  }
  vec3 reflected = reflect(-viewDirection, mirrorNormal);
  vec2 brdf = environmentBrdf(lobeRoughness.y, nv);
  // The prefiltered studio is evaluated once, at the dominant (broad) lobe.
  vec3 environment = environmentSpecular(reflected, lobeRoughness.y, nv) * (f0Color * brdf.x + brdf.y) * glancing;
  if (uSkinDetail2.z > 0.5) {
    // Folds and cavities see the inside of themselves, not the surroundings.
    environment *= smoothstep(0.12, 0.62, clamp(vSurface.z, 0.0, 1.0));
    if (uComponent == 2 || uComponent == 3) environment *= 1.1 * smoothstep(0.1, 0.5, nv);
  }
  specular = (specular + environment * specularOcclusion(nv, ambientVisibility, roughness)) * specularScale * specularWeight;
  // Down on cheeks, jaw, upper lip and ears glows against the light.
  vec3 fuzz = vec3(0.0);
  if (uComponent == 0) {
    float bridge = gaussian3(vTemplate, uRegionAnchors[0] + vec3(0.0, 0.022, -0.012), vec3(0.008, 0.018, 0.02));
    float downy = clamp(0.35 + 0.5 * regions.w + 0.5 * vB.z + 0.4 * beardShadowMask() - 0.35 * regions.z + 0.2 * bridge, 0.0, 1.0);
    downy *= (1.0 - smoothstep(0.05, 0.4, vA.x)) * (1.0 - vA.y) * (1.0 - vB.w) * (1.0 - clamp(vEyeMask.y + vEyeMask.x, 0.0, 1.0));
    downy *= (1.0 - clamp(vFacialHair.x + vFacialHair.y, 0.0, 1.0)) * (1.0 - smoothstep(-12.0, 0.0, vC.x) * uHairStyle2.w);
    vec3 lit = uKeyColor * shadow * charlieSheen(normal, uKeyDirection, viewDirection, 0.42)
      + uRimColor * min(rimVisibility, 0.6) * charlieSheen(normal, uRimDirection, viewDirection, 0.42)
      + shDiffuse(normal) * pow(1.0 - nv, 3.0) * 0.22 * ambientVisibility;
    fuzz = lit * downy * mix(vec3(0.13, 0.095, 0.07), vec3(0.3, 0.25, 0.2), uSkinLightness);
  }
  if (clothSheen.x > 0.0) {
    // Fibres that stand up from the cloth; what they send back does not reach
    // the threads below.
    vec3 fibres = mix(vec3(dot(albedo, vec3(0.2126, 0.7152, 0.0722))), albedo, 0.75);
    fibres = sqrt(max(fibres, vec3(0.0))) * 0.55 * clothSheen.x;
    vec3 lit = uKeyColor * shadow * charlieSheen(normal, uKeyDirection, viewDirection, clothSheen.y)
      + uRimColor * rimVisibility * charlieSheen(normal, uRimDirection, viewDirection, clothSheen.y)
      + shDiffuse(normal) * pow(1.0 - nv, 2.5) * 0.6 * ambientVisibility;
    fuzz = lit * fibres * 0.35;
    diffuse *= 1.0 - 0.12 * clothSheen.x;
  }
  float rimSheen = pow(1.0 - nv, 3.0) * sheen;
  vec3 radiance = (diffuse + specular + fuzz) * occlusion * mouthShade + uHair * rimSheen * 0.25 * ambientVisibility;
  if (any(isnan(radiance)) || any(isinf(radiance))) radiance = albedo * 0.5;
  color = vec4(max(radiance, vec3(0.0)), 1.0);
  if (skin && uSkinDetail2.z > 0.5) {
    vec3 light = (diffuseLight + ambientLight * multiBounce(ambientVisibility, albedo)) * occlusion * mouthShade;
    float level = clamp(dot(albedo, vec3(0.2126, 0.7152, 0.0722)), 0.0, 1.0) * (1.0 - lipInside);
#ifdef WHOLE_BODY
    level = clamp(level, 0.0, 1.0);
    if (level < 0.004) level = 0.0;
#endif
    if (!any(isnan(light)) && !any(isinf(light))) scattered = vec4(max(light, vec3(0.0)) * level, level);
    // How far it spreads, for scatter.frag, as half of the usual distance:
    // through thin parts further, less where the skin lies tight on the bone.
    float reach = uComponent == 0 ? mix(1.35, 0.85, smoothstep(0.006, 0.024, vSurface.w)) : 1.0;
    reach *= 1.0 + 0.15 * regions.w - 0.12 * regions.z;
    reach *= mix(1.0, 0.45, clamp(max(vEyeMask.x, vEyeMask.y) + vB.w, 0.0, 1.0)) * mix(1.0, 0.6, lipInside);
    color.a = clamp(reach, 0.3, 1.6) * 0.5;
  }
}
