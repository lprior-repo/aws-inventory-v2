#[cfg(inventory_verus)]
use vstd::prelude::*;

use crate::finance::charge_category::classify_cur_line;
use crate::finance::cur2_adapter::Cur2Line;
use crate::prices::p01::{DecimalScaled, Money};
use thiserror::Error;

mod decision;
#[cfg(kani)]
mod proofs;

pub use decision::CommitmentComponent;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[error("CUR2 row {row_number} has an unclassified commitment charge (kind {line_item_type})")]
pub struct UnclassifiedCommitmentCharge<'a> {
    row_number: usize,
    line_item_type: &'a str,
    amount: Money,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl<'a> UnclassifiedCommitmentCharge<'a> {
    pub const fn row_number(self) -> usize {
        self.row_number
    }

    pub const fn line_item_type(self) -> &'a str {
        self.line_item_type
    }

    pub const fn amount(self) -> Money {
        self.amount
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UtilizationEvidence(Option<DecimalScaled>);

#[cfg_attr(inventory_verus, verus_verify)]
impl UtilizationEvidence {
    pub const fn value(self) -> Option<DecimalScaled> {
        self.0
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[cfg_attr(flux, flux::invariant(1 <= code && code <= 4))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommitmentChargeAssessment {
    #[cfg_attr(flux, flux::field(CommitmentComponent[code]))]
    component: CommitmentComponent,
    amount: Money,
    utilization: UtilizationEvidence,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl CommitmentChargeAssessment {
    pub const fn component(self) -> CommitmentComponent {
        self.component
    }

    pub const fn amount(self) -> Money {
        self.amount
    }

    pub const fn utilization(self) -> UtilizationEvidence {
        self.utilization
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() ==> result->Ok_0.component != CommitmentComponent::Unclassified,
    result.is_ok() ==> result->Ok_0.amount == line.amount(),
    result.is_err() ==> result->Err_0.row_number == line.row_number(),
    result.is_err() ==> result->Err_0.line_item_type == line.line_item_type(),
    result.is_err() ==> result->Err_0.amount == line.amount(),
    result.is_ok() ==> result->Ok_0.component == decision::classify(
        line.line_item_type(), classify_cur_line(line).category(), payment_option),
    line.line_item_type()@ == "CommitmentFeeX"@ ==> result.is_err(),
))]
pub fn assess_commitment_charge<'a>(
    line: &Cur2Line<'a>,
    payment_option: &str,
    utilization_metadata: Option<DecimalScaled>,
) -> Result<CommitmentChargeAssessment, UnclassifiedCommitmentCharge<'a>> {
    let category = classify_cur_line(line).category();
    let component = decision::classify(line.line_item_type(), category, payment_option);
    if component == CommitmentComponent::Unclassified {
        return Err(UnclassifiedCommitmentCharge {
            row_number: line.row_number(),
            line_item_type: line.line_item_type(),
            amount: line.amount(),
        });
    }
    Ok(CommitmentChargeAssessment {
        component,
        amount: line.amount(),
        utilization: UtilizationEvidence(
            utilization_metadata.filter(|value| decision::utilization_valid(value.scaled_units())),
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::{CommitmentComponent, assess_commitment_charge};
    use crate::finance::cur2_adapter::{Cur2ExportRow, adapt_cur2_row};

    fn row(line_item_type: &'static str, amount: &'static str) -> Cur2ExportRow<'static> {
        Cur2ExportRow {
            row_number: 411,
            line_item_type: Some(line_item_type),
            reservation_arn: None,
            bill_billing_period_start_date: Some("2026-01-01T00:00:00Z"),
            payer_account: Some("123456789012"),
            usage_account: Some("123456789012"),
            region: Some("us-east-1"),
            service: Some("AmazonEC2"),
            usage: Some(line_item_type),
            usage_start: Some("2026-01-05T12:00:00Z"),
            usage_end: Some("2026-01-05T13:00:00Z"),
            usage_amount: Some("0"),
            amount: Some(amount),
            currency: Some("USD"),
            resource_id: None,
            bedrock_model: None,
        }
    }

    #[test]
    fn unsupported_kind_after_valid_charge_returns_identity_preserving_non_success() {
        let fee_row = row("SavingsPlanRecurringFee", "1.25");
        let fee = adapt_cur2_row(&fee_row).expect("valid fee row");
        let assessment =
            assess_commitment_charge(&fee, "No Upfront", None).expect("recognized commitment fee");
        assert_eq!(assessment.component(), CommitmentComponent::CommitmentFee);
        assert_eq!(assessment.amount().scaled_units(), 12_500_000_000);

        let unsupported_row = Cur2ExportRow {
            row_number: 412,
            ..row("CommitmentFeeX", "2.50")
        };
        let unsupported = adapt_cur2_row(&unsupported_row).expect("valid unknown-kind row");
        let rejection = assess_commitment_charge(&unsupported, "", None)
            .expect_err("unknown kind is a non-success outcome");
        assert_eq!(rejection.row_number(), 412);
        assert_eq!(rejection.line_item_type(), "CommitmentFeeX");
        assert_eq!(rejection.amount(), unsupported.amount());
        assert_eq!(rejection.amount().scaled_units(), 25_000_000_000);
        assert_ne!(assessment.component(), CommitmentComponent::Unclassified);
    }
}
