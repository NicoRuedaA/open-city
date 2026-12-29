layout(location = 0) in vec3 aPosition;
layout(location = 1) in vec3 aNormal;
layout(location = 0) out vec3 vPosition;
layout(location = 1) out vec3 vNormal;
void main() {
  int index = uBase + int(gl_VertexIndex);
  vec2 texel = vec2(float(index % uTarget.x), float(index / uTarget.x)) + 0.5;
  gl_Position = vec4(texel / vec2(uTarget) * 2.0 - 1.0, 0.0, 1.0);
  vPosition = aPosition;
  vNormal = aNormal;
  gl_Position = targetClip(gl_Position);
}
