# SciPlate

Local-first, open-source scientific visual communication suite built around the open `.biofig` format and a Rust-authoritative WASM + Native kernel.

## Documentation

- [Technical Specification v2.1](docs/TECHNICAL_SPEC_v2_1.md)

## Phase 0 De-Risking Spike

### 1. Oklab SVG Normalizer Audit (20 Open SVGs)

```bash
cargo run -p normalize-audit -- fixtures/open-svgs reports
```

Opens `reports/normalizer-audit.html` for a side-by-side comparison of 20 real Bioicons SVGs across **Nature**, **Cell**, **Science**, and **Okabe-Ito** palettes, plus `reports/normalizer-audit.json` metrics.

### 2. 120 FPS Bilayer Brush & Protein Snapping Demo (Rust → WASM → Canvas2D)

```bash
cargo build --release -p biofig-wasm --target wasm32-unknown-unknown
wasm-bindgen target/wasm32-unknown-unknown/release/biofig_wasm.wasm --out-dir apps/spike-canvas/src/wasm --target web
pnpm --dir apps/spike-canvas install
pnpm --dir apps/spike-canvas dev
```

## Licensing

- **Core crates (`crates/biofig-*`) and `.biofig` format:** Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE).
- **SciPlate desktop application (`apps/`):** Licensed under [AGPL-3.0](LICENSE).
