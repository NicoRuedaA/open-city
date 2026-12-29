layout(location = 0) out vec2 vScreen;
void main() {
  vec2 corner = vec2(float((gl_VertexIndex << 1) & 2), float(gl_VertexIndex & 2));
  vScreen = corner;
  gl_Position = vec4(corner * 2.0 - 1.0, 0.0, 1.0);
  gl_Position = targetClip(gl_Position);
}
