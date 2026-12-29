float linearDepth(float depth) {
  float z = depth * 2.0 - 1.0;
  return 2.0 * uClip.x * uClip.y / (uClip.y + uClip.x - z * (uClip.y - uClip.x));
}
// Signed thin-lens circle of confusion (px), negative in front of the focus.
float circleOfConfusion(float distance) {
  return clamp(uDof.z * (1.0 - uDof.y / distance), -uDof.w, uDof.w);
}
