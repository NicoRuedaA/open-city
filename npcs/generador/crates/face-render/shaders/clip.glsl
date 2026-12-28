// Images keep OpenGL's bottom-up row order until the final pass, so window
// coordinates and derivatives mean the same as in the original shaders.
vec4 targetClip(vec4 position) {
  return vec4(position.x, -position.y, 0.5 * (position.z + position.w), position.w);
}
