use thiserror::Error;

#[derive(Debug, Error)]
pub enum Mol3dError {
    #[error("structure contains no parseable atoms")]
    EmptyStructure,
    #[error("failed to parse molecular structure: {0}")]
    ParseError(String),
}
