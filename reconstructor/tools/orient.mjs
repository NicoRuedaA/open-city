// Gemelo Node de src/world/orient.ts: la convención ÚNICA de orientación (docs/research/21-convenciones-orientacion.md).
//   x = este, z = sur; yaw en radianes con frente = (sin yaw, cos yaw) (rotation.y de three, frente del modelo = +Z local);
//   rumbo de brújula (grados, norte = 0, horario) → yaw = π − rumbo; ángulo matemático atan2(dz, dx) → yaw = π/2 − a.
export const yawFromDir = (dx, dz) => Math.atan2(dx, dz);
export const dirFromYaw = (yaw) => [Math.sin(yaw), Math.cos(yaw)];
export const rightFromYaw = (yaw) => [Math.cos(yaw), -Math.sin(yaw)];
export const wrapAngle = (a) => Math.atan2(Math.sin(a), Math.cos(a));
export const yawFromCompass = (deg) => wrapAngle(Math.PI - (deg * Math.PI) / 180);
export const compassFromYaw = (yaw) => (((180 - (yaw * 180) / Math.PI) % 360) + 360) % 360;
export const yawFromMathAngle = (a) => wrapAngle(Math.PI / 2 - a);
export const mathAngleFromYaw = (yaw) => wrapAngle(Math.PI / 2 - yaw);
/** Eje (sin sentido) de una polilínea: yaw de su dirección principal (de extremo a extremo; si es casi cerrada, el tramo más largo). */
export function axisYawOf(pts) {
  if (pts.length < 2) return null;
  const a = pts[0], b = pts[pts.length - 1];
  let dx = b[0] - a[0], dz = b[1] - a[1];
  if (Math.hypot(dx, dz) < 0.5) {
    let best = 0;
    for (let i = 1; i < pts.length; i++) { const ex = pts[i][0] - pts[i - 1][0], ez = pts[i][1] - pts[i - 1][1], L = Math.hypot(ex, ez); if (L > best) { best = L; dx = ex; dz = ez; } }
    if (best < 0.3) return null;
  }
  return yawFromDir(dx, dz);
}
