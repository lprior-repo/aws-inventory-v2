use super::cur2_adapter::Cur2Line;

pub(super) mod decision;

pub use decision::Category as ChargeCategory;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CurChargeAssessment<'row, 'data> {
    line: &'row Cur2Line<'data>,
    category: ChargeCategory,
}

impl<'row, 'data> CurChargeAssessment<'row, 'data> {
    pub const fn line(self) -> &'row Cur2Line<'data> {
        self.line
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(category => ensures category == self.category,))]
    pub const fn category(self) -> ChargeCategory {
        self.category
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.category() == decision::classify(
        line.line_item_type(),
        line.reservation_arn().is_some(),
    ),
))]
pub fn classify_cur_line<'row, 'data>(
    line: &'row Cur2Line<'data>,
) -> CurChargeAssessment<'row, 'data> {
    CurChargeAssessment {
        line,
        category: decision::classify(line.line_item_type(), line.reservation_arn().is_some()),
    }
}

#[cfg(test)]
mod tests {
    use super::{ChargeCategory, classify_cur_line};
    use crate::finance::cur_line::{CurField, CurParseError};
    use crate::finance::cur2_adapter::{Cur2AdapterError, Cur2ExportRow, adapt_cur2_row};

    #[test]
    fn normalized_usage_is_validated_and_non_authoritative_for_charge_category() {
        let base = Cur2ExportRow {
            row_number: 11,
            line_item_type: Some("Usage"),
            reservation_arn: None,
            bill_billing_period_start_date: Some("2026-10-01T00:00:00Z"),
            payer_account: Some("123456789012"),
            usage_account: Some("210987654321"),
            region: Some("us-east-1"),
            service: Some("AmazonEC2"),
            usage: Some("BoxUsage:m7i.large"),
            usage_start: Some("2026-10-03T00:00:00Z"),
            usage_end: Some("2026-10-03T01:00:00Z"),
            usage_amount: Some("1"),
            amount: Some("-12.34"),
            currency: Some("USD"),
            resource_id: None,
            bedrock_model: None,
        };
        let accepted = adapt_cur2_row(&base).expect("valid CUR2 row");
        assert_eq!(accepted.normalized().usage(), "BoxUsage:m7i.large");
        assert_eq!(
            classify_cur_line(&accepted).category(),
            ChargeCategory::Usage
        );

        for (line_item_type, usage, expected) in [
            ("Usage", "ReadCapacityUnit-Hrs", ChargeCategory::Usage),
            ("Fee", "RIFee", ChargeCategory::Fee),
            ("FlatRateSubscription", "Plan", ChargeCategory::Fee),
            // AWS's CUR 2.0 table dictionary spells this type with "Flate".
            ("FlateRateSubscription", "Plan", ChargeCategory::Fee),
            (
                "FlateRateSubscriptions",
                "Plan",
                ChargeCategory::Unclassified,
            ),
            ("RIFeeX", "RIFee", ChargeCategory::Unclassified),
        ] {
            let row = Cur2ExportRow {
                line_item_type: Some(line_item_type),
                usage: Some(usage),
                ..base
            };
            let line = adapt_cur2_row(&row).expect("valid CUR2 row");
            assert_eq!(line.normalized().usage(), usage);
            assert_eq!(classify_cur_line(&line).category(), expected);
        }

        for (row_number, usage, source) in [
            (12, None, CurParseError::EmptyField(CurField::Usage)),
            (13, Some(""), CurParseError::EmptyField(CurField::Usage)),
            (
                14,
                Some("BoxUsage\u{85}"),
                CurParseError::InvalidIdentity(CurField::Usage),
            ),
        ] {
            let row = Cur2ExportRow {
                row_number,
                usage,
                ..base
            };
            assert_eq!(
                adapt_cur2_row(&row),
                Err(Cur2AdapterError::Normalization { row_number, source }),
            );
        }

        let recovered = adapt_cur2_row(&base).expect("valid CUR2 row after rejected inputs");
        assert_eq!(recovered.normalized().usage(), "BoxUsage:m7i.large");
        assert_eq!(
            classify_cur_line(&recovered).category(),
            ChargeCategory::Usage
        );
    }
}

#[cfg(kani)]
mod verification {
    use super::{ChargeCategory, classify_cur_line};
    use crate::finance::cur_line::{CurField, CurParseError};
    use crate::finance::cur2_adapter::{Cur2AdapterError, Cur2ExportRow, adapt_cur2_row};

    macro_rules! priced_case {
        ($name:ident, $kind:literal, $usage:literal, $evidence:expr, $expected:ident) => {
            #[kani::proof]
            #[kani::unwind(80)]
            fn $name() {
                let result = classify_priced_line($kind, $usage, $evidence);
                kani::cover!(result == Some(ChargeCategory::$expected), $kind);
                assert_eq!(result, Some(ChargeCategory::$expected));
            }
        };
    }

    priced_case!(priced_usage, "Usage", "RIFee", None, Usage);
    priced_case!(
        priced_upfront_reservation,
        "Fee",
        "RIFee",
        Some("arn:aws:ec2:us-east-1:123456789012:reserved-instances/ri-1"),
        Commitment
    );
    priced_case!(
        priced_recurring_reservation,
        "RIFee",
        "RIFee",
        None,
        Commitment
    );
    priced_case!(
        priced_usage_label_cannot_promote_fee,
        "Fee",
        "RIFee",
        None,
        Fee
    );
    priced_case!(
        priced_subscription,
        "FlatRateSubscription",
        "RIFee",
        None,
        Fee
    );
    priced_case!(
        priced_unknown_recurring,
        "RIFeeX",
        "RIFee",
        None,
        Unclassified
    );
    priced_case!(
        priced_commitment,
        "CommitmentFee",
        "RIFee",
        None,
        Commitment
    );
    priced_case!(
        priced_unknown_commitment,
        "CommitmentFeeX",
        "RIFee",
        None,
        Unclassified
    );

    #[kani::proof]
    #[kani::unwind(80)]
    fn production_adapter_rejects_missing_empty_and_controlled_usage() {
        let base = Cur2ExportRow {
            row_number: 11,
            line_item_type: Some("Usage"),
            reservation_arn: None,
            bill_billing_period_start_date: Some("2026-10-01T00:00:00Z"),
            payer_account: Some("123456789012"),
            usage_account: Some("210987654321"),
            region: Some("us-east-1"),
            service: Some("AmazonEC2"),
            usage: Some("BoxUsage:m7i.large"),
            usage_start: Some("2026-10-03T00:00:00Z"),
            usage_end: Some("2026-10-03T01:00:00Z"),
            usage_amount: Some("1"),
            amount: Some("-12.34"),
            currency: Some("USD"),
            resource_id: None,
            bedrock_model: None,
        };
        for (row_number, usage, source) in [
            (12, None, CurParseError::EmptyField(CurField::Usage)),
            (13, Some(""), CurParseError::EmptyField(CurField::Usage)),
            (
                14,
                Some("BoxUsage\u{85}"),
                CurParseError::InvalidIdentity(CurField::Usage),
            ),
        ] {
            let row = Cur2ExportRow {
                row_number,
                usage,
                ..base
            };
            assert_eq!(
                adapt_cur2_row(&row),
                Err(Cur2AdapterError::Normalization { row_number, source }),
            );
        }
    }

    fn classify_priced_line(
        kind: &str,
        usage: &str,
        evidence: Option<&str>,
    ) -> Option<ChargeCategory> {
        let row = Cur2ExportRow {
            row_number: 11,
            line_item_type: Some(kind),
            reservation_arn: evidence,
            bill_billing_period_start_date: Some("2026-10-01T00:00:00Z"),
            payer_account: Some("123456789012"),
            usage_account: Some("210987654321"),
            region: Some("us-east-1"),
            service: Some("AmazonEC2"),
            usage: Some(usage),
            usage_start: Some("2026-10-03T00:00:00Z"),
            usage_end: Some("2026-10-03T01:00:00Z"),
            usage_amount: Some("1"),
            amount: Some("-12.34"),
            currency: Some("USD"),
            resource_id: None,
            bedrock_model: None,
        };
        let line = adapt_cur2_row(&row).ok()?;
        let result = classify_cur_line(&line);
        assert_eq!(result.line().amount().scaled_units(), -123_400_000_000);
        assert_eq!(result.line().line_item_type(), kind);
        assert_eq!(result.line().reservation_arn(), evidence);
        assert_eq!(result.line().normalized().usage(), usage);
        assert_eq!(result.line().resource_id(), None);
        Some(result.category())
    }
}
