layout(location = 0) in vec3 vObject;
layout(location = 1) in vec3 vViewPosition;
layout(location = 2) in vec3 vTangent;
layout(location = 3) in vec4 vStrand;
layout(location = 4) in float vAmbient;
layout(location = 0) out vec4 color;
layout(location = 1) out vec4 scattered;

// Longitudinal fibre lobe: a normalized Gaussian in sin(theta_i) + sin(theta_r).
float fibreLobe(float x, float width) { return exp(-0.5 * x * x / (width * width)) / (width * 2.5066283); }
// Marschner-style fibre scattering (in the spirit of the published real-time
// approximations): R, TT and TRT longitudinal lobes around the half angle,
// shifted by the cuticle tilt (R towards the root, TT and the coloured TRT
// towards the tip), simple azimuthal terms and fixed absorption exponents,
// plus a wrapped volume diffuse for multiple scattering. T runs root to tip.
// A render strand stands for several aligned fibres; the R lobe keeps a
// modest, neutral sheen band so dark hair stays dark between highlights.
vec3 hairFibre(vec3 T, vec3 V, vec3 L, vec3 albedo, vec3 tt, vec3 trt, vec3 volumeNormal, float shift, float roughness) {
  float sinL = clamp(dot(T, L), -1.0, 1.0);
  float sinV = clamp(dot(T, V), -1.0, 1.0);
  float cosL = sqrt(max(1.0 - sinL * sinL, 0.0));
  vec3 lp = L - sinL * T;
  vec3 vp = V - sinV * T;
  float cosPhi = dot(lp, vp) * inversesqrt(max(dot(lp, lp) * dot(vp, vp), 1e-8));
  float cosHalfPhi = sqrt(clamp(0.5 + 0.5 * cosPhi, 0.0, 1.0));
  float sum = sinL + sinV;
  float x = 1.0 - sqrt(clamp(0.5 + 0.5 * dot(V, L), 0.0, 1.0));
  float x2 = x * x;
  float fresnel = 0.046 + 0.954 * x2 * x2 * x;
  float r = fibreLobe(sum + 2.0 * shift, 1.6 * roughness) * 0.8 * cosHalfPhi * fresnel;
  vec3 transmitted = fibreLobe(sum - shift, roughness) * exp(-3.65 * cosPhi - 3.98) * tt * (1.0 - fresnel) * (1.0 - fresnel);
  vec3 internal = fibreLobe(sum - 3.0 * shift, 4.0 * roughness) * exp(3.0 * (cosPhi - 1.0)) * 0.7 * trt;
  float wrapped = clamp((dot(volumeNormal, L) + 0.5) / 1.5, 0.0, 1.0);
  vec3 scatter = albedo * mix(wrapped * wrapped, cosL, 0.3) * 0.42;
  return (vec3(r) + transmitted + internal) * cosL + scatter;
}
// Deep-shadow approximation from the key depth map: each of four rotated
// taps attenuates by the thickness of hair between the first occluder and
// the receiver, so strands darken gradually with depth in the volume and
// fibres never hard-shadow their neighbours.
float hairShadow(vec3 position, float thicknessMm) {
  if (uShadowParams.x < 0.5) return 1.0;
  float texel = uShadowParams.y;
  float diameter = uShadowParams.w;
  vec3 coord = (uKeyLightMatrix * vec4(position + uKeyWorld * texel * diameter, 1.0)).xyz * 0.5 + 0.5;
  if (coord.x < 0.002 || coord.y < 0.002 || coord.x > 0.998 || coord.y > 0.998 || coord.z >= 1.0) return 1.0;
  float angle = interleavedNoise(floor(gl_FragCoord.xy)) * 6.2831853;
  vec2 axis = vec2(cos(angle), sin(angle)) * texel * 1.7;
  vec4 occluders = vec4(texture(uShadowDepth, coord.xy + axis).r, texture(uShadowDepth, coord.xy + vec2(-axis.y, axis.x)).r,
                        texture(uShadowDepth, coord.xy - axis).r, texture(uShadowDepth, coord.xy + vec2(axis.y, -axis.x)).r);
  vec4 depthMm = max((coord.z - occluders) * diameter * 1000.0 - 0.6, 0.0);
  vec4 lit = exp(-depthMm / thicknessMm);
  return dot(lit, vec4(0.25));
}
// Rim light visibility: one hardware-filtered tap of the rim depth map.
float rimVisibility(vec3 position, vec3 normal) {
  if (uRimShadowParams.x < 0.5) return 1.0;
  float texel = uRimShadowParams.y;
  float diameter = uRimShadowParams.w;
  vec3 coord = (uRimLightMatrix * vec4(position + normal * texel * diameter * 2.0, 1.0)).xyz * 0.5 + 0.5;
  if (coord.x < 0.002 || coord.y < 0.002 || coord.x > 0.998 || coord.y > 0.998 || coord.z >= 1.0) return 1.0;
  return texture(uRimShadowMap, vec3(coord.xy, coord.z - texel * 3.0));
}
void main() {
  scattered = vec4(0.0);
  float t = clamp(vStrand.x, 0.0, 1.0);
  float random = vStrand.y;
  float kind = vStrand.z; // scalp: 0 hair, 1 flyaway, 2 baby hair, 3 braid, 4 bun; beard and brows: 0 terminal, 1 stray, 2 fine
  // Coverage: scalp fibre bodies stay nearly opaque (alpha-to-coverage does
  // not accumulate across strands), wisps keep their sub-pixel coverage,
  // tips fade. Beard and brow hairs (one strand per hair) keep more of their
  // true coverage, so their density reads the same at every resolution.
  float body = kind < 0.5 || kind > 2.5 ? uStrandOpacity.x : uStrandOpacity.y;
  // Scalp strands fade over their last ~8 mm (uHairFibre.w), wisps over 20%.
  float alpha = clamp(mix(vStrand.w, 1.0, body) * (kind > 2.5 ? 1.0 : 1.0 - smoothstep(kind < 0.5 ? uHairFibre.w : 0.8, 1.0, t)), 0.0, 1.0);
  if (uStrandDither > 0.0) {
    // Coverage always fills the same samples first, so equal thin strands on
    // top of each other stay a see-through haze. Uneven coverage closes it.
    float draw = fract(interleavedNoise(floor(gl_FragCoord.xy)) + random * 17.13);
    alpha = clamp(alpha + (draw - 0.5) * uStrandDither, 0.0, 1.0);
  }
  vec3 viewDirection = normalize(-vViewPosition);
  vec3 tangent = normalize(vTangent);
  // Pigment: each render strand is a lock of several hairs, so its grey share
  // spreads symmetrically around the age fraction (the mean stays the hair
  // colour: salt and pepper up close, grey at a distance); melanin jitter,
  // darker roots, sun-lightened tips on lighter colours.
  float grey = uHairFibre.y;
  float greyShare = grey + (fract(random * 7.31 + 0.137) - 0.5) * 1.8 * min(grey, 1.0 - grey);
  // Mixed in display-like (gamma 2) space, like the model's age-greyed hair
  // colour, so a few grey strands do not read greyer than that colour.
  vec3 pigment = mix(sqrt(uHairPigment), sqrt(uHairGrey), greyShare);
  pigment *= pigment * (0.8 + 0.4 * fract(random * 3.71 + 0.5));
  pigment *= mix(0.68, 1.0, smoothstep(0.0, 0.3, t));
  pigment = mix(pigment, pigment * 1.5 + vec3(0.035, 0.026, 0.014), uHairFibre.x * (1.0 - greyShare) * smoothstep(0.4, 1.0, t));
  pigment = clamp(pigment, vec3(0.002), vec3(0.95));
  // Absorption along the fibre: once through (TT) and twice (TRT); dark
  // (eumelanin-rich) fibres transmit almost nothing, so black and dark brown
  // hair never glow grey in the rim or through thin frizz.
  vec3 tt = sqrt(pigment) * clamp(pigment * 6.0, 0.0, 1.0);
  vec3 trt = pigment * sqrt(tt);
  vec3 volumeWorld = normalize(vObject - uHairCenter);
  vec3 volumeView = normalize(mat3(uView) * volumeWorld);
  // Cuticle tilt (~3 degrees), varying slightly per strand.
  float shift = 0.052 + 0.03 * (fract(random * 5.3) - 0.5);
  float roughness = uHairFibre.z;
  float keyLit = hairShadow(vObject, 3.2);
  if (uStrandDither > 0.0 && uStrandReal < 0.5) {
    // Short hairs reach out of the skin's own shade; they must not glow there.
    keyLit *= smoothstep(-0.05, 0.4, dot(volumeView, uKeyDirection));
  }
  if (uStrandReal > 0.5) {
    // Light seeps through the outer locks: soft tips, dark depths.
    float depth = 1.0 - vAmbient;
    pigment *= mix(1.22, 0.72, smoothstep(0.1, 0.75, depth));
    tt = mix(tt, sqrt(pigment), 0.55);
    trt = mix(trt, pigment, 0.35);
    keyLit = mix(keyLit, 1.0, 0.12);
  }
  float rimLit = dot(volumeView, uRimDirection) < -0.6 ? 0.0 : rimVisibility(vObject, volumeWorld);
  vec3 radiance = uKeyColor * keyLit * hairFibre(tangent, viewDirection, uKeyDirection, pigment, tt, trt, volumeView, shift, roughness)
    + uRimColor * rimLit * hairFibre(tangent, viewDirection, uRimDirection, pigment, tt, trt, volumeView, shift, roughness);
  // Ambient: studio SH on the volume normal (multiple scattering keeps the
  // mass warm) and a faint sheen of the studio around the fibre.
  vec3 fibreNormal = normalize(viewDirection - tangent * dot(viewDirection, tangent) + vec3(0.0, 0.0, 1e-4));
  radiance += (pigment * shDiffuse(volumeView) * 0.75 + shDiffuse(reflect(-viewDirection, fibreNormal)) * 0.02) * vAmbient;
  // Soft shoulder on HDR highlights so single MSAA samples cannot alias.
  float peak = max(max(radiance.r, radiance.g), radiance.b);
  if (peak > 2.5) radiance *= (2.5 + (peak - 2.5) / (1.0 + (peak - 2.5) / 2.5)) / peak;
  if (any(isnan(radiance)) || any(isinf(radiance))) radiance = pigment * 0.3;
  color = vec4(max(radiance, vec3(0.0)), sampleCoverage(alpha));
}
