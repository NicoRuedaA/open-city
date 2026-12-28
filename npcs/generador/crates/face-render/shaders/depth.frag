layout(location = 0) in float vClip;
layout(location = 1) in float vCoverage;
layout(location = 2) in float vRandom;
layout(location = 3) in float vSocket;
void main() {
  // Skin below the crew neck is hidden inside the jersey: it must not cast.
  if (vClip < 0.0 || vSocket > 0.5) discard;
  if (uStrand == 1) {
    uvec2 texel = uvec2(gl_FragCoord.xy);
    uint hash = pcgHash(texel.x + pcgHash(texel.y + uint(vRandom * 65535.0)));
    if (float(hash >> 8u) / 16777216.0 >= vCoverage) discard;
  }
}
