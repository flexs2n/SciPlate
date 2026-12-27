import { useEffect, useMemo, useState } from 'react';
import {
  analyze_dataset_stats_with_options,
  flag_dataset_outliers,
  parse_graph_csv,
  parse_graph_prism,
  parse_graph_pzfx,
  parse_graph_xlsx,
  sample_graph_datasets,
} from './wasm/biofig_wasm';
import type {
  DatasetTable,
  GraphAnalysisResult,
  PlotKind,
  PlotNode,
  PlotStyle,
} from './types';

export interface PlotCommitRequest {
  plotId: string;
  dataset: DatasetTable;
  plotKind: PlotKind;
  style: PlotStyle;
}

interface GraphingStudioModalProps {
  initialPlot: PlotNode | null;
  initialDataset: DatasetTable | null;
  paletteSlug: string;
  onClose: () => void;
  onCommit: (request: PlotCommitRequest) => void;
}

const DEFAULT_STYLE: PlotStyle = {
  width_mm: 78,
  height_mm: 56,
  font_family: 'Liberation Sans',
  font_size_pt: 7.0,
  palette: ['#2A9D8F', '#457B9D', '#E76F51', '#E9C46A', '#6D597A'],
  axis_color: '#1E293B',
  error_bar_mode: 'sd',
  show_significance: true,
  show_individual_points: true,
};

const PALETTE_PRESETS: Record<string, string[]> = {
  nature: ['#2A9D8F', '#457B9D', '#E76F51', '#E9C46A', '#6D597A'],
  cell: ['#0072B2', '#D55E00', '#009E73', '#E69F00', '#CC79A7'],
  science: ['#1D3557', '#E63946', '#457B9D', '#F4A261', '#2A9D8F'],
  okabe_ito: ['#E69F00', '#56B4E9', '#009E73', '#0072B2', '#D55E00'],
};

function defaultPlotKindForDataset(ds: DatasetTable): PlotKind {
  const lower = ds.title.toLowerCase();
  if (lower.includes('heatmap')) {
    return 'heatmap';
  }
  if (ds.kind === 'xy_replicates') {
    if (lower.includes('survival') || lower.includes('kaplan')) {
      return 'kaplan_meier';
    }
    return lower.includes('michaelis') ? 'michaelis_menten' : 'dose_response_4pl';
  }
  return 'bar_with_points';
}

export function GraphingStudioModal({
  initialPlot,
  initialDataset,
  paletteSlug,
  onClose,
  onCommit,
}: GraphingStudioModalProps) {
  const samples = useMemo(() => sample_graph_datasets() as DatasetTable[], []);

  const [dataset, setDataset] = useState<DatasetTable>(
    () => initialDataset ?? samples[1] ?? samples[0]
  );
  const [plotKind, setPlotKind] = useState<PlotKind>(
    () => initialPlot?.kind ?? defaultPlotKindForDataset(initialDataset ?? samples[1] ?? samples[0])
  );
  const [style, setStyle] = useState<PlotStyle>(() => ({
    ...DEFAULT_STYLE,
    palette: PALETTE_PRESETS[paletteSlug] ?? DEFAULT_STYLE.palette,
    ...(initialPlot?.style ?? {}),
  }));
  const [analysis, setAnalysis] = useState<GraphAnalysisResult | null>(null);
  const [pairedMode, setPairedMode] = useState(false);
  const [postHocMethod, setPostHocMethod] = useState<'tukey' | 'dunnett' | 'sidak'>('tukey');
  const [controlGroupIdx, setControlGroupIdx] = useState(0);
  const [statusNote, setStatusNote] = useState<string | null>(null);
  const [errorText, setErrorText] = useState<string | null>(null);

  useEffect(() => {
    try {
      const result = analyze_dataset_stats_with_options(dataset, plotKind, style, {
        paired: pairedMode,
        post_hoc_method: postHocMethod,
        control_group_index: controlGroupIdx,
      }) as GraphAnalysisResult;
      setAnalysis(result);
      setErrorText(null);
    } catch (err) {
      setErrorText(String(err));
    }
  }, [controlGroupIdx, dataset, pairedMode, plotKind, postHocMethod, style]);

  const handleDownloadStandaloneSvg = () => {
    if (!analysis) {
      return;
    }
    const blob = new Blob([analysis.svg], { type: 'image/svg+xml' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `${dataset.id}_${plotKind}.svg`;
    a.click();
    URL.revokeObjectURL(url);
    setStatusNote('Downloaded standalone publication SVG');
  };

  const handleLoadSample = (sample: DatasetTable) => {
    const cloned = structuredClone(sample);
    setDataset(cloned);
    setPlotKind(defaultPlotKindForDataset(cloned));
    setStatusNote(`Loaded sample: ${cloned.title}`);
  };

  const handleFileUpload = async (event: React.ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    if (!file) {
      return;
    }
    const ext = file.name.split('.').pop()?.toLowerCase() ?? 'csv';
    const id = `ds_${Date.now()}`;
    const title = file.name.replace(/\.(csv|tsv|xlsx|pzfx|prism)$/i, '');
    try {
      let parsed: DatasetTable;
      if (ext === 'xlsx') {
        const buf = new Uint8Array(await file.arrayBuffer());
        parsed = parse_graph_xlsx(id, title, buf) as DatasetTable;
      } else if (ext === 'prism') {
        const buf = new Uint8Array(await file.arrayBuffer());
        parsed = parse_graph_prism(id, buf) as DatasetTable;
      } else if (ext === 'pzfx') {
        const text = await file.text();
        parsed = parse_graph_pzfx(id, text) as DatasetTable;
      } else {
        const text = await file.text();
        parsed = parse_graph_csv(id, title, text) as DatasetTable;
      }
      setDataset(parsed);
      setPlotKind(defaultPlotKindForDataset(parsed));
      setStatusNote(`Imported ${file.name} (${parsed.source_format.toUpperCase()})`);
    } catch (err) {
      setErrorText(String(err));
    }
  };

  const updateCellValue = (groupIdx: number, rowIdx: number, repIdx: number, raw: string) => {
    const next = structuredClone(dataset);
    const val = raw.trim() === '' ? null : Number(raw);
    if (val !== null && Number.isNaN(val)) {
      return;
    }
    next.groups[groupIdx].rows[rowIdx][repIdx] = val;
    setDataset(next);
  };

  const toggleCellExcluded = (groupIdx: number, rowIdx: number, repIdx: number) => {
    const next = structuredClone(dataset);
    const current = next.groups[groupIdx].excluded[rowIdx]?.[repIdx] ?? false;
    next.groups[groupIdx].excluded[rowIdx][repIdx] = !current;
    setDataset(next);
  };

  const updateXValue = (rowIdx: number, raw: string) => {
    const val = Number(raw);
    if (Number.isNaN(val)) {
      return;
    }
    const next = structuredClone(dataset);
    next.x_values[rowIdx] = val;
    setDataset(next);
  };

  const handleFlagOutliers = (method: 'grubbs' | 'rout') => {
    try {
      const res = flag_dataset_outliers(dataset, method) as {
        dataset: DatasetTable;
        flagged_count: number;
      };
      setDataset(res.dataset);
      setStatusNote(
        res.flagged_count > 0
          ? `${method.toUpperCase()} flagged & excluded ${res.flagged_count} outlier(s)`
          : `${method.toUpperCase()} detected no outliers`
      );
    } catch (err) {
      setErrorText(String(err));
    }
  };

  const handleClearExclusions = () => {
    const next = structuredClone(dataset);
    for (const group of next.groups) {
      group.excluded = group.excluded.map((row) => row.map(() => false));
    }
    setDataset(next);
    setStatusNote('Cleared all outlier exclusions');
  };

  const maxRows =
    dataset.kind === 'xy_replicates'
      ? dataset.x_values.length
      : Math.max(...dataset.groups.map((g) => g.rows.length), 0);

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/35 p-4 backdrop-blur-[2px]">
      <div className="flex max-h-[92vh] w-full max-w-6xl flex-col overflow-hidden rounded-2xl border border-[#E2E7EF] bg-white text-[#111827] shadow-2xl">
        <header className="flex items-center justify-between border-b border-[#E2E7EF] bg-[#FAFBFD] px-5 py-3.5">
          <div>
            <h2 className="text-sm font-semibold text-[#111827]">
              Scientific Graphing & Biostatistics Studio (biofig-stats)
            </h2>
            <p className="text-[11px] text-[#64748B]">
              Live-linked CSV / XLSX / GraphPad .pzfx / Prism 10 .prism · Grubbs/ROUT outliers · t-test, ANOVA, 4PL & Michaelis-Menten
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg border border-[#E2E7EF] bg-white px-3 py-1.5 text-xs font-medium text-[#475569] transition hover:bg-[#F7F8FA] hover:text-[#111827]"
          >
            Close
          </button>
        </header>

        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[#E2E7EF] bg-[#F7F8FA] px-5 py-2.5 text-xs">
          <div className="flex flex-wrap items-center gap-1.5">
            {samples.map((s) => (
              <button
                key={s.id}
                type="button"
                onClick={() => handleLoadSample(s)}
                className={`rounded-lg border px-2.5 py-1 font-medium transition ${
                  dataset.id === s.id
                    ? 'border-[#1A73E8] bg-[#E8F1FD] text-[#1A73E8]'
                    : 'border-[#E2E7EF] bg-white text-[#475569] hover:border-[#CBD5E1] hover:text-[#111827]'
                }`}
              >
                {s.title.split('(')[0].trim()}
              </button>
            ))}
            <label className="cursor-pointer rounded-lg border border-[#1A73E8]/35 bg-[#E8F1FD] px-2.5 py-1 font-medium text-[#1A73E8] transition hover:bg-[#D8E8FC]">
              Import CSV / XLSX / .pzfx / .prism
              <input
                type="file"
                accept=".csv,.tsv,.xlsx,.pzfx,.prism"
                onChange={handleFileUpload}
                className="hidden"
              />
            </label>
          </div>

          <div className="flex items-center gap-1.5">
            <button
              type="button"
              onClick={() => handleFlagOutliers('grubbs')}
              className="rounded-lg border border-amber-300 bg-amber-50 px-2.5 py-1 font-medium text-amber-800 transition hover:bg-amber-100"
            >
              Flag Outliers (Grubbs)
            </button>
            <button
              type="button"
              onClick={() => handleFlagOutliers('rout')}
              className="rounded-lg border border-amber-300 bg-amber-50 px-2.5 py-1 font-medium text-amber-800 transition hover:bg-amber-100"
            >
              Flag Outliers (ROUT)
            </button>
            <button
              type="button"
              onClick={handleClearExclusions}
              className="rounded-lg border border-[#E2E7EF] bg-white px-2.5 py-1 font-medium text-[#475569] transition hover:bg-[#F7F8FA]"
            >
              Reset Exclusions
            </button>
          </div>
        </div>

        <div className="grid flex-1 grid-cols-1 gap-5 overflow-y-auto p-5 lg:grid-cols-12">
          <div className="flex flex-col gap-3.5 lg:col-span-6">
            <div className="flex items-center justify-between gap-2 text-xs">
              <input
                type="text"
                value={dataset.title}
                onChange={(e) => setDataset({ ...dataset, title: e.target.value })}
                className="flex-1 rounded-lg border border-[#D8E0EA] bg-white px-2.5 py-1.5 font-semibold text-[#111827] outline-none focus:border-[#1A73E8] focus:ring-2 focus:ring-[#1A73E8]/15"
              />
              <span className="rounded-md border border-[#E2E7EF] bg-[#F7F8FA] px-2 py-1 font-mono text-[10px] uppercase text-[#64748B]">
                {dataset.source_format}
              </span>
            </div>

            <div className="max-h-72 overflow-auto rounded-xl border border-[#E2E7EF] bg-white">
              <table className="w-full border-collapse text-left text-xs">
                <thead className="sticky top-0 bg-[#F7F8FA] text-[11px] text-[#475569]">
                  <tr>
                    <th className="border-b border-[#E2E7EF] px-2.5 py-2 font-semibold">#</th>
                    {dataset.kind === 'xy_replicates' && (
                      <th className="border-b border-[#E2E7EF] px-2.5 py-2 font-semibold">
                        {dataset.x_label}
                      </th>
                    )}
                    {dataset.groups.map((g, gIdx) => {
                      const repCount = Math.max(g.rows[0]?.length ?? 1, 1);
                      return Array.from({ length: repCount }).map((_, repIdx) => (
                        <th
                          key={`${gIdx}-${repIdx}`}
                          className="border-b border-[#E2E7EF] px-2.5 py-2 font-semibold"
                        >
                          {repCount > 1 ? `${g.name} R${repIdx + 1}` : g.name}
                        </th>
                      ));
                    })}
                  </tr>
                </thead>
                <tbody>
                  {Array.from({ length: maxRows }).map((_, rowIdx) => (
                    <tr key={rowIdx} className="border-b border-[#EEF2F6] hover:bg-[#FAFBFD]">
                      <td className="px-2.5 py-1.5 font-mono text-[10px] text-[#64748B]">
                        {dataset.row_labels?.[rowIdx] ?? rowIdx + 1}
                      </td>
                      {dataset.kind === 'xy_replicates' && (
                        <td className="px-1.5 py-1">
                          <input
                            type="number"
                            step="any"
                            value={dataset.x_values[rowIdx] ?? ''}
                            onChange={(e) => updateXValue(rowIdx, e.target.value)}
                            className="w-20 rounded-md border border-[#E2E7EF] bg-[#FAFBFD] px-1.5 py-0.5 font-mono text-[#1A73E8] outline-none focus:border-[#1A73E8] focus:bg-white"
                          />
                        </td>
                      )}
                      {dataset.groups.map((g, gIdx) => {
                        const repCount = Math.max(g.rows[0]?.length ?? 1, 1);
                        return Array.from({ length: repCount }).map((_, repIdx) => {
                          const val = g.rows[rowIdx]?.[repIdx];
                          const excl = g.excluded[rowIdx]?.[repIdx] ?? false;
                          return (
                            <td key={`${gIdx}-${repIdx}`} className="px-1.5 py-1">
                              <div className="flex items-center gap-1">
                                <input
                                  type="number"
                                  step="any"
                                  value={val ?? ''}
                                  onChange={(e) =>
                                    updateCellValue(gIdx, rowIdx, repIdx, e.target.value)
                                  }
                                  className={`w-16 rounded-md border px-1.5 py-0.5 font-mono outline-none ${
                                    excl
                                      ? 'border-rose-300 bg-rose-50 text-rose-700 line-through'
                                      : 'border-[#E2E7EF] bg-white text-[#111827] focus:border-[#1A73E8]'
                                  }`}
                                />
                                <button
                                  type="button"
                                  title={excl ? 'Include point' : 'Exclude outlier'}
                                  onClick={() => toggleCellExcluded(gIdx, rowIdx, repIdx)}
                                  className={`rounded px-1 text-[10px] transition ${
                                    excl
                                      ? 'bg-rose-100 text-rose-700'
                                      : 'bg-[#F1F5F9] text-[#94A3B8] hover:bg-rose-50 hover:text-rose-600'
                                  }`}
                                >
                                  ×
                                </button>
                              </div>
                            </td>
                          );
                        });
                      })}
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>

            {analysis && (
              <div className="space-y-2.5 rounded-xl border border-[#E2E7EF] bg-[#FAFBFD] p-3.5 text-xs">
                <div className="font-semibold text-[#0F9D58]">{analysis.summary_line}</div>
                <div className="grid grid-cols-1 gap-1.5 sm:grid-cols-2">
                  {analysis.group_summaries.map((g) => (
                    <div
                      key={g.name}
                      className="rounded-lg border border-[#E2E7EF] bg-white px-2.5 py-1.5 font-mono text-[11px]"
                    >
                      <div className="font-sans font-semibold text-[#111827]">{g.name}</div>
                      <div className="text-[#64748B]">
                        n={g.summary.n} · mean={g.summary.mean.toFixed(2)} ± {g.summary.sd.toFixed(2)}
                      </div>
                    </div>
                  ))}
                </div>

                {analysis.anova && analysis.anova.post_hoc.length > 0 && (
                  <div className="space-y-1.5 border-t border-[#E2E7EF] pt-2.5">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <span className="text-[11px] font-semibold uppercase tracking-wider text-[#64748B]">
                        {analysis.anova.post_hoc[0].method} Post-Hoc
                      </span>
                      <div className="flex items-center gap-1.5 text-[11px]">
                        <select
                          data-testid="posthoc-method-select"
                          value={postHocMethod}
                          onChange={(e) =>
                            setPostHocMethod(e.target.value as 'tukey' | 'dunnett' | 'sidak')
                          }
                          className="rounded-md border border-[#D8E0EA] bg-white px-2 py-0.5 text-[#111827]"
                        >
                          <option value="tukey">Tukey HSD</option>
                          <option value="dunnett">Dunnett vs Control</option>
                          <option value="sidak">Šidák</option>
                        </select>
                        {postHocMethod === 'dunnett' && (
                          <select
                            data-testid="dunnett-control-select"
                            value={controlGroupIdx}
                            onChange={(e) => setControlGroupIdx(Number(e.target.value))}
                            className="rounded-md border border-[#D8E0EA] bg-white px-2 py-0.5 text-[#111827]"
                          >
                            {dataset.groups.map((g, idx) => (
                              <option key={g.name} value={idx}>
                                Ctrl: {g.name}
                              </option>
                            ))}
                          </select>
                        )}
                      </div>
                    </div>
                    <div className="flex flex-wrap gap-1.5">
                      {analysis.anova.post_hoc.map((pair, idx) => (
                        <span
                          key={idx}
                          className="rounded-md border border-[#E2E7EF] bg-white px-2 py-0.5 font-mono text-[11px] text-[#334155]"
                        >
                          {pair.label_a} vs {pair.label_b}: p={pair.p_value.toExponential(2)} ({pair.stars})
                        </span>
                      ))}
                    </div>
                  </div>
                )}

                {analysis.t_test && (
                  <div className="space-y-1 border-t border-[#E2E7EF] pt-2.5 font-mono text-[11px] text-[#334155]">
                    <div className="flex items-center justify-between">
                      <span>
                        Welch t={analysis.t_test.t_statistic.toFixed(3)}, df={analysis.t_test.df.toFixed(1)}, p=
                        {analysis.t_test.p_value.toExponential(2)} ({analysis.t_test.stars})
                      </span>
                      <label className="flex items-center gap-1.5 font-sans font-medium text-[#1A73E8]">
                        <input
                          type="checkbox"
                          data-testid="toggle-paired-stats"
                          checked={pairedMode}
                          onChange={(e) => setPairedMode(e.target.checked)}
                          className="accent-[#1A73E8]"
                        />
                        Paired / Wilcoxon
                      </label>
                    </div>
                    {analysis.mann_whitney && (
                      <div className="text-[#64748B]">
                        Mann-Whitney U={analysis.mann_whitney.u_statistic.toFixed(1)}, p=
                        {analysis.mann_whitney.p_value.toExponential(2)} ({analysis.mann_whitney.stars})
                      </div>
                    )}
                    {pairedMode && analysis.paired_t_test && (
                      <div className="font-medium text-[#0D9488]">
                        Paired t={analysis.paired_t_test.t_statistic.toFixed(3)}, df=
                        {analysis.paired_t_test.df.toFixed(0)}, p=
                        {analysis.paired_t_test.p_value.toExponential(2)} ({analysis.paired_t_test.stars})
                        {analysis.wilcoxon
                          ? ` · Wilcoxon W=${analysis.wilcoxon.w_statistic.toFixed(1)}, p=${analysis.wilcoxon.p_value.toExponential(2)} (${analysis.wilcoxon.stars})`
                          : ''}
                      </div>
                    )}
                  </div>
                )}

                {analysis.log_rank && (
                  <div className="space-y-1 border-t border-[#E2E7EF] pt-2.5 font-mono text-[11px] text-[#0F9D58]">
                    <div className="font-semibold">
                      Mantel-Cox Log-Rank χ²={analysis.log_rank.chi_squared.toFixed(2)}, df=
                      {analysis.log_rank.df.toFixed(0)}, p={analysis.log_rank.p_value.toExponential(2)} (
                      {analysis.log_rank.stars})
                    </div>
                    <div className="flex flex-wrap gap-2 text-[#475569]">
                      {analysis.log_rank.curves.map((c) => (
                        <span key={c.label}>
                          {c.label}: median=
                          {typeof c.median_survival === 'number'
                            ? c.median_survival.toFixed(1)
                            : 'NR'}
                        </span>
                      ))}
                    </div>
                  </div>
                )}

                {plotKind === 'dose_response_4pl' &&
                  analysis.series_fits &&
                  analysis.series_fits.some((s) => s.four_pl) && (
                    <div className="space-y-1 border-t border-[#E2E7EF] pt-2.5 font-mono text-[11px] text-[#1A73E8]">
                      {analysis.series_fits.map(
                        (s) =>
                          s.four_pl && (
                            <div key={s.name}>
                              {s.name} (4PL): IC50={s.four_pl.ic50.toPrecision(4)} · Hill=
                              {s.four_pl.hill_slope.toFixed(2)} · Top={s.four_pl.top.toFixed(1)} · R²=
                              {s.four_pl.r_squared.toFixed(4)}
                            </div>
                          )
                      )}
                    </div>
                  )}

                {plotKind === 'michaelis_menten' &&
                  analysis.series_fits &&
                  analysis.series_fits.some((s) => s.michaelis_menten) && (
                    <div className="space-y-1 border-t border-[#E2E7EF] pt-2.5 font-mono text-[11px] text-[#1A73E8]">
                      {analysis.series_fits.map(
                        (s) =>
                          s.michaelis_menten && (
                            <div key={s.name}>
                              {s.name} (MM): Vmax={s.michaelis_menten.v_max.toFixed(2)} · Km=
                              {s.michaelis_menten.k_m.toFixed(2)} · R²=
                              {s.michaelis_menten.r_squared.toFixed(4)}
                            </div>
                          )
                      )}
                    </div>
                  )}
              </div>
            )}
          </div>

          <div className="flex flex-col gap-3.5 lg:col-span-6">
            <div className="flex flex-wrap items-center gap-1.5 text-xs">
              {(
                [
                  ['bar_with_points', 'Bar + Points'],
                  ['box_whisker', 'Box & Whisker'],
                  ['violin', 'Violin KDE'],
                  ['heatmap', 'Clustered Heatmap'],
                  ['dose_response_4pl', '4PL Dose-Response'],
                  ['michaelis_menten', 'Michaelis-Menten'],
                  ['linear_fit', 'Linear Fit'],
                  ['kaplan_meier', 'Kaplan-Meier'],
                ] as const
              ).map(([kind, label]) => (
                <button
                  key={kind}
                  type="button"
                  onClick={() => setPlotKind(kind)}
                  className={`rounded-lg border px-2.5 py-1 font-medium transition ${
                    plotKind === kind
                      ? 'border-[#1A73E8] bg-[#E8F1FD] text-[#1A73E8]'
                      : 'border-[#E2E7EF] bg-white text-[#475569] hover:bg-[#F7F8FA]'
                  }`}
                >
                  {label}
                </button>
              ))}
            </div>

            <div className="flex h-80 items-center justify-center rounded-xl border border-[#E2E7EF] bg-[#FAFBFD] p-4 shadow-inner">
              {errorText ? (
                <div className="p-3 text-xs text-rose-600">{errorText}</div>
              ) : analysis ? (
                <img
                  src={`data:image/svg+xml;charset=utf-8,${encodeURIComponent(analysis.svg)}`}
                  alt={dataset.title}
                  className="h-full w-full rounded bg-white object-contain p-1 shadow-xs"
                />
              ) : null}
            </div>

            <div className="flex flex-wrap items-center gap-4 rounded-xl border border-[#E2E7EF] bg-[#FAFBFD] px-3.5 py-2.5 text-xs text-[#334155]">
              <label className="flex items-center gap-1.5">
                <span className="font-medium">Error Bars</span>
                <select
                  value={style.error_bar_mode}
                  onChange={(e) =>
                    setStyle({ ...style, error_bar_mode: e.target.value as 'sd' | 'sem' })
                  }
                  className="rounded-md border border-[#D8E0EA] bg-white px-2 py-0.5 text-[#111827]"
                >
                  <option value="sd">SD</option>
                  <option value="sem">SEM</option>
                </select>
              </label>
              <label className="flex items-center gap-1.5">
                <input
                  type="checkbox"
                  checked={style.show_individual_points}
                  onChange={(e) =>
                    setStyle({ ...style, show_individual_points: e.target.checked })
                  }
                  className="accent-[#1A73E8]"
                />
                Show Points
              </label>
              <label className="flex items-center gap-1.5">
                <input
                  type="checkbox"
                  checked={style.show_significance}
                  onChange={(e) =>
                    setStyle({ ...style, show_significance: e.target.checked })
                  }
                  className="accent-[#1A73E8]"
                />
                P-Value Brackets
              </label>
              <label className="flex items-center gap-1.5">
                <span className="font-medium">Font</span>
                <input
                  type="number"
                  min={5}
                  max={14}
                  step={0.5}
                  value={style.font_size_pt}
                  onChange={(e) =>
                    setStyle({ ...style, font_size_pt: Number(e.target.value) || 7.0 })
                  }
                  className="w-14 rounded-md border border-[#D8E0EA] bg-white px-1.5 py-0.5 font-mono text-[#111827]"
                />
                <span>pt</span>
              </label>
            </div>

            <div className="mt-auto flex items-center justify-between gap-3 border-t border-[#E2E7EF] pt-3 text-xs">
              <span className="min-w-0 truncate text-[#64748B]">{statusNote ?? 'Edit any cell for instant WASM recalculation'}</span>
              <div className="flex shrink-0 gap-2">
                <button
                  type="button"
                  data-testid="btn-download-plot-svg"
                  disabled={!analysis}
                  onClick={handleDownloadStandaloneSvg}
                  className="whitespace-nowrap rounded-lg border border-[#E2E7EF] bg-white px-3 py-1.5 font-medium text-[#334155] transition hover:bg-[#F7F8FA] disabled:opacity-40"
                >
                  Download SVG
                </button>
                <button
                  type="button"
                  onClick={onClose}
                  className="whitespace-nowrap rounded-lg border border-[#E2E7EF] bg-white px-3 py-1.5 font-medium text-[#475569] transition hover:bg-[#F7F8FA]"
                >
                  Cancel
                </button>
                <button
                  type="button"
                  disabled={Boolean(errorText) || !analysis}
                  onClick={() =>
                    onCommit({
                      plotId: initialPlot?.id ?? `plot_${Date.now()}`,
                      dataset,
                      plotKind,
                      style,
                    })
                  }
                  className="whitespace-nowrap rounded-lg bg-[#1A73E8] px-4 py-1.5 font-semibold text-white shadow-sm transition hover:bg-[#155EC0] disabled:opacity-40"
                >
                  {initialPlot ? 'Update Live Plot' : 'Insert Live Plot'}
                </button>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
