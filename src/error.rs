//! The library's error type. The underlying cause is kept as the error's
//! source, so the caller can print the whole chain.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("could not read the file")]
    Io(#[from] std::io::Error),
    #[error("invalid JSON")]
    Json(#[from] serde_json::Error),
    #[error("invalid CSV")]
    Csv(#[from] csv::Error),
    #[error("invalid XML")]
    Xml(#[from] roxmltree::Error),
    #[error("missing element <{0}>")]
    MissingElement(&'static str),
    #[error("the document has no item lines")]
    NoLines,
    #[error("{field}: \"{value}\" is not a valid number")]
    InvalidNumber { field: &'static str, value: String },
    #[error("\"{0}\" is not an 8-digit NCM")]
    InvalidNcm(String),
    #[error("\"{0}\" is not an Incoterms 2020 code")]
    InvalidIncoterm(String),
    #[error("history database error")]
    Database(#[from] rusqlite::Error),
}

pub type Result<T> = std::result::Result<T, Error>;
