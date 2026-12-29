layout(location = 0) out vec4 color;

// Light of lamps, sun and wet eyes that strays in the lens and in the film,
// red light the furthest.
void main() {
  vec2 uv = gl_FragCoord.xy / uOutputSize;
  if (uStage < 0.5) {
    vec3 sum = vec3(0.0);
    for (int i = 0; i < 4; ++i) {
      vec2 corner = vec2(float(i & 1), float(i >> 1)) * 2.0 - 1.0;
      vec3 light = texture(uColor, uv + corner * uTexel).rgb;
      float peak = max(max(light.r, light.g), light.b);
      // A single glint does not flood the picture.
      sum += light * max(peak - 1.2, 0.0) / max(peak, 1e-4) * min(1.0, 6.0 / max(peak, 1e-4));
    }
    color = vec4(sum / 4.0, 1.0);
    return;
  }
  if (uStage > 1.5) {
    color = vec4(texture(uColor, uv).rgb * uStrength, 0.0);
    return;
  }
  vec3 sum = vec3(0.0);
  vec3 total = vec3(0.0);
  for (int i = 0; i < 40; ++i) {
    float share = (float(i) + 0.5) / 40.0;
    float angle = float(i) * 2.39996323;
    vec3 weight = exp(-share * vec3(3.0, 5.0, 6.5));
    sum += weight * texture(uColor, uv + vec2(cos(angle), sin(angle)) * sqrt(share) * uReach * uTexel).rgb;
    total += weight;
  }
  color = vec4(sum / total, 1.0);
}
