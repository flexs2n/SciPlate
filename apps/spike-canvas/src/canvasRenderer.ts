import {
  PX_PER_MM,
  type ExplodedLipid,
  type MembraneNode,
  type MembraneRenderPack,
  type PointMm,
  type SceneRenderPack,
  type SceneState,
  type ToolMode,
  type TransmembraneProtein,
} from './types';

export interface RenderOptions {
  showHandles: boolean;
  toolMode: ToolMode;
  hoverMm: PointMm | null;
  activeProteinId: string | null;
}

export function renderScene(
  ctx: CanvasRenderingContext2D,
  widthPx: number,
  heightPx: number,
  scene: SceneState,
  pack: SceneRenderPack,
  options: RenderOptions
): void {
  ctx.save();
  ctx.fillStyle = '#FFFFFF';
  ctx.fillRect(0, 0, widthPx, heightPx);

  drawMillimeterGrid(ctx, widthPx, heightPx);

  ctx.scale(PX_PER_MM, PX_PER_MM);

  for (const membrane of pack.membranes) {
    drawMembranePack(ctx, membrane);
  }

  if (pack.exploded_lipids.length > 0) {
    drawExplodedLipids(ctx, pack.exploded_lipids);
  }

  for (const protein of pack.proteins) {
    drawProtein(ctx, protein, protein.id === options.activeProteinId);
  }

  if (options.showHandles) {
    for (const membrane of scene.membranes) {
      drawBezierHandles(ctx, membrane);
    }
  }

  if (options.toolMode === 'scissors' && options.hoverMm) {
    drawScissorsReticle(ctx, options.hoverMm);
  }

  ctx.restore();
}

function drawMillimeterGrid(
  ctx: CanvasRenderingContext2D,
  widthPx: number,
  heightPx: number
): void {
  const minorStep = 5 * PX_PER_MM;
  const majorStep = 20 * PX_PER_MM;

  ctx.beginPath();
  ctx.strokeStyle = '#F1F5F9';
  ctx.lineWidth = 1;
  for (let x = 0; x < widthPx; x += minorStep) {
    ctx.moveTo(x, 0);
    ctx.lineTo(x, heightPx);
  }
  for (let y = 0; y < heightPx; y += minorStep) {
    ctx.moveTo(0, y);
    ctx.lineTo(widthPx, y);
  }
  ctx.stroke();

  ctx.beginPath();
  ctx.strokeStyle = '#E2E8F0';
  ctx.lineWidth = 1;
  for (let x = 0; x < widthPx; x += majorStep) {
    ctx.moveTo(x, 0);
    ctx.lineTo(x, heightPx);
  }
  for (let y = 0; y < heightPx; y += majorStep) {
    ctx.moveTo(0, y);
    ctx.lineTo(widthPx, y);
  }
  ctx.stroke();
}

function drawMembranePack(
  ctx: CanvasRenderingContext2D,
  membrane: MembraneRenderPack
): void {
  const { tails, outer_heads, inner_heads, style } = membrane;

  ctx.beginPath();
  ctx.strokeStyle = style.tail_color;
  ctx.lineWidth = 0.24;
  ctx.lineCap = 'round';
  for (let i = 0; i + 7 < tails.length; i += 8) {
    ctx.moveTo(tails[i], tails[i + 1]);
    ctx.bezierCurveTo(
      tails[i + 2],
      tails[i + 3],
      tails[i + 4],
      tails[i + 5],
      tails[i + 6],
      tails[i + 7]
    );
  }
  ctx.stroke();

  drawHeadBatch(ctx, outer_heads, style.outer_head_color, style.head_stroke_color);
  drawHeadBatch(ctx, inner_heads, style.inner_head_color, style.head_stroke_color);
}

function drawHeadBatch(
  ctx: CanvasRenderingContext2D,
  heads: number[],
  fillColor: string,
  strokeColor: string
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
  ctx.fillStyle = fillColor;
  ctx.fill();
  ctx.strokeStyle = strokeColor;
  ctx.lineWidth = 0.22;
  ctx.stroke();
}

function drawExplodedLipids(
  ctx: CanvasRenderingContext2D,
  lipids: ExplodedLipid[]
): void {
  for (const lipid of lipids) {
    ctx.beginPath();
    ctx.strokeStyle = lipid.tail_color;
    ctx.lineWidth = 0.24;
    ctx.lineCap = 'round';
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

function drawProtein(
  ctx: CanvasRenderingContext2D,
  protein: TransmembraneProtein,
  isActive: boolean
): void {
  ctx.save();
  ctx.translate(protein.position.x, protein.position.y);
  ctx.rotate(protein.rotation_rad);

  const halfW = protein.width_mm * 0.5;
  const halfH = protein.height_mm * 0.5;

  if (protein.kind === 'gpcr') {
    drawGpcrShape(ctx, halfW, halfH, protein.fill_color, protein.accent_color);
  } else if (protein.kind === 'ion_channel') {
    drawIonChannelShape(ctx, halfW, halfH, protein.fill_color, protein.accent_color);
  } else {
    drawRtkShape(ctx, halfW, halfH, protein.fill_color, protein.accent_color);
  }

  if (protein.snapped_membrane_id) {
    ctx.beginPath();
    ctx.strokeStyle = '#0F766E';
    ctx.lineWidth = 0.24;
    ctx.setLineDash([0.8, 0.6]);
    ctx.moveTo(0, -halfH - 2.2);
    ctx.lineTo(0, halfH + 2.2);
    ctx.stroke();
    ctx.setLineDash([]);
  }

  if (isActive) {
    ctx.strokeStyle = '#0284C7';
    ctx.lineWidth = 0.35;
    ctx.strokeRect(-halfW - 1.0, -halfH - 1.0, protein.width_mm + 2.0, protein.height_mm + 2.0);
  }

  ctx.restore();

  ctx.save();
  ctx.font = '600 2.5px system-ui, sans-serif';
  ctx.textAlign = 'center';
  ctx.fillStyle = '#0F172A';
  ctx.fillText(protein.label, protein.position.x, protein.position.y - halfH - 2.8);
  ctx.restore();
}

function drawGpcrShape(
  ctx: CanvasRenderingContext2D,
  halfW: number,
  halfH: number,
  fill: string,
  accent: string
): void {
  const helices = 5;
  const barrelW = (halfW * 2) / (helices + 0.6);
  const barrelH = halfH * 1.45;

  ctx.strokeStyle = '#1D3557';
  ctx.lineWidth = 0.35;
  ctx.beginPath();
  for (let i = 0; i < helices - 1; i++) {
    const x1 = -halfW + barrelW * (i + 0.8);
    const x2 = -halfW + barrelW * (i + 1.8);
    const y = i % 2 === 0 ? -barrelH * 0.5 : barrelH * 0.5;
    const ctrlY = i % 2 === 0 ? -halfH * 1.15 : halfH * 1.15;
    ctx.moveTo(x1, y);
    ctx.quadraticCurveTo((x1 + x2) * 0.5, ctrlY, x2, y);
  }
  ctx.stroke();

  for (let i = 0; i < helices; i++) {
    const x = -halfW + barrelW * (i + 0.35);
    roundedRect(ctx, x, -barrelH * 0.5, barrelW * 0.88, barrelH, barrelW * 0.42);
    ctx.fillStyle = i % 2 === 0 ? fill : accent;
    ctx.fill();
    ctx.strokeStyle = '#1D3557';
    ctx.lineWidth = 0.28;
    ctx.stroke();
  }
}

function drawIonChannelShape(
  ctx: CanvasRenderingContext2D,
  halfW: number,
  halfH: number,
  fill: string,
  accent: string
): void {
  const lobeW = halfW * 0.72;
  roundedRect(ctx, -halfW, -halfH * 0.9, lobeW, halfH * 1.8, lobeW * 0.45);
  ctx.fillStyle = fill;
  ctx.fill();
  ctx.strokeStyle = '#1D3557';
  ctx.lineWidth = 0.32;
  ctx.stroke();

  roundedRect(ctx, halfW - lobeW, -halfH * 0.9, lobeW, halfH * 1.8, lobeW * 0.45);
  ctx.fillStyle = accent;
  ctx.fill();
  ctx.stroke();

  ctx.beginPath();
  ctx.fillStyle = '#E0F2FE';
  ctx.fillRect(-halfW + lobeW, -halfH * 0.65, (halfW - lobeW) * 2, halfH * 1.3);
}

function drawRtkShape(
  ctx: CanvasRenderingContext2D,
  halfW: number,
  halfH: number,
  fill: string,
  accent: string
): void {
  for (const side of [-1, 1]) {
    const x = side * halfW * 0.42;
    roundedRect(ctx, x - 0.85, -halfH * 0.65, 1.7, halfH * 1.3, 0.8);
    ctx.fillStyle = fill;
    ctx.fill();
    ctx.strokeStyle = '#1D3557';
    ctx.lineWidth = 0.28;
    ctx.stroke();

    ctx.beginPath();
    ctx.arc(x * 1.3, -halfH * 0.82, 2.2, 0, Math.PI * 2);
    ctx.fillStyle = accent;
    ctx.fill();
    ctx.stroke();

    ctx.beginPath();
    ctx.ellipse(x * 1.1, halfH * 0.78, 2.3, 1.8, 0, 0, Math.PI * 2);
    ctx.fillStyle = fill;
    ctx.fill();
    ctx.stroke();
  }
}

function roundedRect(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  w: number,
  h: number,
  r: number
): void {
  ctx.beginPath();
  ctx.roundRect(x, y, w, h, r);
}

function drawBezierHandles(
  ctx: CanvasRenderingContext2D,
  membrane: MembraneNode
): void {
  ctx.save();
  ctx.strokeStyle = '#0EA5E9';
  ctx.lineWidth = 0.26;
  ctx.setLineDash([1.2, 1.0]);

  ctx.beginPath();
  for (const seg of membrane.path.segments) {
    ctx.moveTo(seg.p0.x, seg.p0.y);
    ctx.bezierCurveTo(seg.p1.x, seg.p1.y, seg.p2.x, seg.p2.y, seg.p3.x, seg.p3.y);
  }
  ctx.stroke();
  ctx.setLineDash([]);

  for (const seg of membrane.path.segments) {
    ctx.beginPath();
    ctx.strokeStyle = '#94A3B8';
    ctx.lineWidth = 0.22;
    ctx.moveTo(seg.p0.x, seg.p0.y);
    ctx.lineTo(seg.p1.x, seg.p1.y);
    ctx.moveTo(seg.p3.x, seg.p3.y);
    ctx.lineTo(seg.p2.x, seg.p2.y);
    ctx.stroke();

    drawHandleDot(ctx, seg.p1, '#FFFFFF', '#0284C7', 1.15);
    drawHandleDot(ctx, seg.p2, '#FFFFFF', '#0284C7', 1.15);
    drawHandleDot(ctx, seg.p0, '#0284C7', '#FFFFFF', 1.45);
    drawHandleDot(ctx, seg.p3, '#0284C7', '#FFFFFF', 1.45);
  }

  ctx.restore();
}

function drawHandleDot(
  ctx: CanvasRenderingContext2D,
  pt: PointMm,
  fill: string,
  stroke: string,
  radius: number
): void {
  ctx.beginPath();
  ctx.arc(pt.x, pt.y, radius, 0, Math.PI * 2);
  ctx.fillStyle = fill;
  ctx.fill();
  ctx.strokeStyle = stroke;
  ctx.lineWidth = 0.32;
  ctx.stroke();
}

function drawScissorsReticle(ctx: CanvasRenderingContext2D, pt: PointMm): void {
  ctx.save();
  ctx.strokeStyle = '#DC2626';
  ctx.lineWidth = 0.4;
  ctx.beginPath();
  ctx.arc(pt.x, pt.y, 2.8, 0, Math.PI * 2);
  ctx.moveTo(pt.x - 4.2, pt.y);
  ctx.lineTo(pt.x + 4.2, pt.y);
  ctx.moveTo(pt.x, pt.y - 4.2);
  ctx.lineTo(pt.x, pt.y + 4.2);
  ctx.stroke();
  ctx.restore();
}
