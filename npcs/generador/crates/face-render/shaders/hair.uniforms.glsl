// Uniforms of both stages; the renderer reads this layout to place values by name.
layout(std140, set = 0, binding = 0) uniform Uniforms {
  mat4 uProjection;
  mat4 uView;
  vec3 uCameraPosition;
  vec2 uViewport;
  float uStrandMinPixels;
  float uStrandWidthScale;
  int uAoBase; // first occlusion texel of the surface the strands root in
  vec3 uKeyDirection; // view space, towards the light
  vec3 uKeyWorld; // world space
  vec3 uKeyColor;
  vec3 uRimDirection;
  vec3 uRimColor;
  vec3 uShDiffuse[9];
  mat4 uKeyLightMatrix;
  vec4 uShadowParams; // enabled, texel size (uv), light size (tan), volume diameter (m)
  mat4 uRimLightMatrix;
  vec4 uRimShadowParams;
  vec3 uHairPigment; // un-greyed pigment (linear); the age-greyed mean is the hair colour
  vec3 uHairGrey; // grey strand colour (linear)
  vec4 uHairFibre; // tip lightening, grey-strand fraction, longitudinal roughness (rad), tip fade start (t)
  vec3 uHairCenter; // head centre (world): the volume normal is radial from it
  vec2 uTake; // rounding of the coverage (-1: one take), shift of the noise
  float uStrandReal; // 1: soft light through fine strands, as in photographs
  float uSurroundings; // share of the light around that reaches the hair: the reflector for dark skin does not
  float uStrandDither; // 1: overlapping thin strands add up to a solid edge
  vec4 uHairDye; // color (linear), and where: 1 tips, 2 locks, 3 fading down, 4 grey temples; 5 more for tied hair
  vec2 uStrandOpacity; // body opacity floor of terminal strands, of wisps (fine and stray hairs)
};
