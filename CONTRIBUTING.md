# Contributing to SciPlate

Thank you for helping build an open-source, local-first scientific visual communication suite!

## Ways to Contribute

### 1. Adding Open-Licensed Scientific Icons
SciPlate enforces a strict **SPDX License Firewall**. Only icons under permissive, publication-safe licenses are accepted into the default starter pack:
- `CC0-1.0` / Public Domain (e.g., NIH BioArt Source, Health Icons, original lab artwork)
- `CC-BY-3.0` / `CC-BY-4.0` (e.g., Servier Medical Art, Bioicons, SciDraw, DBCLS TogoTV)
- `MIT` / `Apache-2.0`

*(Copyleft `-SA` and non-commercial `-NC` assets are automatically filtered out under `CC_BY_SAFE`.)*

To add icons locally and verify Oklab normalization:
1. Place clean vector `.svg` files (no embedded raster bitmaps or `<filter>` tags) under a manifest directory with `manifest.json` or `metadata.json`.
2. Run the pack builder to Oklab-normalize strokes/fills and verify SPDX compliance:
   ```bash
   cargo run --release -p sciplate-cli -- icons build-pack \
     --manifest-dir path/to/your-icons \
     --db packs/custom-pack.sqlite \
     --report reports/custom-report.json
   ```

### 2. Adding Curated Wet-Lab Pathway Templates
Templates live in `crates/biofig-core/src/templates.rs`:
1. Add a `TemplateInfo` entry to `list_pathway_templates()` with a clear category (`Immunology`, `Neuroscience`, `Oncology`, `Genome Engineering`, `Signal Transduction`, `Cell Biology`, or `Assays & Workflows`).
2. Add the corresponding builder arm in `build_pathway_template()` using `biofig-core` primitives (`MembraneNode`, `TransmembraneProtein`, `ParametricBrushNode`, `AntibodyNode`, `ConnectorNode`, `ShapeNode`, `RichTextNode`, `TableNode`, `Mol3dNode`).
3. Verify your template exports valid SVG and passes strict preflight:
   ```bash
   cargo test -p biofig-core builds_all_curated_pathway_templates_and_mol3d_svg
   ```

### 3. Code Quality & Verification Checklist
Before opening a pull request, please verify:
```bash
cargo clippy --all-targets -- -D warnings
cargo test --workspace
cargo clippy --manifest-path apps/desktop/src-tauri/Cargo.toml --all-targets -- -D warnings
cargo build --release -p biofig-wasm --target wasm32-unknown-unknown
wasm-bindgen target/wasm32-unknown-unknown/release/biofig_wasm.wasm --out-dir apps/desktop/src/wasm --target web
pnpm --dir apps/desktop run build
pnpm --dir apps/desktop run test:e2e
```
