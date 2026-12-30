import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import initWasm, {
  WasmBiofigEditor,
  expand_bio_search_terms,
  fit_freehand_path,
  journal_presets,
  list_brand_kits,
  list_templates,
  normalize_svg_to_palette,
  parse_graph_csv,
  parse_graph_prism,
  parse_graph_pzfx,
  parse_graph_xlsx,
  render_template_thumbnail,
  scientific_symbols,
  suggest_templates_for_query,
} from './wasm/biofig_wasm';
import { GraphingStudioModal, type PlotCommitRequest } from './GraphingStudioModal';
import {
  Mol3dStudioModal,
  type DroppedMol3dPayload,
  type Mol3dBakeRequest,
} from './Mol3dStudioModal';
import {
  artboardMmToCanvasPx,
  clientToArtboardMm,
  getViewportTransform,
  renderStudioDocument,
  type ConnectorDraftOverlay,
} from './canvasRenderer';
import {
  computeSmartSnap,
  expandGroupSelection,
  findGroupForSelection,
  findNearestMembrane,
  hitTestControlHandle,
  hitTestMarquee,
  hitTestNode,
  hitTestTableCell,
  hitTestTransformHandle,
  type ControlHandleHit,
  type TransformHandleHit,
} from './hitTest';
import { applyTextChangeToSpans, toggleFormatOnRange, type SpanFormatAction } from './richTextEdit';
import {
  consumePendingOpenFile,
  exportNativeFigure,
  getIconPackStatus,
  installFullIconPack,
  isTauriRuntime,
  openNativeBiofig,
  pickExportFolderPath,
  pickOpenBiofigPath,
  pickSaveBiofigPath,
  saveCustomLabIcon,
  saveNativeBiofig,
  searchNativeIcons,
  subscribeLiveFileReload,
  watchNativeBiofig,
  type IconPackStatus,
} from './tauriBridge';
import {
  AntibodyGlyph,
  ArrowGlyph,
  BracketGlyph,
  BrushGlyph,
  BrushPreviewSvg,
  Cube3dGlyph,
  CursorGlyph,
  CurvedTextGlyph,
  EraserGlyph,
  ExportGlyph,
  GraphGlyph,
  GridGlyph,
  IconLibraryGlyph,
  ImageGlyph,
  LoupeGlyph,
  PenGlyph,
  RedoGlyph,
  SciPlateLogo,
  ScissorsGlyph,
  SymbolGlyph,
  TableGlyph,
  TemplateGlyph,
  TextGlyph,
  UndoGlyph,
} from './uiIcons';
import type {
  BezierPath,
  BiofigDocument,
  BrandKitTheme,
  CanvasFrame,
  DatasetTable,
  IconNode,
  IconRecord,
  IconStyleMode,
  JournalSpec,
  LicensePolicy,
  Mol3dNode,
  PlotNode,
  PointMm,
  PreflightReport,
  ProteinState,
  ProvenanceReport,
  RectMm,
  RichTextNode,
  SceneNode,
  SnapGuide,
  StudioTool,
  TableNode,
  TemplateInfo,
  TextSpan,
} from './types';

type LeftTab = 'icons' | 'brushes' | 'templates' | 'symbols';
type RightTab = 'inspector' | 'preflight' | 'review';
type CreditTab = 'plain' | 'markdown' | 'bibtex' | 'methods';

type DragState =
  | { kind: 'pan'; startClientX: number; startClientY: number; startPanMm: PointMm }
  | { kind: 'marquee'; startMm: PointMm; currentMm: PointMm }
  | { kind: 'resize'; hit: TransformHandleHit; centerMm: PointMm }
  | { kind: 'rotate'; hit: TransformHandleHit; centerMm: PointMm }
  | { kind: 'freehand'; tool: StudioTool; points: PointMm[] }
  | { kind: 'connect'; sourceId: string; from: PointMm; to: PointMm; targetId: string | null }
  | { kind: 'handle'; hit: ControlHandleHit }
  | { kind: 'protein'; id: string }
  | {
      kind: 'node';
      id: string;
      movingIds: string[];
      startMm: PointMm;
      appliedDx: number;
      appliedDy: number;
      initialBounds: Record<string, RectMm>;
    }
  | { kind: 'eraser'; nodeId: string; strokeId: string; points: PointMm[] };

interface InlineTextEditState {
  nodeId: string;
  spans: TextSpan[];
  leftPx: number;
  topPx: number;
  fontSizePx: number;
}

interface InlineTableCellEditState {
  nodeId: string;
  row: number;
  col: number;
  text: string;
  leftPx: number;
  topPx: number;
  widthPx: number;
  heightPx: number;
  fontSizePx: number;
}

const COLOR_ROLES = ['navy', 'teal', 'coral', 'amber', 'slate', 'plum'];

export function App() {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const editorRef = useRef<WasmBiofigEditor | null>(null);
  const dragRef = useRef<DragState | null>(null);
  const hoverMmRef = useRef<PointMm | null>(null);
  const panMmRef = useRef<PointMm>({ x: 0, y: 0 });
  const spacePressedRef = useRef<boolean>(false);
  const marqueeRectRef = useRef<RectMm | null>(null);
  const freehandPointsRef = useRef<PointMm[] | null>(null);
  const penVerticesRef = useRef<PointMm[]>([]);
  const connectorDraftRef = useRef<ConnectorDraftOverlay | null>(null);
  const snapGuidesRef = useRef<SnapGuide[]>([]);
  const inlineTextInputRef = useRef<HTMLInputElement | null>(null);
  const clipboardIdsRef = useRef<string[]>([]);
  const iconImagesRef = useRef<Map<string, HTMLImageElement>>(new Map());
  const iconFingerprintsRef = useRef<Map<string, string>>(new Map());
  const openFileInputRef = useRef<HTMLInputElement | null>(null);
  const nextIdRef = useRef<number>(500);

  const [ready, setReady] = useState(false);
  const [doc, setDoc] = useState<BiofigDocument | null>(null);
  const [preflight, setPreflight] = useState<PreflightReport | null>(null);
  const [provenance, setProvenance] = useState<ProvenanceReport | null>(null);
  const [reviewMode, setReviewMode] = useState(false);
  const [activeCommentId, setActiveCommentId] = useState<string | null>(null);
  const [reviewAuthor, setReviewAuthor] = useState('PI Reviewer');
  const [newCommentText, setNewCommentText] = useState('');
  const [replyDrafts, setReplyDrafts] = useState<Record<string, string>>({});
  const [presets, setPresets] = useState<JournalSpec[]>([]);
  const [templates, setTemplates] = useState<TemplateInfo[]>([]);
  const [brandKits, setBrandKits] = useState<BrandKitTheme[]>([]);
  const [symbols, setSymbols] = useState<Array<[string, string]>>([]);
  const [molModalOpen, setMolModalOpen] = useState(false);
  const [editingMolNode, setEditingMolNode] = useState<Mol3dNode | null>(null);
  const [droppedMolPayload, setDroppedMolPayload] = useState<DroppedMol3dPayload | null>(null);
  const [graphModalOpen, setGraphModalOpen] = useState(false);
  const [editingPlotNode, setEditingPlotNode] = useState<PlotNode | null>(null);
  const [droppedDataset, setDroppedDataset] = useState<DatasetTable | null>(null);
  const [isDragOverCanvas, setIsDragOverCanvas] = useState(false);
  const [inlineTextEdit, setInlineTextEdit] = useState<InlineTextEditState | null>(null);
  const [inlineTableEdit, setInlineTableEdit] = useState<InlineTableCellEditState | null>(null);
  const [templateCategory, setTemplateCategory] = useState<string>('All');
  const [templateQuery, setTemplateQuery] = useState<string>('');
  const [templateThumbs, setTemplateThumbs] = useState<Record<string, string>>({});
  const [selectionAnchorPx, setSelectionAnchorPx] = useState<{ left: number; top: number } | null>(
    null
  );
  const [connectorArrow, setConnectorArrow] = useState<
    'activation_arrow' | 'inhibition_t_bar' | 'open_arrow'
  >('activation_arrow');
  const [canUndo, setCanUndo] = useState(false);
  const [canRedo, setCanRedo] = useState(false);

  const [tool, setTool] = useState<StudioTool>('select');
  const [leftTab, setLeftTab] = useState<LeftTab>('icons');
  const [leftDrawerOpen, setLeftDrawerOpen] = useState<boolean>(true);
  const [exportMenuOpen, setExportMenuOpen] = useState<boolean>(false);
  const [rightTab, setRightTab] = useState<RightTab>('inspector');
  const [creditTab, setCreditTab] = useState<CreditTab>('plain');
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const [activeArtboardId, setActiveArtboardId] = useState<string>('board_1');
  const [showHandles, setShowHandles] = useState(true);
  const [zoom, setZoom] = useState(1.05);
  const [panMm, setPanMm] = useState<PointMm>({ x: 0, y: 0 });
  const [statusMessage, setStatusMessage] = useState('Ready — Rust-WASM kernel active');

  const [iconQuery, setIconQuery] = useState('');
  const [iconStyleMode, setIconStyleMode] = useState<IconStyleMode>('biorender_25d');
  const [icons, setIcons] = useState<IconRecord[]>([]);
  const [favoriteIconIds, setFavoriteIconIds] = useState<string[]>(() => {
    try {
      const raw = window.localStorage.getItem('sciplate_fav_icons');
      return raw ? (JSON.parse(raw) as string[]) : [];
    } catch {
      return [];
    }
  });
  const [recentIcons, setRecentIcons] = useState<IconRecord[]>(() => {
    try {
      const raw = window.localStorage.getItem('sciplate_recent_icons');
      return raw ? (JSON.parse(raw) as IconRecord[]) : [];
    } catch {
      return [];
    }
  });
  const [customBrandKit, setCustomBrandKit] = useState<BrandKitTheme>({
    name: 'Custom Lab Theme',
    palette_slug: 'nature',
    primary_color: '#2A9D8F',
    secondary_color: '#457B9D',
    accent_color: '#E76F51',
    stroke_color: '#1D3557',
    font_family: 'Liberation Sans',
    primary_stroke_mm: 0.35,
    detail_stroke_mm: 0.18,
  });
  const [brandEditorOpen, setBrandEditorOpen] = useState(false);
  const [recoveryJson, setRecoveryJson] = useState<string | null>(null);
  const [packStatus, setPackStatus] = useState<IconPackStatus | null>(null);
  const [installingPack, setInstallingPack] = useState(false);
  const [packProgressMsg, setPackProgressMsg] = useState<string | null>(null);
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
      if (node.node_type === 'image') {
        const fp = `image:${node.data_uri.length}:${node.data_uri.slice(0, 32)}`;
        if (iconFingerprintsRef.current.get(node.id) === fp) {
          continue;
        }
        iconFingerprintsRef.current.set(node.id, fp);
        const img = new Image();
        img.onload = onLoaded;
        img.src = node.data_uri;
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
      overrideArtboardId?: string,
      overridePan?: PointMm
    ) => {
      const editor = editorRef.current;
      const canvas = canvasRef.current;
      if (!editor || !canvas) {
        return;
      }
      const activePan = overridePan ?? panMmRef.current;
      const t0 = performance.now();
      const nextDoc = editor.get_document() as BiofigDocument;
      const frame = editor.build_canvas_frame() as CanvasFrame;
      const report = editor.run_preflight() as PreflightReport;
      const prov = editor.generate_provenance_report() as ProvenanceReport;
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
      setProvenance(prov);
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
            panMm: panMmRef.current,
            selectedIds: new Set(overrideSelected ?? selectedIds),
            showHandles,
            tool: overrideTool ?? tool,
            hoverMm: hoverMmRef.current,
            iconImages: iconImagesRef.current,
            posterSections: currentEditor.poster_section_rects(resolvedBoardId) as Record<
              string,
              { x: number; y: number; width: number; height: number }
            >,
            marqueeRect: marqueeRectRef.current,
            freehandPoints: freehandPointsRef.current,
            penVertices: penVerticesRef.current,
            connectorDraft: connectorDraftRef.current,
            snapGuides: snapGuidesRef.current,
            reviewMode,
            activeCommentId,
          }
        );
        ctx2.restore();
      });

      const dpr = window.devicePixelRatio || 1;
      const rect = canvas.getBoundingClientRect();
      const activeSel = overrideSelected ?? selectedIds;
      if (activeSel.length > 0 && rect.width > 80 && rect.height > 80) {
        let minX = Infinity;
        let minY = Infinity;
        let maxX = -Infinity;
        for (const sid of activeSel) {
          const b = frame.bounds[sid];
          if (!b) {
            continue;
          }
          minX = Math.min(minX, b.x);
          minY = Math.min(minY, b.y);
          maxX = Math.max(maxX, b.x + b.width);
        }
        if (Number.isFinite(minX) && Number.isFinite(minY)) {
          const anchor = artboardMmToCanvasPx(
            { x: (minX + maxX) * 0.5, y: minY },
            rect.width,
            rect.height,
            nextDoc,
            resolvedBoardId,
            overrideZoom ?? zoom,
            activePan
          );
          setSelectionAnchorPx({
            left: Math.max(150, Math.min(rect.width - 150, anchor.x)),
            top: Math.max(30, Math.min(rect.height - 54, anchor.y - 42)),
          });
        } else {
          setSelectionAnchorPx(null);
        }
      } else {
        setSelectionAnchorPx(null);
      }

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
        panMm: activePan,
        selectedIds: new Set(overrideSelected ?? selectedIds),
        showHandles,
        tool: overrideTool ?? tool,
        hoverMm: hoverMmRef.current,
        iconImages: iconImagesRef.current,
        posterSections,
        marqueeRect: marqueeRectRef.current,
        freehandPoints: freehandPointsRef.current,
        penVertices: penVerticesRef.current,
        connectorDraft: connectorDraftRef.current,
        snapGuides: snapGuidesRef.current,
        reviewMode,
        activeCommentId,
      });
      ctx.restore();
    },
    [
      activeArtboardId,
      activeCommentId,
      reviewMode,
      selectedIds,
      showHandles,
      syncIconImages,
      tool,
      zoom,
    ]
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
    const expandedGroups =
      ready && iconQuery.trim().length > 0
        ? (expand_bio_search_terms(iconQuery) as string[][])
        : undefined;
    searchNativeIcons(iconQuery, doc.meta.license_policy, 24, expandedGroups).then(setIcons);
  }, [doc?.meta.license_policy, iconQuery, ready]);

  const suggestedTemplates = useMemo(() => {
    if (!ready || iconQuery.trim().length < 2) {
      return [] as TemplateInfo[];
    }
    return suggest_templates_for_query(iconQuery, 2) as TemplateInfo[];
  }, [iconQuery, ready]);

  useEffect(() => {
    if (!ready) {
      return;
    }
    getIconPackStatus().then(setPackStatus).catch(() => void 0);
    consumePendingOpenFile()
      .then(async (pendingPath) => {
        if (!pendingPath || !editorRef.current) {
          return;
        }
        const loaded = await openNativeBiofig(pendingPath);
        editorRef.current.load_json(JSON.stringify(loaded));
        await watchNativeBiofig(pendingPath);
        setStatusMessage(`Opened ${pendingPath} via file association`);
        refreshView();
      })
      .catch(() => void 0);
    try {
      const saved = window.localStorage.getItem('sciplate_autosave_v2');
      if (saved && saved.length > 100) {
        setRecoveryJson(saved);
      }
    } catch {
      void 0;
    }
  }, [ready]);

  useEffect(() => {
    if (!ready || !doc || !canUndo) {
      return;
    }
    const timer = window.setTimeout(() => {
      const editor = editorRef.current;
      if (!editor) {
        return;
      }
      try {
        const json = editor.export_canonical_json();
        if (json.length < 1_500_000) {
          window.localStorage.setItem('sciplate_autosave_v2', json);
        }
      } catch {
        void 0;
      }
    }, 1200);
    return () => window.clearTimeout(timer);
  }, [canUndo, doc, ready]);

  const handleInstallFullIconPack = async () => {
    if (!doc) {
      return;
    }
    setInstallingPack(true);
    setPackProgressMsg('Preparing open icon pack installer...');
    try {
      const nextStatus = await installFullIconPack((prog) => {
        setPackProgressMsg(`${prog.message} (${prog.progress_pct}%)`);
      });
      setPackStatus(nextStatus);
      const nextIcons = await searchNativeIcons(iconQuery, doc.meta.license_policy, 24);
      setIcons(nextIcons);
      setStatusMessage(
        `Icon Pack ready: ${nextStatus.installed_count.toLocaleString()} Oklab icons (${nextStatus.source})`
      );
    } catch (err) {
      setPackProgressMsg(`Install failed: ${String(err)}`);
      setStatusMessage(`Icon pack install failed: ${String(err)}`);
    } finally {
      setInstallingPack(false);
    }
  };

  const nextId = (prefix: string): string => {
    nextIdRef.current += 1;
    return `${prefix}_${nextIdRef.current}`;
  };

  const execute = useCallback(
    (command: unknown, status?: string) => {
      const editor = editorRef.current;
      if (!editor) {
        return;
      }
      editor.execute_command(command);
      if (status) {
        setStatusMessage(status);
      }
      refreshView();
    },
    [refreshView]
  );

  const resetViewport = useCallback(() => {
    const nextZoom =
      doc?.document_mode === 'slides' ? 0.85 : doc?.document_mode === 'poster' ? 0.3 : 1.05;
    panMmRef.current = { x: 0, y: 0 };
    setPanMm({ x: 0, y: 0 });
    setZoom(nextZoom);
    setStatusMessage('Reset viewport zoom & pan');
    refreshView(tool, selectedIds, nextZoom, activeArtboardId, { x: 0, y: 0 });
  }, [activeArtboardId, doc?.document_mode, refreshView, selectedIds, tool]);

  useEffect(() => {
    const isTypingTarget = (target: EventTarget | null): boolean => {
      if (!(target instanceof HTMLElement)) {
        return false;
      }
      const tag = target.tagName;
      return tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || target.isContentEditable;
    };

    const onKeyDown = (event: KeyboardEvent) => {
      if (event.code === 'Space' && !isTypingTarget(event.target) && !molModalOpen && !graphModalOpen) {
        spacePressedRef.current = true;
        event.preventDefault();
        return;
      }
      if (isTypingTarget(event.target) || molModalOpen || graphModalOpen || inlineTextEdit || inlineTableEdit) {
        return;
      }
      const editor = editorRef.current;
      if (!editor) {
        return;
      }
      const mod = event.ctrlKey || event.metaKey;
      const lower = event.key.toLowerCase();

      if (mod && lower === 'z' && !event.shiftKey) {
        event.preventDefault();
        if (editor.undo()) {
          setStatusMessage('Undo');
          refreshView();
        }
        return;
      }
      if (mod && (lower === 'y' || (lower === 'z' && event.shiftKey))) {
        event.preventDefault();
        if (editor.redo()) {
          setStatusMessage('Redo');
          refreshView();
        }
        return;
      }
      if (mod && lower === 'c' && selectedIds.length > 0) {
        event.preventDefault();
        clipboardIdsRef.current = [...selectedIds];
        setStatusMessage(`Copied ${selectedIds.length} node(s)`);
        return;
      }
      if (mod && lower === 'v' && clipboardIdsRef.current.length > 0) {
        event.preventDefault();
        execute(
          {
            command: 'duplicate_nodes',
            artboard_id: activeArtboardId,
            node_ids: clipboardIdsRef.current,
            offset_x_mm: 8,
            offset_y_mm: 8,
          },
          `Pasted ${clipboardIdsRef.current.length} node(s)`
        );
        return;
      }
      if (mod && lower === 'd' && selectedIds.length > 0) {
        event.preventDefault();
        execute(
          {
            command: 'duplicate_nodes',
            artboard_id: activeArtboardId,
            node_ids: selectedIds,
            offset_x_mm: 8,
            offset_y_mm: 8,
          },
          `Duplicated ${selectedIds.length} node(s)`
        );
        return;
      }
      if (mod && lower === 'g' && !event.shiftKey && selectedIds.length >= 2) {
        event.preventDefault();
        execute(
          {
            command: 'group_nodes',
            name: null,
            node_ids: selectedIds,
          },
          `Grouped ${selectedIds.length} node(s)`
        );
        return;
      }
      if (mod && lower === 'g' && event.shiftKey && doc && selectedIds.length > 0) {
        const activeGroup = findGroupForSelection(doc, selectedIds);
        if (activeGroup) {
          event.preventDefault();
          execute(
            {
              command: 'ungroup_nodes',
              group_id: activeGroup.id,
            },
            `Ungrouped ${activeGroup.name}`
          );
          return;
        }
      }
      if ((event.key === 'Delete' || event.key === 'Backspace') && selectedIds.length > 0) {
        event.preventDefault();
        execute(
          { command: 'remove_nodes', node_ids: selectedIds },
          `Deleted ${selectedIds.length} node(s)`
        );
        setSelectedIds([]);
        return;
      }
      if (
        selectedIds.length > 0 &&
        (event.key === 'ArrowUp' ||
          event.key === 'ArrowDown' ||
          event.key === 'ArrowLeft' ||
          event.key === 'ArrowRight')
      ) {
        event.preventDefault();
        const step = event.shiftKey ? 5 : 1;
        const dx = event.key === 'ArrowLeft' ? -step : event.key === 'ArrowRight' ? step : 0;
        const dy = event.key === 'ArrowUp' ? -step : event.key === 'ArrowDown' ? step : 0;
        execute(
          { command: 'translate_nodes', node_ids: selectedIds, dx_mm: dx, dy_mm: dy },
          `Nudged selection (${dx}, ${dy} mm)`
        );
        return;
      }
      if (event.key === 'Enter' && tool === 'draw_pen' && penVerticesRef.current.length >= 2) {
        event.preventDefault();
        commitPenVertices();
        return;
      }
      if (event.key === 'Escape') {
        setTool('select');
        setSelectedIds([]);
        marqueeRectRef.current = null;
        freehandPointsRef.current = null;
        penVerticesRef.current = [];
        connectorDraftRef.current = null;
        refreshView('select', []);
        return;
      }
      if (!mod && !event.altKey) {
        if (lower === 'v') {
          setTool('select');
        } else if (lower === 'm') {
          setTool('draw_membrane');
        } else if (lower === 'c') {
          setTool('connect');
        } else if (lower === 'x') {
          setTool('scissors');
        } else if (lower === 'e') {
          setTool('eraser');
        } else if (lower === 't') {
          setTool('add_text');
        } else if (lower === 'p') {
          setTool('draw_pen');
        } else if (event.key === '0') {
          resetViewport();
        }
      }
    };

    const onKeyUp = (event: KeyboardEvent) => {
      if (event.code === 'Space') {
        spacePressedRef.current = false;
      }
    };

    window.addEventListener('keydown', onKeyDown);
    window.addEventListener('keyup', onKeyUp);
    return () => {
      window.removeEventListener('keydown', onKeyDown);
      window.removeEventListener('keyup', onKeyUp);
    };
  }, [
    activeArtboardId,
    doc,
    execute,
    graphModalOpen,
    inlineTableEdit,
    inlineTextEdit,
    molModalOpen,
    refreshView,
    resetViewport,
    selectedIds,
  ]);

  const selectedNode: SceneNode | null = useMemo(() => {
    if (!doc || selectedIds.length === 0) {
      return null;
    }
    return doc.nodes.find((n) => n.id === selectedIds[0]) ?? null;
  }, [doc, selectedIds]);

  const insertPresetNode = (kind: StudioTool, at: PointMm) => {
    const boardId = activeArtboardId || doc?.artboards[0]?.id || 'board_1';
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
    } else if (kind === 'add_zoom_loupe') {
      const id = nextId('loupe');
      execute(
        {
          command: 'add_node',
          artboard_id: boardId,
          node: {
            node_type: 'shape',
            id,
            name: 'Zoom Loupe',
            kind: 'zoom_loupe',
            bounds: { x: at.x - 14, y: at.y - 14, width: 28, height: 28 },
            rotation_rad: 0,
            fill_color: '#38BDF8',
            stroke_color: '#0284C7',
            stroke_width_mm: 0.5,
            corner_radius_mm: 0,
            opacity: 1,
            eraser_strokes: [],
          },
        },
        `Added Zoom Loupe callout (${id})`
      );
      setSelectedIds([id]);
    } else if (kind === 'add_brace') {
      const id = nextId('brace');
      execute(
        {
          command: 'add_node',
          artboard_id: boardId,
          node: {
            node_type: 'shape',
            id,
            name: 'Domain Bracket',
            kind: 'brace_right',
            bounds: { x: at.x - 4, y: at.y - 16, width: 8, height: 32 },
            rotation_rad: 0,
            fill_color: 'none',
            stroke_color: '#1D3557',
            stroke_width_mm: 0.55,
            corner_radius_mm: 0,
            opacity: 1,
            eraser_strokes: [],
          },
        },
        `Added Scientific Bracket (${id})`
      );
      setSelectedIds([id]);
    }
    setTool('select');
  };

  const commitPenVertices = () => {
    const pts = penVerticesRef.current;
    penVerticesRef.current = [];
    if (pts.length < 2) {
      refreshView();
      return;
    }
    const boardId = activeArtboardId || doc?.artboards[0]?.id || 'board_1';
    const segments = [];
    for (let i = 0; i < pts.length - 1; i++) {
      const p0 = pts[i];
      const p3 = pts[i + 1];
      const prev = pts[Math.max(0, i - 1)];
      const next = pts[Math.min(pts.length - 1, i + 2)];
      const p1 = { x: p0.x + (p3.x - prev.x) / 6, y: p0.y + (p3.y - prev.y) / 6 };
      const p2 = { x: p3.x - (next.x - p0.x) / 6, y: p3.y - (next.y - p0.y) / 6 };
      segments.push({ p0, p1, p2, p3 });
    }
    const id = nextId('path');
    execute(
      {
        command: 'add_node',
        artboard_id: boardId,
        node: {
          node_type: 'vector_path',
          id,
          name: 'Multi-Point Pen Path',
          path: { segments, closed: false },
          stroke_color: '#1D3557',
          stroke_width_mm: 0.5,
          fill_color: null,
          dashed: false,
          end_arrow: 'activation_arrow',
          opacity: 1,
        },
      },
      `Committed ${pts.length}-point Bezier pen path (${id})`
    );
    setSelectedIds([id]);
    setTool('select');
  };

  const commitFreehandBrush = (drawTool: StudioTool, points: PointMm[]) => {
    const boardId = activeArtboardId || doc?.artboards[0]?.id || 'board_1';
    const start = points[0];
    const end = points[points.length - 1];
    const span = Math.hypot(end.x - start.x, end.y - start.y);

    let fittedPath: BezierPath;
    if (points.length >= 3 && span >= 4.0) {
      fittedPath = fit_freehand_path(points, 1.8, drawTool === 'draw_membrane') as BezierPath;
    } else {
      fittedPath = {
        segments: [
          {
            p0: { x: start.x - 28, y: start.y },
            p1: { x: start.x - 10, y: start.y - 8 },
            p2: { x: start.x + 10, y: start.y + 8 },
            p3: { x: start.x + 28, y: start.y },
          },
        ],
        closed: false,
      };
    }

    if (drawTool === 'draw_pen') {
      const id = nextId('path');
      execute(
        {
          command: 'add_node',
          artboard_id: boardId,
          node: {
            node_type: 'vector_path',
            id,
            name: 'Vector Path',
            path: fittedPath,
            stroke_color: '#1D3557',
            stroke_width_mm: 0.5,
            fill_color: null,
            dashed: false,
            end_arrow: 'activation_arrow',
            opacity: 1.0,
          },
        },
        `Drew smooth Bezier vector path (${id})`
      );
      setSelectedIds([id]);
    } else if (drawTool === 'draw_curved_text') {
      const id = nextId('curved_text');
      execute(
        {
          command: 'add_node',
          artboard_id: boardId,
          node: {
            node_type: 'curved_text',
            id,
            path: { ...fittedPath, closed: false },
            text: 'Curved Pathway Label',
            font_family: 'Liberation Sans',
            font_size_pt: 8.0,
            color: '#1D3557',
            letter_spacing_mm: 0.15,
          },
        },
        `Added curved text along path (${id})`
      );
      setSelectedIds([id]);
    } else if (drawTool === 'draw_membrane') {
      const id = nextId('membrane');
      execute(
        {
          command: 'add_node',
          artboard_id: boardId,
          node: {
            node_type: 'membrane',
            id,
            path: fittedPath,
            style: {
              head_radius_mm: 1.05,
              head_gap_mm: 0.35,
              bilayer_thickness_mm: 6.2,
              tail_length_mm: 2.5,
              tail_wave_amplitude_mm: 0.38,
              outer_head_color: '#2A9D8F',
              inner_head_color: '#457B9D',
              tail_color: '#64748B',
              head_stroke_color: '#1D3557',
            },
          },
        },
        `Drew parametric phospholipid bilayer (${id})`
      );
      setSelectedIds([id]);
    } else {
      const brushKind =
        drawTool === 'draw_dna'
          ? 'dna_double_helix'
          : drawTool === 'draw_rna'
            ? 'rna_polypeptide'
            : drawTool === 'draw_vessel'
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
            path: fittedPath,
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
        `Drew freehand ${brushKind.replace(/_/g, ' ')} (${id})`
      );
      setSelectedIds([id]);
    }
    setTool('select');
  };

  const handleWheel = (event: React.WheelEvent<HTMLCanvasElement>) => {
    event.preventDefault();
    const factor = event.deltaY < 0 ? 1.1 : 0.9;
    const nextZoom = Math.min(4.0, Math.max(0.2, +(zoom * factor).toFixed(3)));
    setZoom(nextZoom);
    refreshView(tool, selectedIds, nextZoom);
  };

  const handlePointerDown = (event: React.PointerEvent<HTMLCanvasElement>) => {
    const editor = editorRef.current;
    if (!editor || !doc) {
      return;
    }
    if (inlineTextEdit) {
      commitInlineTextEdit();
    }
    if (inlineTableEdit) {
      commitInlineTableEdit();
    }
    const rect = event.currentTarget.getBoundingClientRect();
    const pt = clientToArtboardMm(
      event.clientX,
      event.clientY,
      rect,
      doc,
      activeArtboardId,
      zoom,
      panMmRef.current
    );

    if (event.button === 1 || spacePressedRef.current) {
      dragRef.current = {
        kind: 'pan',
        startClientX: event.clientX,
        startClientY: event.clientY,
        startPanMm: { ...panMmRef.current },
      };
      event.currentTarget.setPointerCapture(event.pointerId);
      return;
    }

    if (tool.startsWith('add_')) {
      insertPresetNode(tool, pt);
      return;
    }

    if (reviewMode) {
      const existingPin = (doc.review_comments ?? []).find(
        (c) =>
          c.artboard_id === activeArtboardId &&
          Math.hypot(c.position.x - pt.x, c.position.y - pt.y) <= 5.0
      );
      if (existingPin) {
        setActiveCommentId(existingPin.id);
        setRightTab('review');
        setStatusMessage(`Selected review thread by ${existingPin.author}`);
        refreshView();
        return;
      }
      const board = doc.artboards.find((b) => b.id === activeArtboardId) ?? doc.artboards[0];
      const visibleIds = new Set(board?.node_ids ?? []);
      const frame = editor.build_canvas_frame() as CanvasFrame;
      const hitNodeId = hitTestNode(doc, frame, pt, visibleIds);
      const body = newCommentText.trim() || 'Review note pinned on canvas';
      execute(
        {
          command: 'add_review_comment',
          artboard_id: activeArtboardId || board?.id || 'board_1',
          node_id: hitNodeId,
          position: pt,
          author: reviewAuthor,
          body,
          timestamp_iso: new Date().toISOString(),
        },
        `Pinned review comment at (${pt.x.toFixed(1)}, ${pt.y.toFixed(1)} mm)`
      );
      setNewCommentText('');
      setRightTab('review');
      return;
    }

    if (tool.startsWith('draw_')) {
      freehandPointsRef.current = [pt];
      dragRef.current = { kind: 'freehand', tool, points: [pt] };
      event.currentTarget.setPointerCapture(event.pointerId);
      refreshView();
      return;
    }

    const board = doc.artboards.find((b) => b.id === activeArtboardId) ?? doc.artboards[0];
    const visibleIds = new Set(board?.node_ids ?? []);
    const frame = editor.build_canvas_frame() as CanvasFrame;

    if (tool === 'connect') {
      const sourceId = hitTestNode(doc, frame, pt, visibleIds);
      if (sourceId) {
        const sb = frame.bounds[sourceId];
        const from = sb ? { x: sb.x + sb.width * 0.5, y: sb.y + sb.height * 0.5 } : pt;
        const draft: ConnectorDraftOverlay = { sourceId, from, to: pt, targetId: null };
        connectorDraftRef.current = draft;
        dragRef.current = { kind: 'connect', ...draft };
        event.currentTarget.setPointerCapture(event.pointerId);
        refreshView();
      }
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
      const targetId = selectedIds[0] ?? hitTestNode(doc, frame, pt, visibleIds);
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

    const transformHit = hitTestTransformHandle(frame, selectedIds, pt, 3.0);
    if (transformHit) {
      editor.begin_interactive_gesture();
      const centerMm = {
        x: transformHit.box.x + transformHit.box.width * 0.5,
        y: transformHit.box.y + transformHit.box.height * 0.5,
      };
      dragRef.current =
        transformHit.kind === 'rotate'
          ? { kind: 'rotate', hit: transformHit, centerMm }
          : { kind: 'resize', hit: transformHit, centerMm };
      event.currentTarget.setPointerCapture(event.pointerId);
      return;
    }

    if (showHandles) {
      const handleHit = hitTestControlHandle(doc, pt, 3.0, selectedIds);
      if (handleHit) {
        editor.begin_interactive_gesture();
        dragRef.current = { kind: 'handle', hit: handleHit };
        event.currentTarget.setPointerCapture(event.pointerId);
        return;
      }
    }

    const hitId = hitTestNode(doc, frame, pt, visibleIds);
    if (hitId) {
      const grouped = event.altKey ? [hitId] : expandGroupSelection(doc, [hitId]);
      const alreadySelected = grouped.every((id) => selectedIds.includes(id));
      const nextSelection = event.shiftKey
        ? Array.from(new Set([...selectedIds, ...grouped]))
        : alreadySelected
          ? selectedIds
          : grouped;
      setSelectedIds(nextSelection);
      editor.begin_interactive_gesture();
      const hitNode = doc.nodes.find((n) => n.id === hitId);
      if (hitNode?.node_type === 'protein' && nextSelection.length === 1) {
        dragRef.current = { kind: 'protein', id: hitId };
      } else {
        dragRef.current = {
          kind: 'node',
          id: hitId,
          movingIds: nextSelection.length > 0 ? nextSelection : [hitId],
          startMm: pt,
          appliedDx: 0,
          appliedDy: 0,
          initialBounds: { ...frame.bounds },
        };
      }
      event.currentTarget.setPointerCapture(event.pointerId);
      refreshView(tool, nextSelection);
    } else {
      marqueeRectRef.current = { x: pt.x, y: pt.y, width: 0, height: 0 };
      dragRef.current = { kind: 'marquee', startMm: pt, currentMm: pt };
      setSelectedIds([]);
      event.currentTarget.setPointerCapture(event.pointerId);
      refreshView(tool, []);
    }
  };

  const handlePointerMove = (event: React.PointerEvent<HTMLCanvasElement>) => {
    const editor = editorRef.current;
    if (!editor || !doc) {
      return;
    }
    const rect = event.currentTarget.getBoundingClientRect();
    const drag = dragRef.current;

    if (drag?.kind === 'pan') {
      const { scale } = getViewportTransform(
        rect.width,
        rect.height,
        doc,
        activeArtboardId,
        zoom,
        drag.startPanMm
      );
      const nextPan = {
        x: drag.startPanMm.x + (event.clientX - drag.startClientX) / scale,
        y: drag.startPanMm.y + (event.clientY - drag.startClientY) / scale,
      };
      panMmRef.current = nextPan;
      setPanMm(nextPan);
      refreshView(tool, selectedIds, zoom, activeArtboardId, nextPan);
      return;
    }

    const pt = clientToArtboardMm(
      event.clientX,
      event.clientY,
      rect,
      doc,
      activeArtboardId,
      zoom,
      panMmRef.current
    );
    hoverMmRef.current = pt;

    if (!drag) {
      if (
        tool === 'scissors' ||
        tool === 'eraser' ||
        (tool === 'draw_pen' && penVerticesRef.current.length > 0)
      ) {
        refreshView();
      }
      return;
    }

    if (drag.kind === 'marquee') {
      drag.currentMm = pt;
      const x = Math.min(drag.startMm.x, pt.x);
      const y = Math.min(drag.startMm.y, pt.y);
      const width = Math.abs(pt.x - drag.startMm.x);
      const height = Math.abs(pt.y - drag.startMm.y);
      marqueeRectRef.current = { x, y, width, height };
      refreshView();
    } else if (drag.kind === 'resize') {
      const dx = Math.abs(pt.x - drag.centerMm.x);
      const dy = Math.abs(pt.y - drag.centerMm.y);
      const nextW = Math.max(6.0, dx * 2.0);
      const nextH = Math.max(6.0, dy * 2.0);
      editor.transform_node_live(drag.hit.nodeId, nextW, nextH, undefined);
      refreshView();
    } else if (drag.kind === 'rotate') {
      let angle = Math.atan2(pt.y - drag.centerMm.y, pt.x - drag.centerMm.x) + Math.PI * 0.5;
      if (event.shiftKey) {
        const snap = Math.PI / 12;
        angle = Math.round(angle / snap) * snap;
      }
      editor.transform_node_live(drag.hit.nodeId, undefined, undefined, angle);
      refreshView();
    } else if (drag.kind === 'freehand') {
      const prev = drag.points[drag.points.length - 1];
      if (!prev || Math.hypot(pt.x - prev.x, pt.y - prev.y) >= 1.2) {
        drag.points.push(pt);
        freehandPointsRef.current = [...drag.points];
        refreshView();
      }
    } else if (drag.kind === 'connect') {
      const board = doc.artboards.find((b) => b.id === activeArtboardId) ?? doc.artboards[0];
      const visibleIds = new Set(board?.node_ids ?? []);
      const frame = editor.build_canvas_frame() as CanvasFrame;
      const candidate = hitTestNode(doc, frame, pt, visibleIds);
      const targetId = candidate && candidate !== drag.sourceId ? candidate : null;
      drag.to = pt;
      drag.targetId = targetId;
      connectorDraftRef.current = {
        sourceId: drag.sourceId,
        from: drag.from,
        to: pt,
        targetId,
      };
      refreshView();
    } else if (drag.kind === 'handle') {
      editor.move_path_control_point(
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
      const rawDx = pt.x - drag.startMm.x;
      const rawDy = pt.y - drag.startMm.y;
      const board = doc.artboards.find((b) => b.id === activeArtboardId) ?? doc.artboards[0];
      const visibleIds = new Set(board?.node_ids ?? []);
      const snapped = event.altKey
        ? { dx: rawDx, dy: rawDy, guides: [] }
        : computeSmartSnap(
            doc,
            drag.initialBounds,
            drag.movingIds,
            rawDx,
            rawDy,
            board,
            visibleIds,
            2.0
          );
      const stepDx = snapped.dx - drag.appliedDx;
      const stepDy = snapped.dy - drag.appliedDy;
      drag.appliedDx = snapped.dx;
      drag.appliedDy = snapped.dy;
      snapGuidesRef.current = snapped.guides;
      editor.translate_nodes_live(drag.movingIds, stepDx, stepDy);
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
    const editor = editorRef.current;
    if (snapGuidesRef.current.length > 0) {
      snapGuidesRef.current = [];
      refreshView();
    }

    if (drag?.kind === 'marquee') {
      const box = marqueeRectRef.current;
      marqueeRectRef.current = null;
      if (box && editor && doc && (box.width > 2 || box.height > 2)) {
        const board = doc.artboards.find((b) => b.id === activeArtboardId) ?? doc.artboards[0];
        const visibleIds = new Set(board?.node_ids ?? []);
        const frame = editor.build_canvas_frame() as CanvasFrame;
        const hits = hitTestMarquee(doc, frame, box, visibleIds);
        setSelectedIds(hits);
        setStatusMessage(hits.length > 0 ? `Selected ${hits.length} node(s) via marquee` : 'Selection cleared');
        refreshView(tool, hits);
      } else {
        refreshView();
      }
      return;
    }

    if (drag?.kind === 'freehand') {
      const pts = drag.points;
      freehandPointsRef.current = null;
      if (drag.tool === 'draw_pen') {
        const start = pts[0];
        const end = pts[pts.length - 1];
        const span = Math.hypot(end.x - start.x, end.y - start.y);
        if (span < 4.0) {
          penVerticesRef.current = [...penVerticesRef.current, start];
          setStatusMessage(
            `Pen vertex ${penVerticesRef.current.length} placed (click more, Enter or double-click to finish)`
          );
          refreshView();
          return;
        }
        penVerticesRef.current = [];
      }
      commitFreehandBrush(drag.tool, pts);
      return;
    }

    if (drag?.kind === 'connect') {
      const draft = connectorDraftRef.current;
      connectorDraftRef.current = null;
      if (draft && draft.targetId) {
        const connId = nextId('conn');
        execute(
          {
            command: 'add_node',
            artboard_id: activeArtboardId || doc?.artboards[0]?.id || 'board_1',
            node: {
              node_type: 'connector',
              id: connId,
              source: { endpoint_kind: 'node', node_id: draft.sourceId, port: 'auto' },
              target: { endpoint_kind: 'node', node_id: draft.targetId, port: 'auto' },
              routing: 'cubic_bezier',
              style: {
                stroke_color: '#1D3557',
                stroke_width_mm: 0.45,
                dashed: false,
                end_padding_mm: 1.8,
                start_arrow: 'none',
                end_arrow: connectorArrow,
                badge: null,
                label: null,
              },
            },
          },
          `Connected ${draft.sourceId} → ${draft.targetId}`
        );
        setTool('select');
      } else {
        refreshView();
      }
      return;
    }

    if (drag?.kind === 'resize' || drag?.kind === 'rotate') {
      setStatusMessage(
        drag.kind === 'resize'
          ? `Resized ${drag.hit.nodeId}`
          : `Rotated ${drag.hit.nodeId}`
      );
      refreshView();
      return;
    }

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

  const commitInlineTextEdit = () => {
    if (!inlineTextEdit || !doc) {
      return;
    }
    const target = doc.nodes.find(
      (n): n is RichTextNode => n.id === inlineTextEdit.nodeId && n.node_type === 'rich_text'
    );
    if (target) {
      const plain = inlineTextEdit.spans.map((s) => s.text).join('').trim();
      if (plain.length > 0) {
        execute(
          {
            command: 'replace_node',
            node: {
              ...target,
              spans: inlineTextEdit.spans,
            },
          },
          `Updated rich text in ${target.id}`
        );
      }
    }
    setInlineTextEdit(null);
  };

  const applyInlineSpanFormat = (action: SpanFormatAction) => {
    if (!inlineTextEdit) {
      return;
    }
    const input = inlineTextInputRef.current;
    const start = input?.selectionStart ?? 0;
    const end = input?.selectionEnd ?? 0;
    const nextSpans = toggleFormatOnRange(inlineTextEdit.spans, start, end, action);
    setInlineTextEdit({ ...inlineTextEdit, spans: nextSpans });
    requestAnimationFrame(() => {
      if (input) {
        input.focus();
        input.setSelectionRange(start, end);
      }
    });
  };

  const openTableCellEditorAt = (node: TableNode, row: number, col: number) => {
    const canvas = canvasRef.current;
    if (!canvas || !doc) {
      return;
    }
    const rect = canvas.getBoundingClientRect();
    let x = node.position.x;
    for (let c = 0; c < col && c < node.col_widths_mm.length; c++) {
      x += node.col_widths_mm[c];
    }
    let y = node.position.y;
    for (let r = 0; r < row && r < node.row_heights_mm.length; r++) {
      y += node.row_heights_mm[r];
    }
    const w = node.col_widths_mm[col] ?? 20;
    const h = node.row_heights_mm[row] ?? 7;
    const screen = artboardMmToCanvasPx(
      { x, y },
      rect.width,
      rect.height,
      doc,
      activeArtboardId,
      zoom,
      panMmRef.current
    );
    const existing = node.cells.find((c) => c.row === row && c.col === col);
    setInlineTableEdit({
      nodeId: node.id,
      row,
      col,
      text: existing?.text ?? '',
      leftPx: screen.x,
      topPx: screen.y,
      widthPx: Math.max(64, w * screen.scale),
      heightPx: Math.max(24, h * screen.scale),
      fontSizePx: Math.max(11, node.font_size_pt * (25.4 / 72) * screen.scale),
    });
  };

  const commitInlineTableEdit = (advanceNext = false) => {
    if (!inlineTableEdit || !doc) {
      return;
    }
    const target = doc.nodes.find(
      (n): n is TableNode => n.id === inlineTableEdit.nodeId && n.node_type === 'table'
    );
    if (target) {
      const nextCells = target.cells.map((c) => ({ ...c }));
      const idx = nextCells.findIndex(
        (c) => c.row === inlineTableEdit.row && c.col === inlineTableEdit.col
      );
      if (idx >= 0) {
        nextCells[idx].text = inlineTableEdit.text;
      } else {
        nextCells.push({
          row: inlineTableEdit.row,
          col: inlineTableEdit.col,
          row_span: 1,
          col_span: 1,
          text: inlineTableEdit.text,
          bold: inlineTableEdit.row === 0,
          background_color: inlineTableEdit.row === 0 ? target.header_bg_color : null,
          align: inlineTableEdit.col === 0 ? 'left' : 'right',
        });
      }
      const updatedTable: TableNode = { ...target, cells: nextCells };
      execute(
        { command: 'replace_node', node: updatedTable },
        `Updated cell (${inlineTableEdit.row + 1}, ${inlineTableEdit.col + 1}) in ${target.id}`
      );
      if (advanceNext) {
        let nextCol = inlineTableEdit.col + 1;
        let nextRow = inlineTableEdit.row;
        if (nextCol >= target.col_widths_mm.length) {
          nextCol = 0;
          nextRow += 1;
        }
        if (nextRow < target.row_heights_mm.length) {
          openTableCellEditorAt(updatedTable, nextRow, nextCol);
          return;
        }
      }
    }
    setInlineTableEdit(null);
  };

  const placeRegistryIcon = (record: IconRecord) => {
    const editor = editorRef.current;
    if (!editor || !doc) {
      return;
    }
    const normalized = normalize_svg_to_palette(
      record.svg_inline,
      doc.meta.palette_slug,
      record.spdx,
      iconStyleMode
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
    setRecentIcons((prev) => {
      const next = [record, ...prev.filter((r) => r.id !== record.id)].slice(0, 8);
      try {
        window.localStorage.setItem('sciplate_recent_icons', JSON.stringify(next));
      } catch {
        void 0;
      }
      return next;
    });
  };

  const toggleFavoriteIcon = (iconId: string) => {
    setFavoriteIconIds((prev) => {
      const next = prev.includes(iconId)
        ? prev.filter((id) => id !== iconId)
        : [iconId, ...prev].slice(0, 40);
      try {
        window.localStorage.setItem('sciplate_fav_icons', JSON.stringify(next));
      } catch {
        void 0;
      }
      return next;
    });
  };

  const importImageFileAt = async (file: File, position: PointMm) => {
    if (!doc) {
      return;
    }
    const dataUri = await new Promise<string>((resolve, reject) => {
      const reader = new FileReader();
      reader.onload = () => resolve(String(reader.result ?? ''));
      reader.onerror = () => reject(reader.error ?? new Error('Image read failed'));
      reader.readAsDataURL(file);
    });
    const dims = await new Promise<{ w: number; h: number }>((resolve) => {
      const probe = new Image();
      probe.onload = () => resolve({ w: probe.naturalWidth || 400, h: probe.naturalHeight || 300 });
      probe.onerror = () => resolve({ w: 400, h: 300 });
      probe.src = dataUri;
    });
    const widthMm = 54;
    const heightMm = Math.max(20, Math.min(72, widthMm * (dims.h / Math.max(1, dims.w))));
    const id = nextId('img');
    execute(
      {
        command: 'add_node',
        artboard_id: activeArtboardId || doc.artboards[0]?.id || 'board_1',
        node: {
          node_type: 'image',
          id,
          name: file.name,
          data_uri: dataUri,
          position: { x: Math.max(4, position.x - widthMm * 0.5), y: Math.max(4, position.y - heightMm * 0.5) },
          width_mm: widthMm,
          height_mm: heightMm,
          rotation_rad: 0,
          opacity: 1,
          brightness: 1,
          contrast: 1,
          crop: { left: 0, right: 0, top: 0, bottom: 0 },
          scale_bar: {
            enabled: true,
            label: '50 µm',
            bar_width_fraction: 0.24,
            color: '#FFFFFF',
            show_backdrop: true,
          },
        },
      },
      `Imported micrograph "${file.name}" with 50 µm scale bar`
    );
    setSelectedIds([id]);
  };

  const handleImageUpload = async (event: React.ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    if (!file) {
      return;
    }
    await importImageFileAt(file, { x: 86, y: 60 });
  };

  const handleImportBrandKit = async (event: React.ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    if (!file) {
      return;
    }
    try {
      const parsed = JSON.parse(await file.text()) as BrandKitTheme;
      setCustomBrandKit(parsed);
      editorRef.current?.apply_brand_kit(parsed);
      setStatusMessage(`Imported & applied Brand Kit "${parsed.name}"`);
      refreshView();
    } catch (err) {
      setStatusMessage(`Brand Kit import failed: ${String(err)}`);
    }
  };

  const importSvgFileAt = async (file: File, position: PointMm) => {
    const editor = editorRef.current;
    if (!editor || !doc) {
      return;
    }
    const rawSvg = await file.text();
    const normalized = normalize_svg_to_palette(
      rawSvg,
      doc.meta.palette_slug,
      null,
      iconStyleMode
    ) as {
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
        artboard_id: activeArtboardId || doc.artboards[0]?.id || 'board_1',
        node: {
          node_type: 'icon',
          id: iconId,
          name: file.name,
          asset_ref: assetId,
          position,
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

  const handleLocalSvgUpload = async (event: React.ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    if (!file) {
      return;
    }
    await importSvgFileAt(file, { x: 88, y: 65 });
  };

  const handleDroppedFiles = async (files: FileList, dropPtMm: PointMm) => {
    const editor = editorRef.current;
    if (!editor || !doc || files.length === 0) {
      return;
    }
    const file = files[0];
    const ext = file.name.split('.').pop()?.toLowerCase() ?? '';
    try {
      if (ext === 'biofig' || ext === 'json') {
        const text = await file.text();
        editor.load_json(text);
        setSelectedIds([]);
        setStatusMessage(`Loaded ${file.name}`);
        refreshView();
      } else if (ext === 'svg') {
        await importSvgFileAt(file, dropPtMm);
      } else if (ext === 'png' || ext === 'jpg' || ext === 'jpeg' || ext === 'webp') {
        await importImageFileAt(file, dropPtMm);
      } else if (ext === 'pdb' || ext === 'cif' || ext === 'mmcif' || ext === 'sdf' || ext === 'mol') {
        const content = await file.text();
        setEditingMolNode(null);
        setDroppedMolPayload({
          label: file.name.replace(/\.(pdb|cif|mmcif|sdf|mol)$/i, ''),
          format: ext,
          content,
        });
        setMolModalOpen(true);
        setStatusMessage(`Loaded 3D structure "${file.name}" into 3D Studio`);
      } else if (ext === 'csv' || ext === 'tsv' || ext === 'xlsx' || ext === 'pzfx' || ext === 'prism') {
        const id = `ds_${Date.now()}`;
        const title = file.name.replace(/\.(csv|tsv|xlsx|pzfx|prism)$/i, '');
        let parsed: DatasetTable;
        if (ext === 'xlsx') {
          parsed = parse_graph_xlsx(id, title, new Uint8Array(await file.arrayBuffer())) as DatasetTable;
        } else if (ext === 'prism') {
          parsed = parse_graph_prism(id, new Uint8Array(await file.arrayBuffer())) as DatasetTable;
        } else if (ext === 'pzfx') {
          parsed = parse_graph_pzfx(id, await file.text()) as DatasetTable;
        } else {
          parsed = parse_graph_csv(id, title, await file.text()) as DatasetTable;
        }
        setEditingPlotNode(null);
        setDroppedDataset(parsed);
        setGraphModalOpen(true);
        setStatusMessage(`Loaded dataset "${file.name}" into Graphing Studio`);
      } else {
        setStatusMessage(`Unsupported dropped file format: .${ext}`);
      }
    } catch (err) {
      setStatusMessage(`Import failed: ${String(err)}`);
    }
  };

  const handleOpenBiofig = async () => {
    const editor = editorRef.current;
    if (!editor) {
      return;
    }
    if (isTauriRuntime()) {
      const path = await pickOpenBiofigPath();
      if (!path) {
        return;
      }
      try {
        const loaded = await openNativeBiofig(path);
        editor.load_json(JSON.stringify(loaded));
        await watchNativeBiofig(path);
        setSelectedIds([]);
        setStatusMessage(`Opened ${path} (live watch active)`);
        refreshView();
      } catch (err) {
        setStatusMessage(`Open failed: ${String(err)}`);
      }
    } else {
      openFileInputRef.current?.click();
    }
  };

  const handleBrowserBiofigSelected = async (event: React.ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    const editor = editorRef.current;
    if (!file || !editor) {
      return;
    }
    try {
      const text = await file.text();
      editor.load_json(text);
      setSelectedIds([]);
      setStatusMessage(`Opened ${file.name}`);
      refreshView();
    } catch (err) {
      setStatusMessage(`Open failed: ${String(err)}`);
    }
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
    if (tool === 'draw_pen' && penVerticesRef.current.length >= 2) {
      commitPenVertices();
      return;
    }
    const rect = event.currentTarget.getBoundingClientRect();
    const pt = clientToArtboardMm(
      event.clientX,
      event.clientY,
      rect,
      doc,
      activeArtboardId,
      zoom,
      panMmRef.current
    );
    const board = doc.artboards.find((b) => b.id === activeArtboardId) ?? doc.artboards[0];
    const visibleIds = new Set(board?.node_ids ?? []);
    const frame = editor.build_canvas_frame() as CanvasFrame;
    const hitId = hitTestNode(doc, frame, pt, visibleIds);
    const node = doc.nodes.find((n) => n.id === hitId);
    if (node && node.node_type === 'mol3d') {
      setEditingMolNode(node);
      setMolModalOpen(true);
    } else if (node && node.node_type === 'plot') {
      setEditingPlotNode(node);
      setGraphModalOpen(true);
    } else if (node && node.node_type === 'rich_text') {
      const screenPos = artboardMmToCanvasPx(
        node.position,
        rect.width,
        rect.height,
        doc,
        activeArtboardId,
        zoom,
        panMmRef.current
      );
      setInlineTextEdit({
        nodeId: node.id,
        spans: node.spans.map((s) => ({ ...s })),
        leftPx: screenPos.x,
        topPx: screenPos.y,
        fontSizePx: Math.max(12, node.font_size_pt * (25.4 / 72) * screenPos.scale),
      });
    } else if (node && node.node_type === 'table') {
      const cellHit = hitTestTableCell(node, pt);
      if (cellHit) {
        openTableCellEditorAt(node, cellHit.row, cellHit.col);
      }
    }
  };

  const handleExportProvenance = () => {
    if (!provenance) {
      return;
    }
    const stem = (doc?.meta.title || 'sciplate_figure')
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, '_')
      .replace(/^_|_$/g, '');
    downloadFile(
      `${stem}_provenance.json`,
      JSON.stringify(provenance, null, 2),
      'application/json'
    );
    downloadFile(`${stem}_methods.md`, provenance.methods_markdown, 'text/markdown');
    setStatusMessage(`Exported ${stem}_provenance.json & ${stem}_methods.md`);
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
    const outDir = (await pickExportFolderPath()) ?? './build';
    try {
      const files = await exportNativeFigure(
        doc,
        ['pptx'],
        outDir,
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
    const nextZoom = mode === 'slides' ? 0.85 : mode === 'poster' ? 0.3 : 1.05;
    panMmRef.current = { x: 0, y: 0 };
    setPanMm({ x: 0, y: 0 });
    setZoom(nextZoom);
    setStatusMessage(`Switched mode to ${mode}`);
    refreshView(tool, [], nextZoom, firstId, { x: 0, y: 0 });
  };

  const activeBoard = doc?.artboards.find((b) => b.id === activeArtboardId) ?? doc?.artboards[0] ?? null;

  const handleSaveBiofig = async () => {
    const editor = editorRef.current;
    if (!editor || !doc) {
      return;
    }
    if (isTauriRuntime()) {
      const path = await pickSaveBiofigPath('figure.biofig');
      if (!path) {
        return;
      }
      try {
        await saveNativeBiofig(path, doc);
        await watchNativeBiofig(path);
        setStatusMessage(`Saved ${path}`);
      } catch (err) {
        setStatusMessage(`Save failed: ${String(err)}`);
      }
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
    const outDir = (await pickExportFolderPath()) ?? './build';
    try {
      const files = await exportNativeFigure(
        doc,
        ['svg', 'pdf', 'png', 'tiff'],
        outDir,
        'sciplate_figure',
        600,
        true
      );
      setStatusMessage(`Exported ${files.length} publication files to ${outDir}`);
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

  const applyGroupPartOverride = (
    icon: IconNode,
    groupId: string,
    fillColor: string | null,
    visible: boolean
  ) => {
    execute(
      {
        command: 'set_sub_icon_group_override',
        node_id: icon.id,
        group_id: groupId,
        override_spec: {
          fill_color: fillColor,
          stroke_color: null,
          visible,
          translate_x_mm: 0,
          translate_y_mm: 0,
          scale: 1,
        },
      },
      visible
        ? `Updated sub-part "${groupId}" on ${icon.name}`
        : `Hidden sub-part "${groupId}" on ${icon.name}`
    );
  };

  const handleSaveSelectionAsLabIcon = () => {
    const editor = editorRef.current;
    if (!editor || !doc || selectedIds.length === 0) {
      return;
    }
    const svg = editor.export_selection_svg(selectedIds);
    if (!svg) {
      setStatusMessage('Unable to export selection as lab icon');
      return;
    }
    const id = nextId('lab_icon');
    const baseName =
      selectedIds.length === 1 && selectedNode
        ? `Lab ${selectedNode.id}`
        : `Lab Complex (${selectedIds.length})`;
    const record: IconRecord = {
      id,
      name: baseName,
      category: 'Lab Original',
      author: 'Own Lab',
      source: 'Custom Lab Library',
      spdx: 'CC0-1.0',
      url: null,
      sha256: id,
      svg_inline: svg,
      aliases: 'custom lab original reusable component',
      quality_score: 96,
    };
    saveCustomLabIcon(record);
    const expandedGroups =
      ready && iconQuery.trim().length > 0
        ? (expand_bio_search_terms(iconQuery) as string[][])
        : undefined;
    searchNativeIcons(iconQuery, doc.meta.license_policy, 24, expandedGroups).then(setIcons);
    setStatusMessage(`Saved reusable Lab Icon "${baseName}" (CC0-1.0)`);
  };

  const selectedIconNamedGroups = useMemo(() => {
    const editor = editorRef.current;
    if (!editor || !selectedNode || selectedNode.node_type !== 'icon') {
      return [] as string[];
    }
    try {
      return editor.list_icon_named_groups(selectedNode.id) as string[];
    } catch {
      return [] as string[];
    }
  }, [doc, selectedNode]);

  const filteredTemplates = useMemo(() => {
    const q = templateQuery.trim().toLowerCase();
    return templates.filter((tpl) => {
      const catOk = templateCategory === 'All' || tpl.category === templateCategory;
      const qOk =
        q.length === 0 ||
        `${tpl.name} ${tpl.category} ${tpl.description}`.toLowerCase().includes(q);
      return catOk && qOk;
    });
  }, [templateCategory, templateQuery, templates]);

  useEffect(() => {
    if (!ready || leftTab !== 'templates') {
      return;
    }
    const missing = filteredTemplates.filter((tpl) => !templateThumbs[tpl.id]).slice(0, 12);
    if (missing.length === 0) {
      return;
    }
    const timer = window.setTimeout(() => {
      const updates: Record<string, string> = {};
      for (const tpl of missing) {
        try {
          updates[tpl.id] = render_template_thumbnail(tpl.id);
        } catch {
          void 0;
        }
      }
      if (Object.keys(updates).length > 0) {
        setTemplateThumbs((prev) => ({ ...prev, ...updates }));
      }
    }, 16);
    return () => window.clearTimeout(timer);
  }, [filteredTemplates, leftTab, ready, templateThumbs]);

  const applyQuickColor = (hex: string) => {
    if (!selectedNode) {
      return;
    }
    if (selectedNode.node_type === 'shape') {
      execute(
        { command: 'replace_node', node: { ...selectedNode, fill_color: hex } },
        `Recolored ${selectedNode.id} to ${hex}`
      );
    } else if (selectedNode.node_type === 'protein') {
      execute(
        { command: 'replace_node', node: { ...selectedNode, fill_color: hex } },
        `Recolored ${selectedNode.id} to ${hex}`
      );
    } else if (selectedNode.node_type === 'vector_path') {
      execute(
        { command: 'replace_node', node: { ...selectedNode, stroke_color: hex } },
        `Recolored ${selectedNode.id} to ${hex}`
      );
    } else if (selectedNode.node_type === 'rich_text') {
      execute(
        { command: 'replace_node', node: { ...selectedNode, default_color: hex } },
        `Recolored ${selectedNode.id} to ${hex}`
      );
    } else if (selectedNode.node_type === 'curved_text') {
      execute(
        { command: 'replace_node', node: { ...selectedNode, color: hex } },
        `Recolored ${selectedNode.id} to ${hex}`
      );
    }
  };

  const selectRailTab = (tab: LeftTab) => {
    setLeftTab(tab);
    setLeftDrawerOpen(true);
  };

  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden bg-[#ECEFF4] text-[#111827]">
      <header className="flex h-12 shrink-0 items-center justify-between gap-2 border-b border-[#E2E7EF] bg-white px-3 text-xs">
        <div className="flex min-w-0 items-center gap-2">
          <div className="flex shrink-0 items-center gap-2">
            <SciPlateLogo className="h-6 w-6" />
            <span className="text-[13px] font-semibold tracking-tight text-[#111827]">
              SciPlate v2.0
            </span>
          </div>

          <div className="h-5 w-px bg-[#E2E7EF]" />

          <div className="flex shrink-0 items-center rounded-lg border border-[#E2E7EF] bg-[#F7F8FA] p-0.5">
            {(['illustration', 'poster', 'slides'] as const).map((m) => (
              <button
                key={m}
                type="button"
                onClick={() => switchMode(m)}
                className={`rounded-md px-2.5 py-1 text-[11px] font-medium capitalize transition ${
                  doc?.document_mode === m
                    ? 'bg-white text-[#1A73E8] shadow-xs'
                    : 'text-[#64748B] hover:text-[#111827]'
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
              className="shrink-0 rounded-lg border border-amber-300 bg-amber-50 px-2.5 py-1 text-[11px] font-medium text-amber-800 transition hover:bg-amber-100"
            >
              Reflow {activeBoard.poster_layout.orientation === 'landscape' ? '→ Portrait (2-col)' : '→ Landscape (3-col)'}
            </button>
          )}

          <div className="flex shrink-0 items-center gap-0.5">
            <button
              type="button"
              data-testid="btn-undo"
              title="Undo (Ctrl+Z)"
              disabled={!canUndo}
              onClick={() => {
                editorRef.current?.undo();
                refreshView();
              }}
              className="flex h-7 w-7 items-center justify-center rounded-lg text-[#475569] transition hover:bg-[#F1F5F9] hover:text-[#111827] disabled:opacity-35"
            >
              <UndoGlyph />
            </button>
            <button
              type="button"
              data-testid="btn-redo"
              title="Redo (Ctrl+Y)"
              disabled={!canRedo}
              onClick={() => {
                editorRef.current?.redo();
                refreshView();
              }}
              className="flex h-7 w-7 items-center justify-center rounded-lg text-[#475569] transition hover:bg-[#F1F5F9] hover:text-[#111827] disabled:opacity-35"
            >
              <RedoGlyph />
            </button>
          </div>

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
              className="h-7 max-w-[165px] rounded-lg border border-[#E2E7EF] bg-[#FAFBFD] px-2 text-[11px] text-[#334155] outline-none hover:border-[#CBD5E1] focus:border-[#1A73E8]"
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
              className="h-7 rounded-lg border border-[#E2E7EF] bg-[#FAFBFD] px-2 text-[11px] text-[#334155] outline-none hover:border-[#CBD5E1] focus:border-[#1A73E8]"
            >
              <option value="CC_BY_SAFE">SPDX: CC_BY_SAFE</option>
              <option value="CC0_ONLY">SPDX: CC0_ONLY</option>
              <option value="UNRESTRICTED">SPDX: UNRESTRICTED</option>
            </select>
          )}
        </div>

        <div className="flex shrink-0 items-center gap-2">
          <button
            type="button"
            onClick={handleOpenBiofig}
            className="rounded-lg border border-[#E2E7EF] bg-white px-2.5 py-1 text-[11px] font-medium text-[#334155] transition hover:bg-[#F7F8FA]"
          >
            Open
          </button>
          <input
            ref={openFileInputRef}
            type="file"
            accept=".biofig,.json"
            onChange={handleBrowserBiofigSelected}
            className="hidden"
          />
          <button
            type="button"
            onClick={handleSaveBiofig}
            className="rounded-lg border border-[#E2E7EF] bg-white px-2.5 py-1 text-[11px] font-medium text-[#334155] transition hover:bg-[#F7F8FA]"
          >
            Save .biofig
          </button>

          <button
            type="button"
            data-testid="btn-toggle-review"
            onClick={() => {
              const next = !reviewMode;
              setReviewMode(next);
              if (next) {
                setRightTab('review');
              }
            }}
            className={`rounded-full border px-2.5 py-0.5 text-[11px] font-semibold transition ${
              reviewMode
                ? 'border-[#1A73E8] bg-[#E8F1FD] text-[#1A73E8]'
                : 'border-[#E2E7EF] bg-white text-[#475569] hover:bg-[#F7F8FA]'
            }`}
          >
            Review ({(doc?.review_comments ?? []).filter((c) => !c.resolved).length})
          </button>

          {preflight && (
            <button
              type="button"
              onClick={() => setRightTab('preflight')}
              className={`rounded-full border px-2.5 py-0.5 text-[11px] font-semibold transition ${
                preflight.passed
                  ? 'border-emerald-200 bg-emerald-50 text-[#0F9D58] hover:bg-emerald-100'
                  : 'border-rose-200 bg-rose-50 text-[#D93025] hover:bg-rose-100'
              }`}
            >
              {preflight.passed
                ? `Preflight OK (${preflight.warning_count}w)`
                : `${preflight.error_count} Error(s)`}
            </button>
          )}

          <div className="relative">
            <button
              type="button"
              data-testid="btn-export-menu"
              onClick={() => setExportMenuOpen((v) => !v)}
              className="flex items-center gap-1.5 rounded-lg bg-[#1A73E8] px-3 py-1.5 text-[11px] font-semibold text-white shadow-xs transition hover:bg-[#155EC0]"
            >
              <ExportGlyph className="h-3.5 w-3.5" />
              <span>Export Figure</span>
            </button>
            {exportMenuOpen && (
              <div className="absolute right-0 top-9 z-50 w-52 rounded-xl border border-[#E2E7EF] bg-white p-1.5 text-xs shadow-xl">
                <button
                  type="button"
                  onClick={() => {
                    setExportMenuOpen(false);
                    handleExportSvg();
                  }}
                  className="flex w-full items-center justify-between rounded-lg px-2.5 py-2 text-left text-[#111827] hover:bg-[#F7F8FA]"
                >
                  <span className="font-medium">Export SVG</span>
                  <span className="text-[10px] text-[#64748B]">Vector</span>
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setExportMenuOpen(false);
                    void handleExportPptx();
                  }}
                  className="flex w-full items-center justify-between rounded-lg px-2.5 py-2 text-left text-[#111827] hover:bg-[#F7F8FA]"
                >
                  <span className="font-medium">Export .pptx</span>
                  <span className="text-[10px] text-[#64748B]">Slides</span>
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setExportMenuOpen(false);
                    handleExportProvenance();
                  }}
                  className="flex w-full items-center justify-between rounded-lg px-2.5 py-2 text-left text-[#111827] hover:bg-[#F7F8FA]"
                >
                  <span className="font-medium">Provenance &amp; Methods</span>
                  <span className="text-[10px] text-[#64748B]">JSON+MD</span>
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setExportMenuOpen(false);
                    void handleNativeExport();
                  }}
                  className="flex w-full items-center justify-between rounded-lg px-2.5 py-2 text-left text-[#1A73E8] hover:bg-[#E8F1FD]"
                >
                  <span className="font-semibold">Publication Export</span>
                  <span className="text-[10px]">600 DPI</span>
                </button>
              </div>
            )}
          </div>
        </div>
      </header>

      <div className="flex h-11 shrink-0 items-center justify-between gap-2 overflow-x-auto border-b border-[#E2E7EF] bg-[#FAFBFD] px-3 text-[11px]">
        <div className="flex shrink-0 items-center gap-1">
          <ToolbarIconBtn testId="tool-select" active={tool === 'select'} title="Select (V)" label="Select" onClick={() => setTool('select')}>
            <CursorGlyph />
          </ToolbarIconBtn>
          <ToolbarIconBtn testId="tool-connect" active={tool === 'connect'} title="Connect Pathway (C)" label="Arrow" onClick={() => setTool('connect')}>
            <ArrowGlyph />
          </ToolbarIconBtn>
          {tool === 'connect' && (
            <select
              value={connectorArrow}
              onChange={(e) =>
                setConnectorArrow(
                  e.target.value as 'activation_arrow' | 'inhibition_t_bar' | 'open_arrow'
                )
              }
              className="h-7 rounded-lg border border-[#1A73E8]/40 bg-[#E8F1FD] px-1.5 text-[11px] font-medium text-[#1A73E8] outline-none"
            >
              <option value="activation_arrow">Activation (→)</option>
              <option value="inhibition_t_bar">Inhibition (⊣)</option>
              <option value="open_arrow">Open Arrow</option>
            </select>
          )}
          <ToolbarIconBtn testId="tool-draw_membrane" active={tool === 'draw_membrane'} title="Draw Phospholipid Bilayer (M)" label="Bilayer" onClick={() => setTool('draw_membrane')}>
            <BrushGlyph />
          </ToolbarIconBtn>
          <ToolbarIconBtn testId="tool-draw_pen" active={tool === 'draw_pen'} title="Bezier Pen Path (P)" label="Pen" onClick={() => setTool('draw_pen')}>
            <PenGlyph />
          </ToolbarIconBtn>
          <ToolbarIconBtn testId="tool-draw_curved_text" active={tool === 'draw_curved_text'} title="Curved Text Along Path" label="Curved" onClick={() => setTool('draw_curved_text')}>
            <CurvedTextGlyph />
          </ToolbarIconBtn>

          <div className="mx-1 h-5 w-px bg-[#E2E7EF]" />

          <ToolbarIconBtn testId="tool-add_text" active={tool === 'add_text'} title="Insert Rich Text (T)" label="Text" onClick={() => setTool('add_text')}>
            <TextGlyph />
          </ToolbarIconBtn>
          <ToolbarIconBtn testId="tool-add_table" active={tool === 'add_table'} title="Insert Scientific Table" label="Table" onClick={() => setTool('add_table')}>
            <TableGlyph />
          </ToolbarIconBtn>
          <ToolbarIconBtn testId="tool-add_antibody" active={tool === 'add_antibody'} title="Insert IgG Antibody" label="IgG" onClick={() => setTool('add_antibody')}>
            <AntibodyGlyph />
          </ToolbarIconBtn>
          <ToolbarIconBtn testId="tool-add_zoom_loupe" active={tool === 'add_zoom_loupe'} title="Insert Zoom Loupe Callout" label="Loupe" onClick={() => setTool('add_zoom_loupe')}>
            <LoupeGlyph />
          </ToolbarIconBtn>
          <ToolbarIconBtn testId="tool-add_brace" active={tool === 'add_brace'} title="Insert Domain Bracket" label="Bracket" onClick={() => setTool('add_brace')}>
            <BracketGlyph />
          </ToolbarIconBtn>

          <div className="mx-1 h-5 w-px bg-[#E2E7EF]" />

          <ToolbarIconBtn testId="tool-scissors" active={tool === 'scissors'} title="Scissors Cut Bilayer (X)" onClick={() => setTool('scissors')}>
            <ScissorsGlyph />
          </ToolbarIconBtn>
          <ToolbarIconBtn testId="tool-eraser" active={tool === 'eraser'} title="Non-Destructive Vector Eraser (E)" onClick={() => setTool('eraser')}>
            <EraserGlyph />
          </ToolbarIconBtn>

          <div className="mx-1 h-5 w-px bg-[#E2E7EF]" />

          <button
            type="button"
            data-testid="btn-auto-label-panels"
            title="Auto-label figure panels A, B, C, D"
            onClick={() =>
              execute(
                {
                  command: 'auto_label_panels',
                  artboard_id: activeArtboardId || doc?.artboards[0]?.id || 'board_1',
                  node_ids: selectedIds,
                  font_size_pt: 11.0,
                  uppercase: true,
                },
                'Auto-labeled figure panels (A, B, C...)'
              )
            }
            className="h-7 rounded-lg border border-[#E2E7EF] bg-white px-2 font-medium text-[#334155] transition hover:border-[#CBD5E1] hover:bg-[#F7F8FA]"
          >
            A–D
          </button>
          <button
            type="button"
            data-testid="btn-grid-2x2"
            title="Arrange panels into 2×2 publication grid"
            onClick={() =>
              execute(
                {
                  command: 'arrange_panel_grid',
                  artboard_id: activeArtboardId || doc?.artboards[0]?.id || 'board_1',
                  node_ids: selectedIds,
                  columns: 2,
                  gutter_mm: 8.0,
                  margin_mm: 10.0,
                },
                'Arranged panels into 2×2 publication grid'
              )
            }
            className="flex h-7 items-center gap-1 rounded-lg border border-[#E2E7EF] bg-white px-2 font-medium text-[#334155] transition hover:border-[#CBD5E1] hover:bg-[#F7F8FA]"
          >
            <GridGlyph className="h-3.5 w-3.5" />
            <span>2×2</span>
          </button>
          <button
            type="button"
            data-testid="btn-unify-typography"
            title="Unify figure typography to 8pt Liberation Sans & 0.35mm strokes"
            onClick={() =>
              execute(
                {
                  command: 'unify_figure_typography',
                  artboard_id: activeArtboardId || doc?.artboards[0]?.id || 'board_1',
                  font_family: 'Liberation Sans',
                  font_size_pt: 8.0,
                  stroke_width_mm: 0.35,
                },
                'Unified typography (8 pt Liberation Sans) & 0.35 mm strokes'
              )
            }
            className="h-7 rounded-lg border border-[#E2E7EF] bg-white px-2 font-medium text-[#334155] transition hover:border-[#CBD5E1] hover:bg-[#F7F8FA]"
          >
            8pt
          </button>
          <label
            title="Import Western Blot / Microscopy Image with Scale Bar"
            className="flex h-7 cursor-pointer items-center gap-1 rounded-lg border border-[#E2E7EF] bg-white px-2 font-medium text-[#334155] transition hover:border-[#CBD5E1] hover:bg-[#F7F8FA]"
          >
            <ImageGlyph className="h-3.5 w-3.5" />
            <span>Micrograph</span>
            <input
              type="file"
              accept=".png,.jpg,.jpeg,.webp,image/*"
              onChange={handleImageUpload}
              className="hidden"
            />
          </label>
        </div>

        <div className="flex shrink-0 items-center gap-1.5">
          <button
            type="button"
            data-testid="btn-graphing"
            onClick={() => {
              setEditingPlotNode(null);
              setGraphModalOpen(true);
            }}
            className="flex h-7 items-center gap-1.5 rounded-lg border border-[#D8E0EA] bg-white px-2.5 font-medium text-[#111827] shadow-2xs transition hover:border-[#1A73E8] hover:text-[#1A73E8]"
          >
            <GraphGlyph className="h-3.5 w-3.5 text-[#0F9D58]" />
            <span>Graphing Studio</span>
          </button>
          <button
            type="button"
            data-testid="btn-mol3d"
            onClick={() => {
              setEditingMolNode(null);
              setMolModalOpen(true);
            }}
            className="flex h-7 items-center gap-1.5 rounded-lg border border-[#D8E0EA] bg-white px-2.5 font-medium text-[#111827] shadow-2xs transition hover:border-[#1A73E8] hover:text-[#1A73E8]"
          >
            <Cube3dGlyph className="h-3.5 w-3.5 text-[#1A73E8]" />
            <span>3D PDB Studio</span>
          </button>
        </div>
      </div>

      <div className="flex min-h-0 flex-1">
        <nav className="flex w-[62px] shrink-0 flex-col items-center gap-1 border-r border-[#E2E7EF] bg-white py-2.5 text-[10px]">
          {(
            [
              ['icons', <IconLibraryGlyph key="i" className="h-5 w-5" />],
              ['brushes', <BrushGlyph key="b" className="h-5 w-5" />],
              ['templates', <TemplateGlyph key="t" className="h-5 w-5" />],
              ['symbols', <SymbolGlyph key="s" className="h-5 w-5" />],
            ] as const
          ).map(([tab, icon]) => {
            const active = leftDrawerOpen && leftTab === tab;
            return (
              <button
                key={tab}
                type="button"
                onClick={() => selectRailTab(tab)}
                className={`relative flex w-12 flex-col items-center gap-1 rounded-xl py-2 font-medium capitalize transition ${
                  active
                    ? 'bg-[#E8F1FD] text-[#1A73E8]'
                    : 'text-[#64748B] hover:bg-[#F7F8FA] hover:text-[#111827]'
                }`}
              >
                {icon}
                <span>{tab}</span>
              </button>
            );
          })}
          <button
            type="button"
            title={leftDrawerOpen ? 'Collapse Library Drawer' : 'Expand Library Drawer'}
            onClick={() => setLeftDrawerOpen((v) => !v)}
            className="mt-auto flex h-8 w-8 items-center justify-center rounded-lg text-xs text-[#64748B] hover:bg-[#F7F8FA] hover:text-[#111827]"
          >
            {leftDrawerOpen ? '«' : '»'}
          </button>
        </nav>

        {leftDrawerOpen && (
          <aside className="flex w-72 shrink-0 flex-col border-r border-[#E2E7EF] bg-white text-xs">
            <div className="flex-1 overflow-y-auto p-3">
              {leftTab === 'icons' && (
                <div className="space-y-3">
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-[11px] font-semibold text-[#111827]">
                      Scientific Icon Library
                    </span>
                    <div className="flex items-center gap-1">
                      <div
                        className="flex rounded-md border border-[#E2E7EF] bg-[#F7F8FA] p-0.5 text-[9px]"
                        title="Icon visual harmonization style"
                      >
                        {(
                          [
                            ['biorender_25d', '2.5D'],
                            ['clean_flat', 'Flat'],
                            ['line_art', 'Line'],
                          ] as const
                        ).map(([mode, label]) => (
                          <button
                            key={mode}
                            type="button"
                            data-testid={`style-mode-${mode}`}
                            onClick={() => setIconStyleMode(mode)}
                            className={`rounded px-1.5 py-0.5 font-semibold transition ${
                              iconStyleMode === mode
                                ? 'bg-white text-[#1A73E8] shadow-2xs'
                                : 'text-[#64748B] hover:text-[#111827]'
                            }`}
                          >
                            {label}
                          </button>
                        ))}
                      </div>
                      <span className="rounded-full bg-[#E8F1FD] px-2 py-0.5 text-[10px] font-semibold text-[#1A73E8]">
                        {packStatus ? packStatus.installed_count.toLocaleString() : icons.length}
                      </span>
                    </div>
                  </div>

                  <input
                    type="search"
                    value={iconQuery}
                    onChange={(e) => setIconQuery(e.target.value)}
                    placeholder="FTS5 search icons (DNA, receptor...)"
                    className="w-full rounded-lg border border-[#D8E0EA] bg-[#FAFBFD] px-3 py-1.5 text-xs text-[#111827] placeholder-[#94A3B8] outline-none transition focus:border-[#1A73E8] focus:bg-white focus:ring-2 focus:ring-[#1A73E8]/15"
                  />

                  <div className="flex flex-wrap gap-1">
                    {(
                      [
                        ['All', ''],
                        ['Cell', 'cell'],
                        ['Immune', 'antibody'],
                        ['DNA', 'dna'],
                        ['Receptor', 'receptor'],
                        ['Lab', 'micro'],
                      ] as const
                    ).map(([label, q]) => (
                      <button
                        key={label}
                        type="button"
                        onClick={() => setIconQuery(q)}
                        className={`rounded-full px-2.5 py-0.5 text-[10px] font-medium transition ${
                          iconQuery.toLowerCase() === q
                            ? 'bg-[#1A73E8] text-white'
                            : 'bg-[#F1F5F9] text-[#475569] hover:bg-[#E2E8F0]'
                        }`}
                      >
                        {label}
                      </button>
                    ))}
                  </div>

                  {(recentIcons.length > 0 || favoriteIconIds.length > 0) && (
                    <div className="space-y-1.5 rounded-xl border border-[#E2E7EF] bg-[#FAFBFD] p-2">
                      <div className="text-[10px] font-semibold uppercase tracking-wider text-[#64748B]">
                        Recent &amp; Pinned ({favoriteIconIds.length} ★)
                      </div>
                      <div className="flex flex-wrap gap-1.5">
                        {recentIcons.slice(0, 6).map((rec) => (
                          <button
                            key={`recent_${rec.id}`}
                            type="button"
                            title={rec.name}
                            onClick={() => placeRegistryIcon(rec)}
                            className="flex h-8 w-8 items-center justify-center rounded-lg border border-[#E2E7EF] bg-white p-1 transition hover:border-[#1A73E8] hover:shadow-xs"
                          >
                            <img
                              src={`data:image/svg+xml;charset=utf-8,${encodeURIComponent(rec.svg_inline)}`}
                              alt={rec.name}
                              className="h-full w-full object-contain"
                            />
                          </button>
                        ))}
                      </div>
                    </div>
                  )}

                  <div className="grid grid-cols-3 gap-2">
                    {icons
                      .slice()
                      .sort(
                        (a, b) =>
                          Number(favoriteIconIds.includes(b.id)) -
                          Number(favoriteIconIds.includes(a.id))
                      )
                      .map((icon) => {
                        const isFav = favoriteIconIds.includes(icon.id);
                        return (
                          <div
                            key={icon.id}
                            className="group relative flex flex-col rounded-xl border border-[#E2E7EF] bg-white p-1.5 transition hover:border-[#1A73E8] hover:shadow-sm"
                          >
                            <button
                              type="button"
                              title={isFav ? 'Unfavorite' : 'Pin favorite'}
                              onClick={() => toggleFavoriteIcon(icon.id)}
                              className={`absolute right-1 top-1 z-10 rounded px-0.5 text-[11px] leading-none transition ${
                                isFav
                                  ? 'text-amber-500'
                                  : 'text-[#CBD5E1] opacity-0 hover:text-amber-500 group-hover:opacity-100'
                              }`}
                            >
                              {isFav ? '★' : '☆'}
                            </button>
                            <button
                              type="button"
                              onClick={() => placeRegistryIcon(icon)}
                              className="flex flex-col items-center gap-1 text-center"
                            >
                              <div className="flex h-14 w-full items-center justify-center rounded-lg bg-[#FAFBFD] p-1.5">
                                <img
                                  src={`data:image/svg+xml;charset=utf-8,${encodeURIComponent(icon.svg_inline)}`}
                                  alt={icon.name}
                                  loading="lazy"
                                  className="h-full w-full object-contain"
                                />
                              </div>
                              <span className="w-full truncate text-[10px] font-medium text-[#1E293B]">
                                {icon.name}
                              </span>
                              <span className="rounded bg-emerald-50 px-1 py-0.5 text-[8px] font-medium text-[#0F9D58]">
                                {icon.spdx}
                              </span>
                            </button>
                          </div>
                        );
                      })}
                  </div>

                  {suggestedTemplates.length > 0 && (
                    <div
                      data-testid="paired-template-suggestions"
                      className="space-y-1 rounded-xl border border-[#1A73E8]/25 bg-[#E8F1FD]/45 p-2"
                    >
                      <div className="text-[9px] font-semibold uppercase tracking-wider text-[#1A73E8]">
                        Paired Pathway Templates
                      </div>
                      {suggestedTemplates.map((tpl) => (
                        <button
                          key={tpl.id}
                          type="button"
                          data-testid={`suggested-tpl-${tpl.id}`}
                          onClick={() => {
                            editorRef.current?.load_template(tpl.id);
                            setSelectedIds([]);
                            setStatusMessage(`Loaded template: ${tpl.name}`);
                            refreshView(tool, []);
                          }}
                          className="flex w-full items-center justify-between gap-1 rounded-lg border border-[#E2E7EF] bg-white px-2 py-1 text-left text-[10px] font-medium text-[#111827] transition hover:border-[#1A73E8] hover:text-[#1A73E8]"
                        >
                          <span className="truncate">{tpl.name}</span>
                          <span className="shrink-0 text-[9px] text-[#64748B]">Load →</span>
                        </button>
                      ))}
                    </div>
                  )}

                  <label className="block cursor-pointer rounded-xl border border-dashed border-[#CBD5E1] bg-[#FAFBFD] px-3 py-2 text-center text-[11px] font-medium text-[#475569] transition hover:border-[#1A73E8] hover:bg-[#E8F1FD]/40 hover:text-[#1A73E8]">
                    Import Local SVG (Oklab + Quarantine)
                    <input
                      type="file"
                      accept=".svg,image/svg+xml"
                      onChange={handleLocalSvgUpload}
                      className="hidden"
                    />
                  </label>

                  <div className="space-y-1.5 rounded-xl border border-[#E2E7EF] bg-[#FAFBFD] p-2.5">
                    <div className="flex items-center justify-between text-[11px]">
                      <span className="font-semibold text-[#111827]">Open Icon Pack</span>
                      <span
                        className={`rounded-full px-1.5 py-0.5 text-[9px] font-semibold ${
                          packStatus?.full_pack_installed
                            ? 'bg-emerald-50 text-[#0F9D58]'
                            : 'bg-amber-50 text-amber-700'
                        }`}
                      >
                        {packStatus?.full_pack_installed ? 'Full FTS5' : 'Starter'}
                      </span>
                    </div>
                    {packStatus && (
                      <div className="truncate text-[10px] text-[#64748B]">{packStatus.source}</div>
                    )}
                    <button
                      type="button"
                      data-testid="btn-install-icon-pack"
                      disabled={installingPack}
                      onClick={() => void handleInstallFullIconPack()}
                      className="w-full rounded-lg border border-[#1A73E8]/30 bg-[#E8F1FD] py-1.5 text-[11px] font-semibold text-[#1A73E8] transition hover:bg-[#D8E8FC] disabled:opacity-40"
                    >
                      {installingPack
                        ? 'Installing Oklab Pack...'
                        : packStatus?.full_pack_installed
                          ? 'Re-Sync Full Pack (3,000+)'
                          : 'Install Full Icon Pack (3,000+)'}
                    </button>
                    {packProgressMsg && (
                      <div data-testid="icon-pack-progress" className="text-[10px] font-medium text-[#1A73E8]">
                        {packProgressMsg}
                      </div>
                    )}
                  </div>
                </div>
              )}

              {leftTab === 'brushes' && (
                <div className="space-y-3">
                  <div>
                    <div className="text-[11px] font-semibold text-[#111827]">
                      Biological Brushes
                    </div>
                    <p className="text-[10px] text-[#64748B]">
                      Click a brush and draw freehand on the canvas to fit smooth Bezier structures.
                    </p>
                  </div>

                  <div className="space-y-2">
                    {(
                      [
                        ['draw_membrane', 'brush-card-membrane', 'membrane', 'Phospholipid Bilayer', 'Dual-leaflet membrane with Bezier handles'],
                        ['draw_dna', 'tool-draw_dna', 'dna', 'DNA Double Helix', 'Antiparallel strands with base-pair rungs'],
                        ['draw_rna', 'tool-draw_rna', 'rna', 'RNA / Polypeptide', 'Color-coded monomer bead chain'],
                        ['draw_vessel', 'tool-draw_vessel', 'vessel', 'Blood Vessel', 'Endothelial lumen with erythrocytes'],
                        ['draw_cells', 'tool-draw_cells', 'cells', 'Epithelial Cell Layer', 'Polarized monolayer with nuclei'],
                      ] as const
                    ).map(([brushTool, testId, preview, title, subtitle]) => (
                      <button
                        key={brushTool}
                        type="button"
                        data-testid={testId}
                        onClick={() => setTool(brushTool)}
                        className={`flex w-full items-center gap-2.5 rounded-xl border p-2 text-left transition ${
                          tool === brushTool
                            ? 'border-[#1A73E8] bg-[#E8F1FD]/60 shadow-xs'
                            : 'border-[#E2E7EF] bg-white hover:border-[#CBD5E1] hover:bg-[#FAFBFD]'
                        }`}
                      >
                        <div className="rounded-lg border border-[#E2E7EF] bg-white p-1">
                          <BrushPreviewSvg kind={preview} />
                        </div>
                        <div className="min-w-0 flex-1">
                          <div className="truncate font-semibold text-[#111827]">{title}</div>
                          <div className="truncate text-[10px] text-[#64748B]">{subtitle}</div>
                        </div>
                      </button>
                    ))}
                  </div>

                  {doc && (
                    <div className="space-y-2">
                      <button
                        type="button"
                        data-testid="btn-add-vesicle"
                        onClick={() => {
                          const id = nextId('vesicle');
                          const board = activeBoard ?? doc.artboards[0];
                          execute(
                            {
                              command: 'add_closed_vesicle',
                              artboard_id: board?.id ?? 'board_1',
                              id,
                              center: {
                                x: (board?.width_mm ?? 180) * 0.52,
                                y: (board?.height_mm ?? 120) * 0.54,
                              },
                              rx_mm: 24,
                              ry_mm: 18,
                              style: null,
                            },
                            `Added closed bilayer vesicle / cell (${id})`
                          );
                          setSelectedIds([id]);
                        }}
                        className="w-full rounded-lg border border-[#1A73E8]/35 bg-[#E8F1FD] py-1.5 font-semibold text-[#1A73E8] transition hover:bg-[#D8E8FC]"
                      >
                        + Closed Vesicle / Cell / LNP
                      </button>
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
                        className="w-full rounded-lg border border-amber-300 bg-amber-50 py-1.5 font-medium text-amber-800 transition hover:bg-amber-100"
                      >
                        Explode Active Bilayer
                      </button>
                    </div>
                  )}

                  <div className="rounded-xl border border-[#E2E7EF] bg-[#FAFBFD] p-2.5 text-[10px] leading-relaxed text-[#64748B]">
                    Drag empty canvas to marquee select · Drag nodes for magnetic snap guides (Alt bypasses) · Ctrl+G / Ctrl+Shift+G group · Double-click text/table/3D/plot to edit · Arrows nudge
                  </div>
                </div>
              )}

              {leftTab === 'templates' && (
                <div className="space-y-4">
                  <div className="space-y-2">
                    <div className="flex items-center justify-between">
                      <span className="text-[11px] font-semibold text-[#111827]">
                        Wet-Lab Templates ({templates.length})
                      </span>
                    </div>
                    <input
                      type="search"
                      data-testid="template-search"
                      value={templateQuery}
                      onChange={(e) => setTemplateQuery(e.target.value)}
                      placeholder="Filter templates (CRISPR, ELISA, synapse...)"
                      className="w-full rounded-lg border border-[#D8E0EA] bg-[#FAFBFD] px-3 py-1.5 text-[#111827] placeholder-[#94A3B8] outline-none focus:border-[#1A73E8] focus:bg-white"
                    />
                    <div className="flex flex-wrap gap-1">
                      {['All', ...Array.from(new Set(templates.map((t) => t.category)))].map(
                        (cat) => (
                          <button
                            key={cat}
                            type="button"
                            onClick={() => setTemplateCategory(cat)}
                            className={`rounded-full px-2 py-0.5 text-[10px] font-medium transition ${
                              templateCategory === cat
                                ? 'bg-[#1A73E8] text-white'
                                : 'bg-[#F1F5F9] text-[#475569] hover:bg-[#E2E8F0]'
                            }`}
                          >
                            {cat}
                          </button>
                        )
                      )}
                    </div>
                    <div className="grid grid-cols-2 gap-2">
                      {filteredTemplates.map((tpl) => {
                        const thumbSvg = templateThumbs[tpl.id];
                        return (
                          <button
                            key={tpl.id}
                            type="button"
                            data-testid={`tpl-${tpl.id}`}
                            title={tpl.description}
                            onClick={() => {
                              editorRef.current?.load_template(tpl.id);
                              setSelectedIds([]);
                              setStatusMessage(`Loaded template: ${tpl.name}`);
                              refreshView(tool, []);
                            }}
                            className="group flex flex-col overflow-hidden rounded-xl border border-[#E2E7EF] bg-white text-left transition hover:border-[#1A73E8] hover:shadow-sm"
                          >
                            <div className="flex aspect-[183/130] w-full items-center justify-center border-b border-[#EEF2F6] bg-[#FAFBFD] p-1">
                              {thumbSvg ? (
                                <img
                                  src={`data:image/svg+xml;charset=utf-8,${encodeURIComponent(thumbSvg)}`}
                                  alt={tpl.name}
                                  data-testid={`tpl-thumb-${tpl.id}`}
                                  loading="lazy"
                                  className="h-full w-full object-contain"
                                />
                              ) : (
                                <span className="text-[9px] text-[#94A3B8]">Preview...</span>
                              )}
                            </div>
                            <div className="space-y-0.5 p-1.5">
                              <div className="line-clamp-2 text-[10px] font-semibold leading-tight text-[#111827] group-hover:text-[#1A73E8]">
                                {tpl.name}
                              </div>
                              <span className="inline-block rounded-full bg-[#E8F1FD] px-1.5 py-0.5 text-[8px] font-medium text-[#1A73E8]">
                                {tpl.category}
                              </span>
                            </div>
                          </button>
                        );
                      })}
                    </div>
                  </div>

                  <div className="space-y-2 border-t border-[#E2E7EF] pt-3">
                    <div className="flex items-center justify-between">
                      <span className="text-[11px] font-semibold text-[#111827]">
                        Brand Kits
                      </span>
                      <button
                        type="button"
                        data-testid="btn-toggle-brand-editor"
                        onClick={() => setBrandEditorOpen((v) => !v)}
                        className="rounded-lg border border-[#1A73E8]/30 bg-[#E8F1FD] px-2 py-0.5 text-[10px] font-medium text-[#1A73E8] hover:bg-[#D8E8FC]"
                      >
                        {brandEditorOpen ? 'Hide Editor' : '+ Custom Kit'}
                      </button>
                    </div>
                    {brandEditorOpen && (
                      <div className="space-y-2 rounded-xl border border-[#E2E7EF] bg-[#FAFBFD] p-2.5">
                        <input
                          type="text"
                          value={customBrandKit.name}
                          onChange={(e) =>
                            setCustomBrandKit({ ...customBrandKit, name: e.target.value })
                          }
                          className="w-full rounded-lg border border-[#D8E0EA] bg-white px-2 py-1 text-[#111827]"
                        />
                        <div className="grid grid-cols-2 gap-1.5 text-[10px]">
                          {(
                            [
                              ['Primary', 'primary_color'],
                              ['Secondary', 'secondary_color'],
                              ['Accent', 'accent_color'],
                              ['Stroke', 'stroke_color'],
                            ] as const
                          ).map(([lbl, key]) => (
                            <label
                              key={key}
                              className="flex items-center justify-between rounded-lg border border-[#E2E7EF] bg-white px-2 py-1 text-[#334155]"
                            >
                              <span>{lbl}</span>
                              <input
                                type="color"
                                value={customBrandKit[key]}
                                onChange={(e) =>
                                  setCustomBrandKit({ ...customBrandKit, [key]: e.target.value })
                                }
                              />
                            </label>
                          ))}
                        </div>
                        <div className="flex gap-1.5">
                          <button
                            type="button"
                            onClick={() => {
                              editorRef.current?.apply_brand_kit(customBrandKit);
                              setStatusMessage(`Applied Brand Kit: ${customBrandKit.name}`);
                              refreshView();
                            }}
                            className="flex-1 rounded-lg bg-[#1A73E8] py-1 font-semibold text-white hover:bg-[#155EC0]"
                          >
                            Apply
                          </button>
                          <button
                            type="button"
                            onClick={() =>
                              downloadFile(
                                `${customBrandKit.name.toLowerCase().replace(/\s+/g, '_')}.biofig-theme.json`,
                                JSON.stringify(customBrandKit, null, 2),
                                'application/json'
                              )
                            }
                            className="rounded-lg border border-[#E2E7EF] bg-white px-2 py-1 text-[#334155] hover:bg-[#F7F8FA]"
                          >
                            Export
                          </button>
                          <label className="cursor-pointer rounded-lg border border-[#E2E7EF] bg-white px-2 py-1 text-[#334155] hover:bg-[#F7F8FA]">
                            Import
                            <input
                              type="file"
                              accept=".json"
                              onChange={handleImportBrandKit}
                              className="hidden"
                            />
                          </label>
                        </div>
                      </div>
                    )}
                    {brandKits.map((kit) => (
                      <button
                        key={kit.name}
                        type="button"
                        onClick={() => {
                          editorRef.current?.apply_brand_kit(kit);
                          setStatusMessage(`Applied Brand Kit: ${kit.name}`);
                          refreshView();
                        }}
                        className="flex w-full items-center justify-between rounded-xl border border-[#E2E7EF] bg-white px-2.5 py-2 transition hover:border-[#1A73E8]"
                      >
                        <span className="font-medium text-[#111827]">{kit.name}</span>
                        <span className="flex gap-1">
                          {[kit.primary_color, kit.secondary_color, kit.accent_color].map((hex) => (
                            <span
                              key={hex}
                              className="h-3.5 w-3.5 rounded-full border border-black/15"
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
                <div className="space-y-2">
                  <div className="text-[11px] font-semibold text-[#111827]">
                    Scientific Symbols
                  </div>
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
                        className="rounded-xl border border-[#E2E7EF] bg-[#FAFBFD] py-2 text-base font-semibold text-[#111827] transition hover:border-[#1A73E8] hover:bg-white"
                      >
                        {glyph}
                      </button>
                    ))}
                  </div>
                </div>
              )}
            </div>
          </aside>
        )}

        <main
          className="relative flex flex-1 flex-col overflow-hidden bg-[#ECEFF4]"
          onDragOver={(e) => {
            e.preventDefault();
            if (!isDragOverCanvas) {
              setIsDragOverCanvas(true);
            }
          }}
          onDragLeave={(e) => {
            if (e.currentTarget === e.target) {
              setIsDragOverCanvas(false);
            }
          }}
          onDrop={(e) => {
            e.preventDefault();
            setIsDragOverCanvas(false);
            const canvas = canvasRef.current;
            if (!canvas || !doc) {
              return;
            }
            const rect = canvas.getBoundingClientRect();
            const dropPt = clientToArtboardMm(
              e.clientX,
              e.clientY,
              rect,
              doc,
              activeArtboardId,
              zoom,
              panMmRef.current
            );
            if (e.dataTransfer.files && e.dataTransfer.files.length > 0) {
              void handleDroppedFiles(e.dataTransfer.files, dropPt);
            }
          }}
        >
          <div className="relative flex-1 overflow-hidden">
            {recoveryJson && (
              <div
                data-testid="autosave-recovery-banner"
                className="absolute left-7 right-3 top-7 z-40 flex items-center justify-between rounded-xl border border-amber-300 bg-white/95 px-3.5 py-2 text-xs text-amber-900 shadow-lg backdrop-blur-xs"
              >
                <span className="font-medium">Unsaved local draft detected from your previous session.</span>
                <div className="flex gap-1.5">
                  <button
                    type="button"
                    onClick={() => {
                      try {
                        editorRef.current?.load_json(recoveryJson);
                        setStatusMessage('Restored auto-saved .biofig draft');
                        refreshView();
                      } catch {
                        void 0;
                      }
                      setRecoveryJson(null);
                    }}
                    className="rounded-lg bg-[#1A73E8] px-2.5 py-1 font-semibold text-white hover:bg-[#155EC0]"
                  >
                    Restore Draft
                  </button>
                  <button
                    type="button"
                    onClick={() => {
                      window.localStorage.removeItem('sciplate_autosave_v2');
                      setRecoveryJson(null);
                    }}
                    className="rounded-lg border border-[#E2E7EF] bg-white px-2.5 py-1 text-[#475569] hover:bg-[#F7F8FA]"
                  >
                    Dismiss
                  </button>
                </div>
              </div>
            )}

            {isDragOverCanvas && (
              <div
                data-testid="canvas-drop-overlay"
                className="pointer-events-none absolute inset-5 z-40 flex items-center justify-center rounded-2xl border-2 border-dashed border-[#1A73E8] bg-[#E8F1FD]/85 text-sm font-semibold text-[#1A73E8] backdrop-blur-xs"
              >
                Drop .biofig, .svg, .png/.jpg micrograph, .pdb/.cif/.sdf, or .csv/.xlsx/.pzfx/.prism onto canvas
              </div>
            )}

            <canvas
              ref={canvasRef}
              data-testid="studio-canvas"
              onPointerDown={handlePointerDown}
              onPointerMove={handlePointerMove}
              onPointerUp={handlePointerUp}
              onPointerCancel={handlePointerUp}
              onDoubleClick={handleCanvasDoubleClick}
              onWheel={handleWheel}
              className="h-full w-full touch-none"
            />

            {tool === 'select' &&
              selectionAnchorPx &&
              selectedNode &&
              !inlineTextEdit &&
              !inlineTableEdit && (
              <div
                data-testid="floating-selection-bar"
                style={{
                  left: `${selectionAnchorPx.left}px`,
                  top: `${selectionAnchorPx.top}px`,
                }}
                className="absolute z-20 flex -translate-x-1/2 items-center gap-1 rounded-full border border-[#E2E7EF] bg-white/95 px-2 py-1 text-[10px] shadow-lg backdrop-blur-xs"
              >
                {(selectedNode.node_type === 'shape' ||
                  selectedNode.node_type === 'protein' ||
                  selectedNode.node_type === 'vector_path' ||
                  selectedNode.node_type === 'rich_text' ||
                  selectedNode.node_type === 'curved_text') && (
                  <>
                    {['#2A9D8F', '#457B9D', '#E76F51', '#E9C46A', '#1D3557'].map((hex) => (
                      <button
                        key={hex}
                        type="button"
                        title={`Recolor ${hex}`}
                        onClick={() => applyQuickColor(hex)}
                        className="h-4 w-4 rounded-full border border-black/15 transition hover:scale-110"
                        style={{ backgroundColor: hex }}
                      />
                    ))}
                    <div className="mx-0.5 h-3.5 w-px bg-[#E2E7EF]" />
                  </>
                )}
                <button
                  type="button"
                  data-testid="btn-float-duplicate"
                  onClick={() =>
                    execute(
                      {
                        command: 'duplicate_nodes',
                        artboard_id: activeArtboardId,
                        node_ids: selectedIds,
                        offset_x_mm: 8,
                        offset_y_mm: 8,
                      },
                      `Duplicated ${selectedIds.length} node(s)`
                    )
                  }
                  className="rounded-md px-1.5 py-0.5 font-medium text-[#334155] hover:bg-[#F1F5F9]"
                >
                  Duplicate
                </button>
                {selectedIds.length === 1 && (
                  <button
                    type="button"
                    data-testid="btn-float-front"
                    onClick={() =>
                      execute(
                        {
                          command: 'reorder_node_z',
                          artboard_id: activeArtboardId,
                          node_id: selectedNode.id,
                          direction: 'bring_to_front',
                        },
                        `Brought ${selectedNode.id} to front`
                      )
                    }
                    className="rounded-md px-1.5 py-0.5 font-medium text-[#334155] hover:bg-[#F1F5F9]"
                  >
                    Front
                  </button>
                )}
                {selectedIds.length >= 2 && (
                  <button
                    type="button"
                    onClick={() =>
                      execute(
                        { command: 'group_nodes', name: null, node_ids: selectedIds },
                        `Grouped ${selectedIds.length} node(s)`
                      )
                    }
                    className="rounded-md px-1.5 py-0.5 font-semibold text-[#1A73E8] hover:bg-[#E8F1FD]"
                  >
                    Group
                  </button>
                )}
                <button
                  type="button"
                  data-testid="btn-float-delete"
                  onClick={() => {
                    execute(
                      { command: 'remove_nodes', node_ids: selectedIds },
                      `Deleted ${selectedIds.length} node(s)`
                    );
                    setSelectedIds([]);
                  }}
                  className="rounded-md px-1.5 py-0.5 font-medium text-[#D93025] hover:bg-rose-50"
                >
                  Delete
                </button>
              </div>
            )}

            <div className="absolute bottom-3 right-3 z-20 flex items-center gap-1.5 rounded-full border border-[#E2E7EF] bg-white/95 px-2.5 py-1 text-[11px] text-[#334155] shadow-md backdrop-blur-xs">
              <button
                type="button"
                title="Zoom Out"
                onClick={() => {
                  const next = Math.max(0.6, +(zoom - 0.15).toFixed(2));
                  setZoom(next);
                  refreshView(tool, selectedIds, next);
                }}
                className="flex h-6 w-6 items-center justify-center rounded-full font-semibold hover:bg-[#F1F5F9]"
              >
                −
              </button>
              <span className="w-10 text-center font-mono font-medium text-[#111827]">
                {Math.round(zoom * 100)}%
              </span>
              <button
                type="button"
                title="Zoom In"
                onClick={() => {
                  const next = Math.min(4.0, +(zoom + 0.15).toFixed(2));
                  setZoom(next);
                  refreshView(tool, selectedIds, next);
                }}
                className="flex h-6 w-6 items-center justify-center rounded-full font-semibold hover:bg-[#F1F5F9]"
              >
                +
              </button>
              <div className="h-3.5 w-px bg-[#E2E7EF]" />
              <button
                type="button"
                onClick={resetViewport}
                title="Reset Zoom & Pan (0)"
                className="rounded-full px-2 py-0.5 text-[10px] font-medium text-[#475569] hover:bg-[#F1F5F9]"
              >
                {panMm.x !== 0 || panMm.y !== 0 ? 'Reset Pan' : '1:1'}
              </button>
              <div className="h-3.5 w-px bg-[#E2E7EF]" />
              <label className="flex cursor-pointer items-center gap-1 text-[10px] text-[#475569]">
                <input
                  type="checkbox"
                  checked={showHandles}
                  onChange={(e) => setShowHandles(e.target.checked)}
                  className="accent-[#1A73E8]"
                />
                <span>Handles</span>
              </label>
              <div className="h-3.5 w-px bg-[#E2E7EF]" />
              <span className="font-mono text-[10px] text-[#64748B]">
                WASM {wasmMs.toFixed(2)} ms
              </span>
            </div>

            {inlineTextEdit && (
              <div
                style={{
                  left: `${inlineTextEdit.leftPx}px`,
                  top: `${Math.max(24, inlineTextEdit.topPx - 42)}px`,
                }}
                className="absolute z-30 flex flex-col gap-1.5 rounded-xl border border-[#1A73E8] bg-white p-2 shadow-xl"
              >
                <div className="flex items-center gap-1 text-[11px]">
                  <button
                    type="button"
                    data-testid="fmt-bold"
                    onMouseDown={(e) => {
                      e.preventDefault();
                      applyInlineSpanFormat('bold');
                    }}
                    className="rounded-md border border-[#E2E7EF] bg-[#FAFBFD] px-2 py-0.5 font-bold text-[#111827] hover:bg-[#E8F1FD]"
                  >
                    B
                  </button>
                  <button
                    type="button"
                    data-testid="fmt-italic"
                    onMouseDown={(e) => {
                      e.preventDefault();
                      applyInlineSpanFormat('italic');
                    }}
                    className="rounded-md border border-[#E2E7EF] bg-[#FAFBFD] px-2 py-0.5 italic text-[#111827] hover:bg-[#E8F1FD]"
                  >
                    I
                  </button>
                  <button
                    type="button"
                    data-testid="fmt-sub"
                    onMouseDown={(e) => {
                      e.preventDefault();
                      applyInlineSpanFormat('subscript');
                    }}
                    className="rounded-md border border-[#E2E7EF] bg-[#FAFBFD] px-2 py-0.5 text-[#111827] hover:bg-[#E8F1FD]"
                  >
                    x<sub>2</sub>
                  </button>
                  <button
                    type="button"
                    data-testid="fmt-sup"
                    onMouseDown={(e) => {
                      e.preventDefault();
                      applyInlineSpanFormat('superscript');
                    }}
                    className="rounded-md border border-[#E2E7EF] bg-[#FAFBFD] px-2 py-0.5 text-[#111827] hover:bg-[#E8F1FD]"
                  >
                    x<sup>2</sup>
                  </button>
                  <button
                    type="button"
                    data-testid="fmt-done"
                    onMouseDown={(e) => {
                      e.preventDefault();
                      commitInlineTextEdit();
                    }}
                    className="ml-auto rounded-md bg-[#1A73E8] px-2.5 py-0.5 font-semibold text-white hover:bg-[#155EC0]"
                  >
                    Apply
                  </button>
                </div>
                <input
                  ref={inlineTextInputRef}
                  type="text"
                  autoFocus
                  data-testid="inline-text-editor"
                  value={inlineTextEdit.spans.map((s) => s.text).join('')}
                  onChange={(e) =>
                    setInlineTextEdit({
                      ...inlineTextEdit,
                      spans: applyTextChangeToSpans(inlineTextEdit.spans, e.target.value),
                    })
                  }
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') {
                      e.preventDefault();
                      commitInlineTextEdit();
                    } else if (e.key === 'Escape') {
                      e.preventDefault();
                      setInlineTextEdit(null);
                    }
                  }}
                  style={{ fontSize: `${inlineTextEdit.fontSizePx}px` }}
                  className="min-w-[220px] rounded-lg border border-[#D8E0EA] bg-white px-2 py-1 font-sans text-[#111827] outline-none focus:border-[#1A73E8]"
                />
                <div className="rounded-md bg-[#FAFBFD] px-2 py-0.5 text-[11px] text-[#334155]">
                  {inlineTextEdit.spans.map((span, idx) => {
                    const content =
                      span.script === 'superscript' ? (
                        <sup>{span.text}</sup>
                      ) : span.script === 'subscript' ? (
                        <sub>{span.text}</sub>
                      ) : (
                        span.text
                      );
                    return (
                      <span
                        key={idx}
                        style={{
                          fontWeight: span.bold ? 700 : 400,
                          fontStyle: span.italic ? 'italic' : 'normal',
                        }}
                      >
                        {content}
                      </span>
                    );
                  })}
                </div>
              </div>
            )}

            {inlineTableEdit && (
              <input
                type="text"
                autoFocus
                data-testid="inline-table-cell-editor"
                value={inlineTableEdit.text}
                onChange={(e) =>
                  setInlineTableEdit({ ...inlineTableEdit, text: e.target.value })
                }
                onBlur={() => commitInlineTableEdit(false)}
                onKeyDown={(e) => {
                  if (e.key === 'Enter') {
                    e.preventDefault();
                    commitInlineTableEdit(false);
                  } else if (e.key === 'Tab') {
                    e.preventDefault();
                    commitInlineTableEdit(true);
                  } else if (e.key === 'Escape') {
                    e.preventDefault();
                    setInlineTableEdit(null);
                  }
                }}
                style={{
                  left: `${inlineTableEdit.leftPx}px`,
                  top: `${inlineTableEdit.topPx}px`,
                  width: `${inlineTableEdit.widthPx}px`,
                  height: `${inlineTableEdit.heightPx}px`,
                  fontSize: `${inlineTableEdit.fontSizePx}px`,
                }}
                className="absolute z-30 rounded border-2 border-[#1A73E8] bg-white px-1.5 font-sans text-[#111827] shadow-lg outline-none"
              />
            )}

            {!ready && (
              <div className="absolute inset-0 flex items-center justify-center bg-white/85 text-sm font-medium text-[#475569]">
                Initializing SciPlate WASM kernel...
              </div>
            )}
          </div>

          {doc && doc.document_mode === 'slides' && (
            <div className="flex flex-col gap-2 border-t border-[#E2E7EF] bg-white px-3.5 py-2.5 text-xs">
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
                    className={`shrink-0 rounded-lg border px-3 py-1.5 font-medium transition ${
                      board.id === activeArtboardId
                        ? 'border-[#1A73E8] bg-[#E8F1FD] text-[#1A73E8]'
                        : 'border-[#E2E7EF] bg-[#FAFBFD] text-[#475569] hover:bg-[#F1F5F9]'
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
                  className="shrink-0 rounded-lg border border-[#1A73E8]/35 bg-[#E8F1FD] px-2.5 py-1.5 font-semibold text-[#1A73E8] hover:bg-[#D8E8FC]"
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
                    className="shrink-0 rounded-lg border border-rose-200 bg-rose-50 px-2.5 py-1.5 font-medium text-[#D93025] hover:bg-rose-100"
                  >
                    Delete Slide
                  </button>
                )}
              </div>

              {activeBoard && (
                <div className="flex items-center gap-2">
                  <span className="shrink-0 font-semibold text-[#64748B]">Speaker Notes:</span>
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
                    className="flex-1 rounded-lg border border-[#D8E0EA] bg-[#FAFBFD] px-2.5 py-1 text-[#111827] outline-none focus:border-[#1A73E8] focus:bg-white"
                  />
                </div>
              )}
            </div>
          )}
        </main>

        <aside className="flex w-72 shrink-0 flex-col border-l border-[#E2E7EF] bg-white text-xs">
          <div className="grid grid-cols-3 border-b border-[#E2E7EF] bg-[#FAFBFD]">
            <button
              type="button"
              onClick={() => setRightTab('inspector')}
              className={`py-2.5 text-[10px] font-semibold transition ${
                rightTab === 'inspector'
                  ? 'border-b-2 border-[#1A73E8] bg-white text-[#1A73E8]'
                  : 'text-[#64748B] hover:text-[#111827]'
              }`}
            >
              Inspector &amp; Layers
            </button>
            <button
              type="button"
              onClick={() => setRightTab('preflight')}
              className={`py-2.5 text-[10px] font-semibold transition ${
                rightTab === 'preflight'
                  ? 'border-b-2 border-[#1A73E8] bg-white text-[#1A73E8]'
                  : 'text-[#64748B] hover:text-[#111827]'
              }`}
            >
              Preflight &amp; Credits
            </button>
            <button
              type="button"
              data-testid="tab-review-panel"
              onClick={() => {
                setRightTab('review');
                setReviewMode(true);
              }}
              className={`py-2.5 text-[10px] font-semibold transition ${
                rightTab === 'review'
                  ? 'border-b-2 border-[#1A73E8] bg-white text-[#1A73E8]'
                  : 'text-[#64748B] hover:text-[#111827]'
              }`}
            >
              Review ({(doc?.review_comments ?? []).length})
            </button>
          </div>

          <div className="flex-1 overflow-y-auto p-3">
            {rightTab === 'inspector' && doc && (
              <div className="space-y-4">
                {selectedNode ? (
                  <div className="space-y-3 rounded-xl border border-[#E2E7EF] bg-[#FAFBFD] p-3">
                    <div className="flex items-center justify-between gap-2">
                      <span className="truncate font-semibold text-[#111827]">
                        {selectedIds.length > 1
                          ? `${selectedIds.length} nodes selected`
                          : selectedNode.id}
                      </span>
                      <div className="flex shrink-0 items-center gap-1">
                        <button
                          type="button"
                          data-testid="btn-save-lab-icon"
                          title="Bake selection into reusable Lab Icon (CC0-1.0)"
                          onClick={handleSaveSelectionAsLabIcon}
                          className="rounded-md border border-[#1A73E8]/35 bg-[#E8F1FD] px-2 py-0.5 text-[10px] font-semibold text-[#1A73E8] hover:bg-[#D8E8FC]"
                        >
                          Save Icon
                        </button>
                        <button
                          type="button"
                          onClick={() => {
                            execute(
                              { command: 'remove_nodes', node_ids: selectedIds },
                              `Removed ${selectedIds.join(', ')}`
                            );
                            setSelectedIds([]);
                          }}
                          className="rounded-md border border-rose-200 bg-rose-50 px-2 py-0.5 text-[10px] font-medium text-[#D93025] hover:bg-rose-100"
                        >
                          Delete
                        </button>
                      </div>
                    </div>

                    {selectedIds.length >= 2 && (
                      <div className="space-y-2 border-t border-[#E2E7EF] pt-2.5">
                        <div className="flex gap-1.5">
                          <button
                            type="button"
                            data-testid="btn-group"
                            onClick={() =>
                              execute(
                                { command: 'group_nodes', name: null, node_ids: selectedIds },
                                `Grouped ${selectedIds.length} node(s)`
                              )
                            }
                            className="flex-1 rounded-lg border border-[#1A73E8]/35 bg-[#E8F1FD] py-1 text-[10px] font-semibold text-[#1A73E8] hover:bg-[#D8E8FC]"
                          >
                            Group (Ctrl+G)
                          </button>
                          {findGroupForSelection(doc, selectedIds) && (
                            <button
                              type="button"
                              data-testid="btn-ungroup"
                              onClick={() => {
                                const grp = findGroupForSelection(doc, selectedIds);
                                if (grp) {
                                  execute(
                                    { command: 'ungroup_nodes', group_id: grp.id },
                                    `Ungrouped ${grp.name}`
                                  );
                                }
                              }}
                              className="flex-1 rounded-lg border border-amber-300 bg-amber-50 py-1 text-[10px] font-semibold text-amber-800 hover:bg-amber-100"
                            >
                              Ungroup (Shift+Ctrl+G)
                            </button>
                          )}
                        </div>
                        <div className="text-[10px] font-semibold uppercase tracking-wider text-[#64748B]">
                          Align &amp; Distribute
                        </div>
                        <div className="grid grid-cols-3 gap-1">
                          {(
                            [
                              ['left', 'Left'],
                              ['center_x', 'Center H'],
                              ['right', 'Right'],
                              ['top', 'Top'],
                              ['center_y', 'Middle V'],
                              ['bottom', 'Bottom'],
                            ] as const
                          ).map(([alignment, label]) => (
                            <button
                              key={alignment}
                              type="button"
                              onClick={() =>
                                execute(
                                  { command: 'align_nodes', node_ids: selectedIds, alignment },
                                  `Aligned selection (${label})`
                                )
                              }
                              className="rounded-md border border-[#E2E7EF] bg-white py-1 text-[10px] font-medium text-[#334155] hover:border-[#1A73E8] hover:text-[#1A73E8]"
                            >
                              {label}
                            </button>
                          ))}
                        </div>
                      </div>
                    )}

                    {selectedIds.length === 1 && (
                      <div className="flex gap-1.5 border-t border-[#E2E7EF] pt-2.5">
                        <button
                          type="button"
                          onClick={() =>
                            execute(
                              {
                                command: 'reorder_node_z',
                                artboard_id: activeArtboardId,
                                node_id: selectedNode.id,
                                direction: 'bring_to_front',
                              },
                              `Brought ${selectedNode.id} to front`
                            )
                          }
                          className="flex-1 rounded-md border border-[#E2E7EF] bg-white py-1 text-[10px] font-medium text-[#334155] hover:bg-[#F7F8FA]"
                        >
                          Bring Front
                        </button>
                        <button
                          type="button"
                          onClick={() =>
                            execute(
                              {
                                command: 'reorder_node_z',
                                artboard_id: activeArtboardId,
                                node_id: selectedNode.id,
                                direction: 'send_to_back',
                              },
                              `Sent ${selectedNode.id} to back`
                            )
                          }
                          className="flex-1 rounded-md border border-[#E2E7EF] bg-white py-1 text-[10px] font-medium text-[#334155] hover:bg-[#F7F8FA]"
                        >
                          Send Back
                        </button>
                        <button
                          type="button"
                          onClick={() =>
                            execute(
                              {
                                command: 'duplicate_nodes',
                                artboard_id: activeArtboardId,
                                node_ids: [selectedNode.id],
                                offset_x_mm: 8,
                                offset_y_mm: 8,
                              },
                              `Duplicated ${selectedNode.id}`
                            )
                          }
                          className="flex-1 rounded-md border border-[#E2E7EF] bg-white py-1 text-[10px] font-medium text-[#334155] hover:bg-[#F7F8FA]"
                        >
                          Duplicate
                        </button>
                      </div>
                    )}

                    {selectedNode.node_type === 'protein' && (
                      <div className="space-y-2 border-t border-[#E2E7EF] pt-2.5 text-[11px]">
                        <div className="font-semibold text-[#334155]">
                          Biological State ({selectedNode.kind.replace(/_/g, ' ')})
                        </div>
                        <div className="grid grid-cols-2 gap-1.5">
                          {(selectedNode.kind === 'ion_channel'
                            ? ([
                                ['channel_open', 'Open (Flux)'],
                                ['channel_closed', 'Closed Gate'],
                                ['channel_blocked', 'Blocked'],
                                ['inactive', 'Resting'],
                              ] as Array<[ProteinState, string]>)
                            : ([
                                ['inactive', 'Inactive'],
                                ['ligand_bound', 'Ligand-Bound'],
                                ['phosphorylated', 'Phospho (P)'],
                                ['dimerized', 'Dimerized'],
                              ] as Array<[ProteinState, string]>)
                          ).map(([st, label]) => {
                            const current = selectedNode.state ?? 'inactive';
                            return (
                              <button
                                key={st}
                                type="button"
                                data-testid={`protein-state-${st}`}
                                onClick={() =>
                                  execute(
                                    {
                                      command: 'replace_node',
                                      node: { ...selectedNode, state: st },
                                    },
                                    `Set ${selectedNode.id} state to ${label}`
                                  )
                                }
                                className={`rounded-lg border px-2 py-1 text-[10px] font-medium transition ${
                                  current === st
                                    ? 'border-[#1A73E8] bg-[#E8F1FD] text-[#1A73E8]'
                                    : 'border-[#E2E7EF] bg-white text-[#475569] hover:bg-[#F7F8FA]'
                                }`}
                              >
                                {label}
                              </button>
                            );
                          })}
                        </div>
                      </div>
                    )}

                    {selectedNode.node_type === 'parametric_brush' &&
                      selectedNode.kind === 'dna_double_helix' && (
                        <div className="space-y-2 border-t border-[#E2E7EF] pt-2.5 text-[11px]">
                          <div className="font-semibold text-[#334155]">
                            Nucleic Acid Controls
                          </div>
                          <label className="flex items-center justify-between rounded-lg border border-[#E2E7EF] bg-white px-2 py-1 text-[#334155]">
                            <span>Single-Stranded (ssDNA)</span>
                            <input
                              type="checkbox"
                              data-testid="toggle-dna-ss"
                              checked={Boolean(selectedNode.style.single_stranded)}
                              onChange={(e) =>
                                execute(
                                  {
                                    command: 'replace_node',
                                    node: {
                                      ...selectedNode,
                                      style: {
                                        ...selectedNode.style,
                                        single_stranded: e.target.checked,
                                      },
                                    },
                                  },
                                  e.target.checked
                                    ? 'Switched helix to single-stranded'
                                    : 'Switched helix to double-stranded'
                                )
                              }
                            />
                          </label>
                          <label className="flex items-center justify-between rounded-lg border border-[#E2E7EF] bg-white px-2 py-1 text-[#334155]">
                            <span>Show 5&apos; / 3&apos; Polarity</span>
                            <input
                              type="checkbox"
                              data-testid="toggle-dna-polarity"
                              checked={Boolean(selectedNode.style.show_polarity_labels)}
                              onChange={(e) =>
                                execute(
                                  {
                                    command: 'replace_node',
                                    node: {
                                      ...selectedNode,
                                      style: {
                                        ...selectedNode.style,
                                        show_polarity_labels: e.target.checked,
                                      },
                                    },
                                  },
                                  'Toggled DNA 5\'/3\' polarity markers'
                                )
                              }
                            />
                          </label>
                          <label className="flex items-center justify-between rounded-lg border border-[#E2E7EF] bg-white px-2 py-1 text-[#334155]">
                            <span>Cas9 Cleavage Site</span>
                            <input
                              type="checkbox"
                              data-testid="toggle-dna-cleavage"
                              checked={typeof selectedNode.style.cleavage_fraction === 'number'}
                              onChange={(e) =>
                                execute(
                                  {
                                    command: 'replace_node',
                                    node: {
                                      ...selectedNode,
                                      style: {
                                        ...selectedNode.style,
                                        cleavage_fraction: e.target.checked ? 0.5 : null,
                                      },
                                    },
                                  },
                                  e.target.checked
                                    ? 'Enabled CRISPR cleavage site marker'
                                    : 'Cleared CRISPR cleavage marker'
                                )
                              }
                            />
                          </label>
                        </div>
                      )}

                    {selectedNode.node_type === 'icon' && (
                      <div className="space-y-2 border-t border-[#E2E7EF] pt-2.5">
                        {selectedIconNamedGroups.length > 0 && (
                          <div className="space-y-1.5">
                            <div className="text-[11px] font-semibold text-[#334155]">
                              Named Sub-Parts ({selectedIconNamedGroups.length})
                            </div>
                            <div className="space-y-1">
                              {selectedIconNamedGroups.map((gid) => {
                                const spec = selectedNode.group_overrides[gid];
                                const isVisible = spec ? spec.visible : true;
                                return (
                                  <div
                                    key={gid}
                                    data-testid={`subpart-${gid}`}
                                    className="flex items-center justify-between gap-1.5 rounded-lg border border-[#E2E7EF] bg-white px-2 py-1"
                                  >
                                    <label className="flex min-w-0 flex-1 items-center gap-1.5 text-[10px] text-[#334155]">
                                      <input
                                        type="checkbox"
                                        checked={isVisible}
                                        onChange={(e) =>
                                          applyGroupPartOverride(
                                            selectedNode,
                                            gid,
                                            spec?.fill_color ?? null,
                                            e.target.checked
                                          )
                                        }
                                      />
                                      <span className="truncate">{gid}</span>
                                    </label>
                                    <input
                                      type="color"
                                      defaultValue={spec?.fill_color ?? '#2a9d8f'}
                                      onChange={(e) =>
                                        applyGroupPartOverride(
                                          selectedNode,
                                          gid,
                                          e.target.value,
                                          isVisible
                                        )
                                      }
                                      className="h-4 w-5 border-0 bg-transparent"
                                    />
                                  </div>
                                );
                              })}
                            </div>
                          </div>
                        )}
                        <div className="text-[11px] font-semibold text-[#334155]">
                          Sub-Icon Color-Role Isolation
                        </div>
                        <div className="grid grid-cols-3 gap-1.5">
                          {COLOR_ROLES.map((role) => (
                            <label
                              key={role}
                              className="flex items-center justify-between rounded-lg border border-[#E2E7EF] bg-white px-1.5 py-1 text-[#475569]"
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
                            className="flex-1 rounded-md border border-[#E2E7EF] bg-white py-1 text-[10px] font-medium text-[#334155] hover:bg-[#F7F8FA]"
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
                              className="flex-1 rounded-md border border-[#E2E7EF] bg-white py-1 text-[10px] font-medium text-[#334155] hover:bg-[#F7F8FA]"
                            >
                              Replace In-Place
                            </button>
                          )}
                        </div>
                        {doc.assets[selectedNode.asset_ref]?.origin === 'local_unverified' && (
                          <div className="space-y-1.5 rounded-lg border border-amber-300 bg-amber-50 p-2">
                            <div className="font-semibold text-amber-900">Unverified License Quarantine</div>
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
                                className="flex-1 rounded-md bg-emerald-600 py-1 text-[10px] font-semibold text-white hover:bg-emerald-700"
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
                                className="flex-1 rounded-md bg-[#1A73E8] py-1 text-[10px] font-semibold text-white hover:bg-[#155EC0]"
                              >
                                CC-BY-4.0
                              </button>
                            </div>
                          </div>
                        )}
                      </div>
                    )}

                    {selectedNode.node_type === 'plot' && (
                      <div className="space-y-2 border-t border-[#E2E7EF] pt-2.5">
                        <div className="text-[11px] font-semibold text-[#0F9D58]">
                          {selectedNode.summary_line}
                        </div>
                        <div className="text-[10px] text-[#64748B]">
                          Dataset: {selectedNode.dataset_ref} · Kind: {selectedNode.kind}
                        </div>
                        <button
                          type="button"
                          onClick={() => {
                            setEditingPlotNode(selectedNode);
                            setGraphModalOpen(true);
                          }}
                          className="w-full rounded-lg bg-[#1A73E8] py-1.5 font-semibold text-white hover:bg-[#155EC0]"
                        >
                          Edit Live Data &amp; Biostatistics
                        </button>
                      </div>
                    )}

                    {selectedNode.node_type === 'image' && (
                      <div className="space-y-2 border-t border-[#E2E7EF] pt-2.5 text-[11px]">
                        <div className="font-semibold text-[#111827]">
                          Micrograph / Gel Controls
                        </div>
                        <label className="block space-y-0.5 text-[#475569]">
                          <div className="flex justify-between">
                            <span>Brightness</span>
                            <span className="font-mono text-[#111827]">{Math.round(selectedNode.brightness * 100)}%</span>
                          </div>
                          <input
                            type="range"
                            min={0.4}
                            max={2.0}
                            step={0.05}
                            value={selectedNode.brightness}
                            onChange={(e) =>
                              execute({
                                command: 'replace_node',
                                node: { ...selectedNode, brightness: Number(e.target.value) },
                              })
                            }
                            className="w-full"
                          />
                        </label>
                        <label className="block space-y-0.5 text-[#475569]">
                          <div className="flex justify-between">
                            <span>Contrast</span>
                            <span className="font-mono text-[#111827]">{Math.round(selectedNode.contrast * 100)}%</span>
                          </div>
                          <input
                            type="range"
                            min={0.4}
                            max={2.2}
                            step={0.05}
                            value={selectedNode.contrast}
                            onChange={(e) =>
                              execute({
                                command: 'replace_node',
                                node: { ...selectedNode, contrast: Number(e.target.value) },
                              })
                            }
                            className="w-full"
                          />
                        </label>
                        <div className="grid grid-cols-2 gap-1.5 text-[#475569]">
                          {(
                            [
                              ['Crop L', 'left'],
                              ['Crop R', 'right'],
                              ['Crop T', 'top'],
                              ['Crop B', 'bottom'],
                            ] as const
                          ).map(([lbl, key]) => (
                            <label key={key} className="space-y-0.5">
                              <div className="flex justify-between text-[10px]">
                                <span>{lbl}</span>
                                <span>{Math.round(selectedNode.crop[key] * 100)}%</span>
                              </div>
                              <input
                                type="range"
                                min={0}
                                max={0.4}
                                step={0.02}
                                value={selectedNode.crop[key]}
                                onChange={(e) =>
                                  execute({
                                    command: 'replace_node',
                                    node: {
                                      ...selectedNode,
                                      crop: {
                                        ...selectedNode.crop,
                                        [key]: Number(e.target.value),
                                      },
                                    },
                                  })
                                }
                                className="w-full"
                              />
                            </label>
                          ))}
                        </div>
                        <div className="space-y-1.5 rounded-lg border border-[#E2E7EF] bg-white p-2">
                          <label className="flex items-center justify-between">
                            <span className="font-semibold text-[#111827]">Calibrated Scale Bar</span>
                            <input
                              type="checkbox"
                              checked={Boolean(selectedNode.scale_bar?.enabled)}
                              onChange={(e) =>
                                execute({
                                  command: 'replace_node',
                                  node: {
                                    ...selectedNode,
                                    scale_bar: {
                                      enabled: e.target.checked,
                                      label: selectedNode.scale_bar?.label ?? '50 µm',
                                      bar_width_fraction:
                                        selectedNode.scale_bar?.bar_width_fraction ?? 0.24,
                                      color: selectedNode.scale_bar?.color ?? '#FFFFFF',
                                      show_backdrop: selectedNode.scale_bar?.show_backdrop ?? true,
                                    },
                                  },
                                })
                              }
                            />
                          </label>
                          {selectedNode.scale_bar?.enabled && (
                            <div className="space-y-1">
                              <div className="flex gap-1">
                                <input
                                  type="text"
                                  data-testid="scale-bar-label-input"
                                  value={selectedNode.scale_bar.label}
                                  onChange={(e) =>
                                    execute({
                                      command: 'replace_node',
                                      node: {
                                        ...selectedNode,
                                        scale_bar: {
                                          ...selectedNode.scale_bar!,
                                          label: e.target.value,
                                        },
                                      },
                                    })
                                  }
                                  className="flex-1 rounded-md border border-[#D8E0EA] bg-white px-1.5 py-0.5 text-[#111827]"
                                />
                                <input
                                  type="color"
                                  value={selectedNode.scale_bar.color}
                                  onChange={(e) =>
                                    execute({
                                      command: 'replace_node',
                                      node: {
                                        ...selectedNode,
                                        scale_bar: {
                                          ...selectedNode.scale_bar!,
                                          color: e.target.value,
                                        },
                                      },
                                    })
                                  }
                                />
                              </div>
                              <input
                                type="range"
                                min={0.08}
                                max={0.5}
                                step={0.02}
                                value={selectedNode.scale_bar.bar_width_fraction}
                                onChange={(e) =>
                                  execute({
                                    command: 'replace_node',
                                    node: {
                                      ...selectedNode,
                                      scale_bar: {
                                        ...selectedNode.scale_bar!,
                                        bar_width_fraction: Number(e.target.value),
                                      },
                                    },
                                  })
                                }
                                className="w-full"
                              />
                            </div>
                          )}
                        </div>
                        <div className="space-y-1.5 rounded-lg border border-[#E2E7EF] bg-white p-2">
                          <label className="flex items-center justify-between">
                            <span className="font-semibold text-[#111827]">
                              Gel / Blot Lanes &amp; kDa Ladder
                            </span>
                            <input
                              type="checkbox"
                              data-testid="toggle-gel-annotator"
                              checked={Boolean(selectedNode.gel_annotation?.enabled)}
                              onChange={(e) =>
                                execute({
                                  command: 'replace_node',
                                  node: {
                                    ...selectedNode,
                                    gel_annotation: {
                                      enabled: e.target.checked,
                                      lanes: selectedNode.gel_annotation?.lanes ?? [
                                        'Ctrl',
                                        '1 µM',
                                        '10 µM',
                                        '100 µM',
                                      ],
                                      ladder_markers:
                                        selectedNode.gel_annotation?.ladder_markers ?? [
                                          { label: '130 kDa', y_fraction: 0.16 },
                                          { label: '70 kDa', y_fraction: 0.38 },
                                          { label: '55 kDa', y_fraction: 0.58 },
                                          { label: '35 kDa', y_fraction: 0.8 },
                                        ],
                                      label_color:
                                        selectedNode.gel_annotation?.label_color ?? '#0F172A',
                                    },
                                  },
                                })
                              }
                            />
                          </label>
                          {selectedNode.gel_annotation?.enabled && (
                            <div className="space-y-1">
                              <input
                                type="text"
                                data-testid="gel-lanes-input"
                                value={selectedNode.gel_annotation.lanes.join(', ')}
                                onChange={(e) =>
                                  execute({
                                    command: 'replace_node',
                                    node: {
                                      ...selectedNode,
                                      gel_annotation: {
                                        ...selectedNode.gel_annotation!,
                                        lanes: e.target.value
                                          .split(',')
                                          .map((s) => s.trim())
                                          .filter((s) => s.length > 0),
                                      },
                                    },
                                  })
                                }
                                placeholder="Lanes (comma separated)"
                                className="w-full rounded-md border border-[#D8E0EA] bg-white px-1.5 py-0.5 text-[#111827]"
                              />
                              <div className="flex gap-1">
                                <button
                                  type="button"
                                  onClick={() =>
                                    execute({
                                      command: 'replace_node',
                                      node: {
                                        ...selectedNode,
                                        gel_annotation: {
                                          ...selectedNode.gel_annotation!,
                                          ladder_markers: [
                                            { label: '250 kDa', y_fraction: 0.12 },
                                            { label: '130 kDa', y_fraction: 0.32 },
                                            { label: '70 kDa', y_fraction: 0.56 },
                                            { label: '35 kDa', y_fraction: 0.82 },
                                          ],
                                        },
                                      },
                                    })
                                  }
                                  className="flex-1 rounded-md border border-[#E2E7EF] bg-[#FAFBFD] py-0.5 text-[10px] hover:bg-[#F1F5F9]"
                                >
                                  High MW
                                </button>
                                <button
                                  type="button"
                                  onClick={() =>
                                    execute({
                                      command: 'replace_node',
                                      node: {
                                        ...selectedNode,
                                        gel_annotation: {
                                          ...selectedNode.gel_annotation!,
                                          ladder_markers: [
                                            { label: '70 kDa', y_fraction: 0.15 },
                                            { label: '42 kDa', y_fraction: 0.42 },
                                            { label: '25 kDa', y_fraction: 0.68 },
                                            { label: '15 kDa', y_fraction: 0.88 },
                                          ],
                                        },
                                      },
                                    })
                                  }
                                  className="flex-1 rounded-md border border-[#E2E7EF] bg-[#FAFBFD] py-0.5 text-[10px] hover:bg-[#F1F5F9]"
                                >
                                  Low MW
                                </button>
                              </div>
                            </div>
                          )}
                        </div>
                      </div>
                    )}

                    {selectedNode.node_type === 'vector_path' && (
                      <div className="space-y-2 border-t border-[#E2E7EF] pt-2.5 text-[11px]">
                        <div className="font-semibold text-[#111827]">Bezier Vector Path</div>
                        <div className="grid grid-cols-2 gap-1.5">
                          <label className="flex items-center justify-between rounded-lg border border-[#E2E7EF] bg-white px-2 py-1 text-[#334155]">
                            <span>Stroke</span>
                            <input
                              type="color"
                              value={selectedNode.stroke_color}
                              onChange={(e) =>
                                execute({
                                  command: 'replace_node',
                                  node: { ...selectedNode, stroke_color: e.target.value },
                                })
                              }
                            />
                          </label>
                          <label className="flex items-center justify-between rounded-lg border border-[#E2E7EF] bg-white px-2 py-1 text-[#334155]">
                            <span>Dashed</span>
                            <input
                              type="checkbox"
                              checked={selectedNode.dashed}
                              onChange={(e) =>
                                execute({
                                  command: 'replace_node',
                                  node: { ...selectedNode, dashed: e.target.checked },
                                })
                              }
                            />
                          </label>
                        </div>
                        <select
                          value={selectedNode.end_arrow}
                          onChange={(e) =>
                            execute({
                              command: 'replace_node',
                              node: { ...selectedNode, end_arrow: e.target.value },
                            })
                          }
                          className="w-full rounded-lg border border-[#D8E0EA] bg-white px-2 py-1 text-[#111827]"
                        >
                          <option value="activation_arrow">Arrowhead (→)</option>
                          <option value="inhibition_t_bar">Inhibition (⊣)</option>
                          <option value="none">No Arrowhead</option>
                        </select>
                      </div>
                    )}

                    {selectedNode.node_type === 'curved_text' && (
                      <div className="space-y-1.5 border-t border-[#E2E7EF] pt-2.5 text-[11px]">
                        <div className="font-semibold text-[#111827]">Curved Path Text</div>
                        <input
                          type="text"
                          data-testid="curved-text-input"
                          value={selectedNode.text}
                          onChange={(e) =>
                            execute({
                              command: 'replace_node',
                              node: { ...selectedNode, text: e.target.value },
                            })
                          }
                          className="w-full rounded-lg border border-[#D8E0EA] bg-white px-2 py-1 text-[#111827]"
                        />
                      </div>
                    )}

                    {selectedNode.node_type === 'table' && (
                      <div className="space-y-1.5 border-t border-[#E2E7EF] pt-2.5">
                        <div className="text-[10px] text-[#64748B]">
                          Double-click any cell on the canvas to edit inline (Tab moves to next cell).
                        </div>
                        <div className="flex gap-1.5">
                          <button
                            type="button"
                            onClick={() => {
                              const nextRow = selectedNode.row_heights_mm.length;
                              const newCells = selectedNode.col_widths_mm.map((_, col) => ({
                                row: nextRow,
                                col,
                                row_span: 1,
                                col_span: 1,
                                text: col === 0 ? `Row ${nextRow}` : '0.00',
                                bold: false,
                                background_color: null,
                                align: col === 0 ? ('left' as const) : ('right' as const),
                              }));
                              execute(
                                {
                                  command: 'replace_node',
                                  node: {
                                    ...selectedNode,
                                    row_heights_mm: [...selectedNode.row_heights_mm, 6.5],
                                    cells: [...selectedNode.cells, ...newCells],
                                  },
                                },
                                `Added row to ${selectedNode.id}`
                              );
                            }}
                            className="flex-1 rounded-md border border-[#E2E7EF] bg-white py-1 text-[10px] font-medium text-[#334155] hover:bg-[#F7F8FA]"
                          >
                            + Add Row
                          </button>
                          <button
                            type="button"
                            onClick={() => {
                              const nextCol = selectedNode.col_widths_mm.length;
                              const newCells = selectedNode.row_heights_mm.map((_, row) => ({
                                row,
                                col: nextCol,
                                row_span: 1,
                                col_span: 1,
                                text: row === 0 ? `Col ${nextCol + 1}` : '0.00',
                                bold: row === 0,
                                background_color: row === 0 ? selectedNode.header_bg_color : null,
                                align: 'right' as const,
                              }));
                              execute(
                                {
                                  command: 'replace_node',
                                  node: {
                                    ...selectedNode,
                                    col_widths_mm: [...selectedNode.col_widths_mm, 20],
                                    cells: [...selectedNode.cells, ...newCells],
                                  },
                                },
                                `Added column to ${selectedNode.id}`
                              );
                            }}
                            className="flex-1 rounded-md border border-[#E2E7EF] bg-white py-1 text-[10px] font-medium text-[#334155] hover:bg-[#F7F8FA]"
                          >
                            + Add Col
                          </button>
                        </div>
                      </div>
                    )}

                    {selectedNode.node_type === 'rich_text' && (
                      <label className="block space-y-1 border-t border-[#E2E7EF] pt-2.5 text-[#475569]">
                        <div className="flex justify-between">
                          <span>Font Size (pt)</span>
                          <span className="font-mono font-semibold text-[#1A73E8]">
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
                          className="w-full"
                        />
                      </label>
                    )}

                    {selectedNode.node_type === 'antibody' && (
                      <div className="grid grid-cols-2 gap-1.5 border-t border-[#E2E7EF] pt-2.5">
                        {(
                          [
                            ['Fab L', 'fab_left_color'],
                            ['Fab R', 'fab_right_color'],
                            ['Fc', 'fc_color'],
                            ['Hinge', 'hinge_color'],
                          ] as const
                        ).map(([label, key]) => (
                          <label
                            key={key}
                            className="flex items-center justify-between rounded-lg border border-[#E2E7EF] bg-white px-2 py-1 text-[#334155]"
                          >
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
                  <div className="rounded-xl border border-dashed border-[#E2E7EF] bg-[#FAFBFD] p-3 text-center text-[11px] text-[#64748B]">
                    Select an object on the canvas or layer tree to inspect its properties.
                  </div>
                )}

                <div className="space-y-1">
                  <div className="text-[10px] font-semibold uppercase tracking-wider text-[#64748B]">
                    Layers ({doc.nodes.length})
                  </div>
                  <div className="space-y-1">
                    {doc.nodes.map((node) => {
                      const grp = doc.groups?.find((g) => g.node_ids.includes(node.id));
                      return (
                        <button
                          key={node.id}
                          type="button"
                          onClick={() => {
                            const nextSel = grp ? grp.node_ids : [node.id];
                            setSelectedIds(nextSel);
                            refreshView(tool, nextSel);
                          }}
                          className={`flex w-full items-center justify-between gap-1 rounded-lg border px-2.5 py-1.5 text-left transition ${
                            selectedIds.includes(node.id)
                              ? 'border-[#1A73E8]/40 bg-[#E8F1FD] font-medium text-[#1A73E8]'
                              : 'border-transparent bg-[#FAFBFD] text-[#334155] hover:border-[#E2E7EF] hover:bg-[#F1F5F9]'
                          }`}
                        >
                          <span className="truncate">{node.id}</span>
                          <span className="flex shrink-0 items-center gap-1">
                            {grp && (
                              <span className="rounded bg-teal-50 px-1 text-[9px] font-medium text-teal-700">
                                {grp.name}
                              </span>
                            )}
                            <span className="text-[10px] text-[#94A3B8]">{node.node_type}</span>
                          </span>
                        </button>
                      );
                    })}
                  </div>
                </div>
              </div>
            )}

            {rightTab === 'preflight' && preflight && (
              <div className="space-y-4">
                <div className="space-y-2">
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-[10px] font-semibold uppercase tracking-wider text-[#64748B]">
                      Diagnostics ({preflight.diagnostics.length})
                    </span>
                    <button
                      type="button"
                      data-testid="btn-journal-autofix"
                      onClick={() =>
                        execute(
                          {
                            command: 'journal_auto_fix',
                            artboard_id: activeArtboardId || doc?.artboards[0]?.id || 'board_1',
                          },
                          'Applied Journal Auto-Fix (font floor, 0.35mm strokes, CVD palette)'
                        )
                      }
                      className="rounded-lg bg-[#1A73E8] px-2 py-1 text-[10px] font-semibold text-white transition hover:bg-[#155EC0]"
                    >
                      Auto-Fix Issues
                    </button>
                  </div>
                  {preflight.diagnostics.length === 0 ? (
                    <div className="rounded-xl border border-emerald-200 bg-emerald-50 p-2.5 text-[#0F9D58]">
                      All preflight checks passed (SPDX firewall, font floor, colorblind contrast, vector integrity).
                    </div>
                  ) : (
                    preflight.diagnostics.map((d, idx) => (
                      <div
                        key={idx}
                        className={`rounded-xl border p-2.5 ${
                          d.severity === 'error'
                            ? 'border-rose-200 bg-rose-50 text-[#D93025]'
                            : 'border-amber-200 bg-amber-50 text-amber-800'
                        }`}
                      >
                        <div className="font-semibold uppercase">{d.category}</div>
                        <div>{d.message}</div>
                      </div>
                    ))
                  )}
                </div>

                <div className="space-y-2 border-t border-[#E2E7EF] pt-3">
                  <div className="flex items-center justify-between gap-1">
                    <span className="text-[10px] font-semibold uppercase tracking-wider text-[#64748B]">
                      Attribution &amp; Methods
                    </span>
                    <div className="flex gap-1">
                      {(['plain', 'markdown', 'bibtex', 'methods'] as CreditTab[]).map((tab) => (
                        <button
                          key={tab}
                          type="button"
                          data-testid={`credit-tab-${tab}`}
                          onClick={() => setCreditTab(tab)}
                          className={`rounded-md px-1.5 py-0.5 text-[9px] font-medium uppercase ${
                            creditTab === tab
                              ? 'bg-[#E8F1FD] text-[#1A73E8]'
                              : 'bg-[#F1F5F9] text-[#64748B]'
                          }`}
                        >
                          {tab}
                        </button>
                      ))}
                    </div>
                  </div>
                  <pre
                    data-testid="attribution-ledger-preview"
                    className="max-h-56 overflow-auto whitespace-pre-wrap rounded-xl border border-[#E2E7EF] bg-[#FAFBFD] p-2.5 font-mono text-[10px] text-[#334155]"
                  >
                    {creditTab === 'plain'
                      ? preflight.attribution.plain_text
                      : creditTab === 'markdown'
                        ? preflight.attribution.markdown
                        : creditTab === 'methods'
                          ? (provenance?.methods_markdown ?? 'Generating provenance report...')
                          : preflight.attribution.bibtex || 'No external BibTeX entries.'}
                  </pre>
                  <button
                    type="button"
                    data-testid="btn-export-provenance"
                    onClick={handleExportProvenance}
                    className="w-full rounded-lg border border-[#1A73E8]/35 bg-[#E8F1FD] py-1.5 text-[11px] font-semibold text-[#1A73E8] transition hover:bg-[#D8E8FC]"
                  >
                    Export Provenance &amp; Methods Report
                  </button>
                </div>
              </div>
            )}

            {rightTab === 'review' && doc && (
              <div className="space-y-3">
                <div className="space-y-2 rounded-xl border border-[#E2E7EF] bg-[#FAFBFD] p-2.5">
                  <div className="flex items-center justify-between">
                    <span className="text-[11px] font-semibold text-[#111827]">
                      Git-Native Review Pins
                    </span>
                    <label className="flex items-center gap-1 text-[10px] text-[#475569]">
                      <input
                        type="checkbox"
                        checked={reviewMode}
                        onChange={(e) => setReviewMode(e.target.checked)}
                      />
                      Pin on click
                    </label>
                  </div>
                  <input
                    type="text"
                    value={reviewAuthor}
                    onChange={(e) => setReviewAuthor(e.target.value)}
                    placeholder="Reviewer name (e.g. Dr. Patel)"
                    className="w-full rounded-lg border border-[#D8E0EA] bg-white px-2 py-1 text-[11px] text-[#111827]"
                  />
                  <textarea
                    rows={2}
                    data-testid="review-comment-input"
                    value={newCommentText}
                    onChange={(e) => setNewCommentText(e.target.value)}
                    placeholder="Write review note, then click Pin Comment or click canvas..."
                    className="w-full rounded-lg border border-[#D8E0EA] bg-white px-2 py-1 text-[11px] text-[#111827]"
                  />
                  <button
                    type="button"
                    data-testid="btn-add-review-comment"
                    onClick={() => {
                      const text = newCommentText.trim();
                      if (!text) {
                        return;
                      }
                      const board = activeBoard ?? doc.artboards[0];
                      execute(
                        {
                          command: 'add_review_comment',
                          artboard_id: board?.id ?? 'board_1',
                          node_id: selectedNode?.id ?? null,
                          position: {
                            x: (board?.width_mm ?? 180) * 0.5,
                            y: (board?.height_mm ?? 120) * 0.45,
                          },
                          author: reviewAuthor,
                          body: text,
                          timestamp_iso: new Date().toISOString(),
                        },
                        `Pinned review comment by ${reviewAuthor}`
                      );
                      setNewCommentText('');
                      setReviewMode(true);
                    }}
                    className="w-full rounded-lg bg-[#1A73E8] py-1.5 text-[11px] font-semibold text-white hover:bg-[#155EC0]"
                  >
                    + Pin Comment to Figure
                  </button>
                  <p className="text-[10px] text-[#64748B]">
                    Saved inside canonical .biofig JSON for Git PRs and automatically stripped from publication exports.
                  </p>
                </div>

                <div className="space-y-2">
                  {(doc.review_comments ?? []).length === 0 ? (
                    <div className="rounded-xl border border-dashed border-[#E2E7EF] p-3 text-center text-[11px] text-[#64748B]">
                      No review threads yet.
                    </div>
                  ) : (
                    (doc.review_comments ?? []).map((comment, idx) => (
                      <div
                        key={comment.id}
                        data-testid={`review-thread-${idx}`}
                        onClick={() => setActiveCommentId(comment.id)}
                        className={`space-y-2 rounded-xl border p-2.5 transition ${
                          activeCommentId === comment.id
                            ? 'border-[#1A73E8] bg-[#E8F1FD]/35'
                            : 'border-[#E2E7EF] bg-white'
                        }`}
                      >
                        <div className="flex items-center justify-between gap-1">
                          <div className="flex items-center gap-1.5">
                            <span
                              className={`flex h-4 w-4 items-center justify-center rounded-full text-[9px] font-bold text-white ${
                                comment.resolved ? 'bg-[#94A3B8]' : 'bg-[#1A73E8]'
                              }`}
                            >
                              {comment.resolved ? '✓' : idx + 1}
                            </span>
                            <span className="font-semibold text-[#111827]">{comment.author}</span>
                          </div>
                          <div className="flex gap-1">
                            <button
                              type="button"
                              data-testid={`btn-resolve-comment-${idx}`}
                              onClick={(e) => {
                                e.stopPropagation();
                                execute(
                                  {
                                    command: 'set_review_comment_resolved',
                                    comment_id: comment.id,
                                    resolved: !comment.resolved,
                                  },
                                  comment.resolved
                                    ? 'Reopened review thread'
                                    : 'Resolved review thread'
                                );
                              }}
                              className="rounded-md border border-[#E2E7EF] bg-[#FAFBFD] px-1.5 py-0.5 text-[10px] font-medium text-[#334155] hover:bg-[#F1F5F9]"
                            >
                              {comment.resolved ? 'Reopen' : 'Resolve'}
                            </button>
                            <button
                              type="button"
                              onClick={(e) => {
                                e.stopPropagation();
                                execute(
                                  { command: 'remove_review_comment', comment_id: comment.id },
                                  'Removed review thread'
                                );
                              }}
                              className="rounded-md border border-rose-200 bg-rose-50 px-1.5 py-0.5 text-[10px] text-[#D93025]"
                            >
                              ×
                            </button>
                          </div>
                        </div>

                        <p
                          className={`text-[11px] ${
                            comment.resolved ? 'text-[#94A3B8] line-through' : 'text-[#334155]'
                          }`}
                        >
                          {comment.body}
                        </p>

                        {comment.replies.length > 0 && (
                          <div className="space-y-1 border-l-2 border-[#E2E7EF] pl-2">
                            {comment.replies.map((rep, rIdx) => (
                              <div key={rIdx} className="text-[10px]">
                                <span className="font-semibold text-[#111827]">{rep.author}: </span>
                                <span className="text-[#475569]">{rep.body}</span>
                              </div>
                            ))}
                          </div>
                        )}

                        <div className="flex gap-1">
                          <input
                            type="text"
                            data-testid={`reply-input-${idx}`}
                            value={replyDrafts[comment.id] ?? ''}
                            onChange={(e) =>
                              setReplyDrafts((prev) => ({ ...prev, [comment.id]: e.target.value }))
                            }
                            placeholder="Reply..."
                            className="flex-1 rounded-md border border-[#D8E0EA] bg-[#FAFBFD] px-2 py-0.5 text-[10px] text-[#111827]"
                          />
                          <button
                            type="button"
                            data-testid={`btn-reply-comment-${idx}`}
                            onClick={(e) => {
                              e.stopPropagation();
                              const reply = (replyDrafts[comment.id] ?? '').trim();
                              if (!reply) {
                                return;
                              }
                              execute(
                                {
                                  command: 'reply_review_comment',
                                  comment_id: comment.id,
                                  author: reviewAuthor,
                                  body: reply,
                                  timestamp_iso: new Date().toISOString(),
                                },
                                'Added reply to review thread'
                              );
                              setReplyDrafts((prev) => ({ ...prev, [comment.id]: '' }));
                            }}
                            className="rounded-md bg-[#E8F1FD] px-2 py-0.5 text-[10px] font-semibold text-[#1A73E8] hover:bg-[#D8E8FC]"
                          >
                            Reply
                          </button>
                        </div>
                      </div>
                    ))
                  )}
                </div>
              </div>
            )}
          </div>
        </aside>
      </div>

      <footer className="flex h-7 shrink-0 items-center justify-between border-t border-[#E2E7EF] bg-white px-3 text-[11px] text-[#64748B]">
        <span data-testid="status-bar" className="truncate font-medium text-[#334155]">
          {statusMessage}
        </span>
        <span className="shrink-0 font-mono text-[10px] text-[#64748B]">
          {activeBoard
            ? `${activeBoard.name} · ${activeBoard.width_mm.toFixed(1)} × ${activeBoard.height_mm.toFixed(1)} mm`
            : ''}
        </span>
      </footer>

      {molModalOpen && (
        <Mol3dStudioModal
          initialNode={editingMolNode}
          initialDropped={droppedMolPayload}
          onClose={() => {
            setMolModalOpen(false);
            setEditingMolNode(null);
            setDroppedMolPayload(null);
          }}
          onBake={(req) => {
            setDroppedMolPayload(null);
            handleBakeMol3d(req);
          }}
        />
      )}

      {graphModalOpen && (
        <GraphingStudioModal
          initialPlot={editingPlotNode}
          initialDataset={
            droppedDataset ??
            (editingPlotNode && doc?.datasets
              ? (doc.datasets[editingPlotNode.dataset_ref] ?? null)
              : null)
          }
          paletteSlug={doc?.meta.palette_slug ?? 'nature'}
          onClose={() => {
            setGraphModalOpen(false);
            setEditingPlotNode(null);
            setDroppedDataset(null);
          }}
          onCommit={(req) => {
            setDroppedDataset(null);
            handleCommitPlot(req);
          }}
        />
      )}
    </div>
  );
}

function ToolbarIconBtn({
  active,
  title,
  label,
  onClick,
  testId,
  children,
}: {
  active: boolean;
  title: string;
  label?: string;
  onClick: () => void;
  testId?: string;
  children: React.ReactNode;
}) {
  return (
    <button
      type="button"
      data-testid={testId}
      title={title}
      onClick={onClick}
      className={`flex h-7 items-center gap-1 rounded-lg px-2 font-medium transition ${
        active
          ? 'bg-[#E8F1FD] text-[#1A73E8] ring-1 ring-[#1A73E8]/30'
          : 'text-[#475569] hover:bg-[#EDF1F7] hover:text-[#111827]'
      }`}
    >
      {children}
      {label && <span>{label}</span>}
    </button>
  );
}
