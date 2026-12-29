layout(set = 0, binding = 1) uniform sampler sNearest;
layout(set = 0, binding = 2) uniform texture2D tRaw;
#define uRawAo sampler2D(tRaw, sNearest)
