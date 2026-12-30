import {
  MM_PER_PT,
  PX_PER_MM,
  type AntibodyNode,
  type BiofigDocument,
  type CanvasFrame,
  type ConnectorNode,
  type CurvedTextNode,
  type ExplodedBrushNode,
  type IconNode,
  type ImageNode,
  type MembraneNode,
  type Mol3dNode,
  type ParametricBrushNode,
  type PlotNode,
  type PointMm,
  type ProteinNode,
  type RectMm,
  type RichTextNode,
  type ShapeNode,
  type SnapGuide,
  type StudioTool,
  type TableNode,
  type VectorPathNode,
} from './types';
import { ROTATE_HANDLE_OFFSET_MM } from './hitTest';

export interface ConnectorDraftOverlay {
  sourceId: string;
  from: PointMm;
  to: PointMm;
  targetId: string | null;
}

export interface StudioRenderOptions {
  artboardId: string;
  zoom: number;
  panMm?: PointMm;
  selectedIds: Set<string>;
  showHandles: boolean;
  tool: StudioTool;
  hoverMm: PointMm | null;
  iconImages: Map<string, HTMLImageElement>;
  posterSections?: Record<string, { x: number; y: number; width: number; height: number }>;
  marqueeRect?: RectMm | null;
  freehandPoints?: PointMm[] | null;
  penVertices?: PointMm[] | null;
  connectorDraft?: ConnectorDraftOverlay | null;
  snapGuides?: SnapGuide[] | null;
  reviewMode?: boolean;
  activeCommentId?: string | null;
}

const RULER_SIZE_PX = 20;

export function renderStudioDocument(
  ctx: CanvasRenderingContext2D,
  widthPx: number,
  heightPx: number,
  doc: BiofigDocument,
  frame: CanvasFrame,
  options: StudioRenderOptions
): void {
  const boardIndex = Math.max(
    0,
    doc.artboards.findIndex((b) => b.id === options.artboardId)
  );
  const board = doc.artboards[boardIndex] ?? doc.artboards[0];
  if (!board) {
    return;
  }

  ctx.save();
  ctx.fillStyle = '#ECEFF4';
  ctx.fillRect(0, 0, widthPx, heightPx);

  const { scale, offsetX, offsetY } = getViewportTransform(
    widthPx,
    heightPx,
    doc,
    options.artboardId,
    options.zoom,
    options.panMm
  );
  const boardW = board.width_mm * scale;
  const boardH = board.height_mm * scale;

  ctx.save();
  ctx.translate(offsetX, offsetY);
  ctx.shadowColor = 'rgba(15, 23, 42, 0.12)';
  ctx.shadowBlur = 20;
  ctx.shadowOffsetY = 4;
  ctx.fillStyle = board.background_color;
  ctx.fillRect(0, 0, boardW, boardH);
  ctx.shadowBlur = 0;
  ctx.shadowOffsetY = 0;
  ctx.strokeStyle = '#CBD5E1';
  ctx.lineWidth = 1;
  ctx.strokeRect(0, 0, boardW, boardH);

  ctx.save();
  ctx.beginPath();
  ctx.rect(0, 0, boardW, boardH);
  ctx.clip();

  if (board.width_mm <= 400) {
    drawArtboardGrid(ctx, board.width_mm, board.height_mm, scale);
  }

  ctx.scale(scale, scale);

  if (board.poster_layout && options.posterSections) {
    const layout = board.poster_layout;
    ctx.fillStyle = '#1D3557';
    ctx.beginPath();
    ctx.roundRect(
      layout.margin_mm,
      layout.margin_mm,
      board.width_mm - layout.margin_mm * 2,
      layout.header_height_mm,
      12
    );
    ctx.fill();

    for (const sec of layout.sections) {
      const rect = options.posterSections[sec.id];
      if (!rect) {
        continue;
      }
      ctx.fillStyle = '#FFFFFF';
      ctx.strokeStyle = '#CBD5E1';
      ctx.lineWidth = 1.4;
      ctx.beginPath();
      ctx.roundRect(rect.x, rect.y, rect.width, rect.height, 10);
      ctx.fill();
      ctx.stroke();

      ctx.fillStyle = sec.accent_color;
      ctx.beginPath();
      ctx.roundRect(rect.x, rect.y, rect.width, 28, 8);
      ctx.fill();

      ctx.font = '700 13px "Liberation Sans", sans-serif';
      ctx.textAlign = 'left';
      ctx.fillStyle = '#FFFFFF';
      ctx.fillText(sec.title, rect.x + 14, rect.y + 19);
    }
  }

  const visibleIds = new Set(board.node_ids);
  const nodesToDraw =
    visibleIds.size > 0
      ? doc.nodes.filter((n) => visibleIds.has(n.id))
      : doc.nodes;

  for (const node of nodesToDraw) {
    switch (node.node_type) {
      case 'membrane':
        drawMembrane(ctx, node, frame);
        break;
      case 'parametric_brush':
        drawParametricBrush(ctx, node, frame);
        break;
      case 'exploded_brush':
        drawExplodedBrush(ctx, node);
        break;
      case 'shape':
        drawShape(ctx, node);
        break;
      case 'icon':
        drawIcon(ctx, node, options.iconImages);
        break;
      case 'mol3d':
        drawMol3d(ctx, node, options.iconImages);
        break;
      case 'plot':
        drawPlot(ctx, node, options.iconImages);
        break;
      case 'image':
        drawImageNode(ctx, node, options.iconImages);
        break;
      case 'vector_path':
        drawVectorPath(ctx, node);
        break;
      case 'protein':
        drawProtein(ctx, node);
        break;
      case 'antibody':
        drawAntibody(ctx, node, frame);
        break;
      case 'connector':
        drawConnector(ctx, node, frame);
        break;
      case 'rich_text':
        drawRichText(ctx, node);
        break;
      case 'curved_text':
        drawCurvedText(ctx, node, frame);
        break;
      case 'table':
        drawTable(ctx, node);
        break;
    }

    if (options.selectedIds.has(node.id)) {
      const rect = frame.bounds[node.id];
      if (rect) {
        ctx.save();
        ctx.strokeStyle = '#1A73E8';
        ctx.lineWidth = 0.42;
        ctx.setLineDash([1.4, 0.9]);
        ctx.strokeRect(rect.x - 0.8, rect.y - 0.8, rect.width + 1.6, rect.height + 1.6);
        ctx.setLineDash([]);
        if (options.selectedIds.size === 1) {
          drawTransformGizmo(ctx, rect);
        }
        ctx.restore();
      }
    }
  }

  if (options.snapGuides && options.snapGuides.length > 0) {
    ctx.save();
    ctx.strokeStyle = '#EC4899';
    ctx.lineWidth = 0.35;
    ctx.setLineDash([1.6, 1.0]);
    for (const guide of options.snapGuides) {
      ctx.beginPath();
      if (guide.orientation === 'vertical') {
        ctx.moveTo(guide.positionMm, guide.startMm);
        ctx.lineTo(guide.positionMm, guide.endMm);
      } else {
        ctx.moveTo(guide.startMm, guide.positionMm);
        ctx.lineTo(guide.endMm, guide.positionMm);
      }
      ctx.stroke();
    }
    ctx.restore();
  }

  if (doc.groups && doc.groups.length > 0) {
    for (const group of doc.groups) {
      if (!group.node_ids.some((id) => options.selectedIds.has(id))) {
        continue;
      }
      let gx1 = Infinity;
      let gy1 = Infinity;
      let gx2 = -Infinity;
      let gy2 = -Infinity;
      for (const id of group.node_ids) {
        const b = frame.bounds[id];
        if (!b) {
          continue;
        }
        gx1 = Math.min(gx1, b.x);
        gy1 = Math.min(gy1, b.y);
        gx2 = Math.max(gx2, b.x + b.width);
        gy2 = Math.max(gy2, b.y + b.height);
      }
      if (Number.isFinite(gx1)) {
        ctx.save();
        ctx.strokeStyle = '#14B8A6';
        ctx.lineWidth = 0.45;
        ctx.setLineDash([2.2, 1.2]);
        ctx.strokeRect(gx1 - 2.0, gy1 - 2.0, gx2 - gx1 + 4.0, gy2 - gy1 + 4.0);
        ctx.restore();
      }
    }
  }

  if (options.marqueeRect) {
    const m = options.marqueeRect;
    ctx.save();
    ctx.fillStyle = 'rgba(14, 165, 233, 0.14)';
    ctx.strokeStyle = '#0284C7';
    ctx.lineWidth = 0.45;
    ctx.setLineDash([1.6, 1.0]);
    ctx.fillRect(m.x, m.y, m.width, m.height);
    ctx.strokeRect(m.x, m.y, m.width, m.height);
    ctx.restore();
  }

  if (options.freehandPoints && options.freehandPoints.length >= 2) {
    ctx.save();
    ctx.strokeStyle = '#0EA5E9';
    ctx.lineWidth = 0.65;
    ctx.setLineDash([1.5, 1.0]);
    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';
    ctx.beginPath();
    ctx.moveTo(options.freehandPoints[0].x, options.freehandPoints[0].y);
    for (let i = 1; i < options.freehandPoints.length; i++) {
      ctx.lineTo(options.freehandPoints[i].x, options.freehandPoints[i].y);
    }
    ctx.stroke();
    ctx.restore();
  }

  if (options.penVertices && options.penVertices.length >= 1) {
    ctx.save();
    ctx.strokeStyle = '#0EA5E9';
    ctx.lineWidth = 0.5;
    ctx.setLineDash([1.4, 0.9]);
    ctx.beginPath();
    ctx.moveTo(options.penVertices[0].x, options.penVertices[0].y);
    for (let i = 1; i < options.penVertices.length; i++) {
      ctx.lineTo(options.penVertices[i].x, options.penVertices[i].y);
    }
    if (options.hoverMm) {
      ctx.lineTo(options.hoverMm.x, options.hoverMm.y);
    }
    ctx.stroke();
    ctx.setLineDash([]);
    for (const pt of options.penVertices) {
      drawHandle(ctx, pt, '#0EA5E9', '#FFFFFF', 1.2);
    }
    ctx.restore();
  }

  if (options.connectorDraft) {
    const d = options.connectorDraft;
    ctx.save();
    ctx.strokeStyle = d.targetId ? '#10B981' : '#0EA5E9';
    ctx.lineWidth = 0.65;
    ctx.setLineDash([1.8, 1.2]);
    ctx.beginPath();
    ctx.moveTo(d.from.x, d.from.y);
    ctx.lineTo(d.to.x, d.to.y);
    ctx.stroke();
    ctx.setLineDash([]);
    if (d.targetId && frame.bounds[d.targetId]) {
      const tb = frame.bounds[d.targetId];
      ctx.strokeStyle = '#10B981';
      ctx.lineWidth = 0.7;
      ctx.strokeRect(tb.x - 1.2, tb.y - 1.2, tb.width + 2.4, tb.height + 2.4);
    }
    ctx.restore();
  }

  if (doc.slide_master && doc.document_mode === 'slides') {
    const m = doc.slide_master;
    ctx.font = '500 3.2px "Liberation Sans", sans-serif';
    ctx.fillStyle = '#64748B';
    ctx.textAlign = 'left';
    if (m.header_text) {
      ctx.fillText(m.header_text, 10, 8);
    }
    if (m.footer_text) {
      ctx.fillText(m.footer_text, 10, board.height_mm - 5);
    }
    if (m.show_slide_numbers) {
      ctx.textAlign = 'right';
      ctx.fillText(
        `${boardIndex + 1} / ${doc.artboards.length}`,
        board.width_mm - 10,
        board.height_mm - 5
      );
    }
  }

  if (options.showHandles) {
    for (const node of nodesToDraw) {
      if (node.node_type === 'membrane') {
        drawPathHandles(ctx, node.path.segments);
      } else if (
        (node.node_type === 'vector_path' || node.node_type === 'curved_text') &&
        options.selectedIds.has(node.id)
      ) {
        drawPathHandles(ctx, node.path.segments);
      }
    }
  }

  if (options.tool === 'scissors' && options.hoverMm) {
    drawReticle(ctx, options.hoverMm, '#DC2626', 2.6);
  } else if (options.tool === 'eraser' && options.hoverMm) {
    drawReticle(ctx, options.hoverMm, '#F59E0B', 2.2);
  }

  if (options.reviewMode && doc.review_comments && doc.review_comments.length > 0) {
    const boardComments = doc.review_comments.filter((c) => c.artboard_id === board.id);
    boardComments.forEach((comment, idx) => {
      const isActive = options.activeCommentId === comment.id;
      const r = isActive ? 3.4 : 2.9;
      ctx.save();
      ctx.beginPath();
      ctx.arc(comment.position.x, comment.position.y, r, 0, Math.PI * 2);
      ctx.fillStyle = comment.resolved ? '#94A3B8' : '#1A73E8';
      ctx.fill();
      ctx.strokeStyle = isActive ? '#0F172A' : '#FFFFFF';
      ctx.lineWidth = isActive ? 0.7 : 0.55;
      ctx.stroke();

      ctx.font = '700 2.5px "Inter", sans-serif';
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.fillStyle = '#FFFFFF';
      ctx.fillText(comment.resolved ? '✓' : String(idx + 1), comment.position.x, comment.position.y + 0.1);
      ctx.restore();
    });
  }

  ctx.restore();
  ctx.restore();
  drawStudioRulers(ctx, widthPx, heightPx, offsetX, offsetY, scale, options.hoverMm);
  ctx.restore();
}

function drawStudioRulers(
  ctx: CanvasRenderingContext2D,
  widthPx: number,
  heightPx: number,
  offsetX: number,
  offsetY: number,
  scale: number,
  hoverMm: PointMm | null
): void {
  const r = RULER_SIZE_PX;
  ctx.save();
  ctx.fillStyle = '#F7F8FA';
  ctx.fillRect(0, 0, widthPx, r);
  ctx.fillRect(0, 0, r, heightPx);

  ctx.strokeStyle = '#E2E7EF';
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.moveTo(0, r + 0.5);
  ctx.lineTo(widthPx, r + 0.5);
  ctx.moveTo(r + 0.5, 0);
  ctx.lineTo(r + 0.5, heightPx);
  ctx.stroke();

  const majorStepMm = scale * 10 >= 44 ? 10 : scale * 20 >= 40 ? 20 : scale * 50 >= 38 ? 50 : 100;
  const minorStepMm = majorStepMm / 2;

  ctx.font = '500 9px "Inter", -apple-system, sans-serif';
  ctx.fillStyle = '#64748B';
  ctx.strokeStyle = '#CBD5E1';

  const startXMm = Math.floor((r - offsetX) / scale / minorStepMm) * minorStepMm;
  const endXMm = Math.ceil((widthPx - offsetX) / scale / minorStepMm) * minorStepMm;
  ctx.textAlign = 'left';
  for (let mm = startXMm; mm <= endXMm; mm += minorStepMm) {
    const px = offsetX + mm * scale;
    if (px < r || px > widthPx) {
      continue;
    }
    const isMajor = Math.abs(mm % majorStepMm) < 1e-6;
    ctx.beginPath();
    ctx.moveTo(px + 0.5, isMajor ? 5 : 13);
    ctx.lineTo(px + 0.5, r);
    ctx.stroke();
    if (isMajor) {
      ctx.fillText(String(Math.round(mm)), px + 2.5, 11);
    }
  }

  const startYMm = Math.floor((r - offsetY) / scale / minorStepMm) * minorStepMm;
  const endYMm = Math.ceil((heightPx - offsetY) / scale / minorStepMm) * minorStepMm;
  for (let mm = startYMm; mm <= endYMm; mm += minorStepMm) {
    const py = offsetY + mm * scale;
    if (py < r || py > heightPx) {
      continue;
    }
    const isMajor = Math.abs(mm % majorStepMm) < 1e-6;
    ctx.beginPath();
    ctx.moveTo(isMajor ? 5 : 13, py + 0.5);
    ctx.lineTo(r, py + 0.5);
    ctx.stroke();
    if (isMajor) {
      ctx.save();
      ctx.translate(11, py + 2.5);
      ctx.rotate(-Math.PI * 0.5);
      ctx.textAlign = 'right';
      ctx.fillText(String(Math.round(mm)), 0, 0);
      ctx.restore();
    }
  }

  if (hoverMm) {
    const hx = offsetX + hoverMm.x * scale;
    const hy = offsetY + hoverMm.y * scale;
    ctx.strokeStyle = '#1A73E8';
    ctx.lineWidth = 1.25;
    if (hx >= r && hx <= widthPx) {
      ctx.beginPath();
      ctx.moveTo(hx, 0);
      ctx.lineTo(hx, r);
      ctx.stroke();
    }
    if (hy >= r && hy <= heightPx) {
      ctx.beginPath();
      ctx.moveTo(0, hy);
      ctx.lineTo(r, hy);
      ctx.stroke();
    }
  }

  ctx.fillStyle = '#F7F8FA';
  ctx.fillRect(0, 0, r, r);
  ctx.fillStyle = '#94A3B8';
  ctx.font = '600 8px "Inter", sans-serif';
  ctx.textAlign = 'center';
  ctx.fillText('mm', r * 0.5, 13);
  ctx.restore();
}

export function getViewportTransform(
  canvasWidthPx: number,
  canvasHeightPx: number,
  doc: BiofigDocument,
  artboardId: string,
  zoom: number,
  panMm: PointMm = { x: 0, y: 0 }
): { scale: number; offsetX: number; offsetY: number } {
  const board = doc.artboards.find((b) => b.id === artboardId) ?? doc.artboards[0];
  const innerW = Math.max(80, canvasWidthPx - RULER_SIZE_PX);
  const innerH = Math.max(80, canvasHeightPx - RULER_SIZE_PX);
  const fitScale = Math.min(
    (innerW - 44) / Math.max(1, (board?.width_mm ?? 180) * PX_PER_MM),
    (innerH - 44) / Math.max(1, (board?.height_mm ?? 120) * PX_PER_MM)
  );
  const effectiveZoom = (board?.width_mm ?? 180) > 400 ? Math.min(zoom, fitScale) : zoom;
  const scale = PX_PER_MM * effectiveZoom;
  const boardW = (board?.width_mm ?? 180) * scale;
  const boardH = (board?.height_mm ?? 120) * scale;
  const offsetX = RULER_SIZE_PX + Math.max(20, (innerW - boardW) * 0.5) + panMm.x * scale;
  const offsetY = RULER_SIZE_PX + Math.max(20, (innerH - boardH) * 0.5) + panMm.y * scale;
  return { scale, offsetX, offsetY };
}

export function clientToArtboardMm(
  clientX: number,
  clientY: number,
  canvasRect: DOMRect,
  doc: BiofigDocument,
  artboardId: string,
  zoom: number,
  panMm: PointMm = { x: 0, y: 0 }
): PointMm {
  const { scale, offsetX, offsetY } = getViewportTransform(
    canvasRect.width,
    canvasRect.height,
    doc,
    artboardId,
    zoom,
    panMm
  );
  return {
    x: (clientX - canvasRect.left - offsetX) / scale,
    y: (clientY - canvasRect.top - offsetY) / scale,
  };
}

export function artboardMmToCanvasPx(
  pt: PointMm,
  canvasWidthPx: number,
  canvasHeightPx: number,
  doc: BiofigDocument,
  artboardId: string,
  zoom: number,
  panMm: PointMm = { x: 0, y: 0 }
): { x: number; y: number; scale: number } {
  const { scale, offsetX, offsetY } = getViewportTransform(
    canvasWidthPx,
    canvasHeightPx,
    doc,
    artboardId,
    zoom,
    panMm
  );
  return {
    x: offsetX + pt.x * scale,
    y: offsetY + pt.y * scale,
    scale,
  };
}

function drawTransformGizmo(ctx: CanvasRenderingContext2D, rect: RectMm): void {
  const cx = rect.x + rect.width * 0.5;
  const rotY = rect.y - ROTATE_HANDLE_OFFSET_MM;

  ctx.beginPath();
  ctx.strokeStyle = '#1A73E8';
  ctx.lineWidth = 0.4;
  ctx.moveTo(cx, rect.y - 0.8);
  ctx.lineTo(cx, rotY);
  ctx.stroke();

  ctx.beginPath();
  ctx.arc(cx, rotY, 1.5, 0, Math.PI * 2);
  ctx.fillStyle = '#FFFFFF';
  ctx.fill();
  ctx.strokeStyle = '#1A73E8';
  ctx.lineWidth = 0.45;
  ctx.stroke();

  const corners: Array<[number, number]> = [
    [rect.x, rect.y],
    [rect.x + rect.width, rect.y],
    [rect.x + rect.width, rect.y + rect.height],
    [rect.x, rect.y + rect.height],
  ];
  for (const [x, y] of corners) {
    ctx.fillStyle = '#FFFFFF';
    ctx.strokeStyle = '#1A73E8';
    ctx.lineWidth = 0.45;
    ctx.fillRect(x - 1.3, y - 1.3, 2.6, 2.6);
    ctx.strokeRect(x - 1.3, y - 1.3, 2.6, 2.6);
  }
}

function drawArtboardGrid(
  ctx: CanvasRenderingContext2D,
  widthMm: number,
  heightMm: number,
  scale: number
): void {
  const wPx = widthMm * scale;
  const hPx = heightMm * scale;
  ctx.beginPath();
  ctx.strokeStyle = '#F1F5F9';
  ctx.lineWidth = 1;
  for (let mm = 0; mm <= widthMm; mm += 5) {
    const x = mm * scale;
    ctx.moveTo(x, 0);
    ctx.lineTo(x, hPx);
  }
  for (let mm = 0; mm <= heightMm; mm += 5) {
    const y = mm * scale;
    ctx.moveTo(0, y);
    ctx.lineTo(wPx, y);
  }
  ctx.stroke();

  ctx.beginPath();
  ctx.strokeStyle = '#E2E8F0';
  for (let mm = 0; mm <= widthMm; mm += 20) {
    const x = mm * scale;
    ctx.moveTo(x, 0);
    ctx.lineTo(x, hPx);
  }
  for (let mm = 0; mm <= heightMm; mm += 20) {
    const y = mm * scale;
    ctx.moveTo(0, y);
    ctx.lineTo(wPx, y);
  }
  ctx.stroke();
}

function drawMembrane(
  ctx: CanvasRenderingContext2D,
  node: MembraneNode,
  frame: CanvasFrame
): void {
  const pack = frame.bilayers[node.id];
  if (!pack) {
    return;
  }

  ctx.beginPath();
  ctx.strokeStyle = node.style.tail_color;
  ctx.lineWidth = 0.24;
  ctx.lineCap = 'round';
  for (let i = 0; i + 7 < pack.tails.length; i += 8) {
    ctx.moveTo(pack.tails[i], pack.tails[i + 1]);
    ctx.bezierCurveTo(
      pack.tails[i + 2],
      pack.tails[i + 3],
      pack.tails[i + 4],
      pack.tails[i + 5],
      pack.tails[i + 6],
      pack.tails[i + 7]
    );
  }
  ctx.stroke();

  drawHeads(ctx, pack.outer_heads, node.style.outer_head_color, node.style.head_stroke_color);
  drawHeads(ctx, pack.inner_heads, node.style.inner_head_color, node.style.head_stroke_color);
}

function drawHeads(
  ctx: CanvasRenderingContext2D,
  heads: number[],
  fill: string,
  stroke: string
): void {
  if (heads.length === 0) {
    return;
  }
  ctx.beginPath();
  for (let i = 0; i + 2 < heads.length; i += 3) {
    const x = heads[i];
    const y = heads[i + 1];
    const r = heads[i + 2];
    ctx.moveTo(x + r, y);
    ctx.arc(x, y, r, 0, Math.PI * 2);
  }
  ctx.fillStyle = fill;
  ctx.fill();
  ctx.strokeStyle = stroke;
  ctx.lineWidth = 0.22;
  ctx.stroke();
}

function drawExplodedBrush(ctx: CanvasRenderingContext2D, node: ExplodedBrushNode): void {
  for (const lipid of node.lipids) {
    ctx.beginPath();
    ctx.strokeStyle = lipid.tail_color;
    ctx.lineWidth = 0.24;
    const [a0, a1, a2, a3] = lipid.tail_left;
    ctx.moveTo(a0.x, a0.y);
    ctx.bezierCurveTo(a1.x, a1.y, a2.x, a2.y, a3.x, a3.y);
    const [b0, b1, b2, b3] = lipid.tail_right;
    ctx.moveTo(b0.x, b0.y);
    ctx.bezierCurveTo(b1.x, b1.y, b2.x, b2.y, b3.x, b3.y);
    ctx.stroke();

    ctx.beginPath();
    ctx.arc(lipid.head.x, lipid.head.y, lipid.radius, 0, Math.PI * 2);
    ctx.fillStyle = lipid.head_color;
    ctx.fill();
    ctx.strokeStyle = lipid.stroke_color;
    ctx.lineWidth = 0.22;
    ctx.stroke();
  }
}

function drawParametricBrush(
  ctx: CanvasRenderingContext2D,
  node: ParametricBrushNode,
  frame: CanvasFrame
): void {
  const geom = frame.brushes[node.id] as
    | {
        geometry_kind: 'dna_helix';
        strand_a: PointMm[];
        strand_b: PointMm[];
        rungs: Array<{ start: PointMm; end: PointMm; color: string }>;
        cleavage_point?: PointMm | null;
        cleavage_normal?: PointMm | null;
      }
    | {
        geometry_kind: 'beads';
        backbone: PointMm[];
        beads: Array<{ center: PointMm; radius_mm: number; fill_color: string }>;
      }
    | {
        geometry_kind: 'vessel';
        upper_wall: PointMm[];
        lower_wall: PointMm[];
        cells: Array<{
          center: PointMm;
          rotation_rad: number;
          width_mm: number;
          height_mm: number;
        }>;
      }
    | {
        geometry_kind: 'cells';
        tiles: Array<{
          center: PointMm;
          rotation_rad: number;
          width_mm: number;
          height_mm: number;
          nucleus_rx: number;
          nucleus_ry: number;
        }>;
      }
    | undefined;
  if (!geom) {
    return;
  }

  if (geom.geometry_kind === 'dna_helix') {
    for (const rung of geom.rungs) {
      ctx.beginPath();
      ctx.strokeStyle = rung.color;
      ctx.lineWidth = 0.42;
      ctx.lineCap = 'round';
      ctx.moveTo(rung.start.x, rung.start.y);
      ctx.lineTo(rung.end.x, rung.end.y);
      ctx.stroke();
    }
    strokePolyline(ctx, geom.strand_a, node.style.primary_color, 0.72);
    if (geom.strand_b.length > 1) {
      strokePolyline(ctx, geom.strand_b, node.style.secondary_color, 0.72);
    }
    if (node.style.show_polarity_labels && geom.strand_a.length > 1) {
      const a0 = geom.strand_a[0];
      const a1 = geom.strand_a[geom.strand_a.length - 1];
      ctx.save();
      ctx.font = '700 2.4px "Liberation Sans", sans-serif';
      ctx.fillStyle = node.style.primary_color;
      ctx.textAlign = 'left';
      ctx.fillText("5'", a0.x - 2.6, a0.y - 1.2);
      ctx.fillText("3'", a1.x + 1.0, a1.y - 1.2);
      if (geom.strand_b.length > 1) {
        const b0 = geom.strand_b[0];
        const b1 = geom.strand_b[geom.strand_b.length - 1];
        ctx.fillStyle = node.style.secondary_color;
        ctx.fillText("3'", b0.x - 2.6, b0.y + 3.0);
        ctx.fillText("5'", b1.x + 1.0, b1.y + 3.0);
      }
      ctx.restore();
    }
    if (geom.cleavage_point && geom.cleavage_normal) {
      const off = node.style.amplitude_mm + 2.4;
      const topX = geom.cleavage_point.x + geom.cleavage_normal.x * off;
      const topY = geom.cleavage_point.y + geom.cleavage_normal.y * off;
      const botX = geom.cleavage_point.x - geom.cleavage_normal.x * off;
      const botY = geom.cleavage_point.y - geom.cleavage_normal.y * off;
      ctx.save();
      ctx.strokeStyle = '#DC2626';
      ctx.lineWidth = 0.42;
      ctx.setLineDash([1.0, 0.8]);
      ctx.beginPath();
      ctx.moveTo(topX, topY);
      ctx.lineTo(botX, botY);
      ctx.stroke();
      ctx.setLineDash([]);
      ctx.fillStyle = '#DC2626';
      for (const [cx, cy] of [
        [topX, topY],
        [botX, botY],
      ]) {
        ctx.beginPath();
        ctx.arc(cx, cy, 1.1, 0, Math.PI * 2);
        ctx.fill();
      }
      ctx.restore();
    }
  } else if (geom.geometry_kind === 'beads') {
    strokePolyline(ctx, geom.backbone, node.style.stroke_color, 0.35);
    for (const bead of geom.beads) {
      ctx.beginPath();
      ctx.arc(bead.center.x, bead.center.y, bead.radius_mm, 0, Math.PI * 2);
      ctx.fillStyle = bead.fill_color;
      ctx.fill();
      ctx.strokeStyle = node.style.stroke_color;
      ctx.lineWidth = 0.25;
      ctx.stroke();
    }
  } else if (geom.geometry_kind === 'vessel') {
    if (geom.upper_wall.length > 1 && geom.lower_wall.length > 1) {
      ctx.beginPath();
      geom.upper_wall.forEach((p, idx) =>
        idx === 0 ? ctx.moveTo(p.x, p.y) : ctx.lineTo(p.x, p.y)
      );
      for (let i = geom.lower_wall.length - 1; i >= 0; i--) {
        ctx.lineTo(geom.lower_wall[i].x, geom.lower_wall[i].y);
      }
      ctx.closePath();
      ctx.fillStyle = node.style.secondary_color;
      ctx.fill();
      strokePolyline(ctx, geom.upper_wall, node.style.primary_color, 0.7);
      strokePolyline(ctx, geom.lower_wall, node.style.primary_color, 0.7);
    }
    for (const cell of geom.cells) {
      ctx.save();
      ctx.translate(cell.center.x, cell.center.y);
      ctx.rotate(cell.rotation_rad);
      ctx.beginPath();
      ctx.ellipse(0, 0, cell.width_mm * 0.5, cell.height_mm * 0.5, 0, 0, Math.PI * 2);
      ctx.fillStyle = node.style.accent_color;
      ctx.fill();
      ctx.strokeStyle = node.style.stroke_color;
      ctx.lineWidth = 0.2;
      ctx.stroke();
      ctx.restore();
    }
  } else if (geom.geometry_kind === 'cells') {
    for (const tile of geom.tiles) {
      ctx.save();
      ctx.translate(tile.center.x, tile.center.y);
      ctx.rotate(tile.rotation_rad);
      ctx.beginPath();
      ctx.roundRect(
        -tile.width_mm * 0.5,
        -tile.height_mm * 0.5,
        tile.width_mm,
        tile.height_mm,
        1.4
      );
      ctx.fillStyle = node.style.primary_color;
      ctx.fill();
      ctx.strokeStyle = node.style.stroke_color;
      ctx.lineWidth = 0.28;
      ctx.stroke();

      ctx.beginPath();
      ctx.ellipse(0, -tile.height_mm * 0.1, tile.nucleus_rx, tile.nucleus_ry, 0, 0, Math.PI * 2);
      ctx.fillStyle = node.style.secondary_color;
      ctx.fill();
      ctx.restore();
    }
  }
}

function drawShape(ctx: CanvasRenderingContext2D, shape: ShapeNode): void {
  const cx = shape.bounds.x + shape.bounds.width * 0.5;
  const cy = shape.bounds.y + shape.bounds.height * 0.5;
  ctx.save();
  ctx.globalAlpha = shape.opacity;
  ctx.translate(cx, cy);
  ctx.rotate(shape.rotation_rad);
  ctx.translate(-cx, -cy);

  if (shape.eraser_strokes.length > 0) {
    applyEvenOddEraserClip(ctx, shape.bounds, shape.eraser_strokes);
  }

  ctx.beginPath();
  if (shape.kind === 'rectangle') {
    ctx.rect(shape.bounds.x, shape.bounds.y, shape.bounds.width, shape.bounds.height);
    ctx.fillStyle = shape.fill_color;
    ctx.fill();
    ctx.strokeStyle = shape.stroke_color;
    ctx.lineWidth = shape.stroke_width_mm;
    ctx.stroke();
  } else if (shape.kind === 'rounded_box') {
    ctx.roundRect(
      shape.bounds.x,
      shape.bounds.y,
      shape.bounds.width,
      shape.bounds.height,
      shape.corner_radius_mm
    );
    ctx.fillStyle = shape.fill_color;
    ctx.fill();
    ctx.strokeStyle = shape.stroke_color;
    ctx.lineWidth = shape.stroke_width_mm;
    ctx.stroke();
  } else if (shape.kind === 'zoom_loupe') {
    ctx.ellipse(
      cx,
      cy,
      shape.bounds.width * 0.5,
      shape.bounds.height * 0.5,
      0,
      0,
      Math.PI * 2
    );
    ctx.save();
    ctx.globalAlpha = 0.12 * shape.opacity;
    ctx.fillStyle = shape.fill_color;
    ctx.fill();
    ctx.restore();
    ctx.strokeStyle = shape.stroke_color;
    ctx.lineWidth = Math.max(0.45, shape.stroke_width_mm);
    ctx.setLineDash([2.0, 1.2]);
    ctx.stroke();
    ctx.setLineDash([]);
  } else if (shape.kind === 'brace_left' || shape.kind === 'brace_right') {
    const x0 = shape.bounds.x;
    const y0 = shape.bounds.y;
    const w = Math.max(2.0, shape.bounds.width);
    const h = Math.max(6.0, shape.bounds.height);
    const ym = y0 + h * 0.5;
    const outerX = shape.kind === 'brace_left' ? x0 + w : x0;
    const tipX = shape.kind === 'brace_left' ? x0 : x0 + w;
    const midX = x0 + w * 0.5;
    ctx.moveTo(outerX, y0);
    ctx.quadraticCurveTo(midX, y0, midX, y0 + h * 0.18);
    ctx.lineTo(midX, ym - h * 0.14);
    ctx.quadraticCurveTo(midX, ym, tipX, ym);
    ctx.quadraticCurveTo(midX, ym, midX, ym + h * 0.14);
    ctx.lineTo(midX, y0 + h * 0.82);
    ctx.quadraticCurveTo(midX, y0 + h, outerX, y0 + h);
    ctx.strokeStyle = shape.stroke_color;
    ctx.lineWidth = Math.max(0.45, shape.stroke_width_mm);
    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';
    ctx.stroke();
  } else {
    ctx.ellipse(
      cx,
      cy,
      shape.bounds.width * 0.5,
      shape.bounds.height * 0.5,
      0,
      0,
      Math.PI * 2
    );
    ctx.fillStyle = shape.fill_color;
    ctx.fill();
    ctx.strokeStyle = shape.stroke_color;
    ctx.lineWidth = shape.stroke_width_mm;
    ctx.stroke();
  }
  ctx.restore();
}

function drawIcon(
  ctx: CanvasRenderingContext2D,
  icon: IconNode,
  iconImages: Map<string, HTMLImageElement>
): void {
  const img = iconImages.get(icon.id);
  ctx.save();
  ctx.globalAlpha = icon.opacity;
  ctx.translate(icon.position.x, icon.position.y);
  ctx.rotate(icon.rotation_rad);

  const localBounds = {
    x: -icon.width_mm * 0.5,
    y: -icon.height_mm * 0.5,
    width: icon.width_mm,
    height: icon.height_mm,
  };
  if (icon.eraser_strokes.length > 0) {
    applyEvenOddEraserClip(ctx, localBounds, icon.eraser_strokes);
  }

  if (img && img.complete && img.naturalWidth > 0) {
    ctx.drawImage(img, localBounds.x, localBounds.y, icon.width_mm, icon.height_mm);
  } else {
    ctx.fillStyle = '#E2E8F0';
    ctx.fillRect(localBounds.x, localBounds.y, icon.width_mm, icon.height_mm);
    ctx.strokeStyle = '#64748B';
    ctx.lineWidth = 0.25;
    ctx.strokeRect(localBounds.x, localBounds.y, icon.width_mm, icon.height_mm);
  }
  ctx.restore();
}

function drawMol3d(
  ctx: CanvasRenderingContext2D,
  mol: Mol3dNode,
  iconImages: Map<string, HTMLImageElement>
): void {
  const img = iconImages.get(mol.id);
  ctx.save();
  ctx.translate(mol.position.x, mol.position.y);
  ctx.rotate(mol.rotation_rad);
  if (img && img.complete && img.naturalWidth > 0) {
    ctx.drawImage(img, -mol.width_mm * 0.5, -mol.height_mm * 0.5, mol.width_mm, mol.height_mm);
  } else {
    ctx.fillStyle = '#E0F2FE';
    ctx.fillRect(-mol.width_mm * 0.5, -mol.height_mm * 0.5, mol.width_mm, mol.height_mm);
  }
  ctx.restore();

  ctx.save();
  ctx.font = '600 2.2px "Liberation Sans", sans-serif';
  ctx.textAlign = 'center';
  ctx.fillStyle = '#0F172A';
  ctx.fillText(mol.label, mol.position.x, mol.position.y + mol.height_mm * 0.5 + 2.8);
  ctx.restore();
}

function drawPlot(
  ctx: CanvasRenderingContext2D,
  plot: PlotNode,
  iconImages: Map<string, HTMLImageElement>
): void {
  const img = iconImages.get(plot.id);
  ctx.save();
  if (img && img.complete && img.naturalWidth > 0) {
    ctx.drawImage(img, plot.position.x, plot.position.y, plot.style.width_mm, plot.style.height_mm);
  } else {
    ctx.fillStyle = '#FFFFFF';
    ctx.fillRect(plot.position.x, plot.position.y, plot.style.width_mm, plot.style.height_mm);
  }
  ctx.strokeStyle = '#CBD5E1';
  ctx.lineWidth = 0.25;
  ctx.strokeRect(plot.position.x, plot.position.y, plot.style.width_mm, plot.style.height_mm);
  ctx.restore();
}

function drawProtein(ctx: CanvasRenderingContext2D, protein: ProteinNode): void {
  ctx.save();
  ctx.translate(protein.position.x, protein.position.y);
  ctx.rotate(protein.rotation_rad);
  const halfW = protein.width_mm * 0.5;
  const halfH = protein.height_mm * 0.5;

  if (protein.kind === 'gpcr') {
    const helices = 5;
    const barrelW = (halfW * 2) / (helices + 0.6);
    const barrelH = halfH * 1.45;
    for (let i = 0; i < helices; i++) {
      const x = -halfW + barrelW * (i + 0.35);
      ctx.beginPath();
      ctx.roundRect(x, -barrelH * 0.5, barrelW * 0.88, barrelH, barrelW * 0.42);
      ctx.fillStyle = i % 2 === 0 ? protein.fill_color : protein.accent_color;
      ctx.fill();
      ctx.strokeStyle = '#1D3557';
      ctx.lineWidth = 0.28;
      ctx.stroke();
    }
  } else if (protein.kind === 'ion_channel') {
    const lobeW = halfW * 0.72;
    const shift =
      protein.state === 'channel_open'
        ? halfW * 0.18
        : protein.state === 'channel_closed'
          ? -halfW * 0.14
          : 0;
    ctx.beginPath();
    ctx.roundRect(-halfW - shift, -halfH * 0.9, lobeW, halfH * 1.8, lobeW * 0.45);
    ctx.fillStyle = protein.fill_color;
    ctx.fill();
    ctx.strokeStyle = '#1D3557';
    ctx.lineWidth = 0.3;
    ctx.stroke();

    ctx.beginPath();
    ctx.roundRect(halfW - lobeW + shift, -halfH * 0.9, lobeW, halfH * 1.8, lobeW * 0.45);
    ctx.fillStyle = protein.accent_color;
    ctx.fill();
    ctx.stroke();

    if (protein.state === 'channel_open') {
      for (const dy of [-halfH * 0.6, 0, halfH * 0.6]) {
        ctx.beginPath();
        ctx.arc(0, dy, 1.05, 0, Math.PI * 2);
        ctx.fillStyle = '#0EA5E9';
        ctx.fill();
        ctx.strokeStyle = '#0369A1';
        ctx.lineWidth = 0.22;
        ctx.stroke();
      }
    } else if (protein.state === 'channel_closed') {
      ctx.beginPath();
      ctx.moveTo(-halfW * 0.25, 0);
      ctx.lineTo(halfW * 0.25, 0);
      ctx.strokeStyle = '#1D3557';
      ctx.lineWidth = 0.55;
      ctx.stroke();
    } else if (protein.state === 'channel_blocked') {
      ctx.beginPath();
      ctx.moveTo(-1.8, -halfH * 0.85);
      ctx.lineTo(1.8, -halfH * 0.85);
      ctx.lineTo(0, -halfH * 0.15);
      ctx.closePath();
      ctx.fillStyle = '#DC2626';
      ctx.fill();
      ctx.strokeStyle = '#7F1D1D';
      ctx.lineWidth = 0.24;
      ctx.stroke();
    }
  } else {
    for (const side of [-1, 1]) {
      const x = side * halfW * 0.42;
      ctx.beginPath();
      ctx.roundRect(x - 0.85, -halfH * 0.65, 1.7, halfH * 1.3, 0.8);
      ctx.fillStyle = protein.fill_color;
      ctx.fill();
      ctx.strokeStyle = '#1D3557';
      ctx.lineWidth = 0.28;
      ctx.stroke();
      ctx.beginPath();
      ctx.arc(x * 1.3, -halfH * 0.82, 2.2, 0, Math.PI * 2);
      ctx.fillStyle = protein.accent_color;
      ctx.fill();
      ctx.stroke();
    }
  }

  if (protein.state === 'ligand_bound' || protein.state === 'phosphorylated') {
    ctx.beginPath();
    ctx.arc(0, -halfH * 0.96, 1.9, 0, Math.PI * 2);
    ctx.fillStyle = '#F59E0B';
    ctx.fill();
    ctx.strokeStyle = '#92400E';
    ctx.lineWidth = 0.26;
    ctx.stroke();
  }
  if (protein.state === 'phosphorylated') {
    for (const side of [-1, 1]) {
      const px = side * halfW * 0.45;
      const py = halfH * 0.95;
      ctx.beginPath();
      ctx.arc(px, py, 1.75, 0, Math.PI * 2);
      ctx.fillStyle = '#FDE047';
      ctx.fill();
      ctx.strokeStyle = '#B45309';
      ctx.lineWidth = 0.25;
      ctx.stroke();
      ctx.font = '700 2.1px "Liberation Sans", sans-serif';
      ctx.textAlign = 'center';
      ctx.fillStyle = '#78350F';
      ctx.fillText('P', px, py + 0.7);
    }
  } else if (protein.state === 'dimerized') {
    ctx.beginPath();
    ctx.roundRect(-halfW * 0.72, -halfH * 0.88, halfW * 1.44, 1.4, 0.7);
    ctx.fillStyle = '#2A9D8F';
    ctx.fill();
    ctx.strokeStyle = '#1D3557';
    ctx.lineWidth = 0.24;
    ctx.stroke();
  }
  ctx.restore();

  ctx.save();
  ctx.font = '600 2.3px "Liberation Sans", sans-serif';
  ctx.textAlign = 'center';
  ctx.fillStyle = '#0F172A';
  ctx.fillText(protein.label, protein.position.x, protein.position.y - protein.height_mm * 0.5 - 2.2);
  ctx.restore();
}

function drawAntibody(
  ctx: CanvasRenderingContext2D,
  ab: AntibodyNode,
  frame: CanvasFrame
): void {
  const geom = frame.antibodies[ab.id];
  if (!geom) {
    return;
  }
  ctx.save();
  ctx.translate(ab.position.x, ab.position.y);
  ctx.rotate(ab.rotation_rad);

  for (const [p0, p1] of geom.hinge_bars) {
    ctx.beginPath();
    ctx.strokeStyle = ab.hinge_color;
    ctx.lineWidth = 0.45;
    ctx.moveTo(p0.x, p0.y);
    ctx.lineTo(p1.x, p1.y);
    ctx.stroke();
  }

  for (const cap of geom.capsules) {
    ctx.save();
    ctx.translate(cap.x, cap.y);
    ctx.rotate(cap.angle_rad);
    ctx.beginPath();
    ctx.roundRect(-cap.width * 0.5, -cap.height * 0.5, cap.width, cap.height, cap.width * 0.45);
    ctx.fillStyle = cap.color;
    ctx.fill();
    ctx.strokeStyle = ab.stroke_color;
    ctx.lineWidth = 0.26;
    ctx.stroke();
    ctx.restore();
  }

  if (ab.conjugate && geom.conjugate_anchor) {
    ctx.beginPath();
    ctx.arc(geom.conjugate_anchor.x, geom.conjugate_anchor.y, 2.2 * ab.scale, 0, Math.PI * 2);
    ctx.fillStyle = ab.conjugate.color;
    ctx.fill();
    ctx.strokeStyle = ab.stroke_color;
    ctx.lineWidth = 0.25;
    ctx.stroke();

    ctx.font = '700 1.6px "Liberation Sans", sans-serif';
    ctx.textAlign = 'center';
    ctx.fillStyle = '#FFFFFF';
    ctx.fillText(ab.conjugate.label, geom.conjugate_anchor.x, geom.conjugate_anchor.y + 0.55);
  }
  ctx.restore();
}

function drawConnector(
  ctx: CanvasRenderingContext2D,
  conn: ConnectorNode,
  frame: CanvasFrame
): void {
  const routed = frame.connectors[conn.id];
  if (!routed || routed.points.length < 2) {
    return;
  }
  ctx.save();
  ctx.beginPath();
  if (routed.is_cubic && routed.points.length === 4) {
    ctx.moveTo(routed.points[0].x, routed.points[0].y);
    ctx.bezierCurveTo(
      routed.points[1].x,
      routed.points[1].y,
      routed.points[2].x,
      routed.points[2].y,
      routed.points[3].x,
      routed.points[3].y
    );
  } else {
    routed.points.forEach((pt, idx) =>
      idx === 0 ? ctx.moveTo(pt.x, pt.y) : ctx.lineTo(pt.x, pt.y)
    );
  }
  ctx.strokeStyle = conn.style.stroke_color;
  ctx.lineWidth = conn.style.stroke_width_mm;
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';
  if (conn.style.dashed) {
    ctx.setLineDash([1.8, 1.2]);
  }
  ctx.stroke();
  ctx.setLineDash([]);

  drawArrowhead(ctx, routed.end, routed.end_dir, conn.style.end_arrow, conn.style.stroke_color);

  if (conn.style.badge) {
    const sym =
      conn.style.badge.badge_kind === 'phosphorylation'
        ? 'P'
        : conn.style.badge.badge_kind === 'ubiquitination'
          ? 'Ub'
          : conn.style.badge.badge_kind === 'acetylation'
            ? 'Ac'
            : conn.style.badge.badge_kind === 'methylation'
              ? 'Me'
              : (conn.style.badge.text ?? '•');
    ctx.beginPath();
    ctx.arc(routed.midpoint.x, routed.midpoint.y, 2.4, 0, Math.PI * 2);
    ctx.fillStyle = '#E9C46A';
    ctx.fill();
    ctx.strokeStyle = '#1D3557';
    ctx.lineWidth = 0.28;
    ctx.stroke();
    ctx.font = '700 2.0px "Liberation Sans", sans-serif';
    ctx.textAlign = 'center';
    ctx.fillStyle = '#0F172A';
    ctx.fillText(sym, routed.midpoint.x, routed.midpoint.y + 0.7);
  }

  if (conn.style.label) {
    ctx.font = '500 2.1px "Liberation Sans", sans-serif';
    ctx.textAlign = 'left';
    ctx.fillStyle = '#334155';
    ctx.fillText(conn.style.label, routed.midpoint.x + 3.2, routed.midpoint.y + 0.7);
  }
  ctx.restore();
}

function drawArrowhead(
  ctx: CanvasRenderingContext2D,
  tip: PointMm,
  dir: PointMm,
  kind: string,
  color: string
): void {
  const nx = -dir.y;
  const ny = dir.x;
  if (kind === 'activation_arrow') {
    const bx = tip.x - dir.x * 2.6;
    const by = tip.y - dir.y * 2.6;
    ctx.beginPath();
    ctx.moveTo(tip.x, tip.y);
    ctx.lineTo(bx + nx * 1.15, by + ny * 1.15);
    ctx.lineTo(bx - nx * 1.15, by - ny * 1.15);
    ctx.closePath();
    ctx.fillStyle = color;
    ctx.fill();
  } else if (kind === 'inhibition_t_bar') {
    ctx.beginPath();
    ctx.strokeStyle = color;
    ctx.lineWidth = 0.6;
    ctx.moveTo(tip.x + nx * 1.8, tip.y + ny * 1.8);
    ctx.lineTo(tip.x - nx * 1.8, tip.y - ny * 1.8);
    ctx.stroke();
  } else if (kind === 'circle_dot') {
    ctx.beginPath();
    ctx.arc(tip.x, tip.y, 1.1, 0, Math.PI * 2);
    ctx.fillStyle = color;
    ctx.fill();
  }
}

function drawRichText(ctx: CanvasRenderingContext2D, txt: RichTextNode): void {
  const fontMm = txt.font_size_pt * MM_PER_PT;
  const lineStep = fontMm * Math.max(1.1, txt.line_height);
  const maxWidth = txt.max_width_mm && txt.max_width_mm > 1 ? txt.max_width_mm : null;
  let cursorX = txt.position.x;
  let baseY = txt.position.y + fontMm;

  ctx.save();
  ctx.textAlign = 'left';
  for (const span of txt.spans) {
    const size = span.script === 'normal' ? fontMm : fontMm * 0.72;
    const dy =
      span.script === 'superscript'
        ? -fontMm * 0.32
        : span.script === 'subscript'
          ? fontMm * 0.22
          : 0;
    const weight = span.bold ? '700' : '400';
    const style = span.italic ? 'italic' : 'normal';
    ctx.font = `${style} ${weight} ${size}px "${txt.font_family}", sans-serif`;
    ctx.fillStyle = span.color ?? txt.default_color;

    const segments = span.text.split('\n');
    for (let sIdx = 0; sIdx < segments.length; sIdx++) {
      if (sIdx > 0) {
        cursorX = txt.position.x;
        baseY += lineStep;
      }
      const seg = segments[sIdx];
      if (!maxWidth) {
        ctx.fillText(seg, cursorX, baseY + dy);
        cursorX += ctx.measureText(seg).width;
        continue;
      }
      const tokens = seg.match(/\S+|\s+/g) ?? [];
      for (const tok of tokens) {
        const w = ctx.measureText(tok).width;
        if (cursorX > txt.position.x && cursorX - txt.position.x + w > maxWidth && tok.trim().length > 0) {
          cursorX = txt.position.x;
          baseY += lineStep;
        }
        const drawTok = cursorX === txt.position.x ? tok.trimStart() : tok;
        if (drawTok.length > 0) {
          ctx.fillText(drawTok, cursorX, baseY + dy);
          cursorX += ctx.measureText(drawTok).width;
        }
      }
    }
  }
  ctx.restore();
}

function drawCurvedText(
  ctx: CanvasRenderingContext2D,
  ct: CurvedTextNode,
  frame: CanvasFrame
): void {
  const glyphs = frame.curved_glyphs[ct.id];
  if (!glyphs) {
    return;
  }
  const fontMm = ct.font_size_pt * MM_PER_PT;
  ctx.save();
  ctx.font = `600 ${fontMm}px "${ct.font_family}", sans-serif`;
  ctx.textAlign = 'center';
  ctx.fillStyle = ct.color;
  for (const glyph of glyphs) {
    ctx.save();
    ctx.translate(glyph.position.x, glyph.position.y);
    ctx.rotate(glyph.rotation_rad);
    ctx.fillText(glyph.ch, 0, 0);
    ctx.restore();
  }
  ctx.restore();
}

function drawTable(ctx: CanvasRenderingContext2D, table: TableNode): void {
  const fontMm = table.font_size_pt * MM_PER_PT;
  ctx.save();
  for (const cell of table.cells) {
    let x = table.position.x;
    for (let c = 0; c < cell.col; c++) {
      x += table.col_widths_mm[c] ?? 0;
    }
    let y = table.position.y;
    for (let r = 0; r < cell.row; r++) {
      y += table.row_heights_mm[r] ?? 0;
    }
    let w = 0;
    for (let c = cell.col; c < cell.col + Math.max(1, cell.col_span); c++) {
      w += table.col_widths_mm[c] ?? 0;
    }
    let h = 0;
    for (let r = cell.row; r < cell.row + Math.max(1, cell.row_span); r++) {
      h += table.row_heights_mm[r] ?? 0;
    }

    ctx.fillStyle = cell.background_color ?? '#FFFFFF';
    ctx.fillRect(x, y, w, h);
    ctx.strokeStyle = table.border_color;
    ctx.lineWidth = 0.22;
    ctx.strokeRect(x, y, w, h);

    ctx.font = `${cell.bold ? '700' : '400'} ${fontMm}px "${table.font_family}", sans-serif`;
    ctx.fillStyle = table.text_color;
    ctx.textAlign = cell.align;
    const tx =
      cell.align === 'left'
        ? x + 1.5
        : cell.align === 'right'
          ? x + w - 1.5
          : x + w * 0.5;
    ctx.fillText(cell.text, tx, y + h * 0.5 + fontMm * 0.35);
  }
  ctx.restore();
}

function drawImageNode(
  ctx: CanvasRenderingContext2D,
  imgNode: ImageNode,
  iconImages: Map<string, HTMLImageElement>
): void {
  const img = iconImages.get(imgNode.id);
  const cx = imgNode.position.x + imgNode.width_mm * 0.5;
  const cy = imgNode.position.y + imgNode.height_mm * 0.5;
  ctx.save();
  ctx.globalAlpha = imgNode.opacity;
  ctx.translate(cx, cy);
  ctx.rotate(imgNode.rotation_rad);
  ctx.translate(-cx, -cy);

  ctx.save();
  ctx.beginPath();
  ctx.rect(imgNode.position.x, imgNode.position.y, imgNode.width_mm, imgNode.height_mm);
  ctx.clip();

  if (Math.abs(imgNode.brightness - 1) > 0.01 || Math.abs(imgNode.contrast - 1) > 0.01) {
    ctx.filter = `brightness(${imgNode.brightness.toFixed(2)}) contrast(${imgNode.contrast.toFixed(2)})`;
  }

  const cl = Math.max(0, Math.min(0.45, imgNode.crop?.left ?? 0));
  const cr = Math.max(0, Math.min(0.45, imgNode.crop?.right ?? 0));
  const ct = Math.max(0, Math.min(0.45, imgNode.crop?.top ?? 0));
  const cb = Math.max(0, Math.min(0.45, imgNode.crop?.bottom ?? 0));
  const visW = Math.max(0.1, 1 - cl - cr);
  const visH = Math.max(0.1, 1 - ct - cb);
  const fullW = imgNode.width_mm / visW;
  const fullH = imgNode.height_mm / visH;

  if (img && img.complete && img.naturalWidth > 0) {
    ctx.drawImage(
      img,
      imgNode.position.x - cl * fullW,
      imgNode.position.y - ct * fullH,
      fullW,
      fullH
    );
  } else {
    ctx.fillStyle = '#1E293B';
    ctx.fillRect(imgNode.position.x, imgNode.position.y, imgNode.width_mm, imgNode.height_mm);
  }
  ctx.restore();

  ctx.strokeStyle = '#64748B';
  ctx.lineWidth = 0.25;
  ctx.strokeRect(imgNode.position.x, imgNode.position.y, imgNode.width_mm, imgNode.height_mm);

  if (imgNode.scale_bar?.enabled) {
    const sb = imgNode.scale_bar;
    const barW = Math.max(4, imgNode.width_mm * Math.max(0.06, Math.min(0.6, sb.bar_width_fraction)));
    const barH = Math.max(0.7, Math.min(1.8, imgNode.height_mm * 0.025));
    const pad = Math.max(1.8, Math.min(4.0, imgNode.width_mm * 0.05));
    const bx = imgNode.position.x + imgNode.width_mm - pad - barW;
    const by = imgNode.position.y + imgNode.height_mm - pad - barH;
    const fontMm = Math.max(2.0, Math.min(3.6, imgNode.height_mm * 0.07));
    if (sb.show_backdrop) {
      ctx.fillStyle = 'rgba(15, 23, 42, 0.62)';
      ctx.beginPath();
      ctx.roundRect(bx - 1.4, by - fontMm - 1.6, barW + 2.8, barH + fontMm + 2.8, 0.8);
      ctx.fill();
    }
    ctx.fillStyle = sb.color;
    ctx.fillRect(bx, by, barW, barH);
    ctx.font = `700 ${fontMm}px "Liberation Sans", sans-serif`;
    ctx.textAlign = 'center';
    ctx.fillText(sb.label, bx + barW * 0.5, by - 0.9);
  }

  if (imgNode.gel_annotation?.enabled) {
    const gel = imgNode.gel_annotation;
    const fontMm = Math.max(1.9, Math.min(3.0, imgNode.height_mm * 0.065));
    ctx.strokeStyle = gel.label_color;
    ctx.fillStyle = gel.label_color;
    if (gel.lanes.length > 0) {
      const laneW = imgNode.width_mm / gel.lanes.length;
      ctx.font = `600 ${fontMm}px "Liberation Sans", sans-serif`;
      ctx.textAlign = 'center';
      for (let i = 0; i < gel.lanes.length; i++) {
        const lx = imgNode.position.x + laneW * (i + 0.5);
        ctx.beginPath();
        ctx.moveTo(lx, imgNode.position.y - 0.9);
        ctx.lineTo(lx, imgNode.position.y);
        ctx.lineWidth = 0.28;
        ctx.stroke();
        ctx.fillText(gel.lanes[i], lx, imgNode.position.y - 1.5);
      }
    }
    ctx.font = `600 ${fontMm * 0.92}px "Liberation Sans", sans-serif`;
    ctx.textAlign = 'right';
    for (const marker of gel.ladder_markers) {
      const my =
        imgNode.position.y +
        imgNode.height_mm * Math.max(0.02, Math.min(0.98, marker.y_fraction));
      ctx.beginPath();
      ctx.moveTo(imgNode.position.x - 1.4, my);
      ctx.lineTo(imgNode.position.x, my);
      ctx.lineWidth = 0.32;
      ctx.stroke();
      ctx.fillText(marker.label, imgNode.position.x - 2.0, my + fontMm * 0.34);
    }
  }

  ctx.restore();
}

function drawVectorPath(ctx: CanvasRenderingContext2D, vp: VectorPathNode): void {
  if (vp.path.segments.length === 0) {
    return;
  }
  ctx.save();
  ctx.globalAlpha = vp.opacity;
  ctx.beginPath();
  const first = vp.path.segments[0];
  ctx.moveTo(first.p0.x, first.p0.y);
  for (const seg of vp.path.segments) {
    ctx.bezierCurveTo(seg.p1.x, seg.p1.y, seg.p2.x, seg.p2.y, seg.p3.x, seg.p3.y);
  }
  if (vp.path.closed) {
    ctx.closePath();
  }
  if (vp.fill_color) {
    ctx.fillStyle = vp.fill_color;
    ctx.fill();
  }
  ctx.strokeStyle = vp.stroke_color;
  ctx.lineWidth = vp.stroke_width_mm;
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';
  if (vp.dashed) {
    ctx.setLineDash([2.2, 1.4]);
  }
  ctx.stroke();
  ctx.setLineDash([]);

  if (!vp.path.closed && vp.end_arrow !== 'none') {
    const last = vp.path.segments[vp.path.segments.length - 1];
    let dx = last.p3.x - last.p2.x;
    let dy = last.p3.y - last.p2.y;
    let len = Math.hypot(dx, dy);
    if (len < 1e-4) {
      dx = last.p3.x - last.p0.x;
      dy = last.p3.y - last.p0.y;
      len = Math.hypot(dx, dy);
    }
    if (len > 1e-4) {
      const ux = dx / len;
      const uy = dy / len;
      const px = -uy;
      const py = ux;
      if (vp.end_arrow === 'inhibition_t_bar') {
        ctx.beginPath();
        ctx.moveTo(last.p3.x + px * 2.2, last.p3.y + py * 2.2);
        ctx.lineTo(last.p3.x - px * 2.2, last.p3.y - py * 2.2);
        ctx.lineWidth = Math.max(0.55, vp.stroke_width_mm * 1.3);
        ctx.stroke();
      } else {
        const bx = last.p3.x - ux * 2.8;
        const by = last.p3.y - uy * 2.8;
        ctx.beginPath();
        ctx.moveTo(last.p3.x, last.p3.y);
        ctx.lineTo(bx + px * 1.4, by + py * 1.4);
        ctx.lineTo(bx - px * 1.4, by - py * 1.4);
        ctx.closePath();
        ctx.fillStyle = vp.stroke_color;
        ctx.fill();
      }
    }
  }
  ctx.restore();
}

function drawPathHandles(
  ctx: CanvasRenderingContext2D,
  segments: MembraneNode['path']['segments']
): void {
  ctx.save();
  ctx.strokeStyle = '#0EA5E9';
  ctx.lineWidth = 0.24;
  ctx.setLineDash([1.2, 0.9]);
  ctx.beginPath();
  for (const seg of segments) {
    ctx.moveTo(seg.p0.x, seg.p0.y);
    ctx.bezierCurveTo(seg.p1.x, seg.p1.y, seg.p2.x, seg.p2.y, seg.p3.x, seg.p3.y);
  }
  ctx.stroke();
  ctx.setLineDash([]);

  for (const seg of segments) {
    ctx.beginPath();
    ctx.strokeStyle = '#94A3B8';
    ctx.lineWidth = 0.2;
    ctx.moveTo(seg.p0.x, seg.p0.y);
    ctx.lineTo(seg.p1.x, seg.p1.y);
    ctx.moveTo(seg.p3.x, seg.p3.y);
    ctx.lineTo(seg.p2.x, seg.p2.y);
    ctx.stroke();

    drawHandle(ctx, seg.p1, '#FFFFFF', '#0284C7', 1.0);
    drawHandle(ctx, seg.p2, '#FFFFFF', '#0284C7', 1.0);
    drawHandle(ctx, seg.p0, '#0284C7', '#FFFFFF', 1.3);
    drawHandle(ctx, seg.p3, '#0284C7', '#FFFFFF', 1.3);
  }
  ctx.restore();
}

function drawHandle(
  ctx: CanvasRenderingContext2D,
  pt: PointMm,
  fill: string,
  stroke: string,
  r: number
): void {
  ctx.beginPath();
  ctx.arc(pt.x, pt.y, r, 0, Math.PI * 2);
  ctx.fillStyle = fill;
  ctx.fill();
  ctx.strokeStyle = stroke;
  ctx.lineWidth = 0.28;
  ctx.stroke();
}

function drawReticle(
  ctx: CanvasRenderingContext2D,
  pt: PointMm,
  color: string,
  r: number
): void {
  ctx.save();
  ctx.strokeStyle = color;
  ctx.lineWidth = 0.35;
  ctx.beginPath();
  ctx.arc(pt.x, pt.y, r, 0, Math.PI * 2);
  ctx.stroke();
  ctx.restore();
}

function strokePolyline(
  ctx: CanvasRenderingContext2D,
  pts: PointMm[],
  color: string,
  width: number
): void {
  if (pts.length < 2) {
    return;
  }
  ctx.beginPath();
  pts.forEach((p, idx) => (idx === 0 ? ctx.moveTo(p.x, p.y) : ctx.lineTo(p.x, p.y)));
  ctx.strokeStyle = color;
  ctx.lineWidth = width;
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';
  ctx.stroke();
}

function applyEvenOddEraserClip(
  ctx: CanvasRenderingContext2D,
  bounds: { x: number; y: number; width: number; height: number },
  strokes: Array<{ radius_mm: number; points: PointMm[] }>
): void {
  const path = new Path2D();
  path.rect(bounds.x - 1, bounds.y - 1, bounds.width + 2, bounds.height + 2);
  for (const stroke of strokes) {
    for (const pt of stroke.points) {
      path.moveTo(pt.x + stroke.radius_mm, pt.y);
      path.arc(pt.x, pt.y, stroke.radius_mm, 0, Math.PI * 2);
    }
  }
  ctx.clip(path, 'evenodd');
}
