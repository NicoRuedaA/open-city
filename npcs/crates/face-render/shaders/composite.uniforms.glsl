// Uniforms of both stages; the renderer reads this layout to place values by name.
layout(std140, set = 0, binding = 0) uniform Uniforms {
  vec2 uVignette; // strength, power
  float uGrainAmplitude; // display units at mid-tones, 0 = off
  uint uGrainSeed;
  vec4 uDof; // enabled, focus distance (m), blur radius (px) at |1 - focus / distance| = 1, max radius (px)
  vec2 uClip; // near, far (m)
  float uOpen; // how much more light the camera lets in for this face
};
