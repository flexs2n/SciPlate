import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import initWasm, {
  WasmBiofigEditor,
  journal_presets,
  list_brand_kits,
  list_templates,
  normalize_svg_to_palette,
  scientific_symbols,
} from './wasm/biofig_wasm';
import { GraphingStudioModal, type PlotCommitRequest } from './GraphingStudioModal';
import { Mol3dStudioModal, type Mol3dBakeRequest } from './Mol3dStudioModal';
import { clientToArtboardMm, renderStudioDocument } from './canvasRenderer';
import { findNearestMembrane, hitTestControlHandle, hitTestNode, type ControlHandleHit } from './hitTest';
import {
  exportNativeFigure,
  isTauriRuntime,
  searchNativeIcons,
  subscribeLiveFileReload,
} from './tauriBridge';
import type {
  BiofigDocument,
  BrandKitTheme,
  CanvasFrame,
  IconNode,
  IconRecord,
  JournalSpec,
  LicensePolicy,
  Mol3dNode,
  PlotNode,
  PointMm,
  PreflightReport,
  SceneNode,
  StudioTool,
  TemplateInfo,
} from './types';

type LeftTab = 'tools' | 'icons' | 'templates' | 'symbols';
type RightTab = 'inspector' | 'preflight';
type CreditTab = 'plain' | 'markdown' | 'bibtex';

type DragState =
  | { kind: 'handle'; hit: ControlHandleHit }
  | { kind: 'protein'; id: string }
  | { kind: 'node'; id: string; lastMm: PointMm }
  | { kind: 'eraser'; nodeId: string; strokeId: string; points: PointMm[] };

const COLOR_ROLES = ['navy', 'teal', 'coral', 'amber', 'slate', 'plum'];

export function App() {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const editorRef = useRef<WasmBiofigEditor | null>(null);
  const dragRef = useRef<DragState | null>(null);
  const hoverMmRef = useRef<PointMm | null>(null);
  const iconImagesRef = useRef<Map<string, HTMLImageElement>>(new Map());
  const iconFingerprintsRef = useRef<Map<string, string>>(new Map());
  const nextIdRef = useRef<number>(500);

  const [ready, setReady] = useState(false);
  const [doc, setDoc] = useState<BiofigDocument | null>(null);
  const [preflight, setPreflight] = useState<PreflightReport | null>(null);
  const [presets, setPresets] = useState<JournalSpec[]>([]);
  const [templates, setTemplates] = useState<TemplateInfo[]>([]);
  const [brandKits, setBrandKits] = useState<BrandKitTheme[]>([]);
  const [symbols, setSymbols] = useState<Array<[string, string]>>([]);
  const [molModalOpen, setMolModalOpen] = useState(false);
  const [editingMolNode, setEditingMolNode] = useState<Mol3dNode | null>(null);
  const [graphModalOpen, setGraphModalOpen] = useState(false);
  const [editingPlotNode, setEditingPlotNode] = useState<PlotNode | null>(null);
  const [canUndo, setCanUndo] = useState(false);
  const [canRedo, setCanRedo] = useState(false);

  const [tool, setTool] = useState<StudioTool>('select');
  const [leftTab, setLeftTab] = useState<LeftTab>('tools');
  const [rightTab, setRightTab] = useState<RightTab>('inspector');
  const [creditTab, setCreditTab] = useState<CreditTab>('plain');
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const [activeArtboardId, setActiveArtboardId] = useState<string>('board_1');
  const [showHandles, setShowHandles] = useState(true);
  const [zoom, setZoom] = useState(1.25);
  const [statusMessage, setStatusMessage] = useState('Ready — Rust-WASM kernel active');

  const [iconQuery, setIconQuery] = useState('');
  const [icons, setIcons] = useState<IconRecord[]>([]);
  const [wasmMs, setWasmMs] = useState(0);

  const syncIconImages = useCallback((document: BiofigDocument, onLoaded: () => void) => {
    const editor = editorRef.current;
    if (!editor) {
      return;
    }
    for (const node of document.nodes) {
      if (node.node_type === 'mol3d') {
        const fp = `mol3d:${node.cached_svg.length}:${node.camera_quaternion.join(',')}:${node.representation}`;
        if (iconFingerprintsRef.current.get(node.id) === fp) {
          continue;
        }
        iconFingerprintsRef.current.set(node.id, fp);
        const img = new Image();
        img.onload = onLoaded;
        img.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(node.cached_svg)}`;
        iconImagesRef.current.set(node.id, img);
        continue;
      }
      if (node.node_type === 'plot') {
        const fp = `plot:${node.cached_svg.length}:${node.summary_line}:${node.kind}`;
        if (iconFingerprintsRef.current.get(node.id) === fp) {
          continue;
        }
        iconFingerprintsRef.current.set(node.id, fp);
        const img = new Image();
        img.onload = onLoaded;
        img.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(node.cached_svg)}`;
        iconImagesRef.current.set(node.id, img);
        continue;
      }
      if (node.node_type !== 'icon') {
        continue;
      }
      const asset = document.assets[node.asset_ref];
      if (!asset) {
        continue;
      }
      const fingerprint = `${node.asset_ref}:${JSON.stringify(node.role_overrides)}:${JSON.stringify(node.group_overrides)}:${asset.svg_inline.length}`;
      if (iconFingerprintsRef.current.get(node.id) === fingerprint) {
        continue;
      }
      iconFingerprintsRef.current.set(node.id, fingerprint);
      const styledSvg = editor.render_styled_icon_svg(node.id);
      const img = new Image();
      img.onload = onLoaded;
      img.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(styledSvg)}`;
      iconImagesRef.current.set(node.id, img);
    }
  }, []);

  const refreshView = useCallback(
    (
      overrideTool?: StudioTool,
      overrideSelected?: string[],
      overrideZoom?: number,
      overrideArtboardId?: string
    ) => {
      const editor = editorRef.current;
      const canvas = canvasRef.current;
      if (!editor || !canvas) {
        return;
      }
      const t0 = performance.now();
      const nextDoc = editor.get_document() as BiofigDocument;
      const frame = editor.build_canvas_frame() as CanvasFrame;
      const report = editor.run_preflight() as PreflightReport;
      const resolvedBoardId =
        overrideArtboardId ??
        (nextDoc.artboards.some((b) => b.id === activeArtboardId)
          ? activeArtboardId
          : (nextDoc.artboards[0]?.id ?? 'board_1'));
      const posterSections = editor.poster_section_rects(resolvedBoardId) as Record<
        string,
        { x: number; y: number; width: number; height: number }
      >;
      const t1 = performance.now();

      if (resolvedBoardId !== activeArtboardId) {
        setActiveArtboardId(resolvedBoardId);
      }
      setWasmMs(t1 - t0);
      setDoc(nextDoc);
      setPreflight(report);
      setCanUndo(editor.can_undo());
      setCanRedo(editor.can_redo());

      syncIconImages(nextDoc, () => {
        const currentEditor = editorRef.current;
        const currentCanvas = canvasRef.current;
        if (!currentEditor || !currentCanvas) {
          return;
        }
        const ctx2 = currentCanvas.getContext('2d');
        if (!ctx2) {
          return;
        }
        const dpr2 = window.devicePixelRatio || 1;
        const rect2 = currentCanvas.getBoundingClientRect();
        ctx2.save();
        ctx2.scale(dpr2, dpr2);
        renderStudioDocument(
          ctx2,
          rect2.width,
          rect2.height,
          currentEditor.get_document() as BiofigDocument,
          currentEditor.build_canvas_frame() as CanvasFrame,
          {
            artboardId: resolvedBoardId,
            zoom: overrideZoom ?? zoom,
            selectedIds: new Set(overrideSelected ?? selectedIds),
            showHandles,
            tool: overrideTool ?? tool,
            hoverMm: hoverMmRef.current,
            iconImages: iconImagesRef.current,
            posterSections: currentEditor.poster_section_rects(resolvedBoardId) as Record<
              string,
              { x: number; y: number; width: number; height: number }
            >,
          }
        );
        ctx2.restore();
      });

      const dpr = window.devicePixelRatio || 1;
      const rect = canvas.getBoundingClientRect();
      const w = Math.max(1, Math.round(rect.width * dpr));
      const h = Math.max(1, Math.round(rect.height * dpr));
      if (canvas.width !== w || canvas.height !== h) {
        canvas.width = w;
        canvas.height = h;
      }
      const ctx = canvas.getContext('2d');
      if (!ctx) {
        return;
      }
      ctx.save();
      ctx.scale(dpr, dpr);
      renderStudioDocument(ctx, rect.width, rect.height, nextDoc, frame, {
        artboardId: resolvedBoardId,
        zoom: overrideZoom ?? zoom,
        selectedIds: new Set(overrideSelected ?? selectedIds),
        showHandles,
        tool: overrideTool ?? tool,
        hoverMm: hoverMmRef.current,
        iconImages: iconImagesRef.current,
        posterSections,
      });
      ctx.restore();
    },
    [activeArtboardId, selectedIds, showHandles, syncIconImages, tool, zoom]
  );

  useEffect(() => {
    let active = true;
    initWasm().then(() => {
      if (!active) {
        return;
      }
      editorRef.current = new WasmBiofigEditor();
      setPresets(journal_presets() as JournalSpec[]);
      setTemplates(list_templates() as TemplateInfo[]);
      setBrandKits(list_brand_kits() as BrandKitTheme[]);
      setSymbols(scientific_symbols() as Array<[string, string]>);
      setReady(true);
    });
    return () => {
      active = false;
      editorRef.current?.free();
      editorRef.current = null;
    };
  }, []);

  useEffect(() => {
    if (!ready) {
      return;
    }
    refreshView();
    const onResize = () => refreshView();
    window.addEventListener('resize', onResize);
    return () => window.removeEventListener('resize', onResize);
  }, [ready, refreshView]);

  useEffect(() => {
    if (!ready) {
      return;
    }
    let unlisten: (() => void) | null = null;
    subscribeLiveFileReload((rawJson) => {
      const editor = editorRef.current;
      if (!editor) {
        return;
      }
      try {
        editor.load_json(rawJson);
        setStatusMessage('Live-reloaded .biofig from external MCP / disk update');
        refreshView();
      } catch (err) {
        setStatusMessage(`Reload failed: ${String(err)}`);
      }
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      unlisten?.();
    };
  }, [ready, refreshView]);

  useEffect(() => {
    if (!doc) {
      return;
    }
    searchNativeIcons(iconQuery, doc.meta.license_policy, 24).then(setIcons);
  }, [doc?.meta.license_policy, iconQuery]);

  const nextId = (prefix: string): string => {
    nextIdRef.current += 1;
    return `${prefix}_${nextIdRef.current}`;
  };

  const execute = (command: unknown, status?: string) => {
    const editor = editorRef.current;
    if (!editor) {
      return;
    }
    editor.execute_command(command);
    if (status) {
      setStatusMessage(status);
    }
    refreshView();
  };

  const selectedNode: SceneNode | null = useMemo(() => {
    if (!doc || selectedIds.length === 0) {
      return null;
    }
    return doc.nodes.find((n) => n.id === selectedIds[0]) ?? null;
  }, [doc, selectedIds]);

  const insertPresetNode = (kind: StudioTool, at: PointMm) => {
    const boardId = doc?.artboards[0]?.id ?? 'board_1';
    if (kind === 'add_antibody') {
      const id = nextId('antibody');
      execute(
        {
          command: 'add_node',
          artboard_id: boardId,
          node: {
            node_type: 'antibody',
            id,
            label: 'IgG Antibody',
            position: at,
            rotation_rad: 0,
            scale: 1,
            fab_left_color: '#2A9D8F',
            fab_right_color: '#2A9D8F',
            fc_color: '#457B9D',
            hinge_color: '#E9C46A',
            stroke_color: '#1D3557',
            fab_left_label: 'Fab',
            fab_right_label: 'Fab',
            fc_label: 'Fc',
            conjugate: { kind: 'fluorophore', label: 'AF488', color: '#E76F51' },
          },
        },
        `Added IgG Antibody (${id})`
      );
      setSelectedIds([id]);
    } else if (kind === 'add_text') {
      const id = nextId('text');
      execute(
        {
          command: 'add_node',
          artboard_id: boardId,
          node: {
            node_type: 'rich_text',
            id,
            position: at,
            font_family: 'Liberation Sans',
            font_size_pt: 8.5,
            line_height: 1.25,
            default_color: '#1D3557',
            align: 'left',
            max_width_mm: null,
            spans: [
              { text: 'Mg', bold: true, italic: false, script: 'normal', color: null, hyperlink: null },
              { text: '2+', bold: true, italic: false, script: 'superscript', color: null, hyperlink: null },
              { text: ' ATPase', bold: false, italic: false, script: 'normal', color: null, hyperlink: null },
            ],
          },
        },
        `Added Scientific Text (${id})`
      );
      setSelectedIds([id]);
    } else if (kind === 'add_table') {
      const id = nextId('table');
      execute(
        {
          command: 'add_node',
          artboard_id: boardId,
          node: {
            node_type: 'table',
            id,
            position: at,
            col_widths_mm: [22, 18],
            row_heights_mm: [7, 6.5],
            font_family: 'Liberation Sans',
            font_size_pt: 6.5,
            border_color: '#94A3B8',
            text_color: '#0F172A',
            header_bg_color: '#E2E8F0',
            cells: [
              { row: 0, col: 0, row_span: 1, col_span: 1, text: 'Group', bold: true, background_color: '#E2E8F0', align: 'left' },
              { row: 0, col: 1, row_span: 1, col_span: 1, text: 'p-value', bold: true, background_color: '#E2E8F0', align: 'right' },
              { row: 1, col: 0, row_span: 1, col_span: 1, text: 'Treated', bold: false, background_color: null, align: 'left' },
              { row: 1, col: 1, row_span: 1, col_span: 1, text: '< 0.001', bold: false, background_color: null, align: 'right' },
            ],
          },
        },
        `Added Native Table (${id})`
      );
      setSelectedIds([id]);
    } else if (
      kind === 'add_dna' ||
      kind === 'add_rna' ||
      kind === 'add_vessel' ||
      kind === 'add_cells'
    ) {
      const brushKind =
        kind === 'add_dna'
          ? 'dna_double_helix'
          : kind === 'add_rna'
            ? 'rna_polypeptide'
            : kind === 'add_vessel'
              ? 'blood_vessel'
              : 'cell_layer';
      const id = nextId(brushKind);
      execute(
        {
          command: 'add_node',
          artboard_id: boardId,
          node: {
            node_type: 'parametric_brush',
            id,
            name: brushKind.replace(/_/g, ' '),
            kind: brushKind,
            path: {
              segments: [
                {
                  p0: { x: at.x - 28, y: at.y },
                  p1: { x: at.x - 10, y: at.y - 8 },
                  p2: { x: at.x + 10, y: at.y + 8 },
                  p3: { x: at.x + 28, y: at.y },
                },
              ],
              closed: false,
            },
            style:
              brushKind === 'blood_vessel'
                ? {
                    primary_color: '#C1121F',
                    secondary_color: '#FDE2E4',
                    accent_color: '#B2182B',
                    stroke_color: '#780000',
                    amplitude_mm: 4.5,
                    wavelength_mm: 16,
                    radius_mm: 2.1,
                    spacing_mm: 7.5,
                  }
                : {
                    primary_color: '#1D3557',
                    secondary_color: '#2A9D8F',
                    accent_color: '#E76F51',
                    stroke_color: '#1D3557',
                    amplitude_mm: 3.4,
                    wavelength_mm: 18,
                    radius_mm: 1.5,
                    spacing_mm: brushKind === 'cell_layer' ? 7.8 : 3.2,
                  },
          },
        },
        `Added ${brushKind.replace(/_/g, ' ')}`
      );
      setSelectedIds([id]);
    }
    setTool('select');
  };

  const handlePointerDown = (event: React.PointerEvent<HTMLCanvasElement>) => {
    const editor = editorRef.current;
    if (!editor || !doc) {
      return;
    }
    const rect = event.currentTarget.getBoundingClientRect();
    const pt = clientToArtboardMm(event.clientX, event.clientY, rect, doc, activeArtboardId, zoom);

    if (tool.startsWith('add_')) {
      insertPresetNode(tool, pt);
      return;
    }

    if (tool === 'scissors') {
      const membraneId = findNearestMembrane(doc, pt, 8.0);
      if (membraneId) {
        execute(
          { command: 'scissors_cut_membrane', membrane_id: membraneId, point: pt },
          `Split ${membraneId} with Scissors Cut`
        );
      }
      return;
    }

    if (tool === 'eraser') {
      const frame = editor.build_canvas_frame() as CanvasFrame;
      const targetId = selectedIds[0] ?? hitTestNode(doc, frame, pt);
      const targetNode = doc.nodes.find((n) => n.id === targetId);
      if (targetNode && (targetNode.node_type === 'icon' || targetNode.node_type === 'shape')) {
        const localPt =
          targetNode.node_type === 'icon'
            ? { x: pt.x - targetNode.position.x, y: pt.y - targetNode.position.y }
            : pt;
        dragRef.current = {
          kind: 'eraser',
          nodeId: targetNode.id,
          strokeId: nextId('erase'),
          points: [localPt],
        };
        event.currentTarget.setPointerCapture(event.pointerId);
      }
      return;
    }

    if (showHandles) {
      const handleHit = hitTestControlHandle(doc, pt, 3.0);
      if (handleHit) {
        dragRef.current = { kind: 'handle', hit: handleHit };
        event.currentTarget.setPointerCapture(event.pointerId);
        return;
      }
    }

    const frame = editor.build_canvas_frame() as CanvasFrame;
    const hitId = hitTestNode(doc, frame, pt);
    if (hitId) {
      const nextSelection = event.shiftKey
        ? Array.from(new Set([...selectedIds, hitId]))
        : [hitId];
      setSelectedIds(nextSelection);
      const hitNode = doc.nodes.find((n) => n.id === hitId);
      if (hitNode?.node_type === 'protein') {
        dragRef.current = { kind: 'protein', id: hitId };
      } else {
        dragRef.current = { kind: 'node', id: hitId, lastMm: pt };
      }
      event.currentTarget.setPointerCapture(event.pointerId);
      refreshView(tool, nextSelection);
    } else {
      setSelectedIds([]);
      refreshView(tool, []);
    }
  };

  const handlePointerMove = (event: React.PointerEvent<HTMLCanvasElement>) => {
    const editor = editorRef.current;
    if (!editor || !doc) {
      return;
    }
    const rect = event.currentTarget.getBoundingClientRect();
    const pt = clientToArtboardMm(event.clientX, event.clientY, rect, doc, activeArtboardId, zoom);
    hoverMmRef.current = pt;

    const drag = dragRef.current;
    if (!drag) {
      if (tool === 'scissors' || tool === 'eraser') {
        refreshView();
      }
      return;
    }

    if (drag.kind === 'handle') {
      editor.move_membrane_control_point(
        drag.hit.membraneId,
        drag.hit.segmentIndex,
        drag.hit.pointIndex,
        pt.x,
        pt.y
      );
      refreshView();
    } else if (drag.kind === 'protein') {
      editor.move_protein_with_snap(drag.id, pt.x, pt.y);
      refreshView();
    } else if (drag.kind === 'node') {
      const dx = pt.x - drag.lastMm.x;
      const dy = pt.y - drag.lastMm.y;
      drag.lastMm = pt;
      editor.translate_nodes_live(selectedIds.length > 0 ? selectedIds : [drag.id], dx, dy);
      refreshView();
    } else if (drag.kind === 'eraser') {
      const target = doc.nodes.find((n) => n.id === drag.nodeId);
      if (target) {
        const localPt =
          target.node_type === 'icon'
            ? { x: pt.x - target.position.x, y: pt.y - target.position.y }
            : pt;
        drag.points.push(localPt);
      }
      refreshView();
    }
  };

  const handlePointerUp = () => {
    const drag = dragRef.current;
    dragRef.current = null;
    if (drag?.kind === 'eraser' && drag.points.length > 0) {
      execute(
        {
          command: 'add_eraser_stroke',
          node_id: drag.nodeId,
          stroke: {
            id: drag.strokeId,
            radius_mm: 2.2,
            points: drag.points,
          },
        },
        `Applied non-destructive vector eraser mask to ${drag.nodeId}`
      );
    }
  };

  const placeRegistryIcon = (record: IconRecord) => {
    const editor = editorRef.current;
    if (!editor || !doc) {
      return;
    }
    const normalized = normalize_svg_to_palette(
      record.svg_inline,
      doc.meta.palette_slug,
      record.spdx
    ) as { svg: string };
    editor.register_asset({
      id: record.id,
      name: record.name,
      source: record.source,
      author: record.author,
      spdx: record.spdx,
      doi: null,
      url: record.url,
      sha256: record.sha256,
      origin: 'registry',
      modified_by_normalizer: true,
      svg_inline: normalized.svg,
    });
    const iconId = nextId('icon');
    const board = doc.artboards[0];
    execute(
      {
        command: 'add_node',
        artboard_id: board?.id ?? 'board_1',
        node: {
          node_type: 'icon',
          id: iconId,
          name: record.name,
          asset_ref: record.id,
          position: { x: (board?.width_mm ?? 180) * 0.5, y: (board?.height_mm ?? 120) * 0.5 },
          width_mm: 24,
          height_mm: 24,
          rotation_rad: 0,
          opacity: 1,
          snapped_membrane_id: null,
          snapped_arc_length: null,
          group_overrides: {},
          role_overrides: {},
          eraser_strokes: [],
        },
      },
      `Inserted normalized icon "${record.name}" (${record.spdx})`
    );
    setSelectedIds([iconId]);
  };

  const handleLocalSvgUpload = async (event: React.ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    const editor = editorRef.current;
    if (!file || !editor || !doc) {
      return;
    }
    const rawSvg = await file.text();
    const normalized = normalize_svg_to_palette(rawSvg, doc.meta.palette_slug, null) as {
      svg: string;
    };
    const assetId = nextId('local_svg');
    editor.register_asset({
      id: assetId,
      name: file.name.replace(/\.svg$/i, ''),
      source: 'Local Import',
      author: 'Unverified',
      spdx: null,
      doi: null,
      url: null,
      sha256: assetId,
      origin: 'local_unverified',
      modified_by_normalizer: true,
      svg_inline: normalized.svg,
    });
    const iconId = nextId('icon');
    execute(
      {
        command: 'add_node',
        artboard_id: doc.artboards[0]?.id ?? 'board_1',
        node: {
          node_type: 'icon',
          id: iconId,
          name: file.name,
          asset_ref: assetId,
          position: { x: 88, y: 65 },
          width_mm: 24,
          height_mm: 24,
          rotation_rad: 0,
          opacity: 1,
          snapped_membrane_id: null,
          snapped_arc_length: null,
          group_overrides: {},
          role_overrides: {},
          eraser_strokes: [],
        },
      },
      `Imported "${file.name}" with Unverified License badge`
    );
    setSelectedIds([iconId]);
    setRightTab('preflight');
  };

  const downloadFile = (filename: string, content: string, mime: string) => {
    const blob = new Blob([content], { type: mime });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = filename;
    a.click();
    URL.revokeObjectURL(url);
  };

  const handleBakeMol3d = (req: Mol3dBakeRequest) => {
    const editor = editorRef.current;
    if (!editor || !doc) {
      return;
    }
    const existing = doc.nodes.find((n) => n.id === req.id);
    const pos =
      existing && existing.node_type === 'mol3d'
        ? existing.position
        : {
            x: (doc.artboards[0]?.width_mm ?? 180) * 0.72,
            y: (doc.artboards[0]?.height_mm ?? 120) * 0.32,
          };
    editor.upsert_mol3d_node({
      id: req.id,
      label: req.label,
      format: req.format,
      content: req.content,
      x_mm: pos.x,
      y_mm: pos.y,
      size_mm: existing && existing.node_type === 'mol3d' ? existing.width_mm : 32,
      representation: req.representation,
      show_ligands: req.show_ligands,
      camera_quaternion: req.camera_quaternion,
    });
    setMolModalOpen(false);
    setEditingMolNode(null);
    setSelectedIds([req.id]);
    setStatusMessage(`Baked 3D structure "${req.label}" (${req.representation})`);
    refreshView(tool, [req.id]);
  };

  const handleCommitPlot = (req: PlotCommitRequest) => {
    const editor = editorRef.current;
    if (!editor) {
      return;
    }
    const x = editingPlotNode ? editingPlotNode.position.x : 94;
    const y = editingPlotNode ? editingPlotNode.position.y : 58;
    const summary = editor.upsert_plot_and_dataset(
      activeArtboardId,
      req.dataset,
      req.plotId,
      req.plotKind,
      x,
      y,
      req.style
    );
    setGraphModalOpen(false);
    setEditingPlotNode(null);
    setSelectedIds([req.plotId]);
    setStatusMessage(`Embedded live plot (${summary})`);
    refreshView(tool, [req.plotId]);
  };

  const handleCanvasDoubleClick = (event: React.MouseEvent<HTMLCanvasElement>) => {
    const editor = editorRef.current;
    if (!editor || !doc) {
      return;
    }
    const rect = event.currentTarget.getBoundingClientRect();
    const pt = clientToArtboardMm(event.clientX, event.clientY, rect, doc, activeArtboardId, zoom);
    const frame = editor.build_canvas_frame() as CanvasFrame;
    const hitId = hitTestNode(doc, frame, pt);
    const node = doc.nodes.find((n) => n.id === hitId);
    if (node && node.node_type === 'mol3d') {
      setEditingMolNode(node);
      setMolModalOpen(true);
    } else if (node && node.node_type === 'plot') {
      setEditingPlotNode(node);
      setGraphModalOpen(true);
    }
  };

  const handleExportSvg = () => {
    const editor = editorRef.current;
    if (!editor) {
      return;
    }
    const svg = editor.export_artboard_svg(activeArtboardId);
    downloadFile(`${activeArtboardId}.svg`, svg, 'image/svg+xml');
    setStatusMessage(`Exported editable vector SVG (${activeArtboardId})`);
  };

  const handleExportPptx = async () => {
    if (!doc) {
      return;
    }
    if (!isTauriRuntime()) {
      setStatusMessage('Run inside Tauri desktop or CLI (`sciplate export --format pptx`) for native OOXML .pptx');
      return;
    }
    try {
      const files = await exportNativeFigure(
        doc,
        ['pptx'],
        './build',
        'sciplate_deck',
        300,
        false
      );
      setStatusMessage(`Exported native OOXML PowerPoint: ${files[0] ?? 'sciplate_deck.pptx'}`);
    } catch (err) {
      setStatusMessage(`PPTX export failed: ${String(err)}`);
    }
  };

  const switchMode = (mode: 'illustration' | 'poster' | 'slides') => {
    const editor = editorRef.current;
    if (!editor) {
      return;
    }
    editor.switch_document_mode(mode);
    const nextDoc = editor.get_document() as BiofigDocument;
    const firstId = nextDoc.artboards[0]?.id ?? 'board_1';
    setActiveArtboardId(firstId);
    setSelectedIds([]);
    const nextZoom = mode === 'slides' ? 0.85 : mode === 'poster' ? 0.3 : 1.25;
    setZoom(nextZoom);
    setStatusMessage(`Switched mode to ${mode}`);
    refreshView(tool, [], nextZoom, firstId);
  };

  const activeBoard = doc?.artboards.find((b) => b.id === activeArtboardId) ?? doc?.artboards[0] ?? null;

  const handleSaveBiofig = () => {
    const editor = editorRef.current;
    if (!editor) {
      return;
    }
    const json = editor.export_canonical_json();
    downloadFile('figure.biofig', json, 'application/json');
    setStatusMessage('Saved canonical .biofig JSON');
  };

  const handleNativeExport = async () => {
    if (!doc) {
      return;
    }
    if (!isTauriRuntime()) {
      handleExportSvg();
      return;
    }
    try {
      const files = await exportNativeFigure(
        doc,
        ['svg', 'pdf', 'png', 'tiff'],
        './build',
        'sciplate_figure',
        600,
        true
      );
      setStatusMessage(`Exported ${files.length} publication files to ./build`);
    } catch (err) {
      setStatusMessage(`Export blocked: ${String(err)}`);
      setRightTab('preflight');
    }
  };

  const selectAllSameIcon = (icon: IconNode) => {
    const editor = editorRef.current;
    if (!editor) {
      return;
    }
    const ids = editor.select_all_same_icon(icon.asset_ref) as string[];
    setSelectedIds(ids);
    setStatusMessage(`Selected ${ids.length} instance(s) of ${icon.asset_ref}`);
    refreshView(tool, ids);
  };

  const replaceSelectedIcons = (newAssetRef: string) => {
    if (selectedIds.length === 0) {
      return;
    }
    execute(
      {
        command: 'replace_icon_in_place',
        node_ids: selectedIds,
        new_asset_ref: newAssetRef,
      },
      `Replaced ${selectedIds.length} icon(s) in-place`
    );
  };

  const applyRoleColorOverride = (icon: IconNode, role: string, fill: string) => {
    execute(
      {
        command: 'set_sub_icon_role_override',
        node_id: icon.id,
        role,
        override_spec: {
          fill_color: fill,
          stroke_color: null,
          visible: true,
          translate_x_mm: 0,
          translate_y_mm: 0,
          scale: 1,
        },
      },
      `Recolored sub-icon role "${role}" to ${fill}`
    );
  };

  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden bg-slate-950 text-slate-100">
      <header className="flex items-center justify-between gap-3 border-b border-slate-800 bg-slate-900 px-3 py-2 text-xs">
        <div className="flex items-center gap-2">
          <span className="rounded bg-teal-500/20 px-2 py-0.5 font-bold text-teal-300">
            SciPlate v2.0
          </span>
          <div className="flex overflow-hidden rounded border border-slate-700 bg-slate-800">
            {(['illustration', 'poster', 'slides'] as const).map((m) => (
              <button
                key={m}
                type="button"
                onClick={() => switchMode(m)}
                className={`px-2 py-1 text-[11px] font-semibold capitalize ${
                  doc?.document_mode === m
                    ? 'bg-sky-500/30 text-sky-200'
                    : 'text-slate-400 hover:text-slate-200'
                }`}
              >
                {m}
              </button>
            ))}
          </div>
          {activeBoard?.poster_layout && (
            <button
              type="button"
              onClick={() => {
                const nextOrientation =
                  activeBoard.poster_layout?.orientation === 'landscape'
                    ? 'portrait'
                    : 'landscape';
                execute(
                  {
                    command: 'reflow_poster',
                    artboard_id: activeBoard.id,
                    orientation: nextOrientation,
                  },
                  `Auto-reflowed poster to ${nextOrientation}`
                );
              }}
              className="rounded border border-amber-500/40 bg-amber-500/20 px-2 py-1 font-medium text-amber-200 hover:bg-amber-500/30"
            >
              Reflow {activeBoard.poster_layout.orientation === 'landscape' ? '→ Portrait (2-col)' : '→ Landscape (3-col)'}
            </button>
          )}
          <button
            type="button"
            disabled={!canUndo}
            onClick={() => {
              editorRef.current?.undo();
              refreshView();
            }}
            className="rounded border border-slate-700 bg-slate-800 px-2 py-1 hover:bg-slate-700 disabled:opacity-40"
          >
            Undo
          </button>
          <button
            type="button"
            disabled={!canRedo}
            onClick={() => {
              editorRef.current?.redo();
              refreshView();
            }}
            className="rounded border border-slate-700 bg-slate-800 px-2 py-1 hover:bg-slate-700 disabled:opacity-40"
          >
            Redo
          </button>

          {doc && (
            <select
              value={doc.meta.journal_preset}
              onChange={(e) => {
                const chosen = presets.find((p) => p.preset === e.target.value);
                if (chosen) {
                  execute(
                    {
                      command: 'resize_artboard',
                      artboard_id: doc.artboards[0]?.id ?? 'board_1',
                      width_mm: chosen.width_mm,
                      height_mm: chosen.default_height_mm,
                      preset: chosen.preset,
                    },
                    `Switched preset to ${chosen.label}`
                  );
                }
              }}
              className="rounded border border-slate-700 bg-slate-800 px-2 py-1 text-slate-200"
            >
              {presets.map((p) => (
                <option key={p.preset} value={p.preset}>
                  {p.label}
                </option>
              ))}
            </select>
          )}

          {doc && (
            <select
              value={doc.meta.license_policy}
              onChange={(e) => {
                execute(
                  {
                    command: 'update_meta',
                    meta: { ...doc.meta, license_policy: e.target.value as LicensePolicy },
                  },
                  `SPDX Firewall policy set to ${e.target.value}`
                );
              }}
              className="rounded border border-slate-700 bg-slate-800 px-2 py-1 text-slate-200"
            >
              <option value="CC_BY_SAFE">SPDX: CC_BY_SAFE</option>
              <option value="CC0_ONLY">SPDX: CC0_ONLY</option>
              <option value="UNRESTRICTED">SPDX: UNRESTRICTED</option>
            </select>
          )}
        </div>

        <div className="flex items-center gap-2">
          <span className="font-mono text-[11px] text-slate-400">
            WASM {wasmMs.toFixed(2)} ms
          </span>
          <button
            type="button"
            onClick={() => {
              const next = Math.max(0.6, +(zoom - 0.15).toFixed(2));
              setZoom(next);
              refreshView(tool, selectedIds, next);
            }}
            className="rounded border border-slate-700 bg-slate-800 px-2 py-1 hover:bg-slate-700"
          >
            -
          </button>
          <span className="w-10 text-center font-mono">{Math.round(zoom * 100)}%</span>
          <button
            type="button"
            onClick={() => {
              const next = Math.min(2.5, +(zoom + 0.15).toFixed(2));
              setZoom(next);
              refreshView(tool, selectedIds, next);
            }}
            className="rounded border border-slate-700 bg-slate-800 px-2 py-1 hover:bg-slate-700"
          >
            +
          </button>
          <button
            type="button"
            onClick={() => {
              setEditingPlotNode(null);
              setGraphModalOpen(true);
            }}
            className="rounded border border-emerald-500/40 bg-emerald-500/20 px-2.5 py-1 font-medium text-emerald-200 hover:bg-emerald-500/30"
          >
            Graphing Studio
          </button>
          <button
            type="button"
            onClick={() => {
              setEditingMolNode(null);
              setMolModalOpen(true);
            }}
            className="rounded border border-violet-500/40 bg-violet-500/20 px-2.5 py-1 font-medium text-violet-200 hover:bg-violet-500/30"
          >
            3D PDB Studio
          </button>
          <button
            type="button"
            onClick={handleSaveBiofig}
            className="rounded border border-slate-700 bg-slate-800 px-2.5 py-1 hover:bg-slate-700"
          >
            Save .biofig
          </button>
          <button
            type="button"
            onClick={handleExportSvg}
            className="rounded border border-sky-500/40 bg-sky-500/20 px-2.5 py-1 font-medium text-sky-200 hover:bg-sky-500/30"
          >
            Export SVG
          </button>
          <button
            type="button"
            onClick={handleExportPptx}
            className="rounded border border-orange-500/40 bg-orange-500/20 px-2.5 py-1 font-medium text-orange-200 hover:bg-orange-500/30"
          >
            Export .pptx
          </button>
          <button
            type="button"
            onClick={handleNativeExport}
            className="rounded border border-teal-500/40 bg-teal-500/20 px-2.5 py-1 font-medium text-teal-200 hover:bg-teal-500/30"
          >
            Publication Export
          </button>
          {preflight && (
            <button
              type="button"
              onClick={() => setRightTab('preflight')}
              className={`rounded-full px-2.5 py-0.5 font-semibold ${
                preflight.passed
                  ? 'bg-emerald-500/20 text-emerald-300'
                  : 'bg-rose-500/20 text-rose-300'
              }`}
            >
              {preflight.passed
                ? `Preflight OK (${preflight.warning_count}w)`
                : `${preflight.error_count} Error(s)`}
            </button>
          )}
        </div>
      </header>

      <div className="flex min-h-0 flex-1">
        <aside className="flex w-72 shrink-0 flex-col border-r border-slate-800 bg-slate-900 text-xs">
          <div className="grid grid-cols-4 border-b border-slate-800">
            {(['tools', 'icons', 'templates', 'symbols'] as LeftTab[]).map((tab) => (
              <button
                key={tab}
                type="button"
                onClick={() => setLeftTab(tab)}
                className={`py-2 text-[10px] font-semibold uppercase tracking-wide ${
                  leftTab === tab
                    ? 'border-b-2 border-sky-400 text-sky-300'
                    : 'text-slate-400 hover:text-slate-200'
                }`}
              >
                {tab}
              </button>
            ))}
          </div>

          <div className="flex-1 overflow-y-auto p-3">
            {leftTab === 'tools' && (
              <div className="space-y-4">
                <div className="grid grid-cols-2 gap-1.5">
                  <ToolBtn active={tool === 'select'} label="Select / Move" onClick={() => setTool('select')} />
                  <ToolBtn active={tool === 'scissors'} label="Scissors Cut" onClick={() => setTool('scissors')} />
                  <ToolBtn active={tool === 'eraser'} label="Vector Eraser" onClick={() => setTool('eraser')} />
                  <ToolBtn active={tool === 'add_antibody'} label="+ IgG Antibody" onClick={() => setTool('add_antibody')} />
                  <ToolBtn active={tool === 'add_dna'} label="+ DNA Helix" onClick={() => setTool('add_dna')} />
                  <ToolBtn active={tool === 'add_rna'} label="+ RNA Beads" onClick={() => setTool('add_rna')} />
                  <ToolBtn active={tool === 'add_vessel'} label="+ Blood Vessel" onClick={() => setTool('add_vessel')} />
                  <ToolBtn active={tool === 'add_cells'} label="+ Cell Layer" onClick={() => setTool('add_cells')} />
                  <ToolBtn active={tool === 'add_text'} label="+ Rich Text" onClick={() => setTool('add_text')} />
                  <ToolBtn active={tool === 'add_table'} label="+ Data Table" onClick={() => setTool('add_table')} />
                </div>

                <label className="flex items-center gap-2 text-slate-300">
                  <input
                    type="checkbox"
                    checked={showHandles}
                    onChange={(e) => {
                      setShowHandles(e.target.checked);
                    }}
                  />
                  Show Membrane Bezier Handles
                </label>

                {doc && (
                  <button
                    type="button"
                    onClick={() => {
                      const mem = doc.nodes.find((n) => n.node_type === 'membrane');
                      if (mem) {
                        execute(
                          { command: 'explode_membrane', membrane_id: mem.id },
                          `Exploded ${mem.id} into static vector lipids`
                        );
                      }
                    }}
                    className="w-full rounded border border-amber-500/40 bg-amber-500/15 py-1.5 font-medium text-amber-200 hover:bg-amber-500/25"
                  >
                    Explode Active Bilayer
                  </button>
                )}
              </div>
            )}

            {leftTab === 'icons' && (
              <div className="space-y-3">
                <input
                  type="search"
                  value={iconQuery}
                  onChange={(e) => setIconQuery(e.target.value)}
                  placeholder="FTS5 search icons (DNA, receptor...)"
                  className="w-full rounded border border-slate-700 bg-slate-800 px-2.5 py-1.5 text-slate-100 placeholder-slate-400"
                />

                <label className="block cursor-pointer rounded border border-dashed border-slate-600 bg-slate-800/60 px-2.5 py-2 text-center text-slate-300 hover:border-sky-400">
                  Import Local SVG (Oklab + Quarantine)
                  <input
                    type="file"
                    accept=".svg,image/svg+xml"
                    onChange={handleLocalSvgUpload}
                    className="hidden"
                  />
                </label>

                <div className="space-y-1.5">
                  {icons.map((icon) => (
                    <button
                      key={icon.id}
                      type="button"
                      onClick={() => placeRegistryIcon(icon)}
                      className="flex w-full items-center justify-between rounded border border-slate-800 bg-slate-800/70 px-2.5 py-2 text-left hover:border-sky-500/50 hover:bg-slate-800"
                    >
                      <div>
                        <div className="font-medium text-slate-100">{icon.name}</div>
                        <div className="text-[10px] text-slate-400">
                          {icon.author} · {icon.category}
                        </div>
                      </div>
                      <span className="rounded bg-emerald-500/20 px-1.5 py-0.5 text-[10px] text-emerald-300">
                        {icon.spdx}
                      </span>
                    </button>
                  ))}
                </div>
              </div>
            )}

            {leftTab === 'templates' && (
              <div className="space-y-4">
                <div className="space-y-1.5">
                  <div className="font-semibold uppercase tracking-wider text-slate-400">
                    Open Pathway Templates
                  </div>
                  {templates.map((tpl) => (
                    <button
                      key={tpl.id}
                      type="button"
                      onClick={() => {
                        editorRef.current?.load_template(tpl.id);
                        setSelectedIds([]);
                        setStatusMessage(`Loaded template: ${tpl.name}`);
                        refreshView(tool, []);
                      }}
                      className="w-full rounded border border-slate-800 bg-slate-800/70 p-2 text-left hover:border-sky-500/50 hover:bg-slate-800"
                    >
                      <div className="flex items-center justify-between">
                        <span className="font-semibold text-slate-100">{tpl.name}</span>
                        <span className="text-[10px] text-sky-300">{tpl.category}</span>
                      </div>
                      <p className="mt-1 text-[10px] text-slate-400">{tpl.description}</p>
                    </button>
                  ))}
                </div>

                <div className="space-y-1.5 border-t border-slate-800 pt-3">
                  <div className="font-semibold uppercase tracking-wider text-slate-400">
                    Brand Kits (.biofig-theme.json)
                  </div>
                  {brandKits.map((kit) => (
                    <button
                      key={kit.name}
                      type="button"
                      onClick={() => {
                        editorRef.current?.apply_brand_kit(kit);
                        setStatusMessage(`Applied Brand Kit: ${kit.name}`);
                        refreshView();
                      }}
                      className="flex w-full items-center justify-between rounded border border-slate-800 bg-slate-800/70 px-2.5 py-2 hover:border-teal-500/50"
                    >
                      <span className="font-medium text-slate-100">{kit.name}</span>
                      <span className="flex gap-1">
                        {[kit.primary_color, kit.secondary_color, kit.accent_color].map((hex) => (
                          <span
                            key={hex}
                            className="h-3.5 w-3.5 rounded-full border border-slate-600"
                            style={{ backgroundColor: hex }}
                          />
                        ))}
                      </span>
                    </button>
                  ))}
                </div>
              </div>
            )}

            {leftTab === 'symbols' && (
              <div className="grid grid-cols-4 gap-1.5">
                {symbols.map(([name, glyph]) => (
                  <button
                    key={name}
                    type="button"
                    title={name}
                    onClick={() => {
                      navigator.clipboard?.writeText(glyph);
                      setStatusMessage(`Copied symbol ${glyph} (${name})`);
                    }}
                    className="rounded border border-slate-700 bg-slate-800 py-2 text-base font-semibold text-slate-100 hover:border-sky-400 hover:bg-slate-700"
                  >
                    {glyph}
                  </button>
                ))}
              </div>
            )}
          </div>
        </aside>

        <main className="relative flex flex-1 flex-col overflow-hidden bg-slate-950">
          <div className="relative flex-1 overflow-hidden">
            <canvas
              ref={canvasRef}
              onPointerDown={handlePointerDown}
              onPointerMove={handlePointerMove}
              onPointerUp={handlePointerUp}
              onPointerCancel={handlePointerUp}
              onDoubleClick={handleCanvasDoubleClick}
              className="h-full w-full touch-none"
            />
            {!ready && (
              <div className="absolute inset-0 flex items-center justify-center bg-slate-950/80 text-sm">
                Initializing SciPlate WASM kernel...
              </div>
            )}
          </div>

          {doc && doc.document_mode === 'slides' && (
            <div className="flex flex-col gap-2 border-t border-slate-800 bg-slate-900/95 px-3 py-2 text-xs">
              <div className="flex items-center gap-2 overflow-x-auto">
                {doc.artboards.map((board, idx) => (
                  <button
                    key={board.id}
                    type="button"
                    onClick={() => {
                      setActiveArtboardId(board.id);
                      setSelectedIds([]);
                      refreshView(tool, [], zoom, board.id);
                    }}
                    className={`shrink-0 rounded border px-3 py-1.5 font-medium ${
                      board.id === activeArtboardId
                        ? 'border-sky-400 bg-sky-500/20 text-sky-200'
                        : 'border-slate-700 bg-slate-800 text-slate-300 hover:bg-slate-700'
                    }`}
                  >
                    {idx + 1}. {board.name}
                  </button>
                ))}
                <button
                  type="button"
                  onClick={() =>
                    execute(
                      {
                        command: 'add_artboard',
                        name: `Slide ${doc.artboards.length + 1}`,
                        width_mm: activeBoard?.width_mm ?? 338.667,
                        height_mm: activeBoard?.height_mm ?? 190.5,
                      },
                      'Added new slide'
                    )
                  }
                  className="shrink-0 rounded border border-teal-500/40 bg-teal-500/15 px-2.5 py-1.5 font-semibold text-teal-200 hover:bg-teal-500/25"
                >
                  + Add Slide
                </button>
                {doc.artboards.length > 1 && activeBoard && (
                  <button
                    type="button"
                    onClick={() =>
                      execute(
                        { command: 'remove_artboard', artboard_id: activeBoard.id },
                        `Removed ${activeBoard.name}`
                      )
                    }
                    className="shrink-0 rounded border border-rose-500/40 bg-rose-500/15 px-2.5 py-1.5 text-rose-200 hover:bg-rose-500/25"
                  >
                    Delete Slide
                  </button>
                )}
              </div>

              {activeBoard && (
                <div className="flex items-center gap-2">
                  <span className="shrink-0 font-semibold text-slate-400">Speaker Notes:</span>
                  <input
                    type="text"
                    value={activeBoard.speaker_notes ?? ''}
                    onChange={(e) =>
                      execute({
                        command: 'update_speaker_notes',
                        artboard_id: activeBoard.id,
                        notes: e.target.value,
                      })
                    }
                    placeholder="Add presenter speaker notes exported into PPTX notesSlides..."
                    className="flex-1 rounded border border-slate-700 bg-slate-950 px-2.5 py-1 text-slate-200"
                  />
                </div>
              )}
            </div>
          )}
        </main>

        <aside className="flex w-80 shrink-0 flex-col border-l border-slate-800 bg-slate-900 text-xs">
          <div className="grid grid-cols-2 border-b border-slate-800">
            <button
              type="button"
              onClick={() => setRightTab('inspector')}
              className={`py-2 font-semibold uppercase tracking-wide ${
                rightTab === 'inspector'
                  ? 'border-b-2 border-sky-400 text-sky-300'
                  : 'text-slate-400'
              }`}
            >
              Inspector &amp; Layers
            </button>
            <button
              type="button"
              onClick={() => setRightTab('preflight')}
              className={`py-2 font-semibold uppercase tracking-wide ${
                rightTab === 'preflight'
                  ? 'border-b-2 border-sky-400 text-sky-300'
                  : 'text-slate-400'
              }`}
            >
              Preflight &amp; Credits
            </button>
          </div>

          <div className="flex-1 overflow-y-auto p-3">
            {rightTab === 'inspector' && doc && (
              <div className="space-y-4">
                {selectedNode ? (
                  <div className="space-y-3 rounded border border-slate-800 bg-slate-950/60 p-2.5">
                    <div className="flex items-center justify-between">
                      <span className="font-semibold text-sky-300">{selectedNode.id}</span>
                      <button
                        type="button"
                        onClick={() => {
                          execute(
                            { command: 'remove_nodes', node_ids: selectedIds },
                            `Removed ${selectedIds.join(', ')}`
                          );
                          setSelectedIds([]);
                        }}
                        className="rounded bg-rose-500/20 px-2 py-0.5 text-rose-300 hover:bg-rose-500/30"
                      >
                        Delete
                      </button>
                    </div>

                    {selectedNode.node_type === 'icon' && (
                      <div className="space-y-2 border-t border-slate-800 pt-2">
                        <div className="font-semibold text-slate-300">Sub-Icon Color-Role Isolation</div>
                        <div className="grid grid-cols-3 gap-1.5">
                          {COLOR_ROLES.map((role) => (
                            <label
                              key={role}
                              className="flex items-center justify-between rounded border border-slate-700 bg-slate-800 px-1.5 py-1"
                            >
                              <span className="text-[10px]">{role}</span>
                              <input
                                type="color"
                                defaultValue="#2a9d8f"
                                onChange={(e) => applyRoleColorOverride(selectedNode, role, e.target.value)}
                                className="h-4 w-5 border-0 bg-transparent"
                              />
                            </label>
                          ))}
                        </div>
                        <div className="flex gap-1.5 pt-1">
                          <button
                            type="button"
                            onClick={() => selectAllSameIcon(selectedNode)}
                            className="flex-1 rounded border border-slate-700 bg-slate-800 py-1 hover:bg-slate-700"
                          >
                            Select All Same
                          </button>
                          {Object.keys(doc.assets).length > 1 && (
                            <button
                              type="button"
                              onClick={() => {
                                const alt = Object.keys(doc.assets).find(
                                  (k) => k !== selectedNode.asset_ref
                                );
                                if (alt) {
                                  replaceSelectedIcons(alt);
                                }
                              }}
                              className="flex-1 rounded border border-slate-700 bg-slate-800 py-1 hover:bg-slate-700"
                            >
                              Replace In-Place
                            </button>
                          )}
                        </div>
                        {doc.assets[selectedNode.asset_ref]?.origin === 'local_unverified' && (
                          <div className="space-y-1 rounded border border-amber-500/40 bg-amber-500/10 p-2">
                            <div className="font-semibold text-amber-300">Unverified License Quarantine</div>
                            <div className="flex gap-1">
                              <button
                                type="button"
                                onClick={() =>
                                  execute(
                                    {
                                      command: 'tag_asset_license',
                                      asset_id: selectedNode.asset_ref,
                                      spdx: 'CC0-1.0',
                                      author: 'Lab Member',
                                      origin: 'lab_original',
                                    },
                                    'Tagged asset as Own Lab Work'
                                  )
                                }
                                className="flex-1 rounded bg-emerald-600/30 py-1 text-emerald-200"
                              >
                                Own Lab Work
                              </button>
                              <button
                                type="button"
                                onClick={() =>
                                  execute(
                                    {
                                      command: 'tag_asset_license',
                                      asset_id: selectedNode.asset_ref,
                                      spdx: 'CC-BY-4.0',
                                      author: 'External Author',
                                      origin: 'local_verified',
                                    },
                                    'Tagged asset as CC-BY-4.0'
                                  )
                                }
                                className="flex-1 rounded bg-sky-600/30 py-1 text-sky-200"
                              >
                                CC-BY-4.0
                              </button>
                            </div>
                          </div>
                        )}
                      </div>
                    )}

                    {selectedNode.node_type === 'plot' && (
                      <div className="space-y-2 border-t border-slate-800 pt-2">
                        <div className="text-[11px] font-semibold text-emerald-300">
                          {selectedNode.summary_line}
                        </div>
                        <div className="text-[10px] text-slate-400">
                          Dataset: {selectedNode.dataset_ref} · Kind: {selectedNode.kind}
                        </div>
                        <button
                          type="button"
                          onClick={() => {
                            setEditingPlotNode(selectedNode);
                            setGraphModalOpen(true);
                          }}
                          className="w-full rounded border border-emerald-500/40 bg-emerald-500/20 py-1.5 font-medium text-emerald-200 hover:bg-emerald-500/30"
                        >
                          Edit Live Data & Biostatistics
                        </button>
                      </div>
                    )}

                    {selectedNode.node_type === 'rich_text' && (
                      <label className="block space-y-1 border-t border-slate-800 pt-2">
                        <div className="flex justify-between">
                          <span>Font Size (pt)</span>
                          <span className="font-mono text-sky-300">
                            {selectedNode.font_size_pt.toFixed(1)} pt
                          </span>
                        </div>
                        <input
                          type="range"
                          min={3.5}
                          max={16}
                          step={0.5}
                          value={selectedNode.font_size_pt}
                          onChange={(e) =>
                            execute({
                              command: 'replace_node',
                              node: { ...selectedNode, font_size_pt: parseFloat(e.target.value) },
                            })
                          }
                          className="w-full accent-sky-400"
                        />
                      </label>
                    )}

                    {selectedNode.node_type === 'antibody' && (
                      <div className="grid grid-cols-2 gap-2 border-t border-slate-800 pt-2">
                        {(
                          [
                            ['Fab L', 'fab_left_color'],
                            ['Fab R', 'fab_right_color'],
                            ['Fc', 'fc_color'],
                            ['Hinge', 'hinge_color'],
                          ] as const
                        ).map(([label, key]) => (
                          <label key={key} className="flex items-center justify-between rounded bg-slate-800 px-2 py-1">
                            <span>{label}</span>
                            <input
                              type="color"
                              value={selectedNode[key]}
                              onChange={(e) =>
                                execute({
                                  command: 'replace_node',
                                  node: { ...selectedNode, [key]: e.target.value },
                                })
                              }
                            />
                          </label>
                        ))}
                      </div>
                    )}
                  </div>
                ) : (
                  <p className="text-slate-400">Select a node on the canvas or layer tree to inspect.</p>
                )}

                <div className="space-y-1">
                  <div className="font-semibold uppercase tracking-wider text-slate-400">
                    Layer Tree ({doc.nodes.length})
                  </div>
                  {doc.nodes.map((node) => (
                    <button
                      key={node.id}
                      type="button"
                      onClick={() => {
                        setSelectedIds([node.id]);
                        refreshView(tool, [node.id]);
                      }}
                      className={`flex w-full items-center justify-between rounded px-2 py-1.5 text-left ${
                        selectedIds.includes(node.id)
                          ? 'bg-sky-500/20 text-sky-200'
                          : 'bg-slate-800/50 text-slate-300 hover:bg-slate-800'
                      }`}
                    >
                      <span className="truncate">{node.id}</span>
                      <span className="text-[10px] text-slate-400">{node.node_type}</span>
                    </button>
                  ))}
                </div>
              </div>
            )}

            {rightTab === 'preflight' && preflight && (
              <div className="space-y-4">
                <div className="space-y-1.5">
                  <div className="font-semibold uppercase tracking-wider text-slate-400">
                    Diagnostics ({preflight.diagnostics.length})
                  </div>
                  {preflight.diagnostics.length === 0 ? (
                    <div className="rounded border border-emerald-500/30 bg-emerald-500/10 p-2 text-emerald-300">
                      All preflight checks passed (SPDX firewall, font floor, colorblind contrast, vector integrity).
                    </div>
                  ) : (
                    preflight.diagnostics.map((d, idx) => (
                      <div
                        key={idx}
                        className={`rounded border p-2 ${
                          d.severity === 'error'
                            ? 'border-rose-500/40 bg-rose-500/10 text-rose-200'
                            : 'border-amber-500/40 bg-amber-500/10 text-amber-200'
                        }`}
                      >
                        <div className="font-semibold uppercase">{d.category}</div>
                        <div>{d.message}</div>
                      </div>
                    ))
                  )}
                </div>

                <div className="space-y-2 border-t border-slate-800 pt-3">
                  <div className="flex items-center justify-between">
                    <span className="font-semibold uppercase tracking-wider text-slate-400">
                      Attribution Ledger
                    </span>
                    <div className="flex gap-1">
                      {(['plain', 'markdown', 'bibtex'] as CreditTab[]).map((tab) => (
                        <button
                          key={tab}
                          type="button"
                          onClick={() => setCreditTab(tab)}
                          className={`rounded px-1.5 py-0.5 text-[10px] uppercase ${
                            creditTab === tab
                              ? 'bg-sky-500/30 text-sky-200'
                              : 'bg-slate-800 text-slate-400'
                          }`}
                        >
                          {tab}
                        </button>
                      ))}
                    </div>
                  </div>
                  <pre className="max-h-56 overflow-auto whitespace-pre-wrap rounded border border-slate-800 bg-slate-950 p-2 font-mono text-[10px] text-slate-300">
                    {creditTab === 'plain'
                      ? preflight.attribution.plain_text
                      : creditTab === 'markdown'
                        ? preflight.attribution.markdown
                        : preflight.attribution.bibtex || 'No external BibTeX entries.'}
                  </pre>
                </div>
              </div>
            )}
          </div>
        </aside>
      </div>

      <footer className="flex items-center justify-between border-t border-slate-800 bg-slate-900 px-3 py-1 text-[11px] text-slate-400">
        <span>{statusMessage}</span>
        <span>
          {activeBoard
            ? `${activeBoard.name} · ${activeBoard.width_mm.toFixed(1)} × ${activeBoard.height_mm.toFixed(1)} mm`
            : ''}
        </span>
      </footer>

      {molModalOpen && (
        <Mol3dStudioModal
          initialNode={editingMolNode}
          onClose={() => {
            setMolModalOpen(false);
            setEditingMolNode(null);
          }}
          onBake={handleBakeMol3d}
        />
      )}

      {graphModalOpen && (
        <GraphingStudioModal
          initialPlot={editingPlotNode}
          initialDataset={
            editingPlotNode && doc?.datasets
              ? (doc.datasets[editingPlotNode.dataset_ref] ?? null)
              : null
          }
          paletteSlug={doc?.meta.palette_slug ?? 'nature'}
          onClose={() => {
            setGraphModalOpen(false);
            setEditingPlotNode(null);
          }}
          onCommit={handleCommitPlot}
        />
      )}
    </div>
  );
}

function ToolBtn({
  active,
  label,
  onClick,
}: {
  active: boolean;
  label: string;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className={`rounded border px-2 py-1.5 text-left font-medium transition ${
        active
          ? 'border-sky-400 bg-sky-500/20 text-sky-200'
          : 'border-slate-700 bg-slate-800 text-slate-300 hover:bg-slate-700'
      }`}
    >
      {label}
    </button>
  );
}
