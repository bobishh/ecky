import type { ParameterDragHandle } from './tauri/contracts';

export type Vec3 = [number, number, number];

function dot(a: Vec3, b: Vec3): number {
  return a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
}

function sub(a: Vec3, b: Vec3): Vec3 {
  return [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
}

function length(v: Vec3): number {
  return Math.hypot(v[0], v[1], v[2]);
}

export function normalizeAxis(axis: Vec3): Vec3 | null {
  const len = length(axis);
  if (!Number.isFinite(len) || len < 1e-9) return null;
  return [axis[0] / len, axis[1] / len, axis[2] / len];
}

/**
 * Closest scalar parameter `t` along the 3D axis line `L(t) = axisOrigin + t * axisDir`
 * to a pointer ray `R(s) = rayOrigin + s * rayDir` (for `s >= 0`).
 * Returns `null` when the ray is nearly parallel to the drag axis.
 */
export function projectRayOntoAxis(
  rayOrigin: Vec3,
  rayDir: Vec3,
  axisOrigin: Vec3,
  axisDir: Vec3,
): number | null {
  const u = normalizeAxis(axisDir);
  const v = normalizeAxis(rayDir);
  if (!u || !v) return null;

  const w0 = sub(axisOrigin, rayOrigin);
  const b = dot(u, v);
  const denom = 1 - b * b;
  if (denom < 1e-4) return null;

  const d = dot(u, w0);
  const e = dot(v, w0);
  const t = (b * e - d) / denom;
  return Number.isFinite(t) ? t : null;
}

/**
 * Computes the next snapped & clamped parameter value from a 3D axis drag delta (mm).
 */
export function computeDraggedParameterValue(
  handle: Pick<ParameterDragHandle, 'valuePerMm' | 'min' | 'max' | 'step'>,
  startValue: number,
  deltaMm: number,
): number {
  const raw = startValue + deltaMm * handle.valuePerMm;
  const step = handle.step && handle.step > 0 ? handle.step : 0.1;
  const snapped = Math.round(raw / step) * step;
  const min = handle.min ?? Number.NEGATIVE_INFINITY;
  const max = handle.max ?? Number.POSITIVE_INFINITY;
  const clamped = Math.max(min, Math.min(max, snapped));
  // Strip floating-point dust (e.g. 7.1000000000000005 -> 7.1)
  return Number(clamped.toFixed(6));
}

export function selectVisibleDragHandles(
  handles: ParameterDragHandle[],
  selectedPartId: string | null,
  partCount: number,
  hiddenPartIds: string[] = [],
  isolatedPartId: string | null = null,
): ParameterDragHandle[] {
  if (!handles.length) return [];
  const hiddenSet = new Set(hiddenPartIds);
  const effectivePartId =
    selectedPartId ?? (partCount === 1 ? handles[0]?.partId ?? null : null);
  if (!effectivePartId) return [];
  if (hiddenSet.has(effectivePartId)) return [];
  if (isolatedPartId && effectivePartId !== isolatedPartId) return [];
  return handles.filter((handle) => handle.partId === effectivePartId);
}
