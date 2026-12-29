// Uniforms of both stages; the renderer reads this layout to place values by name.
layout(std140, set = 0, binding = 0) uniform Uniforms {
  int uBase;
  ivec2 uTarget;
};
