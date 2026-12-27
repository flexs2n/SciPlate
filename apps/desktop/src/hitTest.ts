import type {
  Artboard,
  BiofigDocument,
  CanvasFrame,
  NodeGroup,
  PointMm,
  RectMm,
  SnapGuide,
  TableNode,
} from './types';

export interface TableCellHit {
  nodeId: string;
  row: number;
  col: number;
  rectMm: RectMm;
  text: string;
}

export function hitTestTableCell(node: TableNode, point: PointMm): TableCellHit | null {
  let y = node.position.y;
  for (let r = 0; r < node.row_heights_mm.length; r++) {
    const rh = node.row_heights_mm[r];
    let x = node.position.x;
    for (let c = 0; c < node.col_widths_mm.length; c++) {
      const cw = node.col_widths_mm[c];
      if (point.x >= x && point.x <= x + cw && point.y >= y && point.y <= y + rh) {
        const existing = node.cells.find(
          (cell) =>
            r >= cell.row &&
            r < cell.row + Math.max(1, cell.row_span) &&
            c >= cell.col &&
            c < cell.col + Math.max(1, cell.col_span)
        );
        return {
          nodeId: node.id,
          row: existing ? existing.row : r,
          col: existing ? existing.col : c,
          rectMm: { x, y, width: cw, height: rh },
          text: existing?.text ?? '',
        };
      }
      x += cw;
    }
    y += rh;
  }
  return null;
}

export function expandGroupSelection(doc: BiofigDocument, ids: string[]): string[] {
  const groups = doc.groups ?? [];
  const expanded = new Set<string>();
  for (const id of ids) {
    const group = groups.find((g) => g.node_ids.includes(id));
    if (group) {
      for (const member of group.node_ids) {
        expanded.add(member);
      }
    } else {
      expanded.add(id);
    }
  }
  return Array.from(expanded);
}

export function findGroupForSelection(doc: BiofigDocument, ids: string[]): NodeGroup | null {
  if (ids.length === 0) {
    return null;
  }
  const groups = doc.groups ?? [];
  const firstGroup = groups.find((g) => g.node_ids.includes(ids[0]));
  if (!firstGroup) {
    return null;
  }
  const allInGroup = ids.every((id) => firstGroup.node_ids.includes(id));
  return allInGroup ? firstGroup : null;
}

export function computeSmartSnap(
  doc: BiofigDocument,
  initialBounds: Record<string, RectMm>,
  movingIds: string[],
  rawDx: number,
  rawDy: number,
  artboard: Artboard | undefined,
  visibleNodeIds: Set<string>,
  thresholdMm = 2.0
): { dx: number; dy: number; guides: SnapGuide[] } {
  const movingSet = new Set(movingIds);
  let minX = Infinity;
  let minY = Infinity;
  let maxX = -Infinity;
  let maxY = -Infinity;
  for (const id of movingIds) {
    const b = initialBounds[id];
    if (!b) {
      continue;
    }
    minX = Math.min(minX, b.x + rawDx);
    minY = Math.min(minY, b.y + rawDy);
    maxX = Math.max(maxX, b.x + b.width + rawDx);
    maxY = Math.max(maxY, b.y + b.height + rawDy);
  }
  if (!Number.isFinite(minX)) {
    return { dx: rawDx, dy: rawDy, guides: [] };
  }

  const mLeft = minX;
  const mCx = (minX + maxX) * 0.5;
  const mRight = maxX;
  const mTop = minY;
  const mCy = (minY + maxY) * 0.5;
  const mBottom = maxY;

  const xTargets: Array<{ pos: number; startY: number; endY: number }> = [];
  const yTargets: Array<{ pos: number; startX: number; endX: number }> = [];

  if (artboard) {
    xTargets.push({ pos: artboard.width_mm * 0.5, startY: 0, endY: artboard.height_mm });
    yTargets.push({ pos: artboard.height_mm * 0.5, startX: 0, endX: artboard.width_mm });
  }

  for (const node of doc.nodes) {
    if (movingSet.has(node.id) || node.node_type === 'connector') {
      continue;
    }
    if (visibleNodeIds.size > 0 && !visibleNodeIds.has(node.id)) {
      continue;
    }
    const b = initialBounds[node.id];
    if (!b) {
      continue;
    }
    xTargets.push(
      { pos: b.x, startY: b.y, endY: b.y + b.height },
      { pos: b.x + b.width * 0.5, startY: b.y, endY: b.y + b.height },
      { pos: b.x + b.width, startY: b.y, endY: b.y + b.height }
    );
    yTargets.push(
      { pos: b.y, startX: b.x, endX: b.x + b.width },
      { pos: b.y + b.height * 0.5, startX: b.x, endX: b.x + b.width },
      { pos: b.y + b.height, startX: b.x, endX: b.x + b.width }
    );
  }

  let bestSnapX = 0;
  let bestAbsX = thresholdMm + 1e-6;
  let bestGuideX: SnapGuide | null = null;
  for (const mX of [mLeft, mCx, mRight]) {
    for (const target of xTargets) {
      const diff = target.pos - mX;
      const absDiff = Math.abs(diff);
      if (absDiff < bestAbsX) {
        bestAbsX = absDiff;
        bestSnapX = diff;
        bestGuideX = {
          orientation: 'vertical',
          positionMm: target.pos,
          startMm: Math.min(mTop, target.startY) - 4,
          endMm: Math.max(mBottom, target.endY) + 4,
        };
      }
    }
  }

  let bestSnapY = 0;
  let bestAbsY = thresholdMm + 1e-6;
  let bestGuideY: SnapGuide | null = null;
  for (const mY of [mTop, mCy, mBottom]) {
    for (const target of yTargets) {
      const diff = target.pos - mY;
      const absDiff = Math.abs(diff);
      if (absDiff < bestAbsY) {
        bestAbsY = absDiff;
        bestSnapY = diff;
        bestGuideY = {
          orientation: 'horizontal',
          positionMm: target.pos,
          startMm: Math.min(mLeft, target.startX) - 4,
          endMm: Math.max(mRight, target.endX) + 4,
        };
      }
    }
  }

  const guides: SnapGuide[] = [];
  if (bestGuideX) {
    guides.push(bestGuideX);
  }
  if (bestGuideY) {
    guides.push(bestGuideY);
  }
  return {
    dx: rawDx + bestSnapX,
    dy: rawDy + bestSnapY,
    guides,
  };
}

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
  radiusMm: number,
  selectedIds?: string[]
): ControlHandleHit | null {
  const r2 = radiusMm * radiusMm;
  const sel = new Set(selectedIds ?? []);
  for (const node of doc.nodes) {
    const isMembrane = node.node_type === 'membrane';
    const isEditablePath =
      (node.node_type === 'vector_path' || node.node_type === 'curved_text') && sel.has(node.id);
    if (!isMembrane && !isEditablePath) {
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
