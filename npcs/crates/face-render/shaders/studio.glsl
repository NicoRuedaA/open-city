// Every take of a picture draws different numbers.
float interleavedNoise(vec2 pixel) { return fract(52.9829189 * fract(dot(pixel, vec2(0.06711056, 0.00583715))) + uTake.y); }
vec3 shDiffuse(vec3 n) {
  vec3 value = uShDiffuse[0] + uShDiffuse[1] * n.y + uShDiffuse[2] * n.z + uShDiffuse[3] * n.x
    + uShDiffuse[4] * (n.x * n.y) + uShDiffuse[5] * (n.y * n.z) + uShDiffuse[6] * (3.0 * n.z * n.z - 1.0)
    + uShDiffuse[7] * (n.x * n.z) + uShDiffuse[8] * (n.x * n.x - n.y * n.y);
  return max(value, vec3(0.0));
}
// Opacity as whole samples of the four per pixel. Left to themselves, graphics
// cards round in different ways and some make dense hair look see-through.
// Several takes together come to the exact opacity.
float sampleCoverage(float alpha) {
  alpha = clamp(alpha, 0.0, 1.0);
  return (uTake.x < 0.0 ? min(floor(alpha * 5.0), 4.0) : min(floor(alpha * 4.0 + uTake.x), 4.0)) / 4.0;
}
