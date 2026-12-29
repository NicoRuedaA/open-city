layout(set = 0, binding = 1) uniform sampler sNearest;
layout(set = 0, binding = 2) uniform sampler sLinear;
layout(set = 0, binding = 3) uniform texture2D tColor;
layout(set = 0, binding = 4) uniform texture2D tDepth;
layout(set = 0, binding = 5) uniform texture2D tBlur;
#define uColor sampler2D(tColor, sLinear)
#define uDepth sampler2D(tDepth, sNearest)
#define uBlur sampler2D(tBlur, sLinear)
