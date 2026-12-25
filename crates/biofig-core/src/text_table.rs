use serde::{Deserialize, Serialize};

use crate::curve::{ArcLengthIndex, BezierPath};
use crate::units::{MM_PER_PT, PointMm, RectMm};

pub const SCIENTIFIC_SYMBOLS: &[(&str, &str)] = &[
    ("alpha", "α"),
    ("beta", "β"),
    ("gamma", "γ"),
    ("delta", "Δ"),
    ("kappa", "κ"),
    ("lambda", "λ"),
    ("mu", "μ"),
    ("sigma", "σ"),
    ("omega", "Ω"),
    ("plus_minus", "±"),
    ("leq", "≤"),
    ("geq", "≥"),
    ("approx", "≈"),
    ("times", "×"),
    ("degree", "°"),
    ("angstrom", "Å"),
    ("right_arrow", "→"),
    ("equilibrium", "⇌"),
    ("infinity", "∞"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScriptPosition {
    Normal,
    Superscript,
    Subscript,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextSpan {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub script: ScriptPosition,
    pub color: Option<String>,
    pub hyperlink: Option<String>,
}

impl TextSpan {
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            bold: false,
            italic: false,
            script: ScriptPosition::Normal,
            color: None,
            hyperlink: None,
        }
    }

    pub fn bold(text: impl Into<String>) -> Self {
        Self {
            bold: true,
            ..Self::plain(text)
        }
    }

    pub fn superscript(text: impl Into<String>) -> Self {
        Self {
            script: ScriptPosition::Superscript,
            ..Self::plain(text)
        }
    }

    pub fn subscript(text: impl Into<String>) -> Self {
        Self {
            script: ScriptPosition::Subscript,
            ..Self::plain(text)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RichTextNode {
    pub id: String,
    pub position: PointMm,
    pub font_family: String,
    pub font_size_pt: f64,
    pub line_height: f64,
    pub default_color: String,
    pub align: TextAlign,
    pub max_width_mm: Option<f64>,
    pub spans: Vec<TextSpan>,
}

impl RichTextNode {
    pub fn bounding_box(&self) -> RectMm {
        let char_count: usize = self.spans.iter().map(|s| s.text.chars().count()).sum();
        let glyph_h = self.font_size_pt * MM_PER_PT;
        let approx_w = (char_count as f64 * glyph_h * 0.56).max(6.0);
        let width = self.max_width_mm.map(|m| approx_w.min(m)).unwrap_or(approx_w);
        let lines = (approx_w / width).ceil().max(1.0);
        let height = lines * glyph_h * self.line_height.max(1.1);
        RectMm::new(self.position.x, self.position.y, width, height)
    }

    pub fn plain_text(&self) -> String {
        self.spans.iter().map(|s| s.text.as_str()).collect()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CurvedTextNode {
    pub id: String,
    pub path: BezierPath,
    pub text: String,
    pub font_family: String,
    pub font_size_pt: f64,
    pub color: String,
    pub letter_spacing_mm: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlacedGlyph {
    pub ch: char,
    pub position: PointMm,
    pub rotation_rad: f64,
}

impl CurvedTextNode {
    pub fn layout_glyphs(&self) -> Vec<PlacedGlyph> {
        let index = ArcLengthIndex::build(&self.path);
        let total = index.total_length();
        if total <= 1e-3 || self.text.is_empty() {
            return Vec::new();
        }

        let glyph_advance = self.font_size_pt * MM_PER_PT * 0.58 + self.letter_spacing_mm;
        let chars: Vec<char> = self.text.chars().collect();
        let total_text_len = chars.len() as f64 * glyph_advance;
        let start_s = ((total - total_text_len) * 0.5).max(0.0);

        let mut placed = Vec::with_capacity(chars.len());
        for (idx, ch) in chars.into_iter().enumerate() {
            let s = start_s + (idx as f64 + 0.5) * glyph_advance;
            if s > total {
                break;
            }
            if let Some(sample) = index.sample_at(s) {
                placed.push(PlacedGlyph {
                    ch,
                    position: sample.position,
                    rotation_rad: sample.tangent.y.atan2(sample.tangent.x),
                });
            }
        }
        placed
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TableCell {
    pub row: usize,
    pub col: usize,
    pub row_span: usize,
    pub col_span: usize,
    pub text: String,
    pub bold: bool,
    pub background_color: Option<String>,
    pub align: TextAlign,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TableNode {
    pub id: String,
    pub position: PointMm,
    pub col_widths_mm: Vec<f64>,
    pub row_heights_mm: Vec<f64>,
    pub font_family: String,
    pub font_size_pt: f64,
    pub border_color: String,
    pub text_color: String,
    pub header_bg_color: String,
    pub cells: Vec<TableCell>,
}

impl TableNode {
    pub fn bounding_box(&self) -> RectMm {
        let width: f64 = self.col_widths_mm.iter().sum();
        let height: f64 = self.row_heights_mm.iter().sum();
        RectMm::new(self.position.x, self.position.y, width, height)
    }

    pub fn cell_rect(&self, cell: &TableCell) -> Option<RectMm> {
        if cell.col >= self.col_widths_mm.len() || cell.row >= self.row_heights_mm.len() {
            return None;
        }
        let x: f64 = self.position.x + self.col_widths_mm[..cell.col].iter().sum::<f64>();
        let y: f64 = self.position.y + self.row_heights_mm[..cell.row].iter().sum::<f64>();
        let col_end = (cell.col + cell.col_span.max(1)).min(self.col_widths_mm.len());
        let row_end = (cell.row + cell.row_span.max(1)).min(self.row_heights_mm.len());
        let width: f64 = self.col_widths_mm[cell.col..col_end].iter().sum();
        let height: f64 = self.row_heights_mm[cell.row..row_end].iter().sum();
        Some(RectMm::new(x, y, width, height))
    }
}
