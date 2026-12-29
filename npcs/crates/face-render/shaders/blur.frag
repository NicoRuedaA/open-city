layout(location = 0) out vec4 color;

// Alpha: 1 where the picture was blurred, 0 where it stays sharp.
void main() {
  vec2 uv = gl_FragCoord.xy / uOutputSize;
  float centerDistance = linearDepth(texture(uDepth, uv).r);
  float centerCoc = abs(circleOfConfusion(centerDistance));
  vec3 sum = texture(uColor, uv).rgb;
  float total = 1.0;
  // In-focus pixels are composited from the sharp image: skip the gather.
  if (centerCoc < 0.25) { color = vec4(sum, 0.0); return; }
  for (int i = 0; i < 24; ++i) {
    float radius = sqrt((float(i) + 0.5) / 24.0) * uDof.w;
    float angle = float(i) * 2.39996323;
    vec2 sampleUv = uv + vec2(cos(angle), sin(angle)) * radius * uTexel;
    float sampleDistance = linearDepth(texture(uDepth, sampleUv).r);
    float coc = abs(circleOfConfusion(sampleDistance));
    if (sampleDistance > centerDistance) coc = min(coc, centerCoc * 2.0);
    float weight = smoothstep(radius - 1.0, radius + 0.5, coc);
    sum += texture(uColor, sampleUv).rgb * weight;
    total += weight;
  }
  vec3 blurred = sum / total;
  color = vec4(blurred, 1.0);
}
