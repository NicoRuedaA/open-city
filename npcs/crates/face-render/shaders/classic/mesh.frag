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
    float facing = smoothstep(0.55, 0.85, front);
    float upward = noise3(p * vec3(1700.0, 130.0, 130.0)), backward = noise3(p * vec3(400.0, 1700.0, 130.0));
    float streak = mix(backward, upward, facing) - 0.5;
    float wander = noise3(p * 95.0) - 0.5;
    above += streak * 9.0 + wander * 6.0;
    float shaved = 1.0 - uHairStyle.z * (1.0 - smoothstep(0.15, 0.85, front)) * (1.0 - smoothstep(0.0, 45.0, scalp - threshold));
    return smoothstep(-1.0, min(6.0 * uHairlineSoftness, 17.0), above) * shaved;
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
// Parting channel of the painted scalp (template space, like the strand roots).
float hairPartMask() {
  if (uHairPart.x < 0.5) return 1.0;
  vec3 p = vTemplate;
  float along = uHairPart.x < 1.5
    ? smoothstep(-0.03, 0.0, p.z) * smoothstep(0.33, 0.36, p.y)
    : smoothstep(-0.02, 0.02, p.z) * smoothstep(0.34, 0.375, p.y);
  // A slightly wandering, uneven line rather than a ruled one.
  float distance_ = abs(p.x - (uHairPart.y + uHairPart.z * p.z) + (noise3(p * 160.0) - 0.5) * 0.0009);
  return mix(1.0, smoothstep(0.0002, 0.0009 + 0.0005 * noise3(p * 70.0 + 3.1), distance_), along * 0.9);
}
float creaseSegment(vec2 p, vec2 a, vec2 b, float width) {
  vec2 segment = b - a;
  float t = clamp(dot(p - a, segment) / max(dot(segment, segment), 1e-9), 0.0, 1.0);
  float distance_ = length(p - a - segment * t);
  float antialias = max(fwidth(distance_), 0.00012);
  return (1.0 - smoothstep(width, width + antialias, distance_)) * smoothstep(0.0, 0.16, t) * (1.0 - smoothstep(0.8, 1.0, t));
}
float ageCreases() {
  if (uFlags.z <= 0.0) return 0.0;
  vec2 p = vObject.xy;
  float browY = uAgeAnchors[0].y;
  float x = p.x - uAgeAnchors[0].x;
  float forehead = 0.0;
  for (int i = 0; i < 3; ++i) {
    float lineY = browY + (i == 0 ? 0.008 : i == 1 ? 0.0145 : 0.023) + 0.002 * (1.0 - pow(x / 0.045, 2.0));
    lineY += 0.0003 * sin(x * 160.0 + float(i) * 2.1);
    float distance_ = abs(p.y - lineY);
    float width = 0.00015 + uFlags.z * 0.00024;
    float crease = 1.0 - smoothstep(width, width + max(fwidth(distance_), 0.00015), distance_);
    float fade = (1.0 - smoothstep(0.028, 0.052 - float(i) * 0.004, abs(x)));
    forehead = max(forehead, crease * fade * (0.85 - float(i) * 0.15));
  }
  forehead *= 1.0 - smoothstep(-0.004, 0.002, vC.x / 1000.0);
  float eyeLines = 0.0, folds = 0.0;
  for (int side = 0; side < 2; ++side) {
    vec2 corner = uAgeAnchors[1 + side].xy;
    float sign_ = sign(corner.x);
    for (int line = 0; line < 3; ++line) {
      vec2 a = corner + vec2(sign_ * 0.0015, -0.001);
      vec2 b = corner + vec2(sign_ * (0.010 + float(line) * 0.001), -0.006 + float(line) * 0.004);
      eyeLines = max(eyeLines, creaseSegment(p, a, b, 0.00012 + uFlags.z * 0.00018));
    }
    vec2 under = uAgeAnchors[3 + side].xy - vec2(0.0, 0.0035);
    eyeLines = max(eyeLines, creaseSegment(p, under - vec2(0.008, 0.0005), under + vec2(0.008, 0.0005), 0.0002) * 0.6);
    vec2 nose = uAgeAnchors[5 + side].xy;
    vec2 mouth = uAgeAnchors[7 + side].xy;
    vec2 a = nose + vec2(sign_ * 0.002, -0.001);
    vec2 b = mix(nose, mouth, 0.5) + vec2(sign_ * 0.005, 0.001);
    vec2 c = mouth + vec2(sign_ * 0.004, -0.006);
    folds = max(folds, max(creaseSegment(p, a, b, 0.00065), creaseSegment(p, b, c, 0.0007)) * 0.55);
  }
  // Front-facing anatomical regions only; never project stripes around the skull.
  float front = smoothstep(0.45, 0.8, vC.y) * (1.0 - vA.x) * (1.0 - vB.z);
  return max(forehead, max(eyeLines * 0.75, folds)) * front;
}
// Key-light visibility from the fixed-volume depth map: blocker search, then a
// contact-hardening PCF kernel (PCSS). Near the terminator a larger bias leaves
// self-shadowing to the N.L / pre-integrated falloff instead of the map. The
// four pixels of each 2x2 quad use complementary kernel rotations; the caller
// averages them (quadAverage), i.e. 64 hardware-bilinear taps per quad. Eye
// receivers pass a wider minimum kernel: eyelashes are thinner than their
// penumbra, so their stochastic shadow-map coverage must average into soft
// partial streaks.
float skinSoftness() { return uComponent == 0 ? uSkinDetail2.z : 0.0; }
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
  return lit / 32.0;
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
vec3 environmentRadiance(vec3 direction) {
  if (uPlaceMap.x > 0.5) return textureLod(uPlacePicture, placeAt(direction), max(uPlaceMap.z - 7.0, 0.0)).rgb * uPlaceMap.y;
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
    vec3 reach = mix(vec3(0.52, 0.82, 0.95), vec3(0.8, 0.86, 0.9), hair);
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
  return vec3(uv, edge.x * edge.y);
}
// Fine relief of the skin, -1..1: shares of forehead, cheek and nose, 4 cm a tile.
const vec2 MICRO_TILES = vec2(13.3, 12.2);
vec4 microLevel(vec2 at, vec2 dx, vec2 dy) {
  vec4 level = mix(textureGrad(uSkinMicro, vec3(at, uSkinMicroAge.x), dx, dy), textureGrad(uSkinMicro, vec3(at, uSkinMicroAge.y), dx, dy), uSkinMicroAge.z);
  return (level - 128.0 / 255.0) * 3.0 * uSkinMicroAge.w;
}
float microRelief(vec2 at, vec2 dx, vec2 dy, vec3 shares) { return dot(microLevel(at, dx, dy).rgb, shares); }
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
    sclera *= mix(vec3(0.70, 0.60, 0.52), vec3(0.88, 0.80, 0.77), uSkinLightness);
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
  vec3 viewDirection = safeNormalize(-vViewPosition, vec3(0.0, 0.0, 1.0));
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
  float upperLid = 0.0;
  vec4 regions = vec4(0.0);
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
    fibre = mix(fibre, fibre * 1.35 + vec3(0.01, 0.008, 0.006), vSurface.x * 0.6);
    float lit = strandShadow(fibreWorld);
    float keyCosine = dot(tangent, uKeyDirection);
    float keySine = sqrt(max(1.0 - keyCosine * keyCosine, 0.0));
    float rimCosine = dot(tangent, uRimDirection);
    vec3 halfKey = safeNormalize(uKeyDirection + viewDirection, fibreNormal);
    float halfCosine = dot(tangent, halfKey);
    float highlight = pow(sqrt(max(1.0 - halfCosine * halfCosine, 0.0)), 80.0);
    float ambient = clamp(vSurface.z, 0.0, 1.0);
    vec3 radiance = fibre * (uKeyColor * (0.25 + 0.55 * keySine) * lit + uRimColor * 0.4 * sqrt(max(1.0 - rimCosine * rimCosine, 0.0)) + shDiffuse(fibreNormal) * ambient)
      + uKeyColor * highlight * lit * 0.05 * (0.35 + fibre);
    if (any(isnan(radiance)) || any(isinf(radiance))) radiance = fibre * 0.3;
    color = vec4(max(radiance, vec3(0.0)), sampleCoverage(vEyeMask.x));
    return;
  }
  if (uComponent == 0) {
    if (vObject.y + 0.12 * (vObject.z - uCollarPlane.y) < uCollarPlane.x - 0.001) discard;
    float variation = noise3(vObject * 900.0) * 0.6 + noise3(vObject * 180.0) * 0.4;
    // Subpixel pore detail fades out rather than sparkling in gallery thumbnails.
    float footprint = max(length(dFdx(vObject)), length(dFdy(vObject)));
    float poreDetail = 1.0 - smoothstep(0.0003, 0.0011, footprint);
    float pores = noise3(vObject * 1800.0);
    float wrinkles = ageCreases() * uFlags.z;
    float height = (pores - 0.5) * 0.000018 * poreDetail * (1.0 - vA.x) - wrinkles * 0.00016;
    vec2 crease = lidCrease();
    height += (crease.y * mix(0.25, 0.6, uLidCrease.w) - crease.x) * 0.0005 * uLidCrease.y;
    vec3 dpdx = dFdx(vViewPosition), dpdy = dFdy(vViewPosition);
    vec3 r1 = cross(dpdy, normal), r2 = cross(normal, dpdx);
    float determinant = dot(dpdx, r1);
    vec3 gradient = sign(determinant) * (dFdx(height) * r1 + dFdy(height) * r2);
    normal = safeNormalize(abs(determinant) * normal - gradient, normal);
    roughness += (pores - 0.5) * 0.07 * poreDetail;
    cavity = clamp(vSurface.x, 0.0, 1.0);
    albedo *= (0.965 + 0.07 * variation) * (1.0 - wrinkles * mix(0.24, 0.15, uSkinDetail2.z));
    // Seed-stable regional variation: hemoglobin, periorbital, shaved-beard
    // shadow and sebum (T-zone vs cheeks), scaled per tone/profile on the CPU.
    regions = skinRegionMasks();
    // The fold is in its own shade, warm from the light under the skin.
    albedo *= mix(vec3(1.0), vec3(0.6, 0.47, 0.44), crease.x * uLidCrease.y * 0.8);
    // Low-frequency blood-flow mottling keeps fair skin from reading as
    // porcelain; template space + a per-seed offset keeps it surface-attached.
    vec3 mottleCoordinate = vTemplate + uSkinMottleOffset;
    float mottling = (noise3(mottleCoordinate * 55.0) * 0.65 + noise3(mottleCoordinate * 150.0) * 0.35 - 0.5) * 0.5 * smoothstep(0.3, 0.7, vC.y);
    albedo *= mix(vec3(1.0), vec3(1.08, 0.78, 0.8), clamp((regions.x + mottling) * uSkinRegions.x, 0.0, 1.2) * 0.8);
    albedo *= mix(vec3(1.0), mix(vec3(0.8, 0.75, 0.74), vec3(0.87, 0.82, 0.9), uSkinLightness), regions.y * uSkinRegions.y * 0.7);
    albedo *= mix(vec3(1.0), vec3(0.86, 0.87, 0.9), beardShadowMask() * uSkinRegions.z * mix(0.3, 0.75, uSkinLightness));
    roughness += 0.05 * regions.w - 0.085 * regions.z * mix(0.6, 1.25, uSkinRegions.w);
    albedo = mix(albedo, albedo * vec3(0.94, 0.74, 0.74), vB.w * 0.65);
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
      float relief = 1.55 * uSkinScan.y * scan.z * mix(1.0, 0.2, lip);
      dx += (textureGrad(uSkinRelief, scan.xy + scanX, scanX, scanY).r - scanBase) * relief;
      dy += (textureGrad(uSkinRelief, scan.xy + scanY, scanX, scanY).r - scanBase) * relief;
      // Pores and creases that the scan is too coarse for.
      float brow = smoothstep(0.312, 0.328, vTemplate.y);
      float nose = (1.0 - smoothstep(0.013, 0.021, abs(vTemplate.x))) * smoothstep(0.248, 0.256, vTemplate.y) * (1.0 - smoothstep(0.284, 0.3, vTemplate.y));
      vec3 shares = vec3(brow, (1.0 - brow) * (1.0 - nose), nose) * open * mix(0.45, 1.0, front);
      vec2 microAt = vUv * MICRO_TILES, microX = dFdx(vUv) * MICRO_TILES, microY = dFdy(vUv) * MICRO_TILES;
      float micro = microRelief(microAt, microX, microY, shares);
      float pore = 0.13 * uSkinScan.y;
      dx += (microRelief(microAt + microX, microX, microY, shares) - micro) * pore;
      dy += (microRelief(microAt + microY, microX, microY, shares) - micro) * pore;
      float lipLine = 0.0;
      if (vA.x > 0.01) {
        vec2 at = lipPlace(vTemplate), atX = lipPlace(vTemplate + dFdx(vTemplate)) - at, atY = lipPlace(vTemplate + dFdy(vTemplate)) - at;
        float share = lip * (1.0 - vA.y);
        lipLine = microLevel(at, atX, atY).a * share;
        dx += (microLevel(at + atX, atX, atY).a * share - lipLine) * 0.0007;
        dy += (microLevel(at + atY, atX, atY).a * share - lipLine) * 0.0007;
      }
      lipCreases = clamp(lipLine, -0.9, 0.4);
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
      roughness += patches * 0.24 * open * frontal - 0.05 * lip;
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
      float blemish = skinSpots(p + 3.1, 0.011, uSkinDetail.y * 0.5, vec2(0.0009, 0.0021), 0.6, footprint) * bare * front;
      albedo *= mix(vec3(1.0), mix(vec3(0.78, 0.55, 0.5), vec3(0.97, 0.56, 0.55), uSkinLightness), blemish * 0.85);
      // Moles: small, dark and sharp.
      float mole = skinSpots(p, 0.015, uSkinDetail.z * 0.55, vec2(0.0005, 0.0015), 0.3, footprint) * bare;
      albedo = mix(albedo, albedo * vec3(0.38, 0.27, 0.22), mole * 0.85);
      // Broad brown spots of older, fair skin.
      float sun = skinSpots(p + 7.7, 0.013, uSkinDetail2.x * 0.7, vec2(0.0012, 0.0034), 0.45, footprint) * bare;
      albedo *= mix(vec3(1.0), vec3(0.8, 0.68, 0.56), sun * 0.7 * fair);
    }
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
      if (gap < 0.00008) discard;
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
      roughness = mix(roughness, 0.2, wet);
      cavity *= 1.0 - wet;
      // The visible waterline faces the opening: the coarse per-vertex bake
      // over-darkens it next to the eyeball.
      aoFloor = max(aoFloor, wet * 0.6);
    }
    // Lash line: dense lash roots darken the anterior lid margin.
    albedo = mix(albedo, albedo * 0.42 + uLashRoot * 0.3, clamp(vEyeMask.x, 0.0, 1.0) * 0.6);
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
      albedo *= 1.0 + 0.3 * lipCreases;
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
      if (uSkinDetail2.w > 0.5) {
        // Closed lips meet in a soft dark line, whatever lies behind it.
        float inside = max(smoothstep(0.05, 0.5, vA.y), seam);
        lipInside = inside;
        albedo = mix(albedo, uLip * vec3(0.32, 0.22, 0.23), inside);
        aoFloor = max(aoFloor, 0.6 * inside);
        specularWeight *= 1.0 - inside;
      }
      float nostril = nostrilMask();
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
    vec2 facialHair = clamp(vFacialHair, 0.0, 1.0);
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
      float density = coverage * part;
      float footprint = max(length(dFdx(vObject)), length(dFdy(vObject)));
      float follicles = mix(noise3(vObject * 2600.0) * 0.7 + noise3(vObject * 900.0) * 0.3, 0.5, smoothstep(0.00022, 0.0007, footprint));
      // Roots are darker than sunlit or bleached lengths.
      vec3 roots = uHair * mix(0.62, 0.36, uSkinDetail2.z * smoothstep(0.03, 0.2, uHair.g));
      // Where the hair is dense (not on buzz cuts) no skin shows between the roots.
      float dense = smoothstep(0.75, 1.0, density) * step(0.7, uHairPart.w);
      albedo = mix(albedo, roots, clamp(density * mix(uHairPart.w * mix(0.72, 1.18, follicles), 1.0, dense), 0.0, 1.0));
      // The parting: a narrow line of paler, unexposed scalp in the shade of
      // the hair on both sides (darker and less saturated than the face).
      float parting = coverage * (1.0 - part);
      albedo = mix(albedo, mix(vec3(dot(albedo, vec3(0.299, 0.587, 0.114))), albedo, 0.3) * 0.55, parting * 0.9);
      roughness = mix(roughness, 0.62, max(density, parting));
      // ...deep in the shade of the hair walls on both sides of it.
      if (uSkinDetail2.z > 0.5) {
        // Roots on both sides cover most of it.
        albedo = mix(albedo, roots, parting * 0.6);
      }
      occlusion *= 1.0 - 0.8 * parting;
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
      // The ball turns away from the light towards both corners.
      occlusion *= mix(1.0, 0.72, smoothstep(0.55, 1.05, polar));
      float height = dot(planar, up) / irisRadius;
      albedo *= mix(1.0, 1.22 - 0.42 * smoothstep(-0.8, 0.8, height), iris * (1.0 - pupil));
    }
    // The tear film and cornea (glass pass) carry the sharp reflections.
    roughness = 0.5;
    f0 = 0.012;
    specularWeight = 0.4 * (1.0 - iris);
    wrap = 0.12;
  } else if (uComponent == 2) {
    albedo = mix(vec3(0.72, 0.36, 0.36), vec3(0.90, 0.87, 0.78), vA.z);
    roughness = mix(0.5, 0.3, vA.z);
    if (uSkinDetail2.z > 0.5) {
      // Ivory enamel, darker towards the gums, the back and the lower row.
      float back = smoothstep(0.012, 0.027, abs(vTemplate.x));
      float lower = smoothstep(0.0, 0.003, uRegionAnchors[5].y - 0.001 - vTemplate.y);
      vec3 enamel = vec3(0.74, 0.64, 0.49) * (0.9 + 0.2 * noise3(vTemplate * 420.0));
      // Every tooth has its own shade; the canines are the yellowest.
      float across = abs(vTemplate.x) * 1000.0;
      float tooth = across < 8.4 ? 0.0 : across < 14.6 ? 1.0 : across < 20.4 ? 2.0 : 3.0 + floor((across - 20.4) / 3.5);
      float own = hash31(vec3(tooth, vTemplate.x > 0.0 ? 1.0 : 2.0, 5.0) + floor(uSkinMottleOffset * 10.0)) - 0.5;
      enamel *= (1.0 + 0.16 * own) * mix(vec3(1.0), vec3(0.93, 0.88, 0.76), tooth == 2.0 ? 0.8 : 0.4 * (own + 0.5));
      albedo = mix(vec3(0.42, 0.16, 0.15), enamel, vA.z) * mix(1.0, 0.68, back) * mix(1.0, 0.5, lower);
      aoFloor = 0.3;
    }
    wrap = 0.2;
  } else if (uComponent == 3) {
    albedo = vec3(0.66, 0.30, 0.29);
    roughness = 0.45;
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
    float keyBox = softbox(mirror, uKeyDirection, vec2(1.15, 0.87) * uShadowParams.z * lamp) * mix(1.0, lamp, 0.8);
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
      veil = mix(0.3, 1.0, smoothstep(uIrisNormals[eye].w * 0.9, uIrisNormals[eye].w * 1.1, radial));
      // Where the corneal shell slips under the lids it is seen edge-on: fade
      // it out so no dark grazing sliver outlines the lid junction.
      lidFade = smoothstep(0.0, 0.00025, lidDistance(eye, vObject).x);
    }
    vec3 reflected = environmentRadiance(mirror) * clamp(vSurface.z * 1.4, 0.0, 1.0) * lidVisibility * veil
      + (uKeyColor * keyBox * keyVisibility + uEnvLobeColors[0] * fillBox * clamp(vSurface.z * 1.4, 0.0, 1.0)) * mix(1.0, lidVisibility, 0.5);
    // Real lenses are clear: no haze, and less shine thanks to their coating.
    float haze = lens * (1.0 - uSkinDetail2.z);
    float coating = mix(1.0, 0.45, lens * uSkinDetail2.z);
    fresnel *= coating;
    vec3 premultiplied = reflected * fresnel * mix(1.0, 0.9, lens) * lidFade + vec3(0.01, 0.012, 0.016) * haze;
    float a = clamp(fresnel * mix(1.0, 0.7, lens) * lidFade + 0.06 * haze + 0.012 * (lens - haze), 0.0, 1.0);
    if (tear > 0.5) {
      // The meniscus fills the lid/eyeball junction: a thin lit body of wet
      // conjunctiva (strongest in the corner of the fillet) under the water.
      float body = pow(sin(PI * clamp(vUv.x, 0.0, 1.0)), 0.7) * 0.8;
      vec3 bodyLight = shDiffuse(normal) + uKeyColor * max(dot(normal, uKeyDirection), 0.0) * keyVisibility;
      premultiplied += vec3(0.6, 0.38, 0.35) * bodyLight * clamp(vSurface.z * 1.3, 0.0, 1.0) * body * (1.0 - fresnel);
      a = body + fresnel * (1.0 - body);
    }
    color = vec4(max(premultiplied, vec3(0.0)), a);
    return;
  } else if (uComponent == 7) {
    albedo = uFrame.rgb;
    roughness = 0.28;
    f0 = 0.05;
    float kind = floor(vSurface.x + 0.5);
    if (uSkinDetail2.z > 0.5) {
      // Highlights thinner than a pixel would break the frame into dashes.
      float small = smoothstep(0.0004, 0.0016, max(length(dFdx(vObject)), length(dFdy(vObject))));
      if (kind < 0.5) {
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
  } else if (uComponent == 6) {
    float collarBand = 1.0 - smoothstep(0.105, 0.125, vUv.y);
    albedo = mix(uKitPrimary, uKitSecondary, collarBand);
    float rib = 0.92 + 0.08 * cos(vUv.x * 804.248);
    albedo *= mix(1.0, rib, collarBand);
    if (uSkinDetail2.z > 0.5) {
      // Folds: soft creases that fall from the shoulders and the collar.
      vec3 cloth = vec3(vObject.x * 8.0, vObject.y * 6.0 + sqrt(vObject.x * vObject.x + 0.0016) * 12.0, vObject.z * 8.0) + uSkinMottleOffset;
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
      float height = ((drape - 0.5) * 0.062 - crease * drape * 0.007) * loose - seam * 0.0006 + pucker * 0.0012;
      albedo *= 1.0 - 0.35 * seam;
      vec3 px = dFdx(vViewPosition), py = dFdy(vViewPosition);
      vec3 rx = cross(py, normal), ry = cross(normal, px);
      float area = dot(px, rx);
      vec3 slope = sign(area) * (dFdx(height) * rx + dFdy(height) * ry);
      normal = safeNormalize(abs(area) * normal - slope, normal);
      geometricNormal = normal;
      albedo *= mix(1.0, 0.86 + 0.28 * min(fold, 0.6), loose);
    }
    float weave = noise3(vObject * 2600.0) * 0.6 + noise3(vObject * 600.0) * 0.4;
    albedo *= (0.88 + 0.14 * weave) * mix(1.0, 0.72, smoothstep(0.6, 1.0, vUv.y));
    roughness = 0.78;
    f0 = 0.03;
    wrap = 0.3;
#ifdef WHOLE_BODY
  } else if (uComponent == 16) {
    // Body and clothes. vUv is the distance along the arm and the height over
    // the ground (m), vSurface.x the material (body-core's `Material`),
    // vSurface.y where sleeves or legs end (the way to the side on shoes),
    // vEyeMask.x the distance to the collar, vTemplate the color.
    // Raised arms go above the collar.
    if (vUv.x < 0.0 && uCollarPlane.x - vObject.y - 0.12 * (vObject.z - uCollarPlane.y) < 0.0) discard;
    int material = int(vSurface.x + 0.5);
    float along = vUv.x, height = vUv.y;
    bareBody = material == 0;
    float footprint = max(length(dFdx(vObject)), length(dFdy(vObject)));
    float relief = 0.0; // height of the surface (m)
    float sewn = 0.0;
    if (bareBody) {
      // The tones that the neck has as well.
      albedo *= vec3(0.93, 0.965, 0.975) * mix(0.84, 1.0, uSkinLightness);
      albedo *= 0.965 + 0.07 * (noise3(vObject * 900.0) * 0.6 + noise3(vObject * 180.0) * 0.4);
      vec3 p = vObject + uSkinMottleOffset * 0.1;
      albedo *= 1.0 + vec3(0.10, -0.06, -0.12) * (noise3(p * 34.0) - 0.5);
      albedo *= 1.0 + vec3(0.13, 0.17, 0.18) * (noise3(p * 95.0 + 5.0) - 0.5) * 0.7;
      // vTemplate: palms, joints and nails. Palms have little pigment.
      float palm = vTemplate.x, joint = vTemplate.y, nail = smoothstep(0.35, 0.6, vTemplate.z);
      vec3 pale = mix(vec3(0.42, 0.25, 0.18), albedo * vec3(1.06, 0.93, 0.9), uSkinLightness);
      albedo = mix(albedo, pale, palm * 0.85);
      albedo *= mix(vec3(1.0), mix(vec3(0.72, 0.7, 0.7), vec3(1.04, 0.84, 0.82), uSkinLightness), joint * 0.7);
      albedo = mix(albedo, mix(albedo * 1.5 + vec3(0.03, 0.018, 0.014), albedo * vec3(1.12, 0.98, 0.98), uSkinLightness), nail * 0.8);
      relief = (noise3(p * 340.0) - 0.5) * 0.00022 * (1.0 - smoothstep(0.0012, 0.003, footprint));
      relief += (noise3(p * 820.0) - 0.5) * 0.00012 * (1.0 - smoothstep(0.0005, 0.0013, footprint));
      // Creases across the knuckles, and veins on arms and hands.
      relief += (noise3(p * vec3(260.0, 520.0, 260.0)) - 0.5) * 0.0005 * joint * (1.0 - smoothstep(0.001, 0.0024, footprint));
      float vein = 1.0 - abs(2.0 * noise3(p * vec3(42.0, 13.0, 42.0) + 7.0) - 1.0);
      vein = smoothstep(0.86, 0.99, vein) * smoothstep(0.24, 0.32, along) * (1.0 - palm) * (1.0 - nail);
      relief += vein * 0.00025;
      albedo *= mix(vec3(1.0), vec3(0.95, 0.985, 0.99), vein * 0.3 * uSkinLightness);
      roughness += 0.04 - 0.12 * nail;
      f0 = mix(f0, 0.035, nail);
    } else {
      albedo = vTemplate;
      roughness = 0.78;
      f0 = 0.03;
      wrap = 0.3;
      float close = 1.0 - smoothstep(0.0004, 0.0012, footprint);
      float weave = noise3(vObject * 2600.0) * 0.6 + noise3(vObject * 600.0) * 0.4;
      bool shoe = material == 4 || material == 8;
      if (!shoe) albedo *= 0.86 + 0.14 * weave;
      if (material == 1) {
        // Jersey: collar and cuffs in the second color.
        float edge = min(vEyeMask.x - 0.018, 0.186 - along);
        albedo = mix(uKitSecondary * (0.86 + 0.14 * weave), albedo, smoothstep(-0.0004, 0.0004 + footprint, edge));
        sewn = min(abs(edge), abs(along + 0.1) < 0.05 ? abs(height - 0.84) : 1.0);
        roughness = 0.66;
      } else if (material == 2) {
        // Shorts: a shiny stripe of the other color at the hem.
        albedo = mix(uKitPrimary * (0.86 + 0.14 * weave), albedo, smoothstep(-0.0004, 0.0004 + footprint, abs(height - 0.585) - 0.005));
        roughness = 0.6;
      } else if (material == 3) {
        // Socks: two rings under the turned top, and ribs.
        float ring = min(abs(height - 0.405), abs(height - 0.387)) - 0.0045;
        if (height > 0.2) albedo = mix(uKitSecondary * (0.86 + 0.14 * weave), albedo, smoothstep(-0.0004, 0.0004 + footprint, ring));
        roughness = 0.85;
      } else if (material == 5) {
        // Cotton: ribbed collar, cuffs and waistband.
        float rib = max(1.0 - smoothstep(0.017, 0.019, vEyeMask.x), smoothstep(0.455, 0.457, along));
        albedo *= 1.0 - 0.1 * rib;
        sewn = min(abs(vEyeMask.x - 0.018), abs(along - vSurface.y + (vSurface.y > 0.3 ? 0.034 : 0.018)));
        roughness = 0.88;
      } else if (material == 6) {
        // Denim: diagonal threads, worn pale on the thighs, sewn hems.
        float thread = noise3(vec3(vObject.x + vObject.y, vObject.y - vObject.x, vObject.z) * vec3(300.0, 2400.0, 900.0));
        float worn = smoothstep(0.35, 0.75, noise3(vObject * vec3(9.0, 4.0, 9.0) + uSkinMottleOffset)) * smoothstep(0.35, 0.55, height) * (1.0 - smoothstep(0.7, 0.85, height));
        albedo *= mix(0.92, 0.7 + 0.5 * thread, close);
        albedo = mix(albedo, albedo * 1.7 + 0.02, worn * 0.45);
        sewn = abs(height - vSurface.y - 0.02);
        roughness = 0.85;
      } else if (material == 7) {
        sewn = abs(height - vSurface.y - 0.025);
        roughness = 0.8;
      } else if (shoe) {
        // vUv.x goes from heel to toe, height starts at the floor and
        // vSurface.y is the way to the side.
        float tall = material == 4 ? 0.011 : 0.026;
        vec3 rubber = material == 4 ? vec3(0.04) + 0.3 * (1.0 - min(dot(albedo, vec3(1.0)), 1.0)) : vec3(0.72, 0.71, 0.68);
        float sole = 1.0 - smoothstep(tall - 0.0004, tall + 0.0004 + footprint, height);
        float across = abs(vSurface.y);
        // Laces over the tongue.
        float laced = smoothstep(0.36, 0.38, along) * (1.0 - smoothstep(0.62, 0.64, along)) * (1.0 - smoothstep(0.016, 0.018, across)) * step(0.045, height);
        float band = abs(fract((along + across * 1.2) * 21.0) - 0.5);
        float lace = laced * (1.0 - smoothstep(0.17, 0.23, band));
        vec3 upper = albedo;
        vec3 tongue = mix(upper, upper * 0.6, laced);
        albedo = mix(tongue, dot(upper, vec3(1.0)) > 0.9 ? vec3(0.55) : vec3(0.75), lace);
        // Another piece of leather around the heel and the toes.
        float piece = max(1.0 - smoothstep(0.2, 0.204, along + height * 0.6), smoothstep(0.8, 0.804, along - height * 0.7));
        albedo *= 1.0 - 0.18 * piece * (1.0 - laced);
        albedo = mix(albedo, rubber, sole);
        relief = lace * 0.0012 - 0.0008 * sole + 0.0006 * piece;
        roughness = mix(material == 4 ? 0.5 : 0.64, 0.7, max(sole, lace));
        sewn = 1.0;
      }
      if (!shoe) {
        // Seams: a shallow groove, puckered cloth beside it.
        float seen = 1.0 - smoothstep(0.0008, 0.0016, footprint);
        float seam = (1.0 - smoothstep(0.0006, 0.0016, sewn)) * seen;
        albedo *= 1.0 - 0.3 * seam;
        relief = (noise3(vObject * 2600.0) - 0.5) * 0.00006 * close - 0.0006 * seam + exp(-sewn / 0.005) * (noise3(vObject * 210.0) - 0.5) * 0.001 * seen;
      }
    }
    vec3 px = dFdx(vViewPosition), py = dFdy(vViewPosition);
    vec3 rx = cross(py, normal), ry = cross(normal, px);
    float area = dot(px, rx);
    vec3 slope = sign(area) * (dFdx(relief) * rx + dFdy(relief) * ry);
    normal = safeNormalize(abs(area) * normal - slope, normal);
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
    vec3 outwards = normalize(mat3(uView) * vec3(vTemplate.x * 12.0, 0.0, 1.0));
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
  vec3 mirrorNormal = safeNormalize(normal - pits * 0.5, normal);
  float nv = max(dot(normal, viewDirection), 1e-3);
  float bakedOcclusion = mix(max(clamp(vSurface.z, 0.0, 1.0), aoFloor), 0.6, lipInside);
  // Baked AO carries hair/ears/jaw/collar occlusion; the cavity adds creases
  // finer than the bake and a little micro-shadowing of direct light.
  float ambientVisibility = bakedOcclusion * (1.0 - cavity * 0.56);
  // Deeper shade under the nose, the lips and the chin.
  if (skin && uSkinDetail2.z > 0.5) ambientVisibility = pow(ambientVisibility, 1.2);
  float microShadow = 1.0 - cavity * 0.3;
  float nlKeyGeometric = dot(geometricNormal, uKeyDirection);
  float nlKey = dot(normal, uKeyDirection);
  // Pre-integrated skin still receives light slightly past the terminator.
  bool eyeball = uComponent == 1;
  // Under beard and brow strands the skin filters their stochastic key-map
  // coverage over a wider kernel (still the 16-tap path): millimetres below
  // its blockers the penumbra is tiny and the dither would show as blotches.
  float strandCover = skin ? clamp(max(vFacialHair.x, vFacialHair.y) * 2.0, 0.0, 1.0) : 0.0;
  float rawShadow = keyShadow(worldNormal, nlKeyGeometric, skin ? 0.3 : wrap, eyeball ? EYE_SHADOW_TEXELS : uComponent == 2 && uSkinDetail2.z > 0.5 ? 3.9 : mix(1.25, 3.9, strandCover), eyeball ? 0.0 : 1.0);
  float shadow = quadAverage(rawShadow);
  // Squares of pixels would show as steps on the teeth; the takes smooth them.
  if ((uComponent == 2 || uComponent == 3) && uTake.x >= 0.0) shadow = rawShadow;
  // At the lid junction a 2x2 quad straddles the lid edge: its hidden pixels
  // (lid skin rolling into the socket, eyeball under the lid) lie in shadow
  // and would stamp dark dashes along the junction. Use the pixel's own
  // kernel there; the analytic lid occlusion covers that band.
  if (uComponent == 1) shadow = mix(rawShadow, shadow, smoothstep(0.0002, 0.0007, lidDistance(nearestEye(vObject), vObject).x));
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
    diffuseLight = uKeyColor * skinDiffuse(nlKeyGeometric, nlKey, curvature) * skinShadow(shadow, uHairStyle2.w * smoothstep(-16.0, 0.0, vC.x)) * microShadow
      + uRimColor * skinDiffuse(dot(geometricNormal, uRimDirection), dot(normal, uRimDirection), curvature) * rimVisibility;
    // Thin ears transmit the rim light from behind as a red glow.
    diffuseLight += uRimColor * vec3(1.0, 0.3, 0.16) * (mix(0.35, 0.2, uSkinDetail2.z) * vB.z * clamp(-dot(geometricNormal, uRimDirection) + 0.2, 0.0, 1.0)) * bakedOcclusion;
  } else {
    diffuseLight = uKeyColor * clamp((nlKey + wrap) / (1.0 + wrap), 0.0, 1.0) * shadow
      + uRimColor * clamp((dot(normal, uRimDirection) + wrap) / (1.0 + wrap), 0.0, 1.0) * rimVisibility;
  }
#ifdef WHOLE_BODY
  // Triangles seen from the side carry values from beyond their corners, and
  // from afar they are as large as a pixel.
  albedo = clamp(albedo, vec3(0.0), vec3(1.0));
  ambientVisibility = clamp(ambientVisibility, 0.0, 1.0);
#endif
  vec3 ambientLight = shDiffuse(normal);
  // Under the skin the soft light spreads over the pores too, red the most.
  if (skin && uSkinDetail2.z > 0.5) ambientLight = mix(ambientLight, shDiffuse(geometricNormal), vec3(0.85, 0.45, 0.25));
  vec3 diffuse = albedo * (diffuseLight + ambientLight * multiBounce(ambientVisibility, albedo));
  // Skin: dual GGX lobes (sharp 25% / broad 75%); other materials keep one
  // lobe at their previous strength.
  vec2 lobeRoughness = skin ? vec2(roughness * 0.72, min(roughness * 1.3, 1.0)) : vec2(roughness);
  float broadWeight = skin ? 0.75 : 1.0;
  float specularScale = skin ? mix(1.0, 1.25, uSkinDetail2.z) : mix(0.55, 1.0, metal);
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
    if (uComponent == 2 || uComponent == 3) environment *= 0.5 * smoothstep(0.15, 0.6, nv);
  }
  specular = (specular + environment * specularOcclusion(nv, ambientVisibility, roughness)) * specularScale * specularWeight;
  float rimSheen = pow(1.0 - nv, 3.0) * sheen;
  vec3 radiance = (diffuse + specular) * occlusion + uHair * rimSheen * 0.25 * ambientVisibility;
  if (any(isnan(radiance)) || any(isinf(radiance))) radiance = albedo * 0.5;
  color = vec4(max(radiance, vec3(0.0)), 1.0);
  if (skin && uSkinDetail2.z > 0.5) {
    vec3 light = (diffuseLight + ambientLight * multiBounce(ambientVisibility, albedo)) * occlusion;
    float level = clamp(dot(albedo, vec3(0.2126, 0.7152, 0.0722)), 0.0, 1.0) * (1.0 - lipInside);
#ifdef WHOLE_BODY
    level = clamp(level, 0.0, 1.0);
    if (level < 0.004) level = 0.0;
#endif
    if (!any(isnan(light)) && !any(isinf(light))) scattered = vec4(max(light, vec3(0.0)) * level, level);
  }
}
