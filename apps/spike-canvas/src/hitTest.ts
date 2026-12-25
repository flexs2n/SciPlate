import type { MembraneNode, PointMm, SceneState, TransmembraneProtein } from './types';

export interface ControlPointHit {
  membraneId: string;
  segmentIndex: number;
  pointIndex: number;
}

export function findControlPointHit(
  scene: SceneState,
  pointer: PointMm,
  radiusMm: number
): ControlPointHit | null {
  const radiusSq = radiusMm * radiusMm;
  for (const membrane of scene.membranes) {
    for (let s = 0; s < membrane.path.segments.length; s++) {
      const seg = membrane.path.segments[s];
      const pts: PointMm[] = [seg.p0, seg.p1, seg.p2, seg.p3];
      for (let p = 0; p < pts.length; p++) {
        const dx = pointer.x - pts[p].x;
        const dy = pointer.y - pts[p].y;
        if (dx * dx + dy * dy <= radiusSq) {
          return { membraneId: membrane.id, segmentIndex: s, pointIndex: p };
        }
      }
    }
  }
  return null;
}

export function findProteinHit(
  proteins: TransmembraneProtein[],
  pointer: PointMm
): TransmembraneProtein | null {
  for (let i = proteins.length - 1; i >= 0; i--) {
    const protein = proteins[i];
    const dx = pointer.x - protein.position.x;
    const dy = pointer.y - protein.position.y;
    const cos = Math.cos(-protein.rotation_rad);
    const sin = Math.sin(-protein.rotation_rad);
    const lx = dx * cos - dy * sin;
    const ly = dx * sin + dy * cos;
    if (
      Math.abs(lx) <= protein.width_mm * 0.58 &&
      Math.abs(ly) <= protein.height_mm * 0.58
    ) {
      return protein;
    }
  }
  return null;
}

export function findNearestMembraneId(
  membranes: MembraneNode[],
  pointer: PointMm,
  maxDistanceMm: number
): string | null {
  let bestId: string | null = null;
  let bestDistSq = maxDistanceMm * maxDistanceMm;

  for (const membrane of membranes) {
    for (const seg of membrane.path.segments) {
      for (let step = 0; step <= 24; step++) {
        const t = step / 24;
        const pt = evalCubic(seg.p0, seg.p1, seg.p2, seg.p3, t);
        const dx = pointer.x - pt.x;
        const dy = pointer.y - pt.y;
        const distSq = dx * dx + dy * dy;
        if (distSq < bestDistSq) {
          bestDistSq = distSq;
          bestId = membrane.id;
        }
      }
    }
  }
  return bestId;
}

function evalCubic(
  p0: PointMm,
  p1: PointMm,
  p2: PointMm,
  p3: PointMm,
  t: number
): PointMm {
  const mt = 1 - t;
  const mt2 = mt * mt;
  const t2 = t * t;
  return {
    x: mt2 * mt * p0.x + 3 * mt2 * t * p1.x + 3 * mt * t2 * p2.x + t2 * t * p3.x,
    y: mt2 * mt * p0.y + 3 * mt2 * t * p1.y + 3 * mt * t2 * p2.y + t2 * t * p3.y,
  };
}
