//! Model-driven synthesis of AWS API responses, and an independent oracle that reads them back.
//!
//! [`Model`] interprets a Smithy JSON AST at runtime. [`respond`] produces the wire response
//! for one page of an operation, in the protocol the model declares. [`expected_rows`] and
//! [`expected_token`] parse such a response using only the model and the wire format, so a
//! generated decoder can be checked against an implementation that shares none of its state.

mod base64;
mod error;
mod generate;
mod json_out;
mod model;
mod oracle;
mod respond;
mod rng;
mod support;
mod time;
mod wire;
mod xml_out;

pub use error::{Error, Result};
pub use model::{HttpBinding, Kind, Model, Operation, Paginated, Protocol};
pub use oracle::{Expected, Row, expected_rows, expected_token, snake};
pub use respond::{Response, SynthParams, respond, respond_with_ids};
pub use wire::{parse_token, token_for};

#[cfg(test)]
mod table_check;
