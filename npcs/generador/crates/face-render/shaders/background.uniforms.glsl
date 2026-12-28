// Uniforms of both stages; the renderer reads this layout to place values by name.
layout(std140, set = 0, binding = 0) uniform Uniforms {
  vec3 uPaper; // linear paper tint (kit colour family)
  float uAspect;
  vec2 uPan; // camera yaw and pitch: the place turns with the camera
  float uHalfView; // tangent of half the vertical field of view
  vec4 uPlaceMap; // photographed place on, brightness, levels, blur
  int uPlace; // see Lighting in lighting.rs
  // Floor under a whole player: on, and its height (m).
  vec2 uFloor;
  vec3 uEye; // camera, and its axes
  vec3 uRight;
  vec3 uUp;
  vec3 uBack;
  // How far the player has come when the shutter opens and closes (m): the
  // ground has gone back as much.
  vec2 uAhead;
  vec4 uFeet[2]; // middle of the shoe (x, z) and its half-length (m)
  vec4 uFeetWays[2]; // direction it points (x, z), height over the floor (m)
  vec3 uDirect; // share of the light that comes from the lamp
  vec3 uFloorShadow; // shadow map: texel, size of the lamp, width (m)
  mat4 uFloorLight;
};
