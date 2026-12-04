#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum EngineError {
    #[error(transparent)]
    IoError(#[from] std::io::Error),

    #[error(transparent)]
    SerdeJsonError(#[from] serde_json::Error),

    #[error("General error: {0}")]
    GeneralError(&'static str),

    #[error("Window system: {0}")]
    Window(String),

    #[error("GPU initialization: {0}")]
    Gpu(String),
}

pub type Result<T> = std::result::Result<T, EngineError>;
