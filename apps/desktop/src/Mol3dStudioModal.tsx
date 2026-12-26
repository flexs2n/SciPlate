import { useEffect, useRef, useState } from 'react';
import {
  render_mol3d_preview,
  rotate_mol3d_quaternion,
  sample_pdb_structure,
  sample_sdf_structure,
} from './wasm/biofig_wasm';
import { fetchRemoteStructure } from './tauriBridge';
import type { Mol3dNode } from './types';

export interface Mol3dBakeRequest {
  id: string;
  label: string;
  format: string;
  content: string;
  representation: 'cartoon' | 'surface' | 'ball_and_stick';
  show_ligands: boolean;
  camera_quaternion: [number, number, number, number];
}

export interface DroppedMol3dPayload {
  label: string;
  format: string;
  content: string;
}

interface Mol3dStudioModalProps {
  initialNode: Mol3dNode | null;
  initialDropped?: DroppedMol3dPayload | null;
  onClose: () => void;
  onBake: (request: Mol3dBakeRequest) => void;
}

const DEFAULT_QUAT: [number, number, number, number] = [0.22, 0.29, 0.04, 0.93];

export function Mol3dStudioModal({
  initialNode,
  initialDropped,
  onClose,
  onBake,
}: Mol3dStudioModalProps) {
  const draggingRef = useRef<{ x: number; y: number } | null>(null);

  const [label, setLabel] = useState(
    initialDropped?.label ?? initialNode?.label ?? 'GPCR 4-Helix Bundle'
  );
  const [format, setFormat] = useState(
    initialDropped?.format ??
      (initialNode?.source.source_kind === 'inline_structure' ? initialNode.source.format : 'pdb')
  );
  const [content, setContent] = useState(() =>
    initialDropped?.content ??
    (initialNode?.source.source_kind === 'inline_structure'
      ? initialNode.source.content
      : sample_pdb_structure())
  );
  const [representation, setRepresentation] = useState<'cartoon' | 'surface' | 'ball_and_stick'>(
    initialDropped?.format === 'sdf' || initialDropped?.format === 'mol'
      ? 'ball_and_stick'
      : (initialNode?.representation ?? 'cartoon')
  );
  const [showLigands, setShowLigands] = useState(initialNode?.show_ligands ?? true);
  const [quat, setQuat] = useState<[number, number, number, number]>(
    initialNode?.camera_quaternion ?? DEFAULT_QUAT
  );
  const [previewSvg, setPreviewSvg] = useState('');
  const [errorText, setErrorText] = useState<string | null>(null);
  const [remoteProvider, setRemoteProvider] = useState<'rcsb_pdb' | 'alphafold'>('rcsb_pdb');
  const [accessionInput, setAccessionInput] = useState('1CRN');
  const [fetchingRemote, setFetchingRemote] = useState(false);
  const [fetchNotice, setFetchNotice] = useState<string | null>(null);

  useEffect(() => {
    try {
      const svg = render_mol3d_preview(content, format, {
        camera_quat: quat,
        zoom: 1.0,
        width_px: 340,
        height_px: 340,
        representation,
        show_ligands: showLigands,
        cel_outline_px: 2.0,
        outline_color: '#1D3557',
        chain_palette: ['#2A9D8F', '#457B9D', '#E76F51', '#E9C46A', '#6D597A'],
      });
      setPreviewSvg(svg);
      setErrorText(null);
    } catch (err) {
      setErrorText(String(err));
    }
  }, [content, format, quat, representation, showLigands]);

  const handlePointerDown = (event: React.PointerEvent<HTMLDivElement>) => {
    draggingRef.current = { x: event.clientX, y: event.clientY };
    event.currentTarget.setPointerCapture(event.pointerId);
  };

  const handlePointerMove = (event: React.PointerEvent<HTMLDivElement>) => {
    const prev = draggingRef.current;
    if (!prev) {
      return;
    }
    const dx = (event.clientX - prev.x) * 0.012;
    const dy = (event.clientY - prev.y) * 0.012;
    draggingRef.current = { x: event.clientX, y: event.clientY };
    const next = rotate_mol3d_quaternion(quat, dx, dy) as [number, number, number, number];
    setQuat(next);
  };

  const handlePointerUp = () => {
    draggingRef.current = null;
  };

  const handleUploadStructure = async (event: React.ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    if (!file) {
      return;
    }
    const text = await file.text();
    const ext = file.name.split('.').pop()?.toLowerCase() ?? 'pdb';
    setLabel(file.name.replace(/\.(pdb|cif|mmcif|sdf|mol)$/i, ''));
    setFormat(ext);
    setContent(text);
    setFetchNotice(null);
  };

  const handleFetchRemote = async (
    overrideProvider?: 'rcsb_pdb' | 'alphafold',
    overrideId?: string
  ) => {
    const provider = overrideProvider ?? remoteProvider;
    const id = overrideId ?? accessionInput;
    if (overrideProvider) {
      setRemoteProvider(overrideProvider);
    }
    if (overrideId) {
      setAccessionInput(overrideId);
    }
    setFetchingRemote(true);
    setFetchNotice(null);
    setErrorText(null);
    try {
      const fetched = await fetchRemoteStructure(provider, id);
      setLabel(fetched.label);
      setFormat(fetched.format);
      setContent(fetched.content);
      setRepresentation('cartoon');
      setFetchNotice(
        fetched.cached
          ? `Loaded ${fetched.label} from local cache`
          : `Fetched & cached ${fetched.label} (.${fetched.format})`
      );
    } catch (err) {
      setErrorText(String(err));
    } finally {
      setFetchingRemote(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/80 p-4">
      <div className="flex w-full max-w-3xl flex-col overflow-hidden rounded-xl border border-slate-700 bg-slate-900 shadow-2xl">
        <header className="flex items-center justify-between border-b border-slate-800 px-4 py-3">
          <div>
            <h2 className="text-sm font-bold text-white">
              3D Molecular Studio (biofig-mol3d)
            </h2>
            <p className="text-[11px] text-slate-400">
              Drag the viewport to rotate quaternion · BioRender-style 2-tone cel outline baking
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded border border-slate-700 bg-slate-800 px-2.5 py-1 text-xs text-slate-300 hover:bg-slate-700"
          >
            Close
          </button>
        </header>

        <div className="grid grid-cols-1 gap-4 p-4 md:grid-cols-2">
          <div
            onPointerDown={handlePointerDown}
            onPointerMove={handlePointerMove}
            onPointerUp={handlePointerUp}
            onPointerCancel={handlePointerUp}
            className="flex h-80 cursor-grab select-none items-center justify-center rounded-lg border border-slate-700 bg-white p-2 active:cursor-grabbing"
          >
            {errorText ? (
              <div className="p-3 text-xs text-rose-600">{errorText}</div>
            ) : (
              <img
                src={`data:image/svg+xml;charset=utf-8,${encodeURIComponent(previewSvg)}`}
                alt={label}
                draggable={false}
                className="h-full w-full object-contain"
              />
            )}
          </div>

          <div className="flex flex-col gap-3 text-xs">
            <label className="space-y-1">
              <span className="font-semibold text-slate-300">Structure Label</span>
              <input
                type="text"
                value={label}
                onChange={(e) => setLabel(e.target.value)}
                className="w-full rounded border border-slate-700 bg-slate-800 px-2.5 py-1.5 text-slate-100"
              />
            </label>

            <div className="space-y-1">
              <span className="font-semibold text-slate-300">Load Structure (.pdb / .cif / .sdf)</span>
              <div className="flex gap-1.5">
                <button
                  type="button"
                  onClick={() => {
                    setLabel('GPCR 4-Helix Bundle');
                    setFormat('pdb');
                    setContent(sample_pdb_structure());
                    setRepresentation('cartoon');
                  }}
                  className="flex-1 rounded border border-slate-700 bg-slate-800 px-2 py-1.5 hover:bg-slate-700"
                >
                  Sample PDB
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setLabel('Caffeine (SDF)');
                    setFormat('sdf');
                    setContent(sample_sdf_structure());
                    setRepresentation('ball_and_stick');
                  }}
                  className="flex-1 rounded border border-slate-700 bg-slate-800 px-2 py-1.5 hover:bg-slate-700"
                >
                  Sample SDF
                </button>
                <label className="flex-1 cursor-pointer rounded border border-sky-500/40 bg-sky-500/20 px-2 py-1.5 text-center text-sky-200 hover:bg-sky-500/30">
                  Upload File
                  <input
                    type="file"
                    accept=".pdb,.cif,.mmcif,.sdf,.mol"
                    onChange={handleUploadStructure}
                    className="hidden"
                  />
                </label>
              </div>
            </div>

            <div className="space-y-1.5 rounded border border-slate-800 bg-slate-950/60 p-2">
              <div className="flex items-center justify-between">
                <span className="font-semibold text-slate-300">
                  Fetch by ID (Cached RCSB PDB / AlphaFold)
                </span>
                <div className="flex overflow-hidden rounded border border-slate-700 text-[10px]">
                  <button
                    type="button"
                    data-testid="provider-rcsb"
                    onClick={() => setRemoteProvider('rcsb_pdb')}
                    className={`px-1.5 py-0.5 ${
                      remoteProvider === 'rcsb_pdb'
                        ? 'bg-sky-500/30 text-sky-200'
                        : 'bg-slate-800 text-slate-400'
                    }`}
                  >
                    RCSB PDB
                  </button>
                  <button
                    type="button"
                    data-testid="provider-alphafold"
                    onClick={() => setRemoteProvider('alphafold')}
                    className={`px-1.5 py-0.5 ${
                      remoteProvider === 'alphafold'
                        ? 'bg-teal-500/30 text-teal-200'
                        : 'bg-slate-800 text-slate-400'
                    }`}
                  >
                    AlphaFold
                  </button>
                </div>
              </div>
              <div className="flex gap-1.5">
                <input
                  type="text"
                  data-testid="mol3d-accession-input"
                  value={accessionInput}
                  onChange={(e) => setAccessionInput(e.target.value)}
                  placeholder={remoteProvider === 'alphafold' ? 'UniProt ID (P69905)' : 'PDB ID (1CRN)'}
                  className="flex-1 rounded border border-slate-700 bg-slate-800 px-2 py-1 text-slate-100"
                />
                <button
                  type="button"
                  data-testid="btn-fetch-structure"
                  disabled={fetchingRemote}
                  onClick={() => void handleFetchRemote()}
                  className="rounded border border-teal-500/40 bg-teal-500/20 px-2.5 py-1 font-medium text-teal-200 hover:bg-teal-500/30 disabled:opacity-40"
                >
                  {fetchingRemote ? 'Fetching...' : 'Fetch'}
                </button>
              </div>
              <div className="flex items-center gap-1 text-[10px] text-slate-400">
                <span>Quick IDs:</span>
                <button
                  type="button"
                  onClick={() => void handleFetchRemote('rcsb_pdb', '1CRN')}
                  className="rounded bg-slate-800 px-1.5 py-0.5 text-sky-300 hover:bg-slate-700"
                >
                  1CRN
                </button>
                <button
                  type="button"
                  onClick={() => void handleFetchRemote('rcsb_pdb', '4HHB')}
                  className="rounded bg-slate-800 px-1.5 py-0.5 text-sky-300 hover:bg-slate-700"
                >
                  4HHB
                </button>
                <button
                  type="button"
                  onClick={() => void handleFetchRemote('alphafold', 'P69905')}
                  className="rounded bg-slate-800 px-1.5 py-0.5 text-teal-300 hover:bg-slate-700"
                >
                  AF:P69905
                </button>
              </div>
              {fetchNotice && <div className="text-[10px] text-emerald-300">{fetchNotice}</div>}
            </div>

            <div className="space-y-1">
              <span className="font-semibold text-slate-300">Representation</span>
              <div className="grid grid-cols-3 gap-1.5">
                {(
                  [
                    ['cartoon', 'Cartoon'],
                    ['surface', 'Surface'],
                    ['ball_and_stick', 'Ball & Stick'],
                  ] as const
                ).map(([key, title]) => (
                  <button
                    key={key}
                    type="button"
                    onClick={() => setRepresentation(key)}
                    className={`rounded border px-2 py-1.5 font-medium ${
                      representation === key
                        ? 'border-teal-400 bg-teal-500/20 text-teal-200'
                        : 'border-slate-700 bg-slate-800 text-slate-300'
                    }`}
                  >
                    {title}
                  </button>
                ))}
              </div>
            </div>

            <label className="flex items-center gap-2 text-slate-300">
              <input
                type="checkbox"
                checked={showLigands}
                onChange={(e) => setShowLigands(e.target.checked)}
              />
              Highlight HETATM Ligands
            </label>

            <div className="mt-auto flex justify-end gap-2 border-t border-slate-800 pt-3">
              <button
                type="button"
                onClick={onClose}
                className="rounded border border-slate-700 bg-slate-800 px-3 py-1.5 text-slate-300"
              >
                Cancel
              </button>
              <button
                type="button"
                disabled={Boolean(errorText)}
                onClick={() =>
                  onBake({
                    id: initialNode?.id ?? `mol3d_${Date.now()}`,
                    label,
                    format,
                    content,
                    representation,
                    show_ligands: showLigands,
                    camera_quaternion: quat,
                  })
                }
                className="rounded bg-teal-500 px-4 py-1.5 font-semibold text-slate-950 hover:bg-teal-400 disabled:opacity-40"
              >
                Bake to 2D Canvas
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
