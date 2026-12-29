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
    const starterUrl = new URL('starter-icons.json', document.baseURI).toString();
    loadingWebStarterPack = fetch(starterUrl)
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

export interface IconPackStatus {
  installed_count: number;
  source: string;
  db_path: string | null;
  full_pack_installed: boolean;
}

export interface IconPackProgress {
  stage: string;
  message: string;
  progress_pct: number;
}

export interface FetchedStructureResult {
  label: string;
  format: string;
  content: string;
  source_url: string;
  cached: boolean;
}

const memoryMol3dCache = new Map<string, FetchedStructureResult>();

export async function getIconPackStatus(): Promise<IconPackStatus> {
  if (!isTauriRuntime()) {
    const pack = await loadBrowserStarterPack();
    return {
      installed_count: pack.length,
      source: 'Web Starter Pack (Bioicons + Servier + NIH BioArt + SciDraw)',
      db_path: null,
      full_pack_installed: pack.length >= 1000,
    };
  }
  return invoke<IconPackStatus>('get_icon_pack_status');
}

export async function installFullIconPack(
  onProgress?: (progress: IconPackProgress) => void
): Promise<IconPackStatus> {
  if (!isTauriRuntime()) {
    onProgress?.({ stage: 'download', message: 'Refreshing open starter icon pack...', progress_pct: 50 });
    cachedWebStarterPack = null;
    loadingWebStarterPack = null;
    const pack = await loadBrowserStarterPack();
    onProgress?.({
      stage: 'ready',
      message: `Loaded ${pack.length} Oklab icons (install Desktop app for 3,000+ offline FTS5 SQLite pack)`,
      progress_pct: 100,
    });
    return {
      installed_count: pack.length,
      source: 'Web Starter Pack (Bioicons + Servier + NIH BioArt + SciDraw)',
      db_path: null,
      full_pack_installed: pack.length >= 1000,
    };
  }
  let unlisten: UnlistenFn | null = null;
  if (onProgress) {
    unlisten = await listen<IconPackProgress>('icon-pack-progress', (event) => {
      onProgress(event.payload);
    });
  }
  try {
    return await invoke<IconPackStatus>('install_full_icon_pack', { downloadUrl: null });
  } finally {
    unlisten?.();
  }
}

export async function fetchRemoteStructure(
  provider: 'rcsb_pdb' | 'alphafold',
  accession: string
): Promise<FetchedStructureResult> {
  const cleaned = accession
    .trim()
    .toUpperCase()
    .replace(/[^A-Z0-9_-]/g, '');
  if (cleaned.length < 4 || cleaned.length > 20) {
    throw new Error('Enter a valid 4-character PDB ID (e.g. 1CRN) or UniProt ID (e.g. P69905)');
  }
  if (isTauriRuntime()) {
    return invoke<FetchedStructureResult>('fetch_remote_structure', {
      provider,
      accession: cleaned,
    });
  }

  const cacheKey = `sciplate_mol3d:${provider}:${cleaned}`;
  const memHit = memoryMol3dCache.get(cacheKey);
  if (memHit) {
    return { ...memHit, cached: true };
  }
  try {
    const raw = window.localStorage.getItem(cacheKey);
    if (raw) {
      const parsed = JSON.parse(raw) as FetchedStructureResult;
      if (parsed?.content) {
        memoryMol3dCache.set(cacheKey, parsed);
        return { ...parsed, cached: true };
      }
    }
  } catch {
    void 0;
  }

  const candidates: Array<{ format: string; url: string }> =
    provider === 'alphafold'
      ? [
          {
            format: 'cif',
            url: `https://alphafold.ebi.ac.uk/files/AF-${cleaned}-F1-model_v6.cif`,
          },
          {
            format: 'cif',
            url: `https://alphafold.ebi.ac.uk/files/AF-${cleaned}-F1-model_v4.cif`,
          },
          {
            format: 'pdb',
            url: `https://alphafold.ebi.ac.uk/files/AF-${cleaned}-F1-model_v6.pdb`,
          },
        ]
      : [
          { format: 'cif', url: `https://files.rcsb.org/download/${cleaned}.cif` },
          { format: 'pdb', url: `https://files.rcsb.org/download/${cleaned}.pdb` },
        ];

  let lastError = 'Unable to fetch remote structure';
  for (const cand of candidates) {
    try {
      const resp = await fetch(cand.url);
      if (!resp.ok) {
        lastError = `HTTP ${resp.status} for ${cand.url}`;
        continue;
      }
      const text = await resp.text();
      if (!text.includes('_atom_site.') && !text.includes('ATOM  ')) {
        lastError = 'Response did not contain atomic coordinates';
        continue;
      }
      const result: FetchedStructureResult = {
        label: provider === 'alphafold' ? `AlphaFold ${cleaned}` : `RCSB PDB ${cleaned}`,
        format: cand.format,
        content: text,
        source_url: cand.url,
        cached: false,
      };
      memoryMol3dCache.set(cacheKey, result);
      try {
        if (text.length < 350000) {
          window.localStorage.setItem(cacheKey, JSON.stringify(result));
        }
      } catch {
        void 0;
      }
      return result;
    } catch (err) {
      lastError = String(err);
    }
  }
  throw new Error(lastError);
}

const CUSTOM_LAB_ICONS_KEY = 'sciplate_custom_lab_icons_v1';

export function loadCustomLabIcons(): IconRecord[] {
  try {
    const raw = window.localStorage.getItem(CUSTOM_LAB_ICONS_KEY);
    if (!raw) {
      return [];
    }
    const parsed = JSON.parse(raw) as IconRecord[];
    return Array.isArray(parsed) ? parsed : [];
  } catch {
    return [];
  }
}

export function saveCustomLabIcon(record: IconRecord): IconRecord[] {
  const existing = loadCustomLabIcons().filter((item) => item.id !== record.id);
  const next = [record, ...existing].slice(0, 80);
  try {
    window.localStorage.setItem(CUSTOM_LAB_ICONS_KEY, JSON.stringify(next));
  } catch {
    void 0;
  }
  return next;
}

export async function searchNativeIcons(
  query: string,
  policy: LicensePolicy,
  limit = 40,
  expandedGroups?: string[][]
): Promise<IconRecord[]> {
  const customIcons = loadCustomLabIcons();
  if (!isTauriRuntime()) {
    const starter = await loadBrowserStarterPack();
    const pack = [...customIcons, ...starter];
    const rawTrimmed = query.trim().toLowerCase();
    const tokens = rawTrimmed.split(/\s+/).filter((t) => t.length > 0);
    const groups =
      expandedGroups && expandedGroups.length > 0
        ? expandedGroups.map((g) => g.map((s) => s.toLowerCase()))
        : tokens.map((t) => [t]);

    const scored: Array<{ score: number; icon: IconRecord }> = [];
    for (const icon of pack) {
      const matchesPolicy =
        policy === 'UNRESTRICTED' ||
        (policy === 'CC0_ONLY'
          ? icon.spdx === 'CC0-1.0'
          : !icon.spdx.includes('-SA') && !icon.spdx.includes('-NC'));
      if (!matchesPolicy) {
        continue;
      }

      const nameLower = icon.name.toLowerCase();
      const hay = `${nameLower} ${icon.category} ${icon.aliases ?? ''} ${icon.author} ${icon.source} ${icon.spdx}`.toLowerCase();
      const baseQuality = icon.quality_score ?? 65;

      if (tokens.length === 0) {
        scored.push({ score: baseQuality, icon });
        continue;
      }

      let matchedAllGroups = true;
      let matchScore = 0;
      if (nameLower.includes(rawTrimmed)) {
        matchScore += 35;
      }
      for (const group of groups) {
        let bestForGroup = 0;
        for (const term of group) {
          if (nameLower.includes(term)) {
            bestForGroup = Math.max(bestForGroup, term === rawTrimmed ? 28 : 16);
          } else if (hay.includes(term)) {
            bestForGroup = Math.max(bestForGroup, 9);
          }
        }
        if (bestForGroup === 0) {
          matchedAllGroups = false;
          break;
        }
        matchScore += bestForGroup;
      }

      if (matchedAllGroups) {
        scored.push({ score: matchScore + baseQuality * 0.2, icon });
      }
    }

    scored.sort((a, b) => b.score - a.score || a.icon.name.localeCompare(b.icon.name));
    return scored.slice(0, limit).map((item) => item.icon);
  }
  const nativeHits = await invoke<IconRecord[]>('search_icons', { query, policy, limit });
  const qLower = query.trim().toLowerCase();
  const customMatches = customIcons.filter(
    (item) => qLower.length === 0 || item.name.toLowerCase().includes(qLower)
  );
  return [...customMatches, ...nativeHits].slice(0, limit);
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

export async function consumePendingOpenFile(): Promise<string | null> {
  if (!isTauriRuntime()) {
    return null;
  }
  return invoke<string | null>('consume_pending_open_file');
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
