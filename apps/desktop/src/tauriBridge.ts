import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type { BiofigDocument, EmbeddedAsset, IconRecord, LicensePolicy } from './types';

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && Boolean(window.__TAURI_INTERNALS__);
}

let cachedWebStarterPack: IconRecord[] | null = null;
let loadingWebStarterPack: Promise<IconRecord[]> | null = null;

async function loadBrowserStarterPack(): Promise<IconRecord[]> {
  if (cachedWebStarterPack) {
    return cachedWebStarterPack;
  }
  if (!loadingWebStarterPack) {
    loadingWebStarterPack = fetch('/starter-icons.json')
      .then((res) => (res.ok ? (res.json() as Promise<IconRecord[]>) : []))
      .then((loaded) => {
        const merged = [...BUILTIN_BROWSER_STARTER_ICONS];
        const seen = new Set(merged.map((i) => i.id));
        for (const item of loaded) {
          if (!seen.has(item.id)) {
            seen.add(item.id);
            merged.push(item);
          }
        }
        cachedWebStarterPack = merged;
        return merged;
      })
      .catch(() => {
        cachedWebStarterPack = BUILTIN_BROWSER_STARTER_ICONS;
        return BUILTIN_BROWSER_STARTER_ICONS;
      });
  }
  return loadingWebStarterPack;
}

export async function searchNativeIcons(
  query: string,
  policy: LicensePolicy,
  limit = 40
): Promise<IconRecord[]> {
  if (!isTauriRuntime()) {
    const pack = await loadBrowserStarterPack();
    const tokens = query
      .trim()
      .toLowerCase()
      .split(/\s+/)
      .filter((t) => t.length > 0);
    return pack
      .filter((icon) => {
        const text = `${icon.name} ${icon.category} ${icon.author} ${icon.source} ${icon.spdx}`.toLowerCase();
        const matchesQuery = tokens.every((tok) => text.includes(tok));
        const matchesPolicy =
          policy === 'UNRESTRICTED' ||
          (policy === 'CC0_ONLY'
            ? icon.spdx === 'CC0-1.0'
            : !icon.spdx.includes('-SA') && !icon.spdx.includes('-NC'));
        return matchesQuery && matchesPolicy;
      })
      .slice(0, limit);
  }
  return invoke<IconRecord[]>('search_icons', { query, policy, limit });
}

export async function exportNativeFigure(
  document: BiofigDocument,
  formats: string[],
  outDir: string,
  stem: string,
  dpi: number,
  strict: boolean
): Promise<string[]> {
  if (!isTauriRuntime()) {
    return [];
  }
  const result = await invoke<{ files: string[] }>('export_figure', {
    document,
    formats,
    outDir,
    stem,
    dpi,
    strict,
  });
  return result.files;
}

export async function saveNativeBiofig(
  path: string,
  document: BiofigDocument
): Promise<string> {
  return invoke<string>('save_biofig', { path, document });
}

export async function openNativeBiofig(path: string): Promise<BiofigDocument> {
  return invoke<BiofigDocument>('open_biofig', { path });
}

export async function pickOpenBiofigPath(): Promise<string | null> {
  if (!isTauriRuntime()) {
    return null;
  }
  return invoke<string | null>('pick_open_biofig_dialog');
}

export async function pickSaveBiofigPath(defaultName: string): Promise<string | null> {
  if (!isTauriRuntime()) {
    return null;
  }
  return invoke<string | null>('pick_save_biofig_dialog', { defaultName });
}

export async function pickExportFolderPath(): Promise<string | null> {
  if (!isTauriRuntime()) {
    return null;
  }
  return invoke<string | null>('pick_export_folder_dialog');
}

export async function watchNativeBiofig(path: string): Promise<void> {
  if (!isTauriRuntime()) {
    return;
  }
  await invoke('watch_biofig', { path });
}

export async function importNativeLocalSvg(
  name: string,
  rawSvg: string,
  paletteSlug: string
): Promise<EmbeddedAsset> {
  return invoke<EmbeddedAsset>('import_local_svg', {
    name,
    rawSvg,
    paletteSlug,
  });
}

export async function subscribeLiveFileReload(
  onDocumentReload: (json: string) => void
): Promise<UnlistenFn | null> {
  if (!isTauriRuntime()) {
    return null;
  }
  return listen<string>('biofig-file-changed', (event) => {
    onDocumentReload(event.payload);
  });
}

const BUILTIN_BROWSER_STARTER_ICONS: IconRecord[] = [
  {
    id: 'starter_mitochondrion',
    name: 'Mitochondrion',
    category: 'Intracellular components',
    author: 'SciPlate Core',
    source: 'SciPlate Starter Pack',
    spdx: 'CC0-1.0',
    url: null,
    sha256: 'starter_mito_01',
    svg_inline:
      '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 60"><g id="outer_membrane"><rect x="4" y="6" width="92" height="48" rx="24" fill="#e76f51" stroke="#1d3557" stroke-width="2.5" data-color-role="coral"/></g><g id="cristae"><path d="M18 30C24 14 30 46 36 30C42 14 48 46 54 30C60 14 66 46 72 30C78 14 82 40 84 30" fill="none" stroke="#f4a261" stroke-width="3.5" stroke-linecap="round" data-color-role="amber"/></g></svg>',
  },
  {
    id: 'starter_nucleus',
    name: 'Cell Nucleus',
    category: 'Intracellular components',
    author: 'SciPlate Core',
    source: 'SciPlate Starter Pack',
    spdx: 'CC0-1.0',
    url: null,
    sha256: 'starter_nuc_01',
    svg_inline:
      '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 80 80"><g id="envelope"><circle cx="40" cy="40" r="34" fill="#457b9d" stroke="#1d3557" stroke-width="2.5" data-color-role="slate"/></g><g id="nucleolus"><circle cx="46" cy="36" r="12" fill="#1d3557" data-color-role="navy"/></g></svg>',
  },
  {
    id: 'starter_vesicle',
    name: 'Endocytic Vesicle',
    category: 'Cell membrane',
    author: 'SciPlate Core',
    source: 'SciPlate Starter Pack',
    spdx: 'CC0-1.0',
    url: null,
    sha256: 'starter_ves_01',
    svg_inline:
      '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 80 80"><g id="bilayer_ring"><circle cx="40" cy="40" r="32" fill="#a8dadc" stroke="#2a9d8f" stroke-width="5" data-color-role="teal"/></g><g id="cargo"><circle cx="32" cy="34" r="6" fill="#e76f51" data-color-role="coral"/><circle cx="48" cy="44" r="6" fill="#e9c46a" data-color-role="amber"/></g></svg>',
  },
  {
    id: 'starter_plasmid',
    name: 'Plasmid Vector',
    category: 'Nucleic acids',
    author: 'SciPlate Core',
    source: 'SciPlate Starter Pack',
    spdx: 'CC0-1.0',
    url: null,
    sha256: 'starter_plasmid_01',
    svg_inline:
      '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 80 80"><g id="backbone"><circle cx="40" cy="40" r="28" fill="none" stroke="#1d3557" stroke-width="4" data-color-role="navy"/></g><g id="gene_cassette"><path d="M40 12A28 28 0 0 1 68 40" fill="none" stroke="#2a9d8f" stroke-width="6" stroke-linecap="round" data-color-role="teal"/><path d="M40 68A28 28 0 0 1 12 40" fill="none" stroke="#e76f51" stroke-width="6" stroke-linecap="round" data-color-role="coral"/></g></svg>',
  },
];
