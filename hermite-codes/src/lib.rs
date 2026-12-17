#![forbid(unsafe_code)]
#![warn(missing_docs)]

//! Эрмитовы коды над конечными полями.

mod configurator;
mod decoder;
mod encoder;
mod error;
mod interpolation;
mod key_equation;
mod poly;

pub use configurator::{HermiteCode, HermiteConfigurator};
pub use decoder::{
    DecodeChecks, DecodeEvent, DecodeResult, DecodeStopReason, HermiteDecodeOutcome,
};
pub use error::HermiteError;
pub use poly::{BivariatePolynomial, Exponents, PolynomialError};
