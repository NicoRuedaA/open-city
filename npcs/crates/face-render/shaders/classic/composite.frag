layout(location = 0) out vec4 color;


vec3 aces(vec3 x) {
  return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0);
}
// Hue-preserving variant: the same curve applied to the peak channel and the
// RGB ratios kept, so bright colors never shift hue or bleach towards white.
vec3 acesHuePreserving(vec3 x) {
  float peak = max(max(x.r, x.g), x.b);
  return x * (aces(vec3(peak)).r / max(peak, 1e-6));
}
// Per-channel ACES keeps mid and dark skin rich; above mid-grey it blends into
// the hue-preserving curve so bright skin does not bleach towards porcelain.
vec3 tonemap(vec3 x) {
  vec3 perChannel = aces(x);
  return mix(perChannel, acesHuePreserving(x), smoothstep(0.3, 0.8, dot(perChannel, vec3(0.2126, 0.7152, 0.0722))));
}
vec3 toSrgb(vec3 linear) {
  return mix(linear * 12.92, 1.055 * pow(linear, vec3(1.0 / 2.4)) - 0.055, step(0.0031308, linear));
}
float cocAt(ivec2 pixel) {
  ivec2 size = textureSize(uDepth, 0);
  return abs(circleOfConfusion(linearDepth(texelFetch(uDepth, clamp(pixel, ivec2(0), size - 1), 0).r)));
}
void main() {
  // The output is stored top row first.
  ivec2 pixel = ivec2(gl_FragCoord.xy);
  pixel.y = textureSize(uColor, 0).y - 1 - pixel.y;
  vec3 scene = texelFetch(uColor, pixel, 0).rgb;
  vec2 size = vec2(textureSize(uColor, 0));
  vec2 uv = (vec2(pixel) + 0.5) / size;
  if (uDof.x > 0.5) {
    float coc = min(cocAt(pixel), min(min(cocAt(pixel + ivec2(1, 0)), cocAt(pixel - ivec2(1, 0))), min(cocAt(pixel + ivec2(0, 1)), cocAt(pixel - ivec2(0, 1)))));
    scene = mix(scene, texture(uBlur, uv).rgb, smoothstep(0.45, 1.25, coc));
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
