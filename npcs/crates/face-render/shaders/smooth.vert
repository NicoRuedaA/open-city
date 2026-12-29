layout(location = 0) in ivec4 aNeighborsA;
layout(location = 1) in ivec4 aNeighborsB;
layout(location = 0) flat out float vOcclusion;
float rawOcclusion(int index) { return texelFetch(uRawAo, ivec2(index % uTarget.x, index / uTarget.x), 0).r; }
void main() {
  int self = uBase + int(gl_VertexIndex);
  float sum = rawOcclusion(self);
  float weight = 1.0;
  for (int i = 0; i < 4; ++i) {
    if (aNeighborsA[i] >= 0) { sum += rawOcclusion(uBase + aNeighborsA[i]); weight += 1.0; }
    if (aNeighborsB[i] >= 0) { sum += rawOcclusion(uBase + aNeighborsB[i]); weight += 1.0; }
  }
  vOcclusion = sum / weight;
  vec2 texel = vec2(float(self % uTarget.x), float(self / uTarget.x)) + 0.5;
  gl_Position = vec4(texel / vec2(uTarget) * 2.0 - 1.0, 0.0, 1.0);
  gl_Position = targetClip(gl_Position);
}
