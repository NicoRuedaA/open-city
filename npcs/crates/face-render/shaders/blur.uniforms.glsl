// Uniforms of both stages; the renderer reads this layout to place values by name.
layout(std140, set = 0, binding = 0) uniform Uniforms {
  vec2 uTexel; // 1 / full-resolution size
  vec2 uOutputSize; // half-resolution size
  vec4 uDof; // enabled, focus distance (m), blur radius (px) at |1 - focus / distance| = 1, max radius (px)
  vec2 uClip; // near, far (m)
};
