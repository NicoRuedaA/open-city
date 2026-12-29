layout(location = 0) out vec4 color;

// Light that enters the skin comes out a few millimetres away, red light the
// furthest. The scene pass writes the diffuse light on the skin times the
// luminance of its color, and that luminance; their quotient is the light.
float linearDepth(float depth) {
  float z = depth * 2.0 - 1.0;
  return 2.0 * uClip.x * uClip.y / (uClip.y + uClip.x - z * (uClip.y - uClip.x));
}
void main() {
  vec2 uv = gl_FragCoord.xy * uTexel;
  bool finish = uFinish > 0.5;
  vec4 own = texture(uColor, uv);
  if (own.a < 1e-4) {
    color = vec4(0.0);
    return;
  }
  float distance_ = linearDepth(texture(uDepth, uv).r);
  // The first pass finds how far in the picture itself, the second in the first.
  float spreads = finish ? texture(uBlur, uv).a : clamp(texture(uBlur, uv).a * 2.0, 0.3, 1.6);
  vec2 reach = spreads * (finish ? vec2(0.0, 1.0) : vec2(1.0, 0.0)) * uTexel * uPixels / distance_;
  vec3 sum = vec3(0.0);
  vec3 total = vec3(0.0);
  for (int i = 0; i < 25; ++i) {
    vec2 at = uv + reach * uKernel[i].w;
    vec4 light = texture(uColor, at);
    if (finish) light.rgb = texture(uBlur, at).rgb;
    // Not from the nose to the cheek behind it.
    float apart = abs(linearDepth(texture(uDepth, at).r) - distance_);
    float near = 1.0 - smoothstep(0.003, 0.009, apart);
    vec3 share = uKernel[i].rgb * near * smoothstep(0.0, 0.01, light.a);
    sum += share * light.rgb / max(light.a, 1e-4);
    total += share;
  }
  vec3 spread = sum / max(total, vec3(1e-4));
  if (!finish) {
    color = vec4(spread * own.a, spreads);
    return;
  }
  vec3 change = spread - own.rgb / own.a;
  // The scene pass already gives the edges of shades their red; without this
  // the corners of the eyes would look sore.
  float level = dot(change, vec3(0.2126, 0.7152, 0.0722));
  color = vec4(mix(change, vec3(level), 0.55 * smoothstep(0.0, 0.25 * max(abs(level), 0.02), change.r - change.g)) * own.a * uTint, 0.0);
}
