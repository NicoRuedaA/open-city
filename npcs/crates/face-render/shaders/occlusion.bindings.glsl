layout(set = 0, binding = 1) uniform samplerShadow sCompare;
layout(set = 0, binding = 2) uniform texture2DArray tDepths;
#define uAoMaps sampler2DArrayShadow(tDepths, sCompare)
