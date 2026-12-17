use crate::finance::cur_line::CurLine;

mod decision;

pub use decision::Category as ChargeCategory;
use decision::classify_codes;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurChargeAssessment<'line, 'charge> {
    Classified {
        line: CurLine<'line>,
        normalized_charge_type: &'charge str,
        category: ChargeCategory,
    },
    Unclassified {
        line: CurLine<'line>,
        normalized_charge_type: &'charge str,
    },
}

impl<'line, 'charge> CurChargeAssessment<'line, 'charge> {
    pub const fn line(&self) -> &CurLine<'line> {
        match self {
            Self::Classified { line, .. } | Self::Unclassified { line, .. } => line,
        }
    }

    pub const fn normalized_charge_type(&self) -> &'charge str {
        match self {
            Self::Classified {
                normalized_charge_type,
                ..
            }
            | Self::Unclassified {
                normalized_charge_type,
                ..
            } => normalized_charge_type,
        }
    }

    pub const fn category(&self) -> ChargeCategory {
        match self {
            Self::Classified { category, .. } => *category,
            Self::Unclassified { .. } => ChargeCategory::Unclassified,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    charge_type == "Usage" ==> result == ChargeCategory::Usage,
    charge_type == "UnknownCharge" ==> result == ChargeCategory::Unclassified,
    (charge_type == "Fee" && usage_type == "RIFee") ==> result == ChargeCategory::Commitment,
    (charge_type == "Fee" && usage_type == "RIFeeX") ==> result == ChargeCategory::Fee,
))]
pub fn classify_charge_category(charge_type: &str, usage_type: &str) -> ChargeCategory {
    let charge_code = match charge_type {
        "Usage" | "DiscountedUsage" | "SavingsPlanCoveredUsage" => 1,
        "Credit" => 2,
        "Refund" => 3,
        "Tax" => 4,
        "Fee" => 5,
        "Discount" | "EdpDiscount" | "PrivateRateDiscount" | "BundledDiscount"
        | "SavingsPlanNegation" => 6,
        "RIFee" | "SavingsPlanRecurringFee" | "SavingsPlanUpfrontFee" | "CommitmentFee" => 7,
        _ => 0,
    };
    let usage_code = u8::from(matches!(
        usage_type,
        "RIFee" | "SavingsPlanRecurringFee" | "SavingsPlanUpfrontFee" | "CommitmentFee"
    ));
    classify_codes(charge_code, usage_code)
}

pub fn classify_cur_line<'line, 'charge>(
    line: CurLine<'line>,
    normalized_charge_type: &'charge str,
) -> CurChargeAssessment<'line, 'charge> {
    let category = classify_charge_category(normalized_charge_type, line.usage());
    match category {
        ChargeCategory::Unclassified => CurChargeAssessment::Unclassified {
            line,
            normalized_charge_type,
        },
        category => CurChargeAssessment::Classified {
            line,
            normalized_charge_type,
            category,
        },
    }
}

#[cfg(kani)]
mod verification {
    use super::{ChargeCategory, classify_charge_category, classify_cur_line};
    use crate::finance::cur_line::{CurLine, RawCurLine, parse_cur_line};

    fn parsed_line(usage: &str) -> CurLine<'_> {
        let raw = RawCurLine {
            payer_account: "payer-1",
            usage_account: "account-1",
            region: "us-east-1",
            service: "AmazonEC2",
            usage,
            period: "2026-10",
            currency: "USD",
            amount: Some("-12.34"),
            resource_id: None,
        };
        parse_cur_line(&raw).unwrap()
    }

    #[kani::proof]
    fn parsed_cur_line_classification_preserves_amount_across_unknown_charge() {
        let line = parsed_line("USE1-BoxUsage:m7i.large");
        let original_amount = line.amount();
        let first = classify_cur_line(line, "Usage");
        let adverse = classify_cur_line(line, "UnknownCharge");
        let repeated = classify_cur_line(line, "Usage");

        assert_eq!(first.category(), ChargeCategory::Usage);
        assert_eq!(adverse.category(), ChargeCategory::Unclassified);
        assert_eq!(adverse.normalized_charge_type(), "UnknownCharge");
        assert_eq!(repeated.category(), ChargeCategory::Usage);
        assert_eq!(first.line().amount(), original_amount);
        assert_eq!(adverse.line().amount(), original_amount);
        assert_eq!(repeated.line().amount(), original_amount);
    }

    #[kani::proof]
    fn parsed_cur_line_fee_commitment_and_adjacent_usage_mapping() {
        let fee = classify_cur_line(parsed_line("RIFee"), "Fee");
        let near_miss = classify_cur_line(parsed_line("RIFeeX"), "Fee");
        let explicit_commitment = classify_cur_line(parsed_line("ordinary"), "RIFee");
        assert_eq!(fee.category(), ChargeCategory::Commitment);
        assert_eq!(near_miss.category(), ChargeCategory::Fee);
        assert_eq!(explicit_commitment.category(), ChargeCategory::Commitment);
    }

    #[kani::proof]
    fn normalized_strings_reach_the_public_classifier() {
        assert_eq!(
            classify_charge_category("Usage", "USE1-BoxUsage:m7i.large"),
            ChargeCategory::Usage
        );
        assert_eq!(
            classify_charge_category("Fee", "RIFee"),
            ChargeCategory::Commitment
        );
        assert_eq!(
            classify_charge_category("Fee", "RIFeeX"),
            ChargeCategory::Fee
        );
        assert_eq!(
            classify_charge_category("Fee", "ordinary"),
            ChargeCategory::Fee
        );
        assert_eq!(
            classify_charge_category("RIFee", "ordinary"),
            ChargeCategory::Commitment
        );
        assert_eq!(
            classify_charge_category("UnknownCharge", "RIFee"),
            ChargeCategory::Unclassified
        );
        kani::cover!(
            classify_charge_category("Fee", "RIFee") == ChargeCategory::Commitment,
            "public commitment fee mapping"
        );
        kani::cover!(
            classify_charge_category("Fee", "RIFeeX") == ChargeCategory::Fee,
            "public adjacent non-marker usage mapping"
        );
    }
}
