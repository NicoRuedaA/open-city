layout(set = 0, binding = 1) uniform sampler sNearest;
layout(set = 0, binding = 2) uniform sampler sLinear;
layout(set = 0, binding = 3) uniform samplerShadow sCompare;
layout(set = 0, binding = 4) uniform texture2D tOcclusion;
layout(set = 0, binding = 5) uniform texture2D tKeyShadow;
// The same depth map again, read as plain numbers.
layout(set = 0, binding = 6) uniform texture2D tKeyDepth;
layout(set = 0, binding = 7) uniform texture2D tRimShadow;
layout(set = 0, binding = 8) uniform texture2D tSkinTable;
// Fine detail of a scanned skin, in the texture layout of the face.
layout(set = 0, binding = 9) uniform texture2D tSkinRelief;
layout(set = 0, binding = 10) uniform texture2D tSkinTone;
// Photograph of the whole surroundings; the middle is ahead of the camera.
layout(set = 0, binding = 11) uniform texture2D tPlace;
layout(set = 0, binding = 12) uniform sampler sAround;
layout(set = 0, binding = 13) uniform texture2D tSkinAges;
layout(set = 0, binding = 14) uniform texture2D tIrises;
layout(set = 0, binding = 15) uniform texture2DArray tSkinMicro;
layout(set = 0, binding = 16) uniform sampler sTiles;
layout(set = 0, binding = 17) uniform texture2DArray tHats;
// Folds of forehead, brows, eyes and cheeks, a channel for each.
layout(set = 0, binding = 18) uniform texture2DArray tWrinkles;
layout(set = 0, binding = 19) uniform texture2DArray tFabrics;
// Numbers, crests and tattoos.
layout(set = 0, binding = 20) uniform texture2DArray tMarks;
layout(set = 0, binding = 21) uniform texture2D tMoreIrises;
// Garments that were made elsewhere: color and roughness, then slope and
// metal of each.
layout(set = 0, binding = 22) uniform texture2DArray tGarments;
#define uGarments sampler2DArray(tGarments, sTiles)
#define uMarks sampler2DArray(tMarks, sLinear)
#define uMoreIrises sampler2D(tMoreIrises, sAround)
#define uWrinkleMap sampler2DArray(tWrinkles, sLinear)
#define uFabrics sampler2DArray(tFabrics, sTiles)
#define uAoTexture sampler2D(tOcclusion, sNearest)
#define uShadowMap sampler2DShadow(tKeyShadow, sCompare)
#define uShadowDepth sampler2D(tKeyDepth, sNearest)
#define uRimShadowMap sampler2DShadow(tRimShadow, sCompare)
#define uSkinLut sampler2D(tSkinTable, sLinear)
#define uSkinRelief sampler2D(tSkinRelief, sLinear)
#define uSkinTone sampler2D(tSkinTone, sLinear)
#define uSkinMicro sampler2DArray(tSkinMicro, sTiles)
#define uHats sampler2DArray(tHats, sTiles)
#define uIrises sampler2D(tIrises, sAround)
#define uSkinAges sampler2D(tSkinAges, sLinear)
#define uPlacePicture sampler2D(tPlace, sAround)
vec2 placeAt(vec3 direction) {
  return vec2(atan(direction.x, -direction.z) / 6.2831853 + 0.5, acos(clamp(direction.y, -1.0, 1.0)) / 3.14159265);
}
