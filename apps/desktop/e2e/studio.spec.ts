import { expect, test } from '@playwright/test';

test.describe('SciPlate v2.0 Desktop Studio E2E', () => {
  test.beforeEach(async ({ page }) => {
    page.on('pageerror', (err) => {
      throw err;
    });
    await page.goto('/');
    await expect(page.getByText('SciPlate v2.0')).toBeVisible();
    await expect(page.getByRole('button', { name: /kinase_box/ })).toBeVisible({ timeout: 15_000 });
    await expect(page.getByText(/WASM \d+\.\d+ ms/)).toBeVisible();
  });

  test('boots with Rust-WASM kernel, showcase nodes, and passing preflight', async ({ page }) => {
    await expect(page.getByText(/Preflight OK/)).toBeVisible();
    await expect(page.getByRole('button', { name: /kinase_box/ })).toBeVisible();
    await expect(page.getByRole('button', { name: /membrane_1/ })).toBeVisible();
    await expect(page.getByTestId('studio-canvas')).toBeVisible();
  });

  test('supports freehand Bezier bilayer drawing with Ctrl+Z undo and Ctrl+Y redo', async ({
    page,
  }) => {
    await page.getByTestId('tool-draw_membrane').click();
    const canvas = page.getByTestId('studio-canvas');
    const box = await canvas.boundingBox();
    expect(box).not.toBeNull();
    if (!box) {
      return;
    }

    await page.mouse.move(box.x + 220, box.y + 420);
    await page.mouse.down();
    await page.mouse.move(box.x + 320, box.y + 380, { steps: 6 });
    await page.mouse.move(box.x + 440, box.y + 440, { steps: 6 });
    await page.mouse.move(box.x + 540, box.y + 400, { steps: 6 });
    await page.mouse.up();

    await expect(page.getByTestId('status-bar')).toContainText('Drew parametric phospholipid bilayer');

    await page.keyboard.press('Control+z');
    await expect(page.getByTestId('status-bar')).toContainText('Undo');

    await page.keyboard.press('Control+y');
    await expect(page.getByTestId('status-bar')).toContainText('Redo');
  });

  test('supports marquee select, keyboard duplicate, arrow nudge, and delete', async ({ page }) => {
    const canvas = page.getByTestId('studio-canvas');
    const box = await canvas.boundingBox();
    expect(box).not.toBeNull();
    if (!box) {
      return;
    }

    await page.mouse.move(box.x + 8, box.y + 8);
    await page.mouse.down();
    await page.mouse.move(box.x + box.width - 12, box.y + box.height - 12, { steps: 6 });
    await page.mouse.up();

    await expect(page.getByTestId('status-bar')).toContainText(/Selected \d+ node\(s\) via marquee/);
    await expect(page.getByText('Align & Distribute')).toBeVisible();

    await page.getByRole('button', { name: /kinase_box/ }).click();
    await page.keyboard.press('Control+d');
    await expect(page.getByTestId('status-bar')).toContainText('Duplicated 1 node(s)');

    await page.keyboard.press('ArrowRight');
    await expect(page.getByTestId('status-bar')).toContainText('Nudged selection (1, 0 mm)');

    await page.keyboard.press('Delete');
    await expect(page.getByTestId('status-bar')).toContainText('Deleted 1 node(s)');
  });

  test('supports Poster Landscape-to-Portrait auto-reflow and Slides mode with speaker notes', async ({
    page,
  }) => {
    await page.getByRole('button', { name: 'poster', exact: true }).click();
    await expect(page.getByTestId('status-bar')).toContainText('Switched mode to poster');
    await page.getByRole('button', { name: /Reflow → Portrait/ }).click();
    await expect(page.getByTestId('status-bar')).toContainText('Auto-reflowed poster to portrait');

    await page.getByRole('button', { name: 'slides', exact: true }).click();
    await expect(page.getByTestId('status-bar')).toContainText('Switched mode to slides');
    await expect(page.getByText('1. 1. Title & Overview')).toBeVisible();
    await page.getByRole('button', { name: '+ Add Slide' }).click();
    await expect(page.getByTestId('status-bar')).toContainText('Added new slide');
  });

  test('searches starter icon pack, places normalized icon, and enforces SPDX quarantine on local SVG', async ({
    page,
  }) => {
    await page.getByRole('button', { name: 'icons', exact: true }).click();
    const searchInput = page.getByPlaceholder(/FTS5 search icons/);
    await searchInput.fill('Mitochondri');
    await expect(page.getByRole('button', { name: /Mitochondri/ }).first()).toBeVisible();
    await page.getByRole('button', { name: /Mitochondri/ }).first().click();
    await expect(page.getByTestId('status-bar')).toContainText('Inserted normalized icon');

    const fileInput = page.locator('input[accept=".svg,image/svg+xml"]');
    await fileInput.setInputFiles({
      name: 'custom_assay.svg',
      mimeType: 'image/svg+xml',
      buffer: Buffer.from(
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40"><rect x="4" y="4" width="32" height="32" fill="#e76f51"/></svg>'
      ),
    });

    await expect(page.getByText(/1 Error\(s\)/)).toBeVisible();
    await page.getByRole('button', { name: 'Inspector & Layers' }).click();
    await page.getByRole('button', { name: 'Own Lab Work' }).click();
    await expect(page.getByText(/Preflight OK/)).toBeVisible();
  });

  test('bakes a 3D PDB structure in 3D Molecular Studio onto canvas', async ({ page }) => {
    await page.getByTestId('btn-mol3d').click();
    await expect(page.getByText('3D Molecular Studio (biofig-mol3d)')).toBeVisible();
    await page.getByRole('button', { name: 'Surface' }).click();
    await page.getByRole('button', { name: 'Bake to 2D Canvas' }).click();
    await expect(page.getByTestId('status-bar')).toContainText('Baked 3D structure');
  });

  test('runs Scientific Graphing Studio with Grubbs outliers and embeds live-linked plot', async ({
    page,
  }) => {
    await page.getByTestId('btn-graphing').click();
    await expect(
      page.getByText('Scientific Graphing & Biostatistics Studio (biofig-stats)')
    ).toBeVisible();
    await expect(page.getByText('Tukey HSD Post-Hoc')).toBeVisible();

    await page.getByRole('button', { name: 'GPCR Agonist Dose-Response' }).click();
    await expect(page.getByText(/WT GPCR \(4PL\): IC50=/)).toBeVisible();
    await expect(page.getByText(/Mutant E134Q \(4PL\): IC50=/)).toBeVisible();

    await page.getByRole('button', { name: 'Flag Outliers (Grubbs)' }).click();
    await page.getByRole('button', { name: 'Insert Live Plot' }).click();

    await expect(page.getByTestId('status-bar')).toContainText('Embedded live plot');
    await expect(page.getByRole('button', { name: /plot_/ })).toBeVisible();
  });

  test('supports inline text editing, wheel zoom, and drag-and-drop CSV onto canvas', async ({
    page,
  }) => {
    await page.getByTestId('tool-add_text').click();
    const canvas = page.getByTestId('studio-canvas');
    const box = await canvas.boundingBox();
    expect(box).not.toBeNull();
    if (!box) {
      return;
    }

    const tx = box.x + box.width * 0.5;
    const ty = box.y + box.height * 0.5;
    await page.mouse.click(tx, ty);
    await expect(page.getByTestId('status-bar')).toContainText('Added Scientific Text');

    await page.mouse.dblclick(tx + 12, ty + 8);
    const editor = page.getByTestId('inline-text-editor');
    await expect(editor).toBeVisible();
    await page.getByTestId('fmt-bold').click();
    await page.getByTestId('fmt-italic').click();
    await page.getByTestId('fmt-sup').click();
    await editor.fill('ATP Synthase Complex');
    await editor.press('Enter');
    await expect(page.getByTestId('status-bar')).toContainText('Updated rich text in text_');

    await page.mouse.move(tx, ty);
    await page.mouse.wheel(0, -120);
    await expect(page.getByText(/11[5-9]%|12\d%/)).toBeVisible();

    const dataTransfer = await page.evaluateHandle(() => {
      const dt = new DataTransfer();
      const file = new File(
        ['Vehicle,Treated\n10.2,24.5\n11.1,26.1\n9.8,25.3\n'],
        'dropped_assay.csv',
        { type: 'text/csv' }
      );
      dt.items.add(file);
      return dt;
    });
    await page.locator('main').dispatchEvent('drop', { dataTransfer });
    await expect(
      page.getByText('Scientific Graphing & Biostatistics Studio (biofig-stats)')
    ).toBeVisible();
    await expect(page.getByTestId('status-bar')).toContainText(
      'Loaded dataset "dropped_assay.csv" into Graphing Studio'
    );
  });

  test('browses 40 curated wet-lab templates with live thumbnails and loads ELISA and Synapse workflows', async ({
    page,
  }) => {
    await page.getByRole('button', { name: 'templates', exact: true }).click();
    await expect(page.getByText('Wet-Lab Templates (40)')).toBeVisible();
    await expect(page.getByTestId('tpl-thumb-gpcr_signaling')).toBeVisible();

    await page.getByTestId('template-search').fill('ELISA');
    await page.getByTestId('tpl-elisa_assay_workflow').click();
    await expect(page.getByTestId('status-bar')).toContainText(
      'Loaded template: Sandwich ELISA Assay Workflow'
    );

    await page.getByTestId('template-search').fill('Synapse');
    await page.getByTestId('tpl-neuro_synapse').click();
    await expect(page.getByTestId('status-bar')).toContainText(
      'Loaded template: Neuroscience Chemical Synapse'
    );
  });

  test('supports object grouping (Ctrl+G / Ctrl+Shift+G) and click-to-edit table cells', async ({
    page,
  }) => {
    const canvas = page.getByTestId('studio-canvas');
    const box = await canvas.boundingBox();
    expect(box).not.toBeNull();
    if (!box) {
      return;
    }

    await page.mouse.move(box.x + box.width * 0.12, box.y + box.height * 0.12);
    await page.mouse.down();
    await page.mouse.move(box.x + box.width * 0.88, box.y + box.height * 0.88, { steps: 6 });
    await page.mouse.up();
    await expect(page.getByTestId('btn-group')).toBeVisible();

    await page.keyboard.press('Control+g');
    await expect(page.getByTestId('status-bar')).toContainText('Grouped');
    await expect(page.getByTestId('btn-ungroup')).toBeVisible();

    await page.keyboard.press('Control+Shift+G');
    await expect(page.getByTestId('status-bar')).toContainText('Ungrouped');

    await page.getByTestId('tool-add_table').click();
    const tx = box.x + box.width * 0.42;
    const ty = box.y + box.height * 0.42;
    await page.mouse.click(tx, ty);
    await expect(page.getByTestId('status-bar')).toContainText('Added Native Table');

    await page.mouse.dblclick(tx + 24, ty + 14);
    const cellInput = page.getByTestId('inline-table-cell-editor');
    await expect(cellInput).toBeVisible();
    await cellInput.fill('IC50 (nM)');
    await cellInput.press('Enter');
    await expect(page.getByTestId('status-bar')).toContainText('Updated cell');
  });

  test('provides one-click open icon pack installer and 3D PDB/AlphaFold fetch controls', async ({
    page,
  }) => {
    await page.getByRole('button', { name: 'icons', exact: true }).click();
    await page.getByTestId('btn-install-icon-pack').click();
    await expect(page.getByTestId('icon-pack-progress')).toContainText('Oklab icons');

    await page.getByTestId('btn-mol3d').click();
    await expect(page.getByTestId('provider-rcsb')).toBeVisible();
    await expect(page.getByTestId('provider-alphafold')).toBeVisible();
    await page.getByTestId('provider-alphafold').click();
    await page.getByTestId('mol3d-accession-input').fill('P69905');
    await expect(page.getByTestId('btn-fetch-structure')).toBeEnabled();
    await page.getByRole('button', { name: 'Close' }).click();
  });

  test('supports Pen Path, Curved Text, Auto-Label A-D, Dunnett/Kaplan-Meier, and Brand Kit Editor', async ({
    page,
  }) => {
    const canvas = page.getByTestId('studio-canvas');
    const box = await canvas.boundingBox();
    expect(box).not.toBeNull();
    if (!box) {
      return;
    }

    await page.getByTestId('tool-draw_pen').click();
    await page.mouse.move(box.x + box.width * 0.25, box.y + box.height * 0.35);
    await page.mouse.down();
    await page.mouse.move(box.x + box.width * 0.45, box.y + box.height * 0.45, { steps: 6 });
    await page.mouse.up();
    await expect(page.getByTestId('status-bar')).toContainText('Drew smooth Bezier vector path');

    await page.getByTestId('tool-draw_curved_text').click();
    await page.mouse.move(box.x + box.width * 0.3, box.y + box.height * 0.65);
    await page.mouse.down();
    await page.mouse.move(box.x + box.width * 0.6, box.y + box.height * 0.6, { steps: 6 });
    await page.mouse.up();
    await expect(page.getByTestId('status-bar')).toContainText('Added curved text along path');

    await page.getByTestId('btn-auto-label-panels').click();
    await expect(page.getByTestId('status-bar')).toContainText('Auto-labeled figure panels');
    await expect(page.getByRole('button', { name: /panel_label_a/ })).toBeVisible();

    await page.getByRole('button', { name: 'templates', exact: true }).click();
    await page.getByTestId('btn-toggle-brand-editor').click();
    await expect(page.getByRole('button', { name: 'Export', exact: true })).toBeVisible();

    await page.getByTestId('btn-graphing').click();
    await page.getByTestId('posthoc-method-select').selectOption('dunnett');
    await expect(page.getByTestId('dunnett-control-select')).toBeVisible();
    await expect(page.getByText('Dunnett Post-Hoc')).toBeVisible();

    await page.getByRole('button', { name: 'Tumor Xenograft Kaplan-Meier Survival' }).click();
    await expect(page.getByText(/Mantel-Cox Log-Rank/)).toBeVisible();
    await expect(page.getByTestId('btn-download-plot-svg')).toBeEnabled();
    await page.getByRole('button', { name: 'Close' }).click();
  });

  test('supports Multi-Panel Grid, Typography Unifier, Zoom Loupe callout, Click-Pen, Violin KDE, and Clustered Heatmap', async ({
    page,
  }) => {
    const canvas = page.getByTestId('studio-canvas');
    const box = await canvas.boundingBox();
    expect(box).not.toBeNull();
    if (!box) {
      return;
    }

    await page.getByTestId('tool-add_zoom_loupe').click();
    await page.mouse.click(box.x + box.width * 0.48, box.y + box.height * 0.48);
    await expect(page.getByTestId('status-bar')).toContainText('Added Zoom Loupe callout');

    await page.getByTestId('tool-draw_pen').click();
    await page.mouse.click(box.x + box.width * 0.25, box.y + box.height * 0.3);
    await page.mouse.click(box.x + box.width * 0.35, box.y + box.height * 0.4);
    await page.mouse.click(box.x + box.width * 0.45, box.y + box.height * 0.32);
    await page.keyboard.press('Enter');
    await expect(page.getByTestId('status-bar')).toContainText('Committed 3-point Bezier pen path');

    await page.getByTestId('btn-grid-2x2').click();
    await expect(page.getByTestId('status-bar')).toContainText(
      'Arranged panels into 2×2 publication grid'
    );

    await page.getByTestId('btn-unify-typography').click();
    await expect(page.getByTestId('status-bar')).toContainText('Unified typography');

    await page.getByTestId('btn-graphing').click();
    await page.getByRole('button', { name: 'Violin KDE' }).click();
    await expect(page.getByText(/Violin KDE · One-way ANOVA/)).toBeVisible();

    await page.getByRole('button', { name: 'Interferon RNA-Seq Expression Heatmap' }).click();
    await expect(page.getByText(/Clustered Z-Score Heatmap/)).toBeVisible();
    await page.getByRole('button', { name: 'Close' }).click();
  });

  test('supports biological ontology synonym search, paired template suggestions, and 2.5D style mode', async ({
    page,
  }) => {
    await page.getByRole('button', { name: 'icons', exact: true }).click();
    await page.getByTestId('style-mode-line_art').click();
    await page.getByTestId('style-mode-biorender_25d').click();

    const searchInput = page.getByPlaceholder(/FTS5 search icons/);
    await searchInput.fill('OXPHOS');
    await expect(page.getByRole('button', { name: /Mitochondri/ }).first()).toBeVisible();

    await searchInput.fill('CD279');
    await expect(page.getByTestId('paired-template-suggestions')).toBeVisible();
    await page.getByTestId('suggested-tpl-tumor_microenvironment').click();
    await expect(page.getByTestId('status-bar')).toContainText(
      'Loaded template: Tumor Microenvironment (TME)'
    );
  });

  test('supports stateful receptors/channels, closed vesicle generator, DNA markers, named sub-parts, and Save as Lab Icon', async ({
    page,
  }) => {
    await page.getByRole('button', { name: /gpcr_1/ }).click();
    await page.getByTestId('protein-state-phosphorylated').click();
    await expect(page.getByTestId('status-bar')).toContainText('Phospho (P)');

    await page.getByRole('button', { name: /channel_1/ }).click();
    await page.getByTestId('protein-state-channel_blocked').click();
    await expect(page.getByTestId('status-bar')).toContainText('Blocked');

    await page.getByRole('button', { name: /dna_1/ }).click();
    await page.getByTestId('toggle-dna-polarity').check();
    await page.getByTestId('toggle-dna-cleavage').check();
    await expect(page.getByTestId('status-bar')).toContainText('CRISPR cleavage site marker');

    await page.getByRole('button', { name: 'brushes', exact: true }).click();
    await page.getByTestId('btn-add-vesicle').click();
    await expect(page.getByTestId('status-bar')).toContainText('Added closed bilayer vesicle');

    await page.getByRole('button', { name: 'icons', exact: true }).click();
    await page.getByPlaceholder(/FTS5 search icons/).fill('Mitochondrion');
    await page.getByRole('button', { name: /Mitochondrion/ }).first().click();
    await expect(page.getByTestId('subpart-cristae')).toBeVisible();
    await page.getByTestId('subpart-cristae').locator('input[type="checkbox"]').uncheck();
    await expect(page.getByTestId('status-bar')).toContainText('Hidden sub-part "cristae"');

    await page.getByTestId('btn-save-lab-icon').click();
    await expect(page.getByTestId('status-bar')).toContainText('Saved reusable Lab Icon');
  });

  test('supports floating selection context bar and one-click Journal Auto-Fix', async ({
    page,
  }) => {
    await page.getByRole('button', { name: /kinase_box/ }).click();
    await expect(page.getByTestId('floating-selection-bar')).toBeVisible();
    await page.getByTestId('btn-float-duplicate').click();
    await expect(page.getByTestId('status-bar')).toContainText('Duplicated 1 node(s)');

    await page.getByRole('button', { name: /title_text/ }).click();
    const fontSlider = page.locator('input[type="range"][min="3.5"]');
    await fontSlider.fill('4');
    await fontSlider.dispatchEvent('change');

    await page.getByRole('button', { name: 'Preflight & Credits' }).click();
    await page.getByTestId('btn-journal-autofix').click();
    await expect(page.getByTestId('status-bar')).toContainText('Applied Journal Auto-Fix');
    await expect(page.getByText(/Preflight OK \(0w\)/)).toBeVisible();
  });

  test('supports Git-native pinned review comments and Provenance & Methods report export', async ({
    page,
  }) => {
    await page.getByTestId('btn-toggle-review').click();
    await page.getByTestId('review-comment-input').fill('Verify Ca2+ channel stoichiometry');
    await page.getByTestId('btn-add-review-comment').click();
    await expect(page.getByTestId('review-thread-0')).toContainText(
      'Verify Ca2+ channel stoichiometry'
    );

    await page.getByTestId('reply-input-0').fill('Confirmed tetramer against PDB');
    await page.getByTestId('btn-reply-comment-0').click();
    await expect(page.getByTestId('review-thread-0')).toContainText(
      'Confirmed tetramer against PDB'
    );

    await page.getByTestId('btn-resolve-comment-0').click();
    await expect(page.getByTestId('status-bar')).toContainText('Resolved review thread');

    await page.getByRole('button', { name: 'Preflight & Credits' }).click();
    await page.getByTestId('credit-tab-methods').click();
    await expect(page.getByTestId('attribution-ledger-preview')).toContainText(
      '# Figure Provenance & Methods Report'
    );
    await page.getByTestId('btn-export-provenance').click();
    await expect(page.getByTestId('status-bar')).toContainText('_provenance.json');
  });
});
