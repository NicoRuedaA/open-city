// Uniforms of both stages; the renderer reads this layout to place values by name.
layout(std140, set = 0, binding = 0) uniform Uniforms {
  vec2 uOutputSize;
  vec2 uTexel; // 1 / size of the picture read
  float uStage; // 0: keep what shines, at a quarter of the size; 1: spread it; 2: give it to the picture
  float uReach; // of the spread (px)
  float uStrength;
};
