use thiserror::Error;

#[derive(Debug, Error)]
pub enum NormalizeError {
    #[error("failed to parse SVG document: {0}")]
    SvgParse(String),
}
