// Uniforms of both stages; the renderer reads this layout to place values by name.
layout(std140, set = 0, binding = 0) uniform Uniforms {
  vec4 uKernel[25]; // share of red, green and blue; distance (mm)
  vec3 uTint; // hue of the skin, luminance 1
  float uFinish; // 0: spread along x, 1: along y, and give the change of the picture
  vec2 uTexel; // 1 / size
  float uPixels; // pixels per mm at a distance of 1 m
  vec2 uClip; // near, far (m)
};
