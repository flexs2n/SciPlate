import type { BiofigDocument, CanvasFrame, PointMm, RectMm } from './types';

export interface ControlHandleHit {
  membraneId: string;
  segmentIndex: number;
  pointIndex: number;
}

export type TransformHandleKind = 'nw' | 'ne' | 'se' | 'sw' | 'rotate';

export interface TransformHandleHit {
  nodeId: string;
  kind: TransformHandleKind;
  box: RectMm;
}

export const ROTATE_HANDLE_OFFSET_MM = 6.5;

export function hitTestTransformHandle(
  frame: CanvasFrame,
  selectedIds: string[],
  point: PointMm,
  radiusMm: number
): TransformHandleHit | null {
  if (selectedIds.length !== 1) {
    return null;
  }
  const nodeId = selectedIds[0];
  const box = frame.bounds[nodeId];
  if (!box) {
    return null;
  }
  const r2 = radiusMm * radiusMm;
  const handles: Array<{ kind: TransformHandleKind; x: number; y: number }> = [
    { kind: 'rotate', x: box.x + box.width * 0.5, y: box.y - ROTATE_HANDLE_OFFSET_MM },
    { kind: 'nw', x: box.x, y: box.y },
    { kind: 'ne', x: box.x + box.width, y: box.y },
    { kind: 'se', x: box.x + box.width, y: box.y + box.height },
    { kind: 'sw', x: box.x, y: box.y + box.height },
  ];
  for (const h of handles) {
    const dx = point.x - h.x;
    const dy = point.y - h.y;
    if (dx * dx + dy * dy <= r2) {
      return { nodeId, kind: h.kind, box };
    }
  }
  return null;
}

export function hitTestMarquee(
  doc: BiofigDocument,
  frame: CanvasFrame,
  marquee: RectMm,
  visibleNodeIds?: Set<string>
): string[] {
  const hits: string[] = [];
  const mx1 = marquee.x;
  const my1 = marquee.y;
  const mx2 = marquee.x + marquee.width;
  const my2 = marquee.y + marquee.height;

  for (const node of doc.nodes) {
    if (node.node_type === 'connector') {
      continue;
    }
    if (visibleNodeIds && visibleNodeIds.size > 0 && !visibleNodeIds.has(node.id)) {
      continue;
    }
    const rect = frame.bounds[node.id];
    if (!rect) {
      continue;
    }
    const intersects =
      rect.x <= mx2 &&
      rect.x + rect.width >= mx1 &&
      rect.y <= my2 &&
      rect.y + rect.height >= my1;
    if (intersects) {
      hits.push(node.id);
    }
  }
  return hits;
}

export function hitTestControlHandle(
  doc: BiofigDocument,
  point: PointMm,
  radiusMm: number
): ControlHandleHit | null {
  const r2 = radiusMm * radiusMm;
  for (const node of doc.nodes) {
    if (node.node_type !== 'membrane') {
      continue;
    }
    for (let s = 0; s < node.path.segments.length; s++) {
      const seg = node.path.segments[s];
      const pts = [seg.p0, seg.p1, seg.p2, seg.p3];
      for (let p = 0; p < pts.length; p++) {
        const dx = point.x - pts[p].x;
        const dy = point.y - pts[p].y;
        if (dx * dx + dy * dy <= r2) {
          return { membraneId: node.id, segmentIndex: s, pointIndex: p };
        }
      }
    }
  }
  return null;
}

export function hitTestNode(
  doc: BiofigDocument,
  frame: CanvasFrame,
  point: PointMm,
  visibleNodeIds?: Set<string>
): string | null {
  for (let i = doc.nodes.length - 1; i >= 0; i--) {
    const node = doc.nodes[i];
    if (node.node_type === 'membrane' || node.node_type === 'connector') {
      continue;
    }
    if (visibleNodeIds && visibleNodeIds.size > 0 && !visibleNodeIds.has(node.id)) {
      continue;
    }
    const rect = frame.bounds[node.id];
    if (
      rect &&
      point.x >= rect.x &&
      point.x <= rect.x + rect.width &&
      point.y >= rect.y &&
      point.y <= rect.y + rect.height
    ) {
      return node.id;
    }
  }
  return null;
}

export function findNearestMembrane(
  doc: BiofigDocument,
  point: PointMm,
  maxDistanceMm: number
): string | null {
  let bestId: string | null = null;
  let bestSq = maxDistanceMm * maxDistanceMm;

  for (const node of doc.nodes) {
    if (node.node_type !== 'membrane') {
      continue;
    }
    for (const seg of node.path.segments) {
      for (let i = 0; i <= 24; i++) {
        const t = i / 24;
        const mt = 1 - t;
        const x =
          mt * mt * mt * seg.p0.x +
          3 * mt * mt * t * seg.p1.x +
          3 * mt * t * t * seg.p2.x +
          t * t * t * seg.p3.x;
        const y =
          mt * mt * mt * seg.p0.y +
          3 * mt * mt * t * seg.p1.y +
          3 * mt * t * t * seg.p2.y +
          t * t * t * seg.p3.y;
        const dx = point.x - x;
        const dy = point.y - y;
        const d2 = dx * dx + dy * dy;
        if (d2 < bestSq) {
          bestSq = d2;
          bestId = node.id;
        }
      }
    }
  }

  return bestId;
}
