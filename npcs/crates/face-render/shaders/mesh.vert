layout(location = 0) in vec3 aPosition;
layout(location = 1) in vec3 aNormal;
layout(location = 2) in vec2 aUv;
layout(location = 3) in vec4 aFieldA;
layout(location = 4) in vec4 aFieldB;
layout(location = 5) in vec4 aFieldC;
layout(location = 6) in vec4 aFieldD;
layout(location = 7) in vec4 aFieldE;
layout(location = 8) in vec4 aSurface;  // cavity, |curvature| (1/mm), lash-line mask, wet mask; strands: half-width (m), random, lower-lid flag, 0
layout(location = 9) in vec3 aTemplate; // static official template position (surface-attached masks)
layout(location = 10) in float aAoIndex; // eye strands: AO texel of their root vertex; head: how thick it is (m)
layout(location = 11) in vec2 aFacialHair; // skin: beard and brow root density (underlay)
// Baked per-vertex ambient occlusion stays on the GPU (one RGBA8 texel per
// vertex, no readback). uAo.x: texel base of this draw (>= 0), -1 = use
// aAoIndex (strands), -2 = none; uAo.y: 1 when a bake is available.
// Strands (uStrand = 1): aPosition is the centreline, aNormal the unit
// tangent, aUv.x the ribbon side (0/1). The ribbon is expanded towards the
// camera to at least uStrandMinPixels wide; the width it lacks becomes
// coverage (alpha-to-coverage) instead of aliasing. Scalp hair has its own
// program (HAIR_VERTEX / HAIR_FRAGMENT).
layout(location = 0) out vec3 vViewPosition;
layout(location = 1) out vec3 vViewNormal;
layout(location = 2) out vec3 vObject;
layout(location = 3) out vec3 vWorldNormal;
layout(location = 4) out vec3 vTemplate;
layout(location = 5) out vec2 vUv;
layout(location = 6) out vec4 vA;
layout(location = 7) out vec4 vB;
layout(location = 8) out vec4 vC;
layout(location = 9) out vec4 vD;
layout(location = 10) out vec4 vE;
layout(location = 11) out vec4 vSurface;
layout(location = 12) out vec2 vEyeMask; // skin: lash line, wet margin; strands: coverage, per-strand random
layout(location = 13) out vec2 vFacialHair;
float bakedOcclusion(int index) {
  int width = textureSize(uAoTexture, 0).x;
  return texelFetch(uAoTexture, ivec2(index % width, index / width), 0).r;
}
#ifdef BAKE
// Place on the atlas; number of the vertex, for the shade; tangent.
layout(location = 12) in vec4 aBake;
layout(location = 13) in vec4 aTangent;
layout(location = 14) out vec4 vTangent;
#endif
void main() {
  vec3 position = aPosition;
  float coverage = 1.0;
  if (uStrand == 1) {
    vec3 tangent = normalize(aNormal);
    vec3 side = cross(tangent, uCameraPosition - aPosition);
    float sideLength = length(side);
    side = sideLength > 1e-9 ? side / sideLength : normalize(cross(tangent, abs(tangent.y) < 0.9 ? vec3(0.0, 1.0, 0.0) : vec3(1.0, 0.0, 0.0)));
    float depth = max(-(uView * vec4(aPosition, 1.0)).z, 1e-3);
    float pixel = 2.0 * depth / (uProjection[1][1] * uViewport.y);
    float halfWidth = max(aSurface.x, 0.5 * uStrandMinPixels * pixel);
    coverage = clamp(aSurface.x / halfWidth, 0.0, 1.0);
    position += side * halfWidth * (aUv.x * 2.0 - 1.0);
  }
  vec4 view = uView * vec4(position, 1.0);
  vViewPosition = view.xyz;
  vViewNormal = mat3(uView) * aNormal;
  vObject = position;
  vWorldNormal = aNormal;
  vTemplate = aTemplate;
  float occlusion = 1.0;
#ifdef BAKE
  occlusion = bakedOcclusion(uAo.x + int(aBake.z + 0.5));
  vTangent = aTangent;
#else
  if (uAo.y == 1 && uAo.x >= 0) occlusion = bakedOcclusion(uAo.x + int(gl_VertexIndex));
  else if (uAo.y == 1 && uAo.x == -1) occlusion = bakedOcclusion(int(aAoIndex + 0.5)) * mix(uStrandRootFactor, 1.0, aUv.y);
#endif
  vSurface = uStrand == 1 ? vec4(aSurface.z, 0.0, occlusion, 0.0) : vec4(aSurface.xy, occlusion, aAoIndex);
  vEyeMask = uStrand == 1 ? vec2(coverage, aSurface.y) : aSurface.zw;
  vFacialHair = aFacialHair;
  vUv = aUv;
  vA = mix(uFieldMin[0], uFieldMax[0], aFieldA);
  vB = mix(uFieldMin[1], uFieldMax[1], aFieldB);
  vC = mix(uFieldMin[2], uFieldMax[2], aFieldC);
  vD = mix(uFieldMin[3], uFieldMax[3], aFieldD);
  vE = mix(uFieldMin[4], uFieldMax[4], aFieldE);
  gl_Position = uProjection * view;
  gl_Position = targetClip(gl_Position);
#ifdef BAKE
  gl_Position = vec4(aBake.x * 2.0 - 1.0, 1.0 - aBake.y * 2.0, 0.5, 1.0);
#endif
}
