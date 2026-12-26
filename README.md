# SciPlate

Local-first, open-source scientific visual communication suite built around the open `.biofig` format and a Rust-authoritative WASM + Native kernel.

## Documentation

- [Technical Specification v2.1](docs/TECHNICAL_SPEC_v2_1.md)

## Workspace Architecture

- `crates/biofig-core` (`MIT OR Apache-2.0`, WASM-clean): `.biofig` v2.1 schema, journal column presets (*Nature*, *Cell*, *Science*, *PNAS*), `kurbo` parametric bilayer & biological brushes (DNA double helix, RNA/polypeptide beads, blood vessel, cell layer), transmembrane snapping, smart object-to-object connectors, antibody builder, `Mol3dNode`, live-linked `PlotNode` & embedded `datasets`, CSS-grid conference poster reflow, multi-artboard slide decks, 4 curated open pathway templates, Brand Kit presets, hybrid sub-icon overrides, non-destructive even-odd vector eraser, rich/curved text & native tables, command-pattern undo/redo, SPDX firewall, attribution ledger, Machado colorblind preflight linter, and SVG emitter.
- `crates/biofig-stats` (`MIT OR Apache-2.0`, WASM-clean): CSV, XLSX (`calamine`), GraphPad Prism `.pzfx`, and Prism 10 `.prism` ingestion; Grubbs & ROUT outlier detection; unpaired/paired t-tests, tie-corrected Mann-Whitney U, One-Way ANOVA + Tukey-Sidak / Dunnett post-hoc, Two-Way ANOVA (`statrs`); pure-Rust Levenberg-Marquardt nonlinear regression (4PL dose-response $IC_{50}$, Michaelis-Menten $V_{\max}/K_m$, linear fit); and publication-grade SVG plot rendering.
- `crates/biofig-mol3d` (`MIT OR Apache-2.0`, WASM-clean): `.pdb`, `.cif` (mmCIF), and `.sdf` parsers + BioRender-style 2-tone cel-shaded cartoon/ribbon, molecular surface, ball-and-stick, and ligand highlight rendering.
- `crates/biofig-normalize` (`MIT OR Apache-2.0`, WASM-clean): `usvg` flattening, named `<g>` & Oklab color-role preservation, Oklab solid & gradient stop remapping, physical stroke normalization, filter stripping, and embedded raster detection.
- `crates/biofig-io` (`MIT OR Apache-2.0`): Native SVG, Vector PDF (`svg2pdf`), PNG & 600–1200 DPI LZW TIFF (`resvg` + `tiny-skia` + `tiff`), Hybrid Native OOXML `.pptx` exporter (editable text boxes, tables, DrawingML shapes/connectors, embedded SVG + PNG fallback, speaker notes), SQLite FTS5 icon registry, and journal/Brand Kit restyler.
- `crates/biofig-wasm` (`MIT OR Apache-2.0`): `wasm-bindgen` in-process WebView bridge powering both `apps/desktop` and `apps/spike-canvas`.
- `crates/sciplate-cli` (`MIT OR Apache-2.0`): Offline `sciplate` CLI (`init`, `export`, `lint`, `restyle`, `reflow-poster`, `icons index`, `icons search`) and offline stdio JSON-RPC 2.0 `sciplate mcp` server (10 tools including `import_graph_data`).
- `apps/desktop` (`AGPL-3.0-only`): SciPlate v2.0 Tauri v2 Desktop Studio (React 19 + TypeScript + Tailwind CSS + Canvas2D + Rust-WASM kernel + Illustration / Poster / Slides modes + Scientific Graphing & Biostatistics Studio + 3D PDB Studio + Templates/Brand Kits + live MCP file-watch reload).

## Quick Start

### Offline `sciplate` CLI

```bash
cargo run -p sciplate-cli -- init --output figure1.biofig --preset nature_double_col
cargo run -p sciplate-cli -- lint figure1.biofig --strict
cargo run -p sciplate-cli -- export figure1.biofig --format svg,pdf,png,tiff --dpi 600 --out ./build
cargo run -p sciplate-cli -- restyle figure1.biofig --preset cell_single_col -o figure1_cell.biofig
cargo run -p sciplate-cli -- icons index --fixtures fixtures/open-svgs --db sciplate-icons.sqlite
cargo run -p sciplate-cli -- icons search DNA --db sciplate-icons.sqlite --policy CC_BY_SAFE
cargo run -p sciplate-cli -- init --output deck.biofig --mode slides
cargo run -p sciplate-cli -- export deck.biofig --format pptx --dpi 300 --out ./build
cargo run -p sciplate-cli -- init --output poster.biofig --mode poster
cargo run -p sciplate-cli -- reflow-poster poster.biofig --orientation portrait -o poster_portrait.biofig
cargo run -p sciplate-cli -- mcp --fixtures fixtures/open-svgs
```

### Bulk Open Icon Starter Pack (3,000+ Oklab-Normalized Icons)

```bash
./scripts/harvest-open-icons.sh
# Windows PowerShell:
# .\scripts\harvest-open-icons.ps1
```

### SciPlate v2.0 Desktop Studio (WASM + Tauri v2 + Playwright E2E)

```bash
cargo build --release -p biofig-wasm --target wasm32-unknown-unknown
wasm-bindgen target/wasm32-unknown-unknown/release/biofig_wasm.wasm --out-dir apps/desktop/src/wasm --target web
pnpm --dir apps/desktop install
pnpm --dir apps/desktop run build
pnpm --dir apps/desktop run test:e2e
pnpm --dir apps/desktop dev
```

### Phase 0 Oklab Normalizer Audit (20 Bioicons SVGs)

```bash
cargo run -p normalize-audit -- fixtures/open-svgs reports
```

## Licensing

- **Core crates (`crates/biofig-*`, `crates/sciplate-cli`) and `.biofig` format:** Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE).
- **SciPlate desktop application (`apps/desktop`):** Licensed under [AGPL-3.0](LICENSE).
