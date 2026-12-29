// Uniforms of both stages; the renderer reads this layout to place values by name.
layout(std140, set = 0, binding = 0) uniform Uniforms {
  int uBase;
  ivec2 uTarget;
  vec3 uAoDirections[32];
  vec4 uVolume; // center, radius
  vec3 uBias; // normal offset (m), depth bias, texel (uv)
};
