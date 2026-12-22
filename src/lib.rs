//! Cross-checks the documents of one export shipment.
//!
//! The pipeline is a straight line: each parser in [`parse`] returns a
//! [`model::DocView`], [`checks::run_all`] compares the three views, and
//! [`report`] prints the findings.

pub mod checks;
pub mod cnpj;
pub mod error;
pub mod history;
pub mod model;
pub mod parse;
pub mod report;
