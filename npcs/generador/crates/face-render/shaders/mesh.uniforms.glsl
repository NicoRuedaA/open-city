// Uniforms of both stages; the renderer reads this layout to place values by name.
layout(std140, set = 0, binding = 0) uniform Uniforms {
  mat4 uProjection;
  mat4 uView;
  vec4 uFieldMin[5];
  vec4 uFieldMax[5];
  ivec2 uAo;
  float uStrandRootFactor;
  int uStrand;
  vec3 uCameraPosition;
  vec2 uViewport;
  float uStrandMinPixels;
  vec4 uEyeCenters[2]; // eyeball sphere centre, radius (m)
  vec4 uEyeAxes[2]; // centre-to-pupil axis (w unused)
  vec3 uIrisCenters[2]; // pupil centre on the iris plane
  vec4 uIrisNormals[2]; // iris plane normal (out of the eye), limbus radius (m)
  vec3 uEyeUps[2]; // azimuth reference, orthogonal to the axis
  vec4 uCorneas[2]; // corneal dome centre, radius (m)
  vec4 uLidContact[16]; // lid/eyeball contact polar angle (rad), 32 azimuths per eye
  vec3 uInnerCanthi[2];
  vec4 uIrisDetail; // pupil fraction, collarette, fibre contrast, crypts
  vec4 uIrisDetail2; // limbal ring, central tint, scleral vessels, row of the photographed pattern
  vec2 uIrisOffset; // seed-stable pattern offset
  vec3 uLashRoot;
  vec3 uLashTip;
  vec3 uKeyDirection;
  vec3 uKeyColor;
  vec3 uRimDirection;
  vec3 uRimColor;
  vec3 uShDiffuse[9]; // irradiance / pi, basis constants folded in
  vec4 uEnvLobes[5]; // spherical Gaussian axis (view space), sharpness
  vec3 uEnvLobeColors[5];
  vec3 uEnvAmbient;
  vec4 uPlaceMap; // photographed place on, brightness, levels, blur
  mat4 uKeyLightMatrix; // world -> key-light clip space (fixed light volume)
  vec4 uShadowParams; // enabled, texel size (uv), light size (tan), volume diameter (m)
  mat4 uRimLightMatrix; // world -> rim-light clip space
  vec4 uRimShadowParams; // enabled, texel size (uv), unused, volume diameter (m)
  float uSkinLutCurvature; // curvature (1/mm) at the last LUT row
  vec4 uSkinRegions; // redness, periorbital, beard shadow, oiliness
  float uSkinLightness;
  vec3 uSkinMottleOffset; // per-seed offset of the template-space mottling
  vec4 uSkinDetail; // pores, blemishes, moles, veins
  vec4 uSkinDetail2; // age spots, dark circles, detail on, unused
  vec4 uSkinAge; // picture for light and for dark skin, age (0 to 2), strength
  vec4 uFrame; // color of the glasses, metal
  vec3 uFrameTips; // ends of metal temples
  vec4 uHat; // color, layer of its cloth
  float uHatRibbon; // brightness compared with the rest
  vec4 uLidCrease; // height (m), depth, inner height, hood
  vec4 uSkinMicroAge; // two layers of the finest relief, share of the second, gain
  vec4 uSkinPerson; // layer of the person's own pores, gain of those of the age, gain of the own ones, share of the scan
  vec4 uSkinScan; // side (1 or -1: mirrored), relief, tone, shine
  vec3 uRegionAnchors[8]; // template space: nose tip, alae R/L, lower lids R/L, mouth, chin, brow center
  vec2 uCollarPlane;
  vec4 uCollarTurn; // sine and cosine of its turn, place (x, z) of the axis
  vec3 uAgeAnchors[9];
  int uComponent;
  vec3 uSkin;
  vec3 uLip;
  vec3 uIris;
  vec3 uHair;
  vec3 uKitPrimary;
  vec3 uKitSecondary;
  vec4 uHairStyle; // hairline, back, fade, thickness
  vec4 uHairStyle2; // top, texture, pattern(0 plain,1 curly,2 braids,3 bun), visible
  vec4 uHairPart; // parting type (0 none, 1 side, 2 centre), x at z = 0 (m), dx/dz, painted root density
  vec4 uHairlineShape; // retreat at the temples, advance in the middle and height of the end of the sideburns (mm); half-width of a mohawk (m), or 0
  float uBareCrown; // radius (m) of the part of the crown without hair
  float uHairlineSoftness; // width scale of the painted hairline transition (1 = default)
  vec3 uBeardRoot; // beard root colour (linear)
  vec3 uBrowRoot; // brow root colour (linear)
  vec4 uFacialUnderlay; // beard root tint, stubble follicle darkening, brow root tint, unused
  vec2 uTake; // rounding of the coverage (-1: one take), shift of the noise
  vec4 uFlags; // freckles, scar, ageShading, dip of the upper lip
  vec4 uWrinkles; // depth of the folds of forehead, brows, eyes and cheeks
  vec4 uWrinklesAge; // those of old skin: around the lips, on the cheeks, under the eyes, chin and forehead
  vec4 uSkinOwn; // place of the finest relief (2), of the scan (2)
  vec4 uStrip; // pattern of the shirt, sleeves, meters for each unit, 1 if any of this is used
  vec3 uKitHem; // stripe of the shorts
  vec3 uKitRings; // rings of the socks
  vec4 uNumber; // tens (-1: none), ones, half the way between them, on
  vec4 uNumberInk; // color, 1 on a patch
  vec3 uNumberPatch;
  vec3 uNumberSize; // height (m) on the back, the chest and the shorts
  vec4 uCrest; // outline (from 1), parts, symbol, half the side of its square (m)
  vec3 uCrestColors[2];
  vec3 uCrestInk;
  vec4 uArmband; // color, on
  vec4 uScar[2]; // ends; half its width (m), 0 for none
  vec4 uTattoos; // on the right arm, the left one, a leg and the neck
  vec4 uTattooPlaces; // way around and along the arms: right, left
  vec4 uGarment; // color of a top in the street, its pattern
  vec4 uGarmentTrim; // color of that pattern, and what a uniform has on it
  vec4 uShoulders; // way (m) down from the neckline to the top of the shoulders, 7 cm beside the middle, and more by the meter; how far they are in front
  vec4 uWorn; // colored ink, vitiligo (1 to 3), dark lenses, a number of the player
};
