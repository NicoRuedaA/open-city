layout(location = 0) in vec3 aPosition;  // centreline
layout(location = 1) in vec4 aNormal;    // unit tangent, root to tip; width boost of hanging hair over 4
layout(location = 2) in vec2 aUv;        // ribbon side (0/1), t along the strand
layout(location = 4) in vec2 aSurface;   // half-width (m), random
layout(location = 3) in uint aPacked;    // head vertex under the root, kind, visibility in the volume
layout(location = 0) out vec3 vObject;
layout(location = 1) out vec3 vViewPosition;
layout(location = 2) out vec3 vTangent;
layout(location = 3) out vec4 vStrand;   // t, random, kind, coverage
layout(location = 4) out float vAmbient; // root AO x visibility in the volume
void main() {
  vec3 tangent = normalize(aNormal.xyz);
  vec3 side = cross(tangent, uCameraPosition - aPosition);
  float sideLength = length(side);
  side = sideLength > 1e-9 ? side / sideLength : normalize(cross(tangent, abs(tangent.y) < 0.9 ? vec3(0.0, 1.0, 0.0) : vec3(1.0, 0.0, 0.0)));
  float depth = max(-(uView * vec4(aPosition, 1.0)).z, 1e-3);
  float pixel = 2.0 * depth / (uProjection[1][1] * uViewport.y);
  // Hanging hair widens both its fibre width and its pixel minimum, so its
  // coverage holds at every resolution.
  float boost = 1.0 + aNormal.w * 4.0;
  float trueWidth = aSurface.x * uStrandWidthScale * boost;
  // Several takes catch thinner hairs than one, which then keep apart.
  float thinnest = uStrandDither > 0.0 && uTake.x >= 0.0 ? 0.5 * uStrandMinPixels : uStrandMinPixels;
  float halfWidth = max(trueWidth, 0.5 * thinnest * pixel * boost);
  vec3 position = aPosition + side * halfWidth * (aUv.x * 2.0 - 1.0);
  vec4 view = uView * vec4(position, 1.0);
  vObject = position;
  vViewPosition = view.xyz;
  vTangent = mat3(uView) * tangent;
  vStrand = vec4(aUv.y, aSurface.y, float((aPacked >> 21) & 7u), clamp(trueWidth / halfWidth, 0.0, 1.0));
  int index = uAoBase + int(aPacked & 0x1fffffu);
  int width = textureSize(uAoTexture, 0).x;
  float occlusion = texelFetch(uAoTexture, ivec2(index % width, index / width), 0).r;
  vAmbient = occlusion * float(aPacked >> 24) / 255.0;
  gl_Position = uProjection * view;
  gl_Position = targetClip(gl_Position);
}
