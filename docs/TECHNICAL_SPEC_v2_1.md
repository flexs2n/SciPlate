# Technical Specification: SciPlate — Local-First Open-Source Scientific Visual Communication Suite

**Document Status:** v2.1 (Settled Architecture & Phase 0 Blueprint)  
**Product / CLI Name:** SciPlate (`sciplate`)  
**Open File Format:** `.biofig` (JSON Schema v2.1)  
**Target Domain:** Scientific Illustration, 3D Molecular Rendering, Biostatistics Graphing, Posters & Slides  
**Licensing:** Core crates (`biofig-*`) and `.biofig` specification dual-licensed **MIT / Apache-2.0**; SciPlate desktop application licensed **AGPL-3.0**.

---

## 1. Executive Summary & Strategic Positioning

SciPlate is a **local-first, open-source scientific visual communication suite** engineered for full workflow parity with BioRender—covering 2D biological illustration, 3D PDB/AlphaFold molecular rendering, biostatistics graphing, conference posters, and slide decks—without cloud lock-in, subscription tiers, or generative raster hallucinations.

### Structural Advantages
1. **True Editable Vector Export:** Native SVG, Vector PDF (subsetted open scientific fonts), 600–1200 DPI LZW TIFF, PNG, and native editable `.pptx` at zero cost.
2. **Offline, Git-Native Ownership:** Canonicalized `.biofig` JSON files stored directly alongside LaTeX, R, and Python code in Git repositories, powered by a zero-credit local `sciplate` CLI and offline `sciplate mcp` server.
3. **Unified Suite, Single Deterministic Kernel:** Core 2D canvas, 3D molecular rendering, biostatistics graphing, posters, and slides share one Rust-authoritative scene graph.
4. **Zero Legal Limbo:** Built-in SPDX License Firewall (CC0 / CC-BY-4.0 enforcement), unverified local asset quarantining, and automated publication attribution ledgers with automatic *"Adapted from..."* derivative phrasing for modified CC-BY assets.

---

## 2. Modular System Architecture

SciPlate is structured as a **desktop-first Tauri v2 application** backed by a **Rust-authoritative core** whose geometry, normalization, layout, and statistics crates remain **100% WASM-clean**.

* **Interactive Viewport Execution:** Core Rust crates compile to **WebAssembly (`wasm32-unknown-unknown`)** and run in-process inside the WebView for zero-IPC 120 FPS parametric brush tessellation, hit-testing, and scene manipulation—guaranteeing 100% behavioral parity with headless native execution and preserving a future zero-install browser/PWA path.
* **Native System Services:** Tauri native Rust commands and the standalone `sciplate` CLI link the exact same core crates natively for filesystem I/O, SQLite FTS5 icon search, `wgpu` 3D rendering, headless PDF/TIFF/PPTX export, and local MCP serving.

```
+-----------------------------------------------------------------------------+
|                    SciPlate Frontend Shell (React 19 + TS)                  |
|  - Multi-Artboard 2D Viewport (Canvas2D behind RenderBackend abstraction)   |
|  - In-Process Rust WASM Kernel (zero-IPC 120 FPS geometry & hit-testing)    |
|  - Mode Switcher: [Illustration] [3D PDB] [Graphing] [Poster] [Slides]      |
|  - Inspector, Layer Tree, Brand Kits, Symbol Picker & FTS5 Icon Browser     |
+--------------------------------------+--------------------------------------+
                                       | Tauri v2 IPC (File I/O, SQLite, Export)
+--------------------------------------v--------------------------------------+
|                Rust-Authoritative Kernel (MIT / Apache-2.0)                 |
|  +-----------------------------+     +-----------------------------------+  |
|  | Crate 1: biofig-core        |     | Crate 2: biofig-normalize         |  |
|  | - Unified .biofig Schema    |     | - usvg Structural Flattening      |  |
|  | - kurbo Parametric Brushes  |     | - Named <g> & Color-Role Grouping |  |
|  | - Transmembrane Snapping    |     | - Oklab Palette & Gradient Remap  |  |
|  | - Smart Connectors & Ports  |     | - Stroke Normalization & Linting  |  |
|  | - Non-Destructive Eraser    |     +-----------------------------------+  |
|  | - parley/cosmic-text Layout |     +-----------------------------------+  |
|  +-----------------------------+     | Crate 3: biofig-mol3d             |  |
|  +-----------------------------+     | - Single Rust wgpu 3D Engine      |  |
|  | Crate 4: biofig-stats       |     |   (Interactive + Headless CLI)    |  |
|  | - csv / calamine / .pzfx /  |     | - PDB / mmCIF / AlphaFold Parser  |  |
|  |   Prism 10 .prism Parser    |     | - Cartoon / Surface / Ball&Stick  |  |
|  | - statrs + LM 4PL Fitting   |     | - Cel/Outline Baking to SVG/PNG   |  |
|  | - Live Vector Plot Nodes    |     +-----------------------------------+  |
|  +-----------------------------+     +-----------------------------------+  |
|                                      | Crate 5: biofig-io (CLI & MCP)    |  |
|                                      | - Native SVG / Vector PDF / TIFF  |  |
|                                      | - Native OOXML .pptx Exporter     |  |
|                                      | - SPDX Firewall & Credit Ledger   |  |
|                                      | - `sciplate` CLI & stdio MCP      |  |
|                                      +-----------------------------------+  |
+-----------------------------------------------------------------------------+
```

### Core Technology Stack
* **Desktop Shell:** **Tauri v2** (macOS, Windows, Linux; AGPL-3.0).
* **Frontend:** **React 19 + TypeScript + Tailwind CSS**, thin UI state in **Zustand** (canonical scene graph & undo/redo command stack owned by Rust core).
* **2D Renderer:** **Canvas2D** behind a clean `RenderBackend` interface driven by Rust-generated display lists / geometry buffers (future **WebGL2 / Vello** swap-in).
* **3D Molecular Renderer:** Single **Rust `wgpu`** engine (`biofig-mol3d`) driving both interactive viewport and headless CLI/CI.
* **Core Rust Crates (WASM-clean):** `kurbo`, `usvg`, `roxmltree`, `palette` (Oklab), `parley` / `cosmic-text`, `statrs`, `csv`, `calamine`, `quick-xml`, `levenberg-marquardt`, `serde` / `serde_json`.
* **Native Rust Crates:** `svg2pdf`, `resvg`, `tiny-skia`, `rusqlite` (FTS5), `wgpu`, `zip`, `tiff`, `notify` (file watching for live MCP reload).

---

## 3. Hybrid File Format (`.biofig`)

A `.biofig` file is a **canonicalized, Git-diffable JSON document** (deterministic key ordering, 3-decimal float rounding) supporting single figures, multi-panel layouts, posters, and multi-slide decks.

* **Physical Units:** All coordinates, font sizes, and stroke widths are stored in millimeters ($\text{mm}$) and typographic points ($\text{pt}$). Viewport projection uses $1\text{ mm} = \frac{96}{25.4}\text{ px}$.
* **Hybrid Payload Storage:**
  * **Inline in `.biofig`:** Normalized SVGs, raw biostatistics data tables, RCSB PDB / AlphaFold IDs, camera quaternions, shader parameters, and asset SHA-256 + SPDX provenance records.
  * **Out-of-Band Cache & Archive:** Large local `.pdb`/`.cif` files and baked 600-DPI transparent PNGs are stored in a deterministic content-addressed local cache (reproducible from camera + structure hash) rather than bloating Git diffs. Users can export a self-contained **`.biofig.zip`** archival bundle whenever sharing offline with collaborators.

---

## 4. Module 1: Core Illustration Canvas & Power-User Primitives

### 4.1 Parametric Biological Brushes (`biofig-core`)
Users draw standard cubic Bézier curves $\mathbf{B}(t)$, $t \in [0, 1]$; `biofig-core` (compiled to WASM in UI) procedurally generates biological geometry at 120 FPS:
* **Arc-Length Parameterization:** Compute $s(t) = \int_0^t \Vert{}\mathbf{B}'(u)\Vert{}\,du$ via Gauss-Legendre quadrature (`kurbo`) and sample at uniform spacing $\Delta s = 2 r_{\text{head}} + g$.
* **Unit Tangent & Normal:**
  $$\mathbf{T}(s_i) = \frac{\mathbf{B}'(t_i)}{\Vert{}\mathbf{B}'(t_i)\Vert{}}, \quad \mathbf{N}(s_i) = \begin{pmatrix} -T_y(s_i) \\ T_x(s_i) \end{pmatrix}$$
* **Phospholipid Bilayer:** Outer and inner heads placed at $\mathbf{P}_{\text{outer}}(s_i) = \mathbf{B}(t_i) + \frac{h}{2}\mathbf{N}(s_i)$ and $\mathbf{P}_{\text{inner}}(s_i) = \mathbf{B}(t_i) - \frac{h}{2}\mathbf{N}(s_i)$, with curvature clamping when radius of curvature $R(s_i) < \frac{h}{2}$ so inner-leaflet lipids never invert or self-intersect.
* **Transmembrane Protein Snapping & Lipid Parting:** Dragging a membrane protein within $d_{\text{snap}}$ projects its center onto the nearest arc-length parameter $s^*$, aligns its local Y-axis to $\mathbf{N}(s^*)$, and excludes lipid samples in $E = [s^* - \frac{w_{\text{icon}}}{2} - c,\; s^* + \frac{w_{\text{icon}}}{2} + c]$. Multiple snapped proteins merge overlapping exclusion intervals cleanly.
* **Additional Brushes:** DNA double helix (out-of-phase $\sin(\omega s)$ strands with Z-sorted base-pair rungs), single-stranded RNA/polypeptide beads, blood vessels, and cell layers.
* **Interactive Parity Actions:** Direct head/tail/backbone recoloring, **Scissors Cut** (splits curve at $t_{\text{cut}}$ and re-binds snapped proteins to their respective segment), and **Explode Brush** (bakes procedural elements into editable grouped SVG nodes while detaching snapped proteins to fixed world transforms).

### 4.2 Smart Object-to-Object Connectors
* 8 bounding-box ports + arbitrary perimeter anchor snapping.
* Straight, orthogonal (elbow), and cubic Bézier routing with configurable end-padding ($\text{mm}$), live re-routing on node movement, and biological arrowheads (activation, inhibition T-bar, dashed translocation, PTM badges).

### 4.3 Sub-Icon Isolation, Non-Destructive Eraser & Power-User Tools
* **Hybrid Sub-Icon Isolation:** Double-clicking an embedded SVG icon exposes both preserved named `<g>` groups and Oklab color-role clusters, allowing per-group or per-color-role recoloring, visibility toggling, and transform overrides without mutating the source asset.
* **Non-Destructive Vector Eraser:** Eraser strokes are stored non-destructively in `.biofig` (always editable/undoable inside SciPlate), previewed rapidly in the viewport, and resolved into clean vector boolean subtraction / even-odd `<clipPath>` geometry on SVG/PDF/PPTX export—preventing Adobe Illustrator and PowerPoint rasterization of SVG `<mask>` nodes.
* **Batch Tools & Antibody Builder:** Select All Same Icon, Replace Icon In-Place (preserving connectors and snapped membrane bindings), Transform Independently vs. As Group, and parametric Y-shaped Immunoglobulin Builder.

### 4.4 Deterministic Scientific Typography & Native Tables
* **Bundled Open Scientific Fonts:** Ships metric-consistent open fonts (Liberation Sans / Inter + STIX Two Math) shaped in Rust (`parley`/`cosmic-text`) so glyph layout is pixel-identical across Windows, macOS, Linux, Canvas2D preview, and Vector PDF export.
* **Rich & Curved Text:** Inline superscripts/subscripts, Greek/math symbols, clickable PDF/PPTX hyperlinks, and arc-length curved text along Bézier paths.
* **Native Tables:** Grid node with cell merging, publication-grade borders, and locked column widths.

### 4.5 Deterministic SVG House-Style Normalizer (`biofig-normalize`)
Unifies visual style across heterogeneous open repositories (NIH BioArt, Bioicons, Servier Medical Art, Reactome, SciDraw, PhyloPic):
1. **Structural Flattening & Group Preservation (`usvg`):** Resolves CSS rules, converts geometric primitives to `<path>`, bakes nested transforms, preserves meaningful named `<g>` groups, strips raster filters/blurs to clean vector style, and flags/rejects embedded raster `<image>` payloads.
2. **Physical Stroke Normalization:** Maps non-zero `stroke-width` onto uniform physical print tiers ($0.35\text{ mm}$ primary silhouette / $0.18\text{ mm}$ interior detail) with rounded line caps and joins.
3. **Perceptual Oklab Palette & Gradient Remapping:** Preserves pure black, pure white, and neutral grays ($C < 0.03$). Clusters chromatic fills and **remaps every linear/radial gradient stop in Oklab $(L, a, b)$ space** onto the active Journal Palette (*Nature*, *Cell*, *Science*, *Okabe-Ito*) while preserving relative lightness ratios and shading contrast. Auto-clusters unnamed paths by Oklab color-role for downstream sub-icon recoloring.

---

## 5. Module 2: 3D PDB & AlphaFold Molecular Studio (`biofig-mol3d`)

* **Single Rust `wgpu` Engine:** One renderer drives both the interactive desktop 3D viewport and headless CLI/CI reproduction—eliminating GUI-vs-CLI visual drift.
* **Supported Inputs:** Direct fetch by RCSB PDB ID or AlphaFold DB UniProt ID, plus local `.pdb`, `.cif` (mmCIF), `.mmtf`, and `.sdf` small-molecule files. (Cryo-EM `.ccp4`/`.dsn6` density maps deferred to v2.x.)
* **Representations & Cel Shading:** Cartoon/ribbon, Gaussian molecular surface, ball-and-stick, and ligand highlight overlays with flat/2-tone toon lighting + screen-space Sobel/normal edge outlines matching 2D vector art.
* **Non-Destructive Baking:** Stores camera quaternion, representation, chain palette, and structure SHA-256 inside `.biofig`, caching crisp 600-DPI transparent rasters or vectorized silhouettes out-of-band.

---

## 6. Module 3: Scientific Graphing & Biostatistics (`biofig-stats`)

* **Lean WASM-Clean Engine:** Pure Rust stack (`csv`, `calamine`, `quick-xml`, `statrs`, `levenberg-marquardt`) avoiding heavy native-only DataFrame dependencies.
* **Data Ingestion:** `.csv`, `.xlsx`, legacy GraphPad Prism `.pzfx` (XML), and Prism 10 `.prism` (ZIP/SQLite) tables with automatic replicate & grouping detection.
* **Statistical Validation:** Descriptive summaries, ROUT/Grubbs outlier flags, paired/unpaired t-test, Mann-Whitney, one-way/two-way ANOVA with Tukey/Dunnett post-hoc brackets, 4PL dose-response ($IC_{50}/EC_{50}$), Michaelis-Menten, and linear regression—every test cross-validated against R and SciPy golden fixtures in CI.
* **Live Vector Plot Nodes:** Plots render as native editable vector nodes inheriting the active Journal Palette and typography floor.

---

## 7. Module 4: Multi-Page Layouts (Poster Builder & Slides)

### 7.1 Scientific Poster Builder
* CSS-Grid / Flexbox container tree on large-format print artboards (A0, $48\times 36\text{ in}$) with locked print margins, gutters, and one-click Landscape $\leftrightarrow$ Portrait reflow holding body typography above the legibility floor.

### 7.2 Slides & Native OOXML `.pptx` Export
* Multi-artboard 16:9 / 4:3 decks with master headers/footers and speaker notes.
* **Hybrid Native `.pptx` Export:** Emits genuine editable OOXML text boxes, native tables, and DrawingML connectors/basic shapes, while embedding complex biological icons and vector plots as native OOXML SVG paired with 600-DPI PNG fallbacks for fast, crisp rendering in PowerPoint 2019+/365 and Keynote.

---

## 8. Governance: Icon Packaging, SPDX Firewall & Publication Export

### 8.1 Curated Starter Pack + Versioned Icon Packs
* Ships a curated **CC0 / CC-BY-safe starter pack (~500–1,000 core biological icons)** plus a pre-built SQLite FTS5 search index inside the installer for instant offline productivity.
* Optional signed, versioned downloadable icon packs unlock the full filtered multi-repo catalog locally.

### 8.2 SPDX License Firewall & Attribution Ledger
* **Policy Modes:** `CC0_ONLY`, `CC_BY_SAFE` (default; blocks `CC-BY-SA`, `CC-BY-NC`, and unknown licenses on strict export), and `UNRESTRICTED`.
* **Local Drag-and-Drop Quarantine:** Untagged local SVGs may be placed immediately on the canvas with an *"Unverified License"* badge and provenance prompt (`Own Lab Work`, `CC0-1.0`, `CC-BY-4.0`, etc.); strict preflight and publication export block until provenance is resolved.
* **Automated Attribution & Derivative Phrasing:** Generates Plain Text, Markdown, and BibTeX credit blocks listing author, repository, SPDX identifier, and DOI—automatically emitting *"Adapted from..."* notices whenever a `CC-BY 4.0` asset has been recolored or normalized.

### 8.3 Journal Presets, Preflight Linter & Exporters
* Exact physical presets for *Nature* ($89/120/183\text{ mm}$), *Cell* ($85/114/174\text{ mm}$), *Science* ($55/120/175\text{ mm}$), and *PNAS* ($87/114/178\text{ mm}$).
* Preflight checks typography floor ($< 5.0\text{ pt}$), Machado deuteranopia/protanopia contrast, embedded raster warnings, and SPDX policy compliance.
* **Exports:** Native Editable **SVG**, **Vector PDF** (subsetted open fonts), **PNG**, **600–1200 DPI LZW TIFF**, and **Editable `.pptx`**. (Native pure-Rust EPS deferred; optional external Ghostscript/Poppler bridge available via CLI.)

---

## 9. Offline CLI & Local MCP Server (`sciplate`)

```bash
sciplate export fig2.biofig --format svg,pdf,tiff --dpi 600 --out ./build/
sciplate lint fig2.biofig --strict
sciplate restyle fig2.biofig --preset cell_single_col --theme lab.biofig-theme.json -o fig2_cell.biofig
sciplate mcp
```

* **File-First Headless MCP + Live GUI Reload:** `sciplate mcp` runs as a local stdio MCP server operating directly on `.biofig` files (CI/SSH friendly). Any open SciPlate desktop window automatically watches open `.biofig` files on disk and live-reloads changes made by AI agents.

---

## 10. Phased Implementation Roadmap

| Phase | Timeline | Scope & Deliverables |
| :--- | :--- | :--- |
| **Phase 0: De-Risking Spike** | Weeks 1–2 | Rust-WASM workspace + **Oklab SVG Normalizer** audited on 20 real CC0/CC-BY SVGs with side-by-side HTML visual report + **120 FPS Bilayer Brush & Protein Snapping** interactive Vite/React/Canvas2D + Rust-WASM prototype. |
| **Phase 1: v1.0 Core Canvas** | Weeks 3–10 | Tauri v2 shell, WASM-backed physical-unit Canvas2D viewport, parametric brushes (+ cut/explode), smart connectors, hybrid sub-icon editing, non-destructive vector eraser, bundled open fonts + Rust text shaping, curated FTS5 starter icon pack, SPDX firewall, SVG/PDF/TIFF export, and `sciplate` CLI. |
| **Phase 2: v1.1 3D PDB & MCP** | Weeks 11–16 | Single Rust `wgpu` `biofig-mol3d` engine (Cartoon, Surface, Ball-and-Stick, Ligands + cel-outline baking), Brand Kits, curated pathway templates, and offline `sciplate mcp` with GUI file-watch live reload. |
| **Phase 3: v1.5 Posters & Slides** | Weeks 17–22 | Multi-artboard Slides mode, hybrid native OOXML `.pptx` exporter, and auto-reflow Conference Poster Builder. |
| **Phase 4: v2.0 Scientific Graphing** | Weeks 23–30 | Lightweight WASM-clean `biofig-stats` crate (CSV/XLSX/`.pzfx`/`.prism`, R/SciPy-validated t-test/ANOVA/4PL/outliers) with live-linked vector plot nodes. |
