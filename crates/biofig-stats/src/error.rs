use thiserror::Error;

#[derive(Debug, Error)]
pub enum StatsError {
    #[error("insufficient data points for statistical calculation: {0}")]
    InsufficientData(String),
    #[error("failed to parse dataset: {0}")]
    ParseError(String),
    #[error("nonlinear regression did not converge: {0}")]
    ConvergenceFailed(String),
}
