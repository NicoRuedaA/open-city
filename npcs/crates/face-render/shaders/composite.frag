layout(location = 0) out vec4 color;

const float EXPOSURE = 2.1;
const float POWER = 1.42;
// Of the shadows and of the lights: deep tones would turn orange.
const vec2 SATURATION = vec2(1.08, 1.38);

// AgX by Troy Sobotka, with the curve fitted by Benjamin Wrensch and the
// Rec. 2020 matrices of Filament: bright colors go to white as on film
// instead of turning yellow or neon.
const mat3 TO_REC2020 = mat3(0.6274, 0.0691, 0.0164, 0.3293, 0.9195, 0.0880, 0.0433, 0.0113, 0.8956);
const mat3 FROM_REC2020 = mat3(1.6605, -0.1246, -0.0182, -0.5876, 1.1329, -0.1006, -0.0728, -0.0083, 1.1187);
const mat3 INSET = mat3(0.856627153315983, 0.137318972929847, 0.11189821299995, 0.0951212405381588, 0.761241990602591,
  0.0767994186031903, 0.0482516061458583, 0.101439036467562, 0.811302368396859);
const mat3 OUTSET = mat3(1.1271005818144368, -0.1413297634984383, -0.14132976349843826, -0.11060664309660323,
  1.157823702216272, -0.11060664309660294, -0.016493938717834573, -0.016493938717834257, 1.2519364065950405);
vec3 contrast(vec3 x) {
  vec3 x2 = x * x;
  vec3 x4 = x2 * x2;
  return 15.5 * x4 * x2 - 40.14 * x4 * x + 31.96 * x4 - 6.868 * x2 * x + 0.4298 * x2 + 0.1191 * x - 0.00232;
}
vec3 tonemap(vec3 scene) {
  vec3 x = INSET * (TO_REC2020 * (scene * EXPOSURE * uOpen));
  x = clamp((log2(max(x, 1e-10)) + 12.47393) / 16.5, 0.0, 1.0);
  x = contrast(x);
  // A little of the "punchy" look.
  x = pow(max(x, 0.0), vec3(POWER));
  float level = dot(x, vec3(0.2126, 0.7152, 0.0722));
  x = mix(vec3(level), x, mix(SATURATION.x, SATURATION.y, smoothstep(0.08, 0.5, level)));
  x = pow(max(OUTSET * x, 0.0), vec3(2.2));
  return clamp(FROM_REC2020 * x, 0.0, 1.0);
}
vec3 toSrgb(vec3 linear) {
  return mix(linear * 12.92, 1.055 * pow(linear, vec3(1.0 / 2.4)) - 0.055, step(0.0031308, linear));
}
float cocAt(ivec2 pixel) {
  ivec2 size = textureSize(uDepth, 0);
  return abs(circleOfConfusion(linearDepth(texelFetch(uDepth, clamp(pixel, ivec2(0), size - 1), 0).r)));
}
// No pixel is brighter than all of those around it: a gap of a few samples
// between the hairs of a beard, with a white collar behind, is a speck.
vec3 withoutSpecks(ivec2 pixel, vec3 scene) {
  ivec2 last = textureSize(uColor, 0) - 1;
  vec3 most = vec3(0.0);
  for (int k = 0; k < 9; ++k) {
    if (k == 4) continue;
    most = max(most, texelFetch(uColor, clamp(pixel + ivec2(k % 3, k / 3) - 1, ivec2(0), last), 0).rgb);
  }
  return min(scene, most);
}
// The blurred copy is smaller: where its pixels straddle an outline, only those
// behind it count, or the sharp face would leave a halo around itself.
vec3 blurredAt(vec2 uv, vec3 sharp) {
  vec2 size = vec2(textureSize(uBlur, 0));
  vec2 at = uv * size - 0.5;
  ivec2 corner = ivec2(floor(at));
  vec2 share = at - floor(at);
  vec4 sum = vec4(0.0);
  for (int k = 0; k < 4; ++k) {
    ivec2 step_ = ivec2(k & 1, k >> 1);
    vec4 taken = texelFetch(uBlur, clamp(corner + step_, ivec2(0), ivec2(size) - 1), 0);
    vec2 near = mix(1.0 - share, share, vec2(step_));
    sum += vec4(taken.rgb, 1.0) * taken.a * (near.x * near.y);
  }
  return sum.a > 0.02 ? sum.rgb / sum.a : sharp;
}
void main() {
  // The output is stored top row first.
  ivec2 pixel = ivec2(gl_FragCoord.xy);
  pixel.y = textureSize(uColor, 0).y - 1 - pixel.y;
  vec3 scene = withoutSpecks(pixel, texelFetch(uColor, pixel, 0).rgb);
  vec2 size = vec2(textureSize(uColor, 0));
  vec2 uv = (vec2(pixel) + 0.5) / size;
  if (uDof.x > 0.5) {
    float coc = min(cocAt(pixel), min(min(cocAt(pixel + ivec2(1, 0)), cocAt(pixel - ivec2(1, 0))), min(cocAt(pixel + ivec2(0, 1)), cocAt(pixel - ivec2(0, 1)))));
    scene = mix(scene, blurredAt(uv, scene), smoothstep(0.45, 1.25, coc));
  }
  float aspect = size.x / size.y;
  float radius = length((uv - 0.5) * vec2(aspect, 1.0)) / length(vec2(0.5 * aspect, 0.5));
  scene *= 1.0 - uVignette.x * pow(radius, uVignette.y);
  vec3 display = toSrgb(tonemap(scene));
  if (uGrainAmplitude > 0.0) {
    uint first = pcgHash(uint(pixel.x) + pcgHash(uint(pixel.y) + uGrainSeed));
    uint second = pcgHash(first);
    float grain = (float(first >> 8u) + float(second >> 8u)) / 16777216.0 - 1.0;
    float luminance = dot(display, vec3(0.2126, 0.7152, 0.0722));
    display += grain * uGrainAmplitude * smoothstep(0.0, 0.18, luminance) * (1.0 - 0.75 * smoothstep(0.55, 1.0, luminance));
  }
  color = vec4(clamp(display, 0.0, 1.0), 1.0);
}
