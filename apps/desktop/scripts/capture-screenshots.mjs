import { spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from '@playwright/test';

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const desktopDir = path.resolve(scriptDir, '..');
const outDir = path.resolve(desktopDir, '..', '..', 'docs', 'screenshots');
fs.mkdirSync(outDir, { recursive: true });

const PORT = 4179;
const URL = `http://127.0.0.1:${PORT}/`;

function startPreviewServer() {
  const isWin = process.platform === 'win32';
  const cmd = isWin ? 'cmd.exe' : 'pnpm';
  const args = isWin
    ? ['/c', 'pnpm', 'exec', 'vite', 'preview', '--host', '127.0.0.1', '--port', String(PORT), '--strictPort']
    : ['exec', 'vite', 'preview', '--host', '127.0.0.1', '--port', String(PORT), '--strictPort'];
  return spawn(cmd, args, { cwd: desktopDir, stdio: 'pipe' });
}

async function waitForServer(url, timeoutMs = 20000) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    try {
      const res = await fetch(url);
      if (res.ok) {
        return;
      }
    } catch {
      void 0;
    }
    await new Promise((r) => setTimeout(r, 250));
  }
  throw new Error(`Preview server did not start within ${timeoutMs}ms`);
}

async function run() {
  const server = startPreviewServer();
  let browser;
  try {
    await waitForServer(URL);
    browser = await chromium.launch();
    const context = await browser.newContext({
      viewport: { width: 1440, height: 900 },
      deviceScaleFactor: 2,
    });
    const page = await context.newPage();

    await page.goto(URL);
    await page.getByRole('button', { name: /kinase_box/ }).waitFor({ state: 'visible', timeout: 15000 });
    await page.getByRole('button', { name: 'templates', exact: true }).click();
    await page.getByTestId('tpl-gpcr_signaling').click();
    await page.getByRole('button', { name: 'icons', exact: true }).click();
    await page.waitForTimeout(450);
    await page.screenshot({ path: path.join(outDir, 'studio-overview.png') });

    await page.getByRole('button', { name: 'templates', exact: true }).click();
    await page.getByTestId('tpl-neuro_synapse').click();
    await page.waitForTimeout(350);
    await page.screenshot({ path: path.join(outDir, 'templates-and-synapse.png') });

    await page.getByTestId('btn-mol3d').click();
    await page.getByText('3D Molecular Studio (biofig-mol3d)').waitFor({ state: 'visible' });
    await page.waitForTimeout(450);
    await page.screenshot({ path: path.join(outDir, 'mol3d-studio.png') });
    await page.getByRole('button', { name: 'Close' }).click();

    await page.getByTestId('btn-graphing').click();
    await page.getByRole('button', { name: 'GPCR Agonist Dose-Response' }).click();
    await page.getByText(/Mutant E134Q \(4PL\): IC50=/).waitFor({ state: 'visible' });
    await page.waitForTimeout(350);
    await page.screenshot({ path: path.join(outDir, 'graphing-studio-4pl.png') });

    await page.getByRole('button', { name: 'Tumor Xenograft Kaplan-Meier Survival' }).click();
    await page.getByText(/Mantel-Cox Log-Rank/).waitFor({ state: 'visible' });
    await page.waitForTimeout(350);
    await page.screenshot({ path: path.join(outDir, 'graphing-studio-km.png') });
    await page.getByRole('button', { name: 'Close' }).click();

    await page.getByRole('button', { name: 'poster', exact: true }).click();
    await page.waitForTimeout(400);
    await page.screenshot({ path: path.join(outDir, 'poster-reflow.png') });

    console.log(`Captured 6 high-DPI screenshots into ${outDir}`);
  } finally {
    await browser?.close();
    if (process.platform === 'win32' && server.pid) {
      spawn('taskkill', ['/pid', String(server.pid), '/f', '/t'], { stdio: 'ignore' });
    } else {
      server.kill('SIGTERM');
    }
  }
  process.exit(0);
}

run().catch((err) => {
  console.error(err);
  process.exit(1);
});
