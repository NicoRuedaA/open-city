layout(location = 0) in vec3 vObject;
layout(location = 1) in vec3 vViewPosition;
layout(location = 2) in vec3 vTangent;
layout(location = 3) in vec4 vStrand;
layout(location = 4) in float vAmbient;
layout(location = 0) out vec4 color;
layout(location = 1) out vec4 scattered;

// Brows: 0.25 in uStrandReal. Their hairs lie side by side, and as cylinders
// all of them would shine at once, like one piece of grey metal.
bool brow() { return uStrandReal > 0.1 && uStrandReal < 0.5; }
bool beard() { return uStrandDither > 0.0 && uStrandReal < 0.1; }
// Longitudinal fibre lobe: a normalized Gaussian in sin(theta_i) + sin(theta_r).
// Absorption of a fibre whose many reflections add up to a colour, and back,
// for an azimuthal roughness of 0.3 (Chiang et al. 2016, equation 9).
const float MELANIN = 5.888;
vec3 absorption(vec3 color) { vec3 root = log(clamp(color, 0.002, 0.98)) / MELANIN; return root * root; }
vec3 reflectance(vec3 sigma) { return exp(-MELANIN * sqrt(sigma)); }
float fibreLobe(float x, float width) { return exp(-0.5 * x * x / (width * width)) / (width * 2.5066283); }
// The mirror of a single hair has no colour, but the shine of a lock has passed
// other hairs on its way: brown hair must not look grey where it shines.
vec3 sheenTint(vec3 albedo) {
  float level = max(dot(albedo, vec3(0.2126, 0.7152, 0.0722)), 1e-3);
  vec3 tint = min(albedo / level, vec3(2.2));
  tint /= max(dot(tint, vec3(0.2126, 0.7152, 0.0722)), 1e-3);
  return mix(vec3(1.0), tint, 0.62);
}
// 1 for black hair of new faces, 0 from brown on.
float blackness(vec3 albedo) {
  return uStrandReal > 0.5 ? 1.0 - smoothstep(0.012, 0.05, dot(albedo, vec3(0.2126, 0.7152, 0.0722))) : 0.0;
}
// Marschner-style fibre scattering (in the spirit of the published real-time
// approximations): R, TT and TRT longitudinal lobes around the half angle,
// shifted by the cuticle tilt (R towards the root, TT and the coloured TRT
// towards the tip), simple azimuthal terms and fixed absorption exponents,
// plus a wrapped volume diffuse for multiple scattering. T runs root to tip.
// Absorption follows the melanin of Chiang et al. 2016 ("A Practical and
// Controllable Hair and Fur Model for Production Path Tracing").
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
  // That wide, the mirror of black hair would lie over it like a grey veil:
  // it shines in narrow bands and stays black between them.
  float black = blackness(albedo);
  float r = fibreLobe(sum + 2.0 * shift, mix(1.6, 0.8, black) * roughness) * mix(0.8, 0.2, black) * cosHalfPhi * fresnel;
  vec3 transmitted = fibreLobe(sum - shift, roughness) * exp(-3.65 * cosPhi - 3.98) * tt * (1.0 - fresnel) * (1.0 - fresnel);
  vec3 internal = fibreLobe(sum - 3.0 * shift, 4.0 * roughness) * exp(3.0 * (cosPhi - 1.0)) * 0.7 * trt;
  float wrapped = clamp((dot(volumeNormal, L) + 0.5) / 1.5, 0.0, 1.0);
  vec3 scatter = albedo * mix(wrapped * wrapped, cosL, 0.3) * 0.42;
  // Short hairs on the skin lie too unevenly to shine as one.
  r *= mix(0.45, 1.0, step(0.5, uStrandReal));
  if (brow()) {
    r *= 0.1;
    transmitted *= 0.3;
    internal *= 0.3;
  }
  return (r * sheenTint(albedo) + transmitted + internal) * cosL + scatter;
}
// Deep-shadow approximation from the key depth map: eight rotated taps on two
// rings attenuate by the thickness of hair between the first occluder and the
// receiver, so strands darken gradually with depth in the volume and fibres
// never hard-shadow their neighbours. Light scattered forwards by many fibres
// takes their colour and reaches deeper into fair hair (after the dual
// scattering of Zinke et al. 2008).
vec3 hairShadow(vec3 position, float thicknessMm, vec3 albedo) {
  if (uShadowParams.x < 0.5) return vec3(1.0);
  float texel = uShadowParams.y;
  float diameter = uShadowParams.w;
  vec3 coord = (uKeyLightMatrix * vec4(position + uKeyWorld * texel * diameter, 1.0)).xyz * 0.5 + 0.5;
  if (coord.x < 0.002 || coord.y < 0.002 || coord.x > 0.998 || coord.y > 0.998 || coord.z >= 1.0) return vec3(1.0);
  float angle = interleavedNoise(floor(gl_FragCoord.xy)) * 6.2831853;
  vec3 depth = 1.0 / (thicknessMm * (0.75 + 1.5 * albedo));
  vec3 lit = vec3(0.0);
  for (int k = 0; k < 8; k++) {
    float turn = angle + float(k) * 2.3999632;
    vec2 offset = vec2(cos(turn), sin(turn)) * texel * 2.6 * sqrt((float(k) + 0.5) / 8.0);
    float covered = max((coord.z - texture(uShadowDepth, coord.xy + offset).r) * diameter * 1000.0 - 0.6, 0.0);
    lit += exp(-covered * depth);
  }
  return lit * 0.125;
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
  if (beard() || brow()) {
    // At the edge of the face dozens of hairs lie one behind another, each as
    // wide as a pixel at least: they would add up to a black outline. There
    // each keeps no more than its own width.
    vec3 outwards = normalize((vObject - uHairCenter + vec3(0.0, 0.05, 0.0)) / vec3(0.0050, 0.0120, 0.0090));
    float facing = dot(normalize(mat3(uView) * outwards), normalize(-vViewPosition));
    alpha *= brow() ? mix(0.35, 1.0, smoothstep(0.1, 0.8, facing)) : mix(0.16, 1.0, smoothstep(0.05, 0.6, facing));
  }
  if (uStrandDither > 0.0) {
    // Coverage always fills the same samples first, so equal thin strands on
    // top of each other stay a see-through haze. Uneven coverage closes it.
    float draw = fract(interleavedNoise(floor(gl_FragCoord.xy)) + random * 17.13);
    alpha = clamp(alpha + (draw - 0.5) * min(uStrandDither, beard() ? alpha * 2.0 : 1.0), 0.0, 1.0);
  }
  vec3 viewDirection = normalize(-vViewPosition);
  vec3 tangent = normalize(vTangent);
  // Pigment: each render strand is a lock of several hairs, so its grey share
  // spreads symmetrically around the age fraction (the mean stays the hair
  // colour: salt and pepper up close, grey at a distance); melanin jitter,
  // darker roots, sun-lightened tips on lighter colours.
  float grey = uHairFibre.y;
  float greyShare = grey + (fract(random * 7.31 + 0.137) - 0.5) * 1.8 * min(grey, 1.0 - grey);
  // Melanin differs from hair to hair, is densest at the roots and bleached
  // at the tips. Grey hairs have hardly any.
  vec3 sigma = mix(absorption(uHairPigment), absorption(uHairGrey), smoothstep(0.0, 1.0, greyShare));
#ifdef STYLED
  if (uHairDye.w > 0.5) {
    vec3 dye = absorption(uHairDye.rgb);
    // Over 5: only the hair that hangs from a tie has its ends in sight.
    float where = uHairDye.w > 4.5 ? uHairDye.w - 5.0 : uHairDye.w;
    float loose = uHairDye.w > 4.5 ? step(0.715, random) : 1.0;
    if (where < 1.5) {
      sigma = mix(sigma, dye, loose * smoothstep(0.42, 0.72, t + 0.16 * (fract(random * 9.7) - 0.5)));
    } else if (where < 2.5) {
      sigma = mix(sigma, dye, step(0.715, random) * smoothstep(0.03, 0.16, t) * 0.9);
    } else if (where < 3.5) {
      sigma = mix(sigma, dye, loose * smoothstep(0.12, 0.85, t + 0.22 * (fract(random * 9.7) - 0.5)));
    } else {
      vec3 place = vObject - uHairCenter;
      float temple = smoothstep(0.045, 0.066, abs(place.x)) * (1.0 - smoothstep(0.045, 0.082, place.y));
      // Of long hair only what hangs in front of the ears, ever less behind.
      temple *= smoothstep(-0.030, 0.045, place.z);
      sigma = mix(sigma, absorption(uHairGrey), step(fract(random * 5.7), temple * 0.85));
    }
  }
#endif
  sigma *= 0.72 + 0.56 * fract(random * 3.71 + 0.5);
  sigma *= mix(1.3, 1.0, smoothstep(0.0, 0.3, t));
  sigma *= mix(1.0, 0.5, uHairFibre.x * (1.0 - greyShare) * smoothstep(0.4, 1.0, t));
  vec3 pigment = clamp(reflectance(sigma), vec3(0.002), vec3(0.95));
  // Once through the few fibres of a strand (TT) and twice (TRT): black hair
  // never glows grey in the rim or through thin frizz.
  vec3 tt = exp(-sigma * 6.0);
  vec3 trt = pigment * sqrt(tt);
  vec3 volumeWorld = normalize(vObject - uHairCenter);
  vec3 volumeView = normalize(mat3(uView) * volumeWorld);
  // Cuticle tilt (~3 degrees), varying slightly per strand.
  float shift = 0.052 + 0.03 * (fract(random * 5.3) - 0.5);
  // Hair without pigment is coarser: no metal in grey locks.
  float roughness = uHairFibre.z * mix(1.0, 1.45, greyShare);
  vec3 keyLit = hairShadow(vObject, 3.2, pigment);
  float fair = smoothstep(0.03, 0.24, dot(pigment, vec3(0.2126, 0.7152, 0.0722)));
  if (uStrandDither > 0.0 && uStrandReal < 0.5) {
    // Short hairs reach out of the skin's own shade; they must not glow there.
    keyLit *= smoothstep(-0.05, 0.4, dot(volumeView, uKeyDirection));
    if (beard()) {
      // Light goes on through white and blond beards: they are bright, not the
      // grey that single hairs over skin add up to.
      keyLit = mix(keyLit, vec3(smoothstep(-0.05, 0.4, dot(volumeView, uKeyDirection))), 0.45 * fair);
      pigment *= 1.0 + 0.45 * fair;
    }
  }
  if (uStrandReal > 0.5) {
    // Light seeps through the outer locks: soft tips, dark depths. Fair hair
    // passes most of it on, and stays fair down to the roots.
    float depth = 1.0 - vAmbient;
    pigment *= mix(1.25, mix(0.55, 0.82, fair), smoothstep(0.08, 0.75, depth));
    tt = mix(tt, sqrt(pigment), 0.55);
    trt = mix(trt, pigment, 0.35);
    keyLit = mix(keyLit, vec3(1.0), mix(0.12, 0.20, fair));
  }
  // Every hair of a brow has a tone of its own. The nose shades the skin of the
  // lip, but hairs that stand out of it still see the room.
  if (brow()) pigment *= 0.75 + 0.7 * fract(random * 11.7);
  float ambient = uStrandDither > 0.0 && uStrandReal < 0.5 ? mix(vAmbient, 1.0, 0.35) : vAmbient;
  if (uStrandReal > 0.5) ambient = mix(ambient, 1.0, 0.18 * fair);
  else if (uStrandDither > 0.0 && beard()) ambient = mix(ambient, 1.0, 0.45 * fair);
  float rimLit = dot(volumeView, uRimDirection) < -0.6 ? 0.0 : rimVisibility(vObject, volumeWorld);
  vec3 radiance = uKeyColor * keyLit * hairFibre(tangent, viewDirection, uKeyDirection, pigment, tt, trt, volumeView, shift, roughness)
    + uRimColor * rimLit * hairFibre(tangent, viewDirection, uRimDirection, pigment, tt, trt, volumeView, shift, roughness);
  // Ambient: studio SH on the volume normal (multiple scattering keeps the
  // mass warm) and a faint sheen of the studio around the fibre.
  vec3 fibreNormal = normalize(viewDirection - tangent * dot(viewDirection, tangent) + vec3(0.0, 0.0, 1e-4));
  radiance += (pigment * shDiffuse(volumeView) * 0.75 + shDiffuse(reflect(-viewDirection, fibreNormal)) * sheenTint(pigment) * (brow() ? 0.002 : mix(0.008, mix(0.02, 0.005, blackness(pigment)), step(0.5, uStrandReal)))) * ambient * uSurroundings;
  // Soft shoulder on HDR highlights so single MSAA samples cannot alias.
  float peak = max(max(radiance.r, radiance.g), radiance.b);
  if (peak > 2.5) radiance *= (2.5 + (peak - 2.5) / (1.0 + (peak - 2.5) / 2.5)) / peak;
  if (any(isnan(radiance)) || any(isinf(radiance))) radiance = pigment * 0.3;
  color = vec4(max(radiance, vec3(0.0)), sampleCoverage(alpha));
}
