use std::io::{Cursor, Read};

use calamine::{Data, Reader, Xlsx};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::StatsError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DatasetKind {
    ColumnGroups,
    XyReplicates,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DataGroup {
    pub name: String,
    pub rows: Vec<Vec<Option<f64>>>,
    pub excluded: Vec<Vec<bool>>,
}

impl DataGroup {
    pub fn from_column_values(name: impl Into<String>, values: Vec<f64>) -> Self {
        let len = values.len();
        Self {
            name: name.into(),
            rows: values.into_iter().map(|v| vec![Some(v)]).collect(),
            excluded: vec![vec![false]; len],
        }
    }

    pub fn active_values(&self) -> Vec<f64> {
        let mut out = Vec::new();
        for (r_idx, row) in self.rows.iter().enumerate() {
            for (c_idx, cell) in row.iter().enumerate() {
                let is_excluded = self
                    .excluded
                    .get(r_idx)
                    .and_then(|r| r.get(c_idx))
                    .copied()
                    .unwrap_or(false);
                if !is_excluded
                    && let Some(val) = cell
                    && val.is_finite()
                {
                    out.push(*val);
                }
            }
        }
        out
    }

    pub fn row_active_values(&self, row_idx: usize) -> Vec<f64> {
        let Some(row) = self.rows.get(row_idx) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (c_idx, cell) in row.iter().enumerate() {
            let is_excluded = self
                .excluded
                .get(row_idx)
                .and_then(|r| r.get(c_idx))
                .copied()
                .unwrap_or(false);
            if !is_excluded
                && let Some(val) = cell
                && val.is_finite()
            {
                out.push(*val);
            }
        }
        out
    }

    pub fn set_excluded(&mut self, row_idx: usize, rep_idx: usize, value: bool) {
        if let Some(row) = self.excluded.get_mut(row_idx)
            && let Some(slot) = row.get_mut(rep_idx)
        {
            *slot = value;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DatasetTable {
    pub id: String,
    pub title: String,
    pub source_format: String,
    pub kind: DatasetKind,
    pub x_label: String,
    pub y_label: String,
    pub x_values: Vec<f64>,
    #[serde(default)]
    pub row_labels: Vec<String>,
    pub groups: Vec<DataGroup>,
}

impl DatasetTable {
    pub fn xy_points(&self, group_index: usize) -> Vec<(f64, f64)> {
        let Some(group) = self.groups.get(group_index) else {
            return Vec::new();
        };
        let mut pts = Vec::new();
        for (r_idx, &x) in self.x_values.iter().enumerate() {
            for y in group.row_active_values(r_idx) {
                pts.push((x, y));
            }
        }
        pts
    }
}

pub fn parse_csv(
    id: impl Into<String>,
    title: impl Into<String>,
    raw_csv: &str,
) -> Result<DatasetTable, StatsError> {
    let lines: Vec<&str> = raw_csv
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if lines.len() < 2 {
        return Err(StatsError::ParseError(
            "CSV requires a header row and at least one data row".to_string(),
        ));
    }

    let delimiter = if lines[0].contains('\t') { '\t' } else { ',' };
    let headers: Vec<String> = lines[0]
        .split(delimiter)
        .map(|h| h.trim().trim_matches('"').to_string())
        .collect();
    if headers.is_empty() {
        return Err(StatsError::ParseError("empty CSV header".to_string()));
    }

    let mut matrix: Vec<Vec<Option<f64>>> = Vec::new();
    for line in &lines[1..] {
        let row: Vec<Option<f64>> = line
            .split(delimiter)
            .map(|tok| tok.trim().trim_matches('"').parse::<f64>().ok())
            .collect();
        matrix.push(row);
    }

    build_dataset_from_matrix(id.into(), title.into(), "csv".to_string(), headers, matrix)
}

pub fn parse_xlsx_bytes(
    id: impl Into<String>,
    title: impl Into<String>,
    bytes: &[u8],
) -> Result<DatasetTable, StatsError> {
    let mut workbook: Xlsx<_> =
        Xlsx::new(Cursor::new(bytes)).map_err(|e| StatsError::ParseError(e.to_string()))?;
    let sheet_name = workbook
        .sheet_names()
        .first()
        .cloned()
        .ok_or_else(|| StatsError::ParseError("XLSX workbook has no sheets".to_string()))?;
    let range = workbook
        .worksheet_range(&sheet_name)
        .map_err(|e| StatsError::ParseError(e.to_string()))?;

    let mut rows_iter = range.rows();
    let header_row = rows_iter
        .next()
        .ok_or_else(|| StatsError::ParseError("XLSX sheet is empty".to_string()))?;
    let headers: Vec<String> = header_row.iter().map(cell_to_string).collect();

    let mut matrix = Vec::new();
    for row in rows_iter {
        let vals: Vec<Option<f64>> = row.iter().map(cell_to_f64).collect();
        if vals.iter().any(Option::is_some) {
            matrix.push(vals);
        }
    }

    build_dataset_from_matrix(id.into(), title.into(), "xlsx".to_string(), headers, matrix)
}

pub fn parse_pzfx(
    id: impl Into<String>,
    raw_xml: &str,
) -> Result<DatasetTable, StatsError> {
    let table_block = extract_first_tag_body(raw_xml, "Table")
        .ok_or_else(|| StatsError::ParseError("missing <Table> in .pzfx".to_string()))?;
    let title = extract_first_tag_body(table_block, "Title")
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "Prism Table".to_string());

    let mut x_values = Vec::new();
    let mut x_label = "X".to_string();
    if let Some(x_col) = extract_first_tag_body(table_block, "XColumn") {
        if let Some(t) = extract_first_tag_body(x_col, "Title") {
            x_label = t.trim().to_string();
        }
        if let Some(sub) = extract_first_tag_body(x_col, "Subcolumn") {
            for (val, _) in parse_pzfx_d_elements(sub) {
                if let Some(v) = val {
                    x_values.push(v);
                }
            }
        }
    }

    let mut groups = Vec::new();
    for y_col in extract_all_tag_bodies(table_block, "YColumn") {
        let g_name = extract_first_tag_body(y_col, "Title")
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|| format!("Group {}", groups.len() + 1));
        let subcolumns = extract_all_tag_bodies(y_col, "Subcolumn");
        let parsed_subs: Vec<Vec<(Option<f64>, bool)>> = subcolumns
            .into_iter()
            .map(parse_pzfx_d_elements)
            .collect();
        let row_count = parsed_subs.iter().map(Vec::len).max().unwrap_or(0);
        let rep_count = parsed_subs.len().max(1);
        let mut rows = vec![vec![None; rep_count]; row_count];
        let mut excluded = vec![vec![false; rep_count]; row_count];

        for (rep_idx, sub) in parsed_subs.iter().enumerate() {
            for (row_idx, &(val, excl)) in sub.iter().enumerate() {
                rows[row_idx][rep_idx] = val;
                excluded[row_idx][rep_idx] = excl;
            }
        }

        groups.push(DataGroup {
            name: g_name,
            rows,
            excluded,
        });
    }

    if groups.is_empty() {
        return Err(StatsError::ParseError("no <YColumn> found in .pzfx".to_string()));
    }

    let kind = if x_values.is_empty() {
        DatasetKind::ColumnGroups
    } else {
        DatasetKind::XyReplicates
    };

    Ok(DatasetTable {
        id: id.into(),
        title,
        source_format: "pzfx".to_string(),
        kind,
        x_label,
        y_label: "Response".to_string(),
        x_values,
        row_labels: Vec::new(),
        groups,
    })
}

pub fn parse_prism_zip_bytes(
    id: impl Into<String>,
    bytes: &[u8],
) -> Result<DatasetTable, StatsError> {
    let mut archive =
        zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| StatsError::ParseError(e.to_string()))?;
    let entry_names: Vec<String> = (0..archive.len())
        .filter_map(|i| archive.by_index(i).ok().map(|f| f.name().to_string()))
        .collect();

    for name in &entry_names {
        if name.ends_with(".pzfx") {
            let mut text = String::new();
            archive
                .by_name(name)
                .map_err(|e| StatsError::ParseError(e.to_string()))?
                .read_to_string(&mut text)
                .map_err(|e| StatsError::ParseError(e.to_string()))?;
            let mut table = parse_pzfx(id, &text)?;
            table.source_format = "prism".to_string();
            return Ok(table);
        }
    }

    for name in &entry_names {
        if name.ends_with(".json") && (name.contains("table") || name.contains("data")) {
            let mut text = String::new();
            archive
                .by_name(name)
                .map_err(|e| StatsError::ParseError(e.to_string()))?
                .read_to_string(&mut text)
                .map_err(|e| StatsError::ParseError(e.to_string()))?;
            if let Ok(value) = serde_json::from_str::<Value>(&text)
                && let Ok(mut table) = parse_prism_json_table(id.into(), &value)
            {
                table.source_format = "prism".to_string();
                return Ok(table);
            }
            return Err(StatsError::ParseError(
                "unsupported JSON table layout in .prism archive".to_string(),
            ));
        }
    }

    Err(StatsError::ParseError(
        "no data table found in Prism 10 .prism archive".to_string(),
    ))
}

pub fn sample_rnaseq_heatmap_dataset() -> DatasetTable {
    DatasetTable {
        id: "rnaseq_heatmap_01".to_string(),
        title: "Interferon RNA-Seq Expression Heatmap".to_string(),
        source_format: "sample".to_string(),
        kind: DatasetKind::ColumnGroups,
        x_label: "Sample".to_string(),
        y_label: "Gene".to_string(),
        x_values: Vec::new(),
        row_labels: vec![
            "ISG15".to_string(),
            "MYC".to_string(),
            "IFIT1".to_string(),
            "CCND1".to_string(),
            "MX1".to_string(),
            "CDK4".to_string(),
            "STAT1".to_string(),
            "OAS1".to_string(),
        ],
        groups: vec![
            DataGroup::from_column_values("Ctrl 1", vec![2.1, 8.8, 1.9, 7.9, 2.3, 8.2, 3.0, 2.0]),
            DataGroup::from_column_values("Ctrl 2", vec![2.4, 9.1, 2.1, 8.2, 2.0, 8.0, 2.8, 2.2]),
            DataGroup::from_column_values("Ctrl 3", vec![1.9, 8.6, 2.0, 7.7, 2.5, 7.9, 3.1, 1.8]),
            DataGroup::from_column_values("IFN 1", vec![9.6, 3.2, 9.2, 3.4, 8.9, 3.6, 8.5, 9.1]),
            DataGroup::from_column_values("IFN 2", vec![10.1, 2.9, 9.5, 3.1, 9.3, 3.3, 8.8, 9.4]),
            DataGroup::from_column_values("IFN 3", vec![9.3, 3.5, 8.9, 3.6, 9.0, 3.8, 8.3, 8.9]),
        ],
    }
}

pub fn sample_survival_dataset() -> DatasetTable {
    DatasetTable {
        id: "survival_km_01".to_string(),
        title: "Tumor Xenograft Kaplan-Meier Survival".to_string(),
        source_format: "sample".to_string(),
        kind: DatasetKind::XyReplicates,
        x_label: "Time (Days)".to_string(),
        y_label: "Survival (%)".to_string(),
        x_values: vec![10.0, 14.0, 18.0, 22.0, 26.0, 30.0, 36.0, 42.0, 50.0, 60.0],
        row_labels: Vec::new(),
        groups: vec![
            DataGroup {
                name: "Vehicle Control".to_string(),
                rows: vec![
                    vec![Some(1.0), Some(1.0)],
                    vec![Some(1.0), Some(1.0)],
                    vec![Some(1.0), Some(0.0)],
                    vec![Some(1.0), Some(1.0)],
                    vec![Some(1.0), Some(1.0)],
                    vec![Some(1.0), None],
                    vec![None, None],
                    vec![None, None],
                    vec![None, None],
                    vec![None, None],
                ],
                excluded: vec![vec![false, false]; 10],
            },
            DataGroup {
                name: "CAR-T + Anti-PD-1".to_string(),
                rows: vec![
                    vec![None, None],
                    vec![None, None],
                    vec![Some(0.0), None],
                    vec![Some(1.0), None],
                    vec![None, None],
                    vec![Some(0.0), Some(1.0)],
                    vec![Some(1.0), None],
                    vec![Some(0.0), Some(1.0)],
                    vec![Some(0.0), Some(0.0)],
                    vec![Some(0.0), Some(0.0)],
                ],
                excluded: vec![vec![false, false]; 10],
            },
        ],
    }
}

pub fn sample_dose_response_dataset() -> DatasetTable {
    DatasetTable {
        id: "dose_response_01".to_string(),
        title: "GPCR Agonist Dose-Response (4PL)".to_string(),
        source_format: "pzfx".to_string(),
        kind: DatasetKind::XyReplicates,
        x_label: "Agonist [nM]".to_string(),
        y_label: "Ca²⁺ Flux (% Max)".to_string(),
        x_values: vec![0.03, 0.1, 0.3, 1.0, 3.0, 10.0, 30.0, 100.0, 300.0],
        row_labels: Vec::new(),
        groups: vec![
            DataGroup {
                name: "WT GPCR".to_string(),
                rows: vec![
                    vec![Some(4.2), Some(5.1), Some(3.8)],
                    vec![Some(6.0), Some(5.4), Some(6.8)],
                    vec![Some(11.5), Some(12.8), Some(10.9)],
                    vec![Some(24.1), Some(26.0), Some(23.5)],
                    vec![Some(49.2), Some(52.1), Some(48.0)],
                    vec![Some(76.4), Some(78.9), Some(75.1)],
                    vec![Some(91.2), Some(93.4), Some(90.5)],
                    vec![Some(96.8), Some(98.1), Some(97.0)],
                    vec![Some(98.5), Some(99.2), Some(97.9)],
                ],
                excluded: vec![vec![false; 3]; 9],
            },
            DataGroup {
                name: "Mutant E134Q".to_string(),
                rows: vec![
                    vec![Some(3.1), Some(3.6), Some(2.9)],
                    vec![Some(3.5), Some(4.0), Some(3.2)],
                    vec![Some(4.8), Some(5.1), Some(4.5)],
                    vec![Some(7.2), Some(8.0), Some(6.9)],
                    vec![Some(14.5), Some(16.1), Some(13.8)],
                    vec![Some(31.2), Some(33.4), Some(29.8)],
                    vec![Some(57.4), Some(60.2), Some(56.1)],
                    vec![Some(81.0), Some(83.5), Some(79.6)],
                    vec![Some(91.8), Some(93.1), Some(90.4)],
                ],
                excluded: vec![vec![false; 3]; 9],
            },
        ],
    }
}

pub fn sample_anova_groups_dataset() -> DatasetTable {
    DatasetTable {
        id: "anova_groups_01".to_string(),
        title: "Cytokine Secretion by Treatment (One-Way ANOVA)".to_string(),
        source_format: "csv".to_string(),
        kind: DatasetKind::ColumnGroups,
        x_label: "Condition".to_string(),
        y_label: "IFN-γ (pg/mL)".to_string(),
        x_values: Vec::new(),
        row_labels: Vec::new(),
        groups: vec![
            DataGroup::from_column_values("Vehicle", vec![12.4, 14.1, 11.8, 13.5, 12.9, 13.8]),
            DataGroup::from_column_values("Low Dose", vec![28.6, 31.2, 27.9, 30.4, 29.1, 32.0]),
            DataGroup::from_column_values("High Dose", vec![64.2, 68.5, 61.9, 66.3, 65.0, 69.1]),
        ],
    }
}

pub fn sample_michaelis_menten_dataset() -> DatasetTable {
    DatasetTable {
        id: "kinetics_mm_01".to_string(),
        title: "Enzyme Kinetics (Michaelis-Menten)".to_string(),
        source_format: "csv".to_string(),
        kind: DatasetKind::XyReplicates,
        x_label: "Substrate [μM]".to_string(),
        y_label: "Velocity (nmol/min)".to_string(),
        x_values: vec![1.0, 2.5, 5.0, 10.0, 25.0, 50.0, 100.0, 200.0],
        row_labels: Vec::new(),
        groups: vec![DataGroup {
            name: "Kinase WT".to_string(),
            rows: vec![
                vec![Some(7.4), Some(8.0)],
                vec![Some(16.8), Some(17.5)],
                vec![Some(28.9), Some(29.8)],
                vec![Some(46.2), Some(47.9)],
                vec![Some(72.1), Some(73.6)],
                vec![Some(87.4), Some(89.1)],
                vec![Some(97.5), Some(99.2)],
                vec![Some(104.0), Some(105.6)],
            ],
            excluded: vec![vec![false; 2]; 8],
        }],
    }
}

fn build_dataset_from_matrix(
    id: String,
    title: String,
    source_format: String,
    headers: Vec<String>,
    matrix: Vec<Vec<Option<f64>>>,
) -> Result<DatasetTable, StatsError> {
    if headers.len() >= 2 {
        let first_lower = headers[0].to_ascii_lowercase();
        let looks_like_x = first_lower.contains("conc")
            || first_lower.contains("dose")
            || first_lower.contains("time")
            || first_lower.contains("sub")
            || first_lower == "x";
        let reps_like = headers[1..]
            .iter()
            .all(|h| h.to_ascii_lowercase().starts_with("rep") || h.to_ascii_lowercase().starts_with('y'));

        if looks_like_x && reps_like {
            let mut x_values = Vec::with_capacity(matrix.len());
            let mut rows = Vec::with_capacity(matrix.len());
            let mut excluded = Vec::with_capacity(matrix.len());
            for row in &matrix {
                if let Some(Some(x)) = row.first() {
                    x_values.push(*x);
                    let reps: Vec<Option<f64>> = row[1..].to_vec();
                    excluded.push(vec![false; reps.len()]);
                    rows.push(reps);
                }
            }
            return Ok(DatasetTable {
                id,
                title,
                source_format,
                kind: DatasetKind::XyReplicates,
                x_label: headers[0].clone(),
                y_label: "Response".to_string(),
                x_values,
                row_labels: Vec::new(),
                groups: vec![DataGroup {
                    name: "Series 1".to_string(),
                    rows,
                    excluded,
                }],
            });
        }
    }

    let mut groups = Vec::with_capacity(headers.len());
    for (col_idx, name) in headers.iter().enumerate() {
        let vals: Vec<f64> = matrix
            .iter()
            .filter_map(|row| row.get(col_idx).and_then(|v| *v))
            .collect();
        groups.push(DataGroup::from_column_values(name.clone(), vals));
    }

    Ok(DatasetTable {
        id,
        title,
        source_format,
        kind: DatasetKind::ColumnGroups,
        x_label: "Group".to_string(),
        y_label: "Value".to_string(),
        x_values: Vec::new(),
        row_labels: Vec::new(),
        groups,
    })
}

fn parse_prism_json_table(id: String, value: &Value) -> Result<DatasetTable, StatsError> {
    let title = value
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("Prism 10 Table")
        .to_string();
    let x_values: Vec<f64> = value
        .get("x")
        .and_then(Value::as_array)
        .map(|arr| arr.iter().filter_map(Value::as_f64).collect())
        .unwrap_or_default();

    let mut groups = Vec::new();
    if let Some(cols) = value.get("groups").and_then(Value::as_array) {
        for col in cols {
            let name = col
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("Group")
                .to_string();
            let vals: Vec<f64> = col
                .get("values")
                .and_then(Value::as_array)
                .map(|arr| arr.iter().filter_map(Value::as_f64).collect())
                .unwrap_or_default();
            groups.push(DataGroup::from_column_values(name, vals));
        }
    }

    if groups.is_empty() {
        return Err(StatsError::ParseError("empty Prism JSON table".to_string()));
    }

    Ok(DatasetTable {
        id,
        title,
        source_format: "prism".to_string(),
        kind: if x_values.is_empty() {
            DatasetKind::ColumnGroups
        } else {
            DatasetKind::XyReplicates
        },
        x_label: value
            .get("x_label")
            .and_then(Value::as_str)
            .unwrap_or("Group")
            .to_string(),
        y_label: value
            .get("y_label")
            .and_then(Value::as_str)
            .unwrap_or("Value")
            .to_string(),
        x_values,
        row_labels: Vec::new(),
        groups,
    })
}

fn cell_to_string(cell: &Data) -> String {
    match cell {
        Data::String(s) => s.trim().to_string(),
        Data::Float(f) => format!("{}", f),
        Data::Int(i) => format!("{}", i),
        Data::Bool(b) => format!("{}", b),
        _ => String::new(),
    }
}

fn cell_to_f64(cell: &Data) -> Option<f64> {
    match cell {
        Data::Float(f) => Some(*f),
        Data::Int(i) => Some(*i as f64),
        Data::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

fn extract_first_tag_body<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    extract_all_tag_bodies(xml, tag).into_iter().next()
}

fn extract_all_tag_bodies<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let open_prefix = format!("<{}", tag);
    let close_tag = format!("</{}>", tag);
    let mut results = Vec::new();
    let mut cursor = 0;

    while let Some(rel_start) = xml[cursor..].find(&open_prefix) {
        let start = cursor + rel_start;
        let after_name = start + open_prefix.len();
        let next_ch = xml[after_name..].chars().next();
        if !matches!(next_ch, Some('>') | Some(' ') | Some('\t') | Some('\n') | Some('\r')) {
            cursor = after_name;
            continue;
        }
        let Some(rel_open_end) = xml[after_name..].find('>') else {
            break;
        };
        let body_start = after_name + rel_open_end + 1;
        let Some(rel_close) = xml[body_start..].find(&close_tag) else {
            break;
        };
        let body_end = body_start + rel_close;
        results.push(&xml[body_start..body_end]);
        cursor = body_end + close_tag.len();
    }
    results
}

fn parse_pzfx_d_elements(subcolumn_xml: &str) -> Vec<(Option<f64>, bool)> {
    let mut out = Vec::new();
    let mut cursor = 0;
    while let Some(rel) = subcolumn_xml[cursor..].find("<d") {
        let start = cursor + rel;
        let next_ch = subcolumn_xml[start + 2..].chars().next();
        if !matches!(next_ch, Some('>') | Some(' ') | Some('/')) {
            cursor = start + 2;
            continue;
        }
        let Some(rel_gt) = subcolumn_xml[start..].find('>') else {
            break;
        };
        let open_end = start + rel_gt;
        let open_tag = &subcolumn_xml[start..=open_end];
        let excluded = open_tag.contains("Excluded=\"1\"");
        if open_tag.ends_with("/>") {
            out.push((None, excluded));
            cursor = open_end + 1;
            continue;
        }
        let body_start = open_end + 1;
        let Some(rel_close) = subcolumn_xml[body_start..].find("</d>") else {
            break;
        };
        let body = subcolumn_xml[body_start..body_start + rel_close].trim();
        out.push((body.parse::<f64>().ok(), excluded));
        cursor = body_start + rel_close + 4;
    }
    out
}
