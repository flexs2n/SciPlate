# SciPlate v2.0

[![CI](https://github.com/flexs2n/SciPlate/actions/workflows/ci.yml/badge.svg)](https://github.com/flexs2n/SciPlate/actions/workflows/ci.yml)
[![Live Web Demo](https://github.com/flexs2n/SciPlate/actions/workflows/pages.yml/badge.svg)](https://flexs2n.github.io/SciPlate/)
[![Release](https://github.com/flexs2n/SciPlate/actions/workflows/release.yml/badge.svg)](https://github.com/flexs2n/SciPlate/releases)
[![Core License: MIT OR Apache-2.0](https://img.shields.io/badge/core-MIT%20%7C%20Apache--2.0-teal.svg)](LICENSE-APACHE)
[![App License: AGPL-3.0](https://img.shields.io/badge/app-AGPL--3.0-blue.svg)](LICENSE)

**The local-first, open-source scientific visual communication suite.**  
Design publication-grade biological pathways, bake 2-tone cel-shaded 3D PDB/AlphaFold structures, run live-linked biostatistics & Kaplan-Meier/4PL graphing, import micrographs with calibrated scale bars, and export journal-ready SVG, Vector PDF, 600–1200 DPI LZW TIFF, and editable native PowerPoint `.pptx` — all backed by a **Rust + WebAssembly** geometry kernel and the human-readable, Git-diffable `.biofig` format.

**[Visit the SciPlate Homepage &amp; BioRender Comparison →](https://flexs2n.github.io/SciPlate/)** · **[Launch Live Web Studio (Zero Install — Client-Side WASM) →](https://flexs2n.github.io/SciPlate/studio/)**

---

## Visual Tour

### BioRender-Grade Light Studio (Millimeter Rulers, 3-Column Icon Gallery, Parametric Bilayers & 3D Insets)
![SciPlate Studio Overview](docs/screenshots/studio-overview.png)

### 22 Curated Wet-Lab Templates & Oklab-Normalized 3,076-Icon Library
![SciPlate Curated Wet-Lab Templates](docs/screenshots/templates-and-synapse.png)

### Built-In 3D Molecular Studio (Cel-Shaded PDB/mmCIF/SDF + Cached RCSB & AlphaFold Fetch)
![SciPlate 3D Molecular Studio](docs/screenshots/mol3d-studio.png)

### Scientific Graphing & Biostatistics Studio (4PL, Kaplan-Meier, Violin KDE & Clustered Heatmaps)
| Multi-Series 4PL Dose-Response (`IC50`, Hill, `R²`) | Kaplan-Meier Survival & Mantel-Cox Log-Rank Test |
| :---: | :---: |
| ![SciPlate 4PL Dose-Response](docs/screenshots/graphing-studio-4pl.png) | ![SciPlate Kaplan-Meier Survival](docs/screenshots/graphing-studio-km.png) |

### Conference Poster Auto-Reflow (`A0` Landscape ↔ Portrait) & Native `.pptx` Slide Decks
![SciPlate Conference Poster Reflow](docs/screenshots/poster-reflow.png)

---

## Why SciPlate?

| Capability | SciPlate v2.0 (Open Source) | Typical Cloud Bio-Illustration Tools |
| :--- | :--- | :--- |
| **Studio Workspace & UX** | Clean light publication studio with live **millimeter rulers**, dual icon rail, **3-column visual icon gallery**, contextual vector toolbar, floating zoom/WASM controls, and `.biofig` OS file associations | Browser-only editor |
| **Ownership & Offline Access** | 100% local-first Desktop (Windows / macOS / Linux) + offline WASM web app + Git-friendly `.biofig` JSON | Cloud-only subscription, proprietary lock-in |
| **Parametric Biological Brushes** | Live `kurbo` cubic Bézier phospholipid bilayers (with transmembrane protein lipid-parting & scissors-cut), DNA double helix, RNA/polypeptide beads, blood vessels, cell layers, click-by-click & freehand Bézier Pen, and proportional Curved Text | Static stamps or subscription-gated brushes |
| **Open Icon Ecosystem** | **3,076+ Oklab-normalized icons** (Servier Medical Art, Bioicons, DBCLS TogoTV, Health Icons, **NIH BioArt Source**, **SciDraw**) with SQLite FTS5 search, category chips, Favorites/Recents, and **one-click in-app pack installer** | Proprietary icon lock-in |
| **SPDX License Firewall** | Automatic `CC0_ONLY` / `CC_BY_SAFE` enforcement, local SVG quarantine, and automatic Plain / Markdown / BibTeX attribution ledger | Manual credit tracking |
| **3D Molecular Studio** | Native Rust `.pdb` / `.cif` (mmCIF `_struct_conf`/`_struct_sheet_range`) / `.sdf` parser, 1.4 Å probe SAS marching-squares surface & cel-shaded cartoon baking, cached **RCSB PDB** & **AlphaFold DB v6** ID fetch | Separate PyMOL / ChimeraX pipeline |
| **Biostatistics & Graphing** | Built-in CSV / XLSX / GraphPad `.pzfx` / Prism 10 `.prism` import; Grubbs & ROUT outliers; unpaired/paired t-test, Mann-Whitney U, **Wilcoxon signed-rank**, exact Gauss-Legendre **Tukey HSD** & **Dunnett**, Šidák, Two-Way ANOVA, multi-series **4PL / Michaelis-Menten**, **Kaplan-Meier + Log-Rank**, **Gaussian KDE Violin**, and **UPGMA Clustered Z-Score Heatmaps** | Separate GraphPad Prism license |
| **Microscopy, Blots & Layout Polish** | Drag-and-drop PNG/JPEG micrographs & blots with Crop, Brightness/Contrast, **calibrated Scale Bars (`µm`/`nm`)**, **Gel / Western Blot Lane & kDa Ladder Annotator**, **Zoom Loupe & Domain Brackets**, **Auto-Label Panels (`A–D`)**, **2×2 Publication Panel Grid**, **8pt / 0.35mm Typography Unifier**, magnetic snap guides, `Ctrl+G` grouping, inline **B / *I* / sub / sup** rich text, and click-to-edit tables | Manual Illustrator / PowerPoint finishing |
| **Export & AI Automation** | Vector SVG, Vector PDF, 600–1200 DPI LZW TIFF, editable hybrid OOXML `.pptx` with speaker notes, plus headless `sciplate` CLI & stdio **MCP Server** | Raster/PDF only; no CLI or MCP |

---

## Live Web Demo & Desktop Installers

### 1. Project Homepage & Live Web Studio (GitHub Pages)
- **Homepage & BioRender Comparison:** **[https://flexs2n.github.io/SciPlate/](https://flexs2n.github.io/SciPlate/)**
- **Live Interactive Web Studio:** **[https://flexs2n.github.io/SciPlate/studio/](https://flexs2n.github.io/SciPlate/studio/)** — runs the full Rust-WASM geometry, 3D molecular, and biostatistics engine locally in your browser with zero server backend.

### 2. Native Desktop App (Windows / macOS / Linux)
Download the latest signed/unsigned pre-built installers from **[GitHub Releases](https://github.com/flexs2n/SciPlate/releases)**:
- **Windows:** `SciPlate_2.0.0_x64-setup.exe` (NSIS) or `SciPlate_2.0.0_x64_en-US.msi`
- **macOS:** `.dmg` (`aarch64` Apple Silicon & `x86_64` Intel)
- **Linux:** `.AppImage` & `.deb` (`x86_64`)

On first launch, open the **Icons** tab and click **Install Full Icon Pack (3,000+)** to download and index the full Oklab-normalized SQLite FTS5 icon pack directly into your local app data directory.

---

## Workspace Architecture

| Crate / App | License | Responsibility |
| :--- | :--- | :--- |
| [`crates/biofig-core`](crates/biofig-core) | `MIT OR Apache-2.0` | WASM-clean `.biofig` v2.1 schema, `Arc` structural-sharing undo/redo, 22 wet-lab templates, Brand Kits, `kurbo` bilayer & biological brushes, `VectorPathNode`, `ImageNode` (crop + calibrated scale bar + gel lane/kDa annotator), `ZoomLoupe` & bracket callouts, `NodeGroup`, `AutoLabelPanels`, `ArrangePanelGrid`, `UnifyFigureTypography`, word-wrapped rich text, proportional curved text, smart connectors, Machado colorblind & SPDX preflight, and SVG export |
| [`crates/biofig-stats`](crates/biofig-stats) | `MIT OR Apache-2.0` | WASM-clean CSV / XLSX / `.pzfx` / `.prism` parsers; Grubbs & ROUT outliers; unpaired/paired t-test, Mann-Whitney U, Wilcoxon signed-rank, exact Gauss-Legendre Tukey HSD & Dunnett, Šidák, Two-Way ANOVA, Kaplan-Meier + Log-Rank Mantel-Cox, multi-series 4PL & Michaelis-Menten LM regression, Gaussian KDE Violin plots, UPGMA clustered Z-score Heatmaps, and vector SVG plot renderer |
| [`crates/biofig-mol3d`](crates/biofig-mol3d) | `MIT OR Apache-2.0` | WASM-clean PDB, mmCIF (`_struct_conf` / `_struct_sheet_range`), and V2000 SDF parsers + quaternion trackball + 2-tone cel-shaded cartoon, 1.4 Å probe Gaussian marching-squares SAS surface, and ball-and-stick renderer |
| [`crates/biofig-normalize`](crates/biofig-normalize) | `MIT OR Apache-2.0` | `usvg` flattening, named `<g>` & Oklab color-role preservation, solid & gradient stop palette remapping, stroke normalization, and raster/filter auditing |
| [`crates/biofig-io`](crates/biofig-io) | `MIT OR Apache-2.0` | Vector PDF (`svg2pdf`), 600–1200 DPI PNG & LZW TIFF (`resvg` + `tiny-skia`), editable native OOXML `.pptx` exporter (text boxes, tables, SVG+PNG art, speaker notes), SQLite FTS5 icon registry, and bulk open-icon pack builder |
| [`crates/biofig-wasm`](crates/biofig-wasm) | `MIT OR Apache-2.0` | `wasm-bindgen` bridge powering the Desktop Studio and Live Web Demo |
| [`crates/sciplate-cli`](crates/sciplate-cli) | `MIT OR Apache-2.0` | Offline CLI (`init`, `export`, `lint`, `restyle`, `reflow-poster`, `icons build-pack/index/search`) & offline stdio JSON-RPC 2.0 **MCP Server** (`sciplate mcp`) |
| [`apps/desktop`](apps/desktop) | `AGPL-3.0-only` | Tauri v2 + React 19 + TypeScript + Tailwind CSS Light Studio (millimeter rulers, dual icon rail, 3-column icon gallery, Canvas2D + WASM kernel, native OS file dialogs & `.biofig` file associations, drag-and-drop import, cached RCSB/AlphaFold fetch, one-click icon pack installer, auto-save recovery, 26 Playwright E2E tests) |

See [docs/TECHNICAL_SPEC_v2_1.md](docs/TECHNICAL_SPEC_v2_1.md) for the full design specification.

---

## Developer Quick Start

### Prerequisites
- **Rust** (stable, Edition 2024) + `rustup target add wasm32-unknown-unknown`
- **`wasm-bindgen-cli`** matching `Cargo.lock` (`0.2.131`)
- **Node.js 22+** & **pnpm 9+**

### Build & Run Desktop / Web Studio

```bash
# 1. Build Rust-WASM kernel & bind TypeScript definitions
cargo build --release -p biofig-wasm --target wasm32-unknown-unknown
wasm-bindgen target/wasm32-unknown-unknown/release/biofig_wasm.wasm --out-dir apps/desktop/src/wasm --target web

# 2. Install frontend dependencies, build, and run Playwright E2E tests
pnpm --dir apps/desktop install
pnpm --dir apps/desktop run build
pnpm --dir apps/desktop run test:e2e

# 3. Launch live dev server (or regenerate docs/screenshots/*.png)
pnpm --dir apps/desktop dev
pnpm --dir apps/desktop run screenshots
```

### Build the 3,000+ Open Icon Starter Pack (Bioicons + Servier + Health Icons + NIH BioArt + SciDraw)

```bash
./scripts/harvest-open-icons.sh
# Windows PowerShell:
# .\scripts\harvest-open-icons.ps1
```

### Offline `sciplate` CLI & MCP Server

```bash
cargo run -p sciplate-cli -- init --output figure1.biofig --preset nature_double_col
cargo run -p sciplate-cli -- lint figure1.biofig --strict
cargo run -p sciplate-cli -- export figure1.biofig --format svg,pdf,png,tiff --dpi 600 --out ./build
cargo run -p sciplate-cli -- restyle figure1.biofig --preset cell_single_col -o figure1_cell.biofig
cargo run -p sciplate-cli -- init --output deck.biofig --mode slides
cargo run -p sciplate-cli -- export deck.biofig --format pptx --dpi 300 --out ./build
cargo run -p sciplate-cli -- init --output poster.biofig --mode poster
cargo run -p sciplate-cli -- reflow-poster poster.biofig --orientation portrait -o poster_portrait.biofig
cargo run -p sciplate-cli -- mcp --fixtures fixtures/open-svgs
```

---

## Contributing & Licensing

Contributions of open-licensed scientific icons (`CC0-1.0` / `CC-BY-4.0` / `MIT`), new wet-lab templates, journal presets, and biostatistics methods are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md).

- **Core crates (`crates/biofig-*`, `crates/sciplate-cli`) and the `.biofig` format:** Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE).
- **SciPlate Studio application (`apps/desktop`):** Licensed under [AGPL-3.0-only](LICENSE).
