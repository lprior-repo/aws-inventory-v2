use super::cur2_adapter::Cur2Line;

mod decision;

pub use decision::Category as ChargeCategory;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CurChargeAssessment<'row, 'data> {
    line: &'row Cur2Line<'data>,
    category: ChargeCategory,
}

impl<'row, 'data> CurChargeAssessment<'row, 'data> {
    pub const fn line(self) -> &'row Cur2Line<'data> {
        self.line
    }

    pub const fn category(self) -> ChargeCategory {
        self.category
    }
}

pub fn classify_cur_line<'row, 'data>(
    line: &'row Cur2Line<'data>,
) -> CurChargeAssessment<'row, 'data> {
    CurChargeAssessment {
        line,
        category: decision::classify(line.line_item_type(), line.reservation_arn().is_some()),
    }
}

#[cfg(kani)]
mod verification {
    use super::{ChargeCategory, classify_cur_line};
    use crate::finance::cur2_adapter::{Cur2ExportRow, adapt_cur2_row};

    #[kani::proof]
    #[kani::unwind(80)]
    fn classification_preserves_priced_line_and_requires_reservation_evidence() {
        let choice: u8 = kani::any();
        let (kind, evidence, expected) = match choice {
            0 => ("Usage", None, ChargeCategory::Usage),
            1 => (
                "Fee",
                Some("arn:aws:ec2:us-east-1:123456789012:reserved-instances/ri-1"),
                ChargeCategory::Commitment,
            ),
            2 => ("RIFee", None, ChargeCategory::Commitment),
            3 => ("Fee", None, ChargeCategory::Fee),
            4 => ("FlatRateSubscription", None, ChargeCategory::Fee),
            6 => ("CommitmentFee", None, ChargeCategory::Commitment),
            7 => ("CommitmentFeeX", None, ChargeCategory::Unclassified),
            _ => ("RIFeeX", None, ChargeCategory::Unclassified),
        };
        let row = Cur2ExportRow {
            row_number: 11,
            line_item_type: Some(kind),
            reservation_arn: evidence,
            bill_billing_period_start_date: Some("2026-10-01T00:00:00Z"),
            payer_account: Some("123456789012"),
            usage_account: Some("210987654321"),
            region: Some("us-east-1"),
            service: Some("AmazonEC2"),
            usage: Some("RIFee"),
            usage_start: Some("2026-10-03T00:00:00Z"),
            usage_end: Some("2026-10-03T01:00:00Z"),
            usage_amount: Some("1"),
            amount: Some("-12.34"),
            currency: Some("USD"),
            resource_id: None,
        };
        let adapted = adapt_cur2_row(&row);
        assert!(adapted.is_ok());
        if let Ok(line) = adapted {
            let result = classify_cur_line(&line);
            assert_eq!(result.category(), expected);
            assert_eq!(result.line().amount().scaled_units(), -123_400_000_000);
            assert_eq!(result.line().line_item_type(), kind);
            assert_eq!(result.line().resource_id(), None);
            kani::cover!(choice == 0, "usage");
            kani::cover!(choice == 1, "upfront reservation fee");
            kani::cover!(choice == 2, "recurring reservation fee");
            kani::cover!(choice == 3, "usage label alone cannot promote a fee");
            kani::cover!(choice == 4, "subscription fee");
            kani::cover!(choice == 5, "adjacent unknown charge");
            kani::cover!(choice == 6, "CommitmentFee without reservation evidence");
            kani::cover!(choice == 7, "CommitmentFeeX remains unclassified");
        }
    }
}
