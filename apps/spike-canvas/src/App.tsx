import { useCallback, useEffect, useRef, useState } from 'react';
import initWasm, { WasmBilayerEngine, kernel_version } from './wasm/biofig_wasm';
import { renderScene } from './canvasRenderer';
import {
  findControlPointHit,
  findNearestMembraneId,
  findProteinHit,
  type ControlPointHit,
} from './hitTest';
import {
  PX_PER_MM,
  type BilayerStyle,
  type FrameMetrics,
  type PointMm,
  type SceneRenderPack,
  type SceneState,
  type ToolMode,
} from './types';

type DragTarget =
  | { kind: 'control'; hit: ControlPointHit }
  | { kind: 'protein'; proteinId: string };

const BRUSH_THEMES: Record<
  string,
  Pick<BilayerStyle, 'outer_head_color' | 'inner_head_color' | 'tail_color' | 'head_stroke_color'>
> = {
  Nature: {
    outer_head_color: '#2A9D8F',
    inner_head_color: '#457B9D',
    tail_color: '#94A3B8',
    head_stroke_color: '#1D3557',
  },
  Cell: {
    outer_head_color: '#B2182B',
    inner_head_color: '#2166AC',
    tail_color: '#94A3B8',
    head_stroke_color: '#1E293B',
  },
  'Okabe-Ito': {
    outer_head_color: '#009E73',
    inner_head_color: '#56B4E9',
    tail_color: '#94A3B8',
    head_stroke_color: '#0072B2',
  },
};

export function App() {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const engineRef = useRef<WasmBilayerEngine | null>(null);
  const dragRef = useRef<DragTarget | null>(null);
  const hoverMmRef = useRef<PointMm | null>(null);
  const lastFrameRef = useRef<number>(performance.now());
  const fpsSmoothRef = useRef<number>(120);

  const [ready, setReady] = useState(false);
  const [version, setVersion] = useState('');
  const [toolMode, setToolMode] = useState<ToolMode>('select');
  const [showHandles, setShowHandles] = useState(true);
  const [activeStyle, setActiveStyle] = useState<BilayerStyle | null>(null);
  const [membraneIds, setMembraneIds] = useState<string[]>([]);
  const [metrics, setMetrics] = useState<FrameMetrics>({
    wasmMs: 0,
    drawMs: 0,
    fps: 0,
    totalLipids: 0,
    partedLipids: 0,
    clampedLipids: 0,
  });

  const redraw = useCallback(
    (overrideTool?: ToolMode, overrideHandles?: boolean) => {
      const canvas = canvasRef.current;
      const engine = engineRef.current;
      if (!canvas || !engine) {
        return;
      }

      const dpr = window.devicePixelRatio || 1;
      const rect = canvas.getBoundingClientRect();
      const targetW = Math.max(1, Math.round(rect.width * dpr));
      const targetH = Math.max(1, Math.round(rect.height * dpr));
      if (canvas.width !== targetW || canvas.height !== targetH) {
        canvas.width = targetW;
        canvas.height = targetH;
      }

      const ctx = canvas.getContext('2d');
      if (!ctx) {
        return;
      }

      const t0 = performance.now();
      const scene = engine.get_scene_state() as SceneState;
      const pack = engine.build_render_pack() as SceneRenderPack;
      const t1 = performance.now();

      ctx.save();
      ctx.scale(dpr, dpr);
      const activeProteinId =
        dragRef.current?.kind === 'protein' ? dragRef.current.proteinId : null;
      renderScene(ctx, rect.width, rect.height, scene, pack, {
        showHandles: overrideHandles ?? showHandles,
        toolMode: overrideTool ?? toolMode,
        hoverMm: hoverMmRef.current,
        activeProteinId,
      });
      ctx.restore();
      const t2 = performance.now();

      const now = t2;
      const dt = Math.max(0.5, now - lastFrameRef.current);
      lastFrameRef.current = now;
      const instantFps = Math.min(240, 1000 / dt);
      fpsSmoothRef.current = fpsSmoothRef.current * 0.85 + instantFps * 0.15;

      let parted = 0;
      let clamped = 0;
      for (const m of pack.membranes) {
        parted += m.parted_count;
        clamped += m.clamped_count;
      }

      setMembraneIds(scene.membranes.map((m) => m.id));
      if (scene.membranes.length > 0) {
        setActiveStyle(scene.membranes[0].style);
      }
      setMetrics({
        wasmMs: t1 - t0,
        drawMs: t2 - t1,
        fps: fpsSmoothRef.current,
        totalLipids: pack.total_lipids,
        partedLipids: parted,
        clampedLipids: clamped,
      });
    },
    [showHandles, toolMode]
  );

  useEffect(() => {
    let active = true;
    initWasm().then(() => {
      if (!active) {
        return;
      }
      engineRef.current = new WasmBilayerEngine();
      setVersion(kernel_version());
      setReady(true);
    });
    return () => {
      active = false;
      engineRef.current?.free();
      engineRef.current = null;
    };
  }, []);

  useEffect(() => {
    if (!ready) {
      return;
    }
    redraw();
    const onResize = () => redraw();
    window.addEventListener('resize', onResize);
    return () => window.removeEventListener('resize', onResize);
  }, [ready, redraw]);

  const toMillimeters = (event: React.PointerEvent<HTMLCanvasElement>): PointMm => {
    const rect = event.currentTarget.getBoundingClientRect();
    return {
      x: (event.clientX - rect.left) / PX_PER_MM,
      y: (event.clientY - rect.top) / PX_PER_MM,
    };
  };

  const handlePointerDown = (event: React.PointerEvent<HTMLCanvasElement>) => {
    const engine = engineRef.current;
    if (!engine) {
      return;
    }
    const pt = toMillimeters(event);
    const scene = engine.get_scene_state() as SceneState;

    if (toolMode === 'scissors') {
      const targetId = findNearestMembraneId(scene.membranes, pt, 8.0);
      if (targetId) {
        engine.scissors_cut(targetId, pt.x, pt.y);
        redraw();
      }
      return;
    }

    if (showHandles) {
      const ctrlHit = findControlPointHit(scene, pt, 3.2);
      if (ctrlHit) {
        dragRef.current = { kind: 'control', hit: ctrlHit };
        event.currentTarget.setPointerCapture(event.pointerId);
        return;
      }
    }

    const proteinHit = findProteinHit(scene.proteins, pt);
    if (proteinHit) {
      dragRef.current = { kind: 'protein', proteinId: proteinHit.id };
      event.currentTarget.setPointerCapture(event.pointerId);
      redraw();
    }
  };

  const handlePointerMove = (event: React.PointerEvent<HTMLCanvasElement>) => {
    const engine = engineRef.current;
    if (!engine) {
      return;
    }
    const pt = toMillimeters(event);
    hoverMmRef.current = pt;

    const drag = dragRef.current;
    if (drag) {
      if (drag.kind === 'control') {
        engine.move_control_point(
          drag.hit.membraneId,
          drag.hit.segmentIndex,
          drag.hit.pointIndex,
          pt.x,
          pt.y
        );
      } else {
        engine.move_protein(drag.proteinId, pt.x, pt.y);
      }
      redraw();
    } else if (toolMode === 'scissors') {
      redraw();
    }
  };

  const handlePointerUp = () => {
    if (dragRef.current) {
      dragRef.current = null;
      redraw();
    }
  };

  const applyStylePatch = (patch: Partial<BilayerStyle>) => {
    const engine = engineRef.current;
    if (!engine || !activeStyle) {
      return;
    }
    const next: BilayerStyle = { ...activeStyle, ...patch };
    for (const id of membraneIds) {
      engine.update_style(id, next);
    }
    setActiveStyle(next);
    redraw();
  };

  const loadWave = () => {
    engineRef.current?.load_wave_preset();
    setToolMode('select');
    redraw('select', showHandles);
  };

  const loadVesicle = () => {
    engineRef.current?.load_vesicle_preset();
    setToolMode('select');
    redraw('select', showHandles);
  };

  const explodeAll = () => {
    const engine = engineRef.current;
    if (!engine) {
      return;
    }
    for (const id of membraneIds) {
      engine.explode_membrane(id);
    }
    redraw();
  };

  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden bg-slate-950 text-slate-100">
      <header className="flex items-center justify-between border-b border-slate-800 bg-slate-900/90 px-4 py-2.5">
        <div className="flex items-center gap-3">
          <span className="rounded-md bg-teal-500/20 px-2 py-0.5 text-xs font-semibold text-teal-300">
            Phase 0 Spike
          </span>
          <h1 className="text-sm font-semibold tracking-tight text-white">
            SciPlate Rust-WASM Bilayer &amp; Protein Snapping Engine
          </h1>
          {ready && (
            <span className="text-xs text-slate-400">kernel v{version}</span>
          )}
        </div>

        <div className="flex items-center gap-3 text-xs">
          <MetricBadge label="WASM" value={`${metrics.wasmMs.toFixed(2)} ms`} />
          <MetricBadge label="Draw" value={`${metrics.drawMs.toFixed(2)} ms`} />
          <MetricBadge label="Lipids" value={`${metrics.totalLipids}`} />
          <MetricBadge label="Parted" value={`${metrics.partedLipids}`} />
          <MetricBadge label="Clamped" value={`${metrics.clampedLipids}`} />
        </div>
      </header>

      <div className="flex min-h-0 flex-1">
        <aside className="flex w-72 shrink-0 flex-col gap-4 overflow-y-auto border-r border-slate-800 bg-slate-900 p-4 text-xs">
          <section className="space-y-2">
            <h2 className="font-semibold uppercase tracking-wider text-slate-400">
              Tools
            </h2>
            <div className="grid grid-cols-2 gap-2">
              <button
                type="button"
                onClick={() => {
                  setToolMode('select');
                  redraw('select', showHandles);
                }}
                className={`rounded-lg border px-3 py-2 font-medium transition ${
                  toolMode === 'select'
                    ? 'border-sky-400 bg-sky-500/20 text-sky-200'
                    : 'border-slate-700 bg-slate-800 text-slate-300 hover:bg-slate-700'
                }`}
              >
                Select / Drag
              </button>
              <button
                type="button"
                onClick={() => {
                  setToolMode('scissors');
                  redraw('scissors', showHandles);
                }}
                className={`rounded-lg border px-3 py-2 font-medium transition ${
                  toolMode === 'scissors'
                    ? 'border-rose-400 bg-rose-500/20 text-rose-200'
                    : 'border-slate-700 bg-slate-800 text-slate-300 hover:bg-slate-700'
                }`}
              >
                Scissors Cut
              </button>
            </div>

            <div className="grid grid-cols-2 gap-2 pt-1">
              <button
                type="button"
                onClick={loadWave}
                className="rounded-lg border border-slate-700 bg-slate-800 px-3 py-1.5 text-slate-200 hover:bg-slate-700"
              >
                Wave Preset
              </button>
              <button
                type="button"
                onClick={loadVesicle}
                className="rounded-lg border border-slate-700 bg-slate-800 px-3 py-1.5 text-slate-200 hover:bg-slate-700"
              >
                Vesicle Loop
              </button>
            </div>

            <div className="flex items-center justify-between pt-1">
              <label className="flex items-center gap-2 text-slate-300">
                <input
                  type="checkbox"
                  checked={showHandles}
                  onChange={(e) => {
                    const next = e.target.checked;
                    setShowHandles(next);
                    redraw(toolMode, next);
                  }}
                />
                Show Bezier Handles
              </label>
              <button
                type="button"
                onClick={explodeAll}
                disabled={membraneIds.length === 0}
                className="rounded-md border border-amber-500/40 bg-amber-500/15 px-2.5 py-1 font-medium text-amber-200 hover:bg-amber-500/25 disabled:opacity-40"
              >
                Explode Brush
              </button>
            </div>
          </section>

          {activeStyle && (
            <section className="space-y-3 border-t border-slate-800 pt-4">
              <h2 className="font-semibold uppercase tracking-wider text-slate-400">
                Bilayer Parameters (mm)
              </h2>

              <SliderControl
                label="Head Radius"
                value={activeStyle.head_radius_mm}
                min={0.8}
                max={2.4}
                step={0.05}
                onChange={(v) => applyStylePatch({ head_radius_mm: v })}
              />
              <SliderControl
                label="Head Gap"
                value={activeStyle.head_gap_mm}
                min={0.05}
                max={1.5}
                step={0.05}
                onChange={(v) => applyStylePatch({ head_gap_mm: v })}
              />
              <SliderControl
                label="Bilayer Thickness"
                value={activeStyle.bilayer_thickness_mm}
                min={5.5}
                max={14.0}
                step={0.2}
                onChange={(v) => applyStylePatch({ bilayer_thickness_mm: v })}
              />

              <div className="space-y-2 pt-2">
                <span className="block font-medium text-slate-300">
                  Journal Brush Palette
                </span>
                <div className="flex gap-1.5">
                  {Object.entries(BRUSH_THEMES).map(([name, colors]) => (
                    <button
                      key={name}
                      type="button"
                      onClick={() => applyStylePatch(colors)}
                      className="flex-1 rounded-md border border-slate-700 bg-slate-800 px-2 py-1 text-slate-200 hover:bg-slate-700"
                    >
                      {name}
                    </button>
                  ))}
                </div>
                <div className="grid grid-cols-3 gap-2 pt-1">
                  <ColorField
                    label="Outer"
                    value={activeStyle.outer_head_color}
                    onChange={(v) => applyStylePatch({ outer_head_color: v })}
                  />
                  <ColorField
                    label="Inner"
                    value={activeStyle.inner_head_color}
                    onChange={(v) => applyStylePatch({ inner_head_color: v })}
                  />
                  <ColorField
                    label="Tails"
                    value={activeStyle.tail_color}
                    onChange={(v) => applyStylePatch({ tail_color: v })}
                  />
                </div>
              </div>
            </section>
          )}

          <section className="mt-auto space-y-1.5 border-t border-slate-800 pt-3 text-[11px] text-slate-400">
            <p>Drag blue Bezier anchors/handles to bend membranes and test concave curvature clamping.</p>
            <p>Drag GPCR, Ion Channel, or RTK Dimer near any membrane to snap, align to normal, and part lipids.</p>
            <p>Switch to Scissors Cut and click a membrane to split it and re-bind snapped proteins.</p>
          </section>
        </aside>

        <main className="relative flex-1 bg-slate-200">
          <canvas
            ref={canvasRef}
            onPointerDown={handlePointerDown}
            onPointerMove={handlePointerMove}
            onPointerUp={handlePointerUp}
            onPointerCancel={handlePointerUp}
            className={`h-full w-full touch-none ${
              toolMode === 'scissors' ? 'cursor-crosshair' : 'cursor-default'
            }`}
          />
          {!ready && (
            <div className="absolute inset-0 flex items-center justify-center bg-slate-950/70 text-sm text-slate-200">
              Loading Rust WASM kernel...
            </div>
          )}
        </main>
      </div>
    </div>
  );
}

function MetricBadge({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-md border border-slate-700 bg-slate-800 px-2.5 py-1">
      <span className="text-slate-400">{label}: </span>
      <span className="font-mono font-semibold text-sky-300">{value}</span>
    </div>
  );
}

function SliderControl({
  label,
  value,
  min,
  max,
  step,
  onChange,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  onChange: (value: number) => void;
}) {
  return (
    <label className="block space-y-1">
      <div className="flex justify-between text-slate-300">
        <span>{label}</span>
        <span className="font-mono text-sky-300">{value.toFixed(2)} mm</span>
      </div>
      <input
        type="range"
        min={min}
        max={max}
        step={step}
        value={value}
        onChange={(e) => onChange(parseFloat(e.target.value))}
        className="w-full accent-sky-400"
      />
    </label>
  );
}

function ColorField({
  label,
  value,
  onChange,
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
}) {
  return (
    <label className="flex flex-col items-center gap-1 rounded-md border border-slate-700 bg-slate-800 p-1.5">
      <input
        type="color"
        value={value}
        onChange={(e) => onChange(e.target.value)}
        className="h-6 w-full cursor-pointer rounded border-0 bg-transparent"
      />
      <span className="text-[10px] text-slate-300">{label}</span>
    </label>
  );
}
