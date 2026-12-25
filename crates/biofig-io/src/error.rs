use thiserror::Error;

#[derive(Debug, Error)]
pub enum IoError {
    #[error("filesystem error: {0}")]
    Filesystem(#[from] std::io::Error),
    #[error("json serialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("svg normalization error: {0}")]
    Normalize(#[from] biofig_normalize::NormalizeError),
    #[error("3D molecular structure error: {0}")]
    Mol3d(#[from] biofig_mol3d::Mol3dError),
    #[error("svg parse error: {0}")]
    SvgParse(String),
    #[error("pdf export error: {0}")]
    PdfExport(String),
    #[error("raster encoding error: {0}")]
    RasterEncode(String),
    #[error("sqlite registry error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("preflight check failed with {0} error(s)")]
    PreflightBlocked(usize),
}
