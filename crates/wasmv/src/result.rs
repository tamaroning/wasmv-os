use thiserror::Error;

pub type WasmVResult<T> = std::result::Result<T, WasmVError>;

#[derive(Debug, Error)]
pub enum WasmVError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}
