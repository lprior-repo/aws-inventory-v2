#[cfg(flux)]
extern crate flux_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

use crate::finance::cur_line::BillingPeriod;
use crate::finance::cur2_adapter::{Cur2Line, MAX_CUR2_ROWS};
use crate::prices::p01::{Currency, DecimalScaled, Money, PriceError};
use thiserror::Error;

mod core;
mod decision;

#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_BEDROCK_MODEL_ID_BYTES: usize = 4096;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BedrockModel<'a> {
    #[cfg_attr(flux, flux::variant(BedrockModel[0]))]
    Unknown,
    #[cfg_attr(flux, flux::variant((&'a str) -> BedrockModel[1]))]
    Known(&'a str),
}

#[cfg_attr(inventory_verus, verus_verify)]
impl<'a> BedrockModel<'a> {
    #[must_use]
    pub const fn model_id(self) -> Option<&'a str> {
        match self {
            Self::Unknown => None,
            Self::Known(model_id) => Some(model_id),
        }
    }

    #[must_use]
    pub const fn is_unknown(self) -> bool {
        matches!(self, Self::Unknown)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BedrockModelEvidence<'row, 'data, 'model> {
    line: &'row Cur2Line<'data>,
    model_id: &'model str,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl<'row, 'data> BedrockModelEvidence<'row, 'data, 'data> {
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result.is_ok() ==> result->Ok_0.line == line,
        result.is_ok() ==> decision::observed_model_id(line) == Some(result->Ok_0.model_id),
        result.is_err() ==> result->Err_0.row_number == line.row_number(),
    ))]
    pub fn for_line(line: &'row Cur2Line<'data>) -> Result<Self, BedrockSpendError> {
        if !decision::is_bedrock_inference_usage(line) {
            return Err(BedrockSpendError::NotBedrockInferenceUsage {
                row_number: line.row_number(),
            });
        }
        let model_id =
            decision::observed_model_id(line).ok_or_else(|| BedrockSpendError::InvalidModelId {
                row_number: line.row_number(),
            })?;
        Ok(Self { line, model_id })
    }

    #[must_use]
    pub const fn row_number(self) -> usize {
        self.line.row_number()
    }

    #[must_use]
    pub const fn model_id(self) -> &'data str {
        self.model_id
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BedrockSpendKey<'a, 'model> {
    model: BedrockModel<'model>,
    payer_account: &'a str,
    usage_account: Option<&'a str>,
    region: &'a str,
    resource_id: Option<&'a str>,
    period: BillingPeriod<'a>,
    currency: Currency,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl<'a, 'model> BedrockSpendKey<'a, 'model> {
    read_fields! {
        const_take model: BedrockModel<'model>;
        const_take payer_account: &'a str;
        const_take usage_account: Option<&'a str>;
        const_take region: &'a str;
        const_take resource_id: Option<&'a str>;
        const_take period: BillingPeriod<'a>;
        const_take currency: Currency;
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BedrockSpendTotal<'a, 'model> {
    key: BedrockSpendKey<'a, 'model>,
    usage_amount: DecimalScaled,
    spend: Money,
    sources: Vec<BedrockSpendSource<'a>>,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl<'a, 'model> BedrockSpendTotal<'a, 'model> {
    read_fields! {
        const_value key: BedrockSpendKey<'a, 'model>;
        const_value usage_amount: DecimalScaled;
        const_value spend: Money;
        borrow sources: &[BedrockSpendSource<'a>];
    }

    #[must_use]
    pub const fn source_count(&self) -> usize {
        self.sources.len()
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == matches!(self.key.model, BedrockModel::Known(_)),
    ))]
    #[must_use]
    pub const fn usage_model_known(&self) -> bool {
        matches!(self.key.model, BedrockModel::Known(_))
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BedrockSpendSource<'a> {
    row_number: usize,
    line_item_type: &'a str,
    usage: &'a str,
    usage_amount: DecimalScaled,
    amount: Money,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl<'a> BedrockSpendSource<'a> {
    read_fields! {
        const_take row_number: usize;
        const_take line_item_type: &'a str;
        const_take usage: &'a str;
        const_take usage_amount: DecimalScaled;
        const_take amount: Money;
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BedrockSpendReport<'a, 'model> {
    totals: Vec<BedrockSpendTotal<'a, 'model>>,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl<'a, 'model> BedrockSpendReport<'a, 'model> {
    #[must_use]
    pub fn totals(&self) -> &[BedrockSpendTotal<'a, 'model>] {
        &self.totals
    }

    #[must_use]
    pub fn has_unknown_model(&self) -> bool {
        self.totals.iter().any(|total| total.key.model.is_unknown())
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(complete: bool))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BedrockSpendOutcome<'a, 'model> {
    #[cfg_attr(flux, flux::field(bool[complete]))]
    complete: bool,
    report: BedrockSpendReport<'a, 'model>,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl<'a, 'model> BedrockSpendOutcome<'a, 'model> {
    #[must_use]
    pub const fn is_complete(&self) -> bool {
        self.complete
    }

    #[must_use]
    pub const fn report(&self) -> &BedrockSpendReport<'a, 'model> {
        &self.report
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum BedrockSpendError {
    #[error("Bedrock input has more than {MAX_CUR2_ROWS} CUR2 rows")]
    TooManyLines,
    #[error("model evidence has {evidence} entries for {lines} CUR2 rows")]
    EvidenceCountMismatch { lines: usize, evidence: usize },
    #[error("model evidence does not match CUR2 row {row_number}")]
    EvidenceScopeMismatch { row_number: usize },
    #[error("CUR2 row {row_number} is not a Bedrock inference usage line")]
    NotBedrockInferenceUsage { row_number: usize },
    #[error("CUR2 row {row_number} has no recognized Bedrock model identifier")]
    InvalidModelId { row_number: usize },
    #[error("could not reserve space for Bedrock spend results")]
    AllocationFailure,
    #[error("Bedrock spend group has no source rows")]
    EmptyGroup,
    #[error("spend arithmetic failed at CUR2 row {row_number}: {source}")]
    Spend {
        row_number: usize,
        #[source]
        source: PriceError,
    },
}

#[cfg_attr(inventory_verus, verus_verify)]
pub fn aggregate_bedrock_spend<'row, 'data, 'model>(
    lines: &'row [Cur2Line<'data>],
    model_evidence: &[Option<BedrockModelEvidence<'row, 'data, 'model>>],
) -> Result<BedrockSpendOutcome<'data, 'model>, BedrockSpendError> {
    decision::aggregate(lines, model_evidence)
}
