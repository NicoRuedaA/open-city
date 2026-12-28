layout(location = 0) in vec3 vPosition;
layout(location = 1) in vec3 vNormal;
layout(location = 0) out vec4 color;
// Branchless orthonormal basis (Duff et al. 2017), mirrored by orthonormalBasis() in JS.
void basis(vec3 n, out vec3 t, out vec3 b) {
  float s = n.z >= 0.0 ? 1.0 : -1.0;
  float a = -1.0 / (s + n.z);
  float c = n.x * n.y * a;
  t = vec3(1.0 + s * n.x * n.x * a, s * c, -s * n.x);
  b = vec3(c, s + n.y * n.y * a, -n.y);
}
void main() {
  float lengthSquared = dot(vNormal, vNormal);
  vec3 normal = lengthSquared > 1e-12 ? vNormal * inversesqrt(lengthSquared) : vec3(0.0, 1.0, 0.0);
  vec3 q = vPosition + normal * uBias.x - uVolume.xyz;
  float sum = 0.0;
  float weight = 0.0;
  for (int k = 0; k < 32; ++k) {
    vec3 direction = uAoDirections[k];
    float cosine = dot(normal, direction);
    if (cosine <= 0.0) continue;
    vec3 t;
    vec3 b;
    basis(direction, t, b);
    vec2 uv = vec2(dot(q, t), dot(q, b)) / uVolume.w * 0.5 + 0.5;
    float depth = 0.5 - 0.5 * dot(q, direction) / uVolume.w;
    float visible = 1.0;
    if (uv.x > uBias.z && uv.y > uBias.z && uv.x < 1.0 - uBias.z && uv.y < 1.0 - uBias.z && depth < 1.0) visible = texture(uAoMaps, vec4(uv, float(k), depth - uBias.y));
    sum += cosine * visible;
    weight += cosine;
  }
  float visibility = weight > 0.0 ? sum / weight : 1.0;
  color = vec4(visibility, visibility, visibility, 1.0);
}
