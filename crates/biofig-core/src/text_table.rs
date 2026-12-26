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

pub fn proportional_glyph_em(ch: char) -> f64 {
    match ch {
        ' ' => 0.28,
        'i' | 'l' | 'I' | '!' | '|' | '.' | ',' | ':' | ';' | '\'' => 0.26,
        'j' | 'f' | 'r' | 't' | '(' | ')' | '[' | ']' | '/' | '\\' | '-' => 0.36,
        'm' | 'w' | 'M' | 'W' | 'Ω' | 'Δ' => 0.84,
        'A'..='Z' => 0.66,
        '0'..='9' => 0.56,
        _ => 0.54,
    }
}

pub fn measure_text_mm(text: &str, font_mm: f64, bold: bool, script: ScriptPosition) -> f64 {
    let scale = match script {
        ScriptPosition::Normal => 1.0,
        ScriptPosition::Superscript | ScriptPosition::Subscript => 0.72,
    } * if bold { 1.05 } else { 1.0 };
    text.chars().map(proportional_glyph_em).sum::<f64>() * font_mm * scale
}

impl RichTextNode {
    pub fn layout_wrapped_lines(&self) -> Vec<Vec<TextSpan>> {
        let font_mm = self.font_size_pt * MM_PER_PT;
        let max_w = self.max_width_mm.filter(|&w| w > 1.0);
        let mut lines: Vec<Vec<TextSpan>> = vec![Vec::new()];
        let mut current_w = 0.0_f64;

        for span in &self.spans {
            let mut segments = span.text.split('\n').peekable();
            while let Some(seg) = segments.next() {
                if !seg.is_empty() {
                    if let Some(limit) = max_w {
                        for token in split_preserving_spaces(seg) {
                            let tok_w = measure_text_mm(token, font_mm, span.bold, span.script);
                            if current_w > 0.0 && current_w + tok_w > limit && !token.trim().is_empty() {
                                lines.push(Vec::new());
                                current_w = 0.0;
                            }
                            let trimmed = if current_w == 0.0 {
                                token.trim_start()
                            } else {
                                token
                            };
                            if !trimmed.is_empty() {
                                let w = measure_text_mm(trimmed, font_mm, span.bold, span.script);
                                push_span_chunk(lines.last_mut().unwrap(), span, trimmed);
                                current_w += w;
                            }
                        }
                    } else {
                        let w = measure_text_mm(seg, font_mm, span.bold, span.script);
                        push_span_chunk(lines.last_mut().unwrap(), span, seg);
                        current_w += w;
                    }
                }
                if segments.peek().is_some() {
                    lines.push(Vec::new());
                    current_w = 0.0;
                }
            }
        }

        if lines.is_empty() {
            lines.push(Vec::new());
        }
        lines
    }

    pub fn bounding_box(&self) -> RectMm {
        let glyph_h = self.font_size_pt * MM_PER_PT;
        let lines = self.layout_wrapped_lines();
        let max_line_w = lines
            .iter()
            .map(|line| {
                line.iter()
                    .map(|s| measure_text_mm(&s.text, glyph_h, s.bold, s.script))
                    .sum::<f64>()
            })
            .fold(6.0_f64, f64::max);
        let width = self.max_width_mm.map(|m| max_line_w.min(m)).unwrap_or(max_line_w);
        let height = lines.len().max(1) as f64 * glyph_h * self.line_height.max(1.1);
        RectMm::new(self.position.x, self.position.y, width, height)
    }

    pub fn plain_text(&self) -> String {
        self.spans.iter().map(|s| s.text.as_str()).collect()
    }
}

fn split_preserving_spaces(input: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let start = i;
        let is_ws = bytes[i].is_ascii_whitespace();
        while i < bytes.len() && bytes[i].is_ascii_whitespace() == is_ws {
            i += 1;
        }
        out.push(&input[start..i]);
    }
    out
}

fn push_span_chunk(line: &mut Vec<TextSpan>, template: &TextSpan, text: &str) {
    if let Some(last) = line.last_mut()
        && last.bold == template.bold
        && last.italic == template.italic
        && last.script == template.script
        && last.color == template.color
        && last.hyperlink == template.hyperlink
    {
        last.text.push_str(text);
        return;
    }
    line.push(TextSpan {
        text: text.to_string(),
        bold: template.bold,
        italic: template.italic,
        script: template.script,
        color: template.color.clone(),
        hyperlink: template.hyperlink.clone(),
    });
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

        let font_mm = self.font_size_pt * MM_PER_PT;
        let glyphs: Vec<(char, f64)> = self
            .text
            .chars()
            .map(|ch| (ch, proportional_glyph_em(ch) * font_mm + self.letter_spacing_mm))
            .collect();
        let total_text_len: f64 = glyphs.iter().map(|(_, adv)| *adv).sum();
        let start_s = ((total - total_text_len) * 0.5).max(0.0);

        let mut placed = Vec::with_capacity(glyphs.len());
        let mut cursor = start_s;
        for (ch, adv) in glyphs {
            let center_s = cursor + 0.5 * adv;
            cursor += adv;
            if center_s > total {
                break;
            }
            if let Some(sample) = index.sample_at(center_s) {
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
