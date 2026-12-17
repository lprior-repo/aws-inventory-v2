use inventory_assessment::finance::charge_category::{
    ChargeCategory, CurChargeAssessment, classify_charge_category, classify_cur_line,
};
use inventory_assessment::finance::cur_line::{CurLine, RawCurLine, parse_cur_line};
use proptest::prelude::*;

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

#[test]
fn usage_line_classifies_as_usage_and_repeats_deterministically() {
    let line = parsed_line("USE1-BoxUsage:m7i.large");
    let original_amount = line.amount();
    let first = classify_cur_line(line, "Usage");
    let adverse = classify_cur_line(line, "UnknownCharge");
    let repeated = classify_cur_line(line, "Usage");

    assert!(matches!(
        first,
        CurChargeAssessment::Classified {
            category: ChargeCategory::Usage,
            ..
        }
    ));
    assert!(matches!(adverse, CurChargeAssessment::Unclassified { .. }));
    assert_eq!(adverse.category(), ChargeCategory::Unclassified);
    assert_eq!(adverse.normalized_charge_type(), "UnknownCharge");
    assert!(matches!(
        repeated,
        CurChargeAssessment::Classified {
            category: ChargeCategory::Usage,
            ..
        }
    ));

    for assessment in [first, adverse, repeated] {
        assert_eq!(assessment.line().amount(), original_amount);
        assert_eq!(assessment.line().amount().currency().code(), *b"USD");
        assert!(assessment.line().amount().scaled_units() < 0);
    }
}

#[test]
fn commitment_and_near_miss_are_distinguished_through_cur_line_boundary() {
    let commitment_line = parsed_line("RIFee");
    let commitment_amount = commitment_line.amount();
    let commitment = classify_cur_line(commitment_line, "Fee");
    assert!(matches!(
        commitment,
        CurChargeAssessment::Classified {
            category: ChargeCategory::Commitment,
            ..
        }
    ));
    assert_eq!(commitment.line().amount(), commitment_amount);

    let ordinary_fee = classify_cur_line(parsed_line("RIFeeX"), "Fee");
    assert!(matches!(
        ordinary_fee,
        CurChargeAssessment::Classified {
            category: ChargeCategory::Fee,
            ..
        }
    ));
}

#[test]
fn unknown_charge_is_unclassified_even_when_usage_type_suggests_commitment() {
    assert_eq!(
        classify_charge_category("UnrecognizedCharge", "RIFee"),
        ChargeCategory::Unclassified
    );
}

#[test]
fn commitment_fee_type_maps_to_commitment_without_erasing_ordinary_fees() {
    assert_eq!(
        classify_charge_category("Fee", "RIFee"),
        ChargeCategory::Commitment
    );
    assert_eq!(
        classify_charge_category("Fee", "USE1-DataTransfer-Out-Bytes"),
        ChargeCategory::Fee
    );
    assert_eq!(
        classify_charge_category("Fee", "RIFeeX"),
        ChargeCategory::Fee
    );
    assert_eq!(
        classify_charge_category("RIFee", "UnusedBox"),
        ChargeCategory::Commitment
    );
    assert_eq!(
        classify_charge_category("SavingsPlanRecurringFee", "ComputeSP:1yr"),
        ChargeCategory::Commitment
    );
}

#[test]
fn cur_charge_categories_separate_usage_adjustments_and_commitments() {
    let cases = [
        ("Usage", ChargeCategory::Usage),
        ("DiscountedUsage", ChargeCategory::Usage),
        ("SavingsPlanCoveredUsage", ChargeCategory::Usage),
        ("Credit", ChargeCategory::Credit),
        ("Refund", ChargeCategory::Refund),
        ("Tax", ChargeCategory::Tax),
        ("Fee", ChargeCategory::Fee),
        ("Discount", ChargeCategory::Discount),
        ("EdpDiscount", ChargeCategory::Discount),
        ("PrivateRateDiscount", ChargeCategory::Discount),
        ("BundledDiscount", ChargeCategory::Discount),
        ("SavingsPlanNegation", ChargeCategory::Discount),
        ("RIFee", ChargeCategory::Commitment),
        ("SavingsPlanRecurringFee", ChargeCategory::Commitment),
        ("SavingsPlanUpfrontFee", ChargeCategory::Commitment),
        ("CommitmentFee", ChargeCategory::Commitment),
        ("Mystery", ChargeCategory::Unclassified),
    ];
    for (raw_type, category) in cases {
        assert_eq!(
            classify_charge_category(raw_type, "EC2 BoxUsage:m7i.large"),
            category,
            "incorrect CUR category for {raw_type}"
        );
    }
}

#[test]
fn charge_matching_is_exact_and_does_not_trim_or_case_fold() {
    for raw in ["usage", " Usage", "Usage ", "USAGE", "", "Fee\n"] {
        assert_eq!(
            classify_charge_category(raw, "RIFee"),
            ChargeCategory::Unclassified,
            "unexpected classification for {raw:?}"
        );
    }
}

#[test]
fn long_usage_fields_remain_classifiable_and_unknown_charge_types_stay_unclassified() {
    let unknown_charge = "x".repeat(129);
    let long_usage = "x".repeat(257);
    assert_eq!(
        classify_charge_category(&unknown_charge, "ordinary"),
        ChargeCategory::Unclassified
    );

    let line = parsed_line(&long_usage);
    let original_amount = line.amount();
    let assessment = classify_cur_line(line, "Usage");
    assert!(matches!(
        assessment,
        CurChargeAssessment::Classified {
            category: ChargeCategory::Usage,
            ..
        }
    ));
    assert_eq!(assessment.line().amount(), original_amount);
}

fn valid_charge_case() -> impl Strategy<Value = (&'static str, &'static str, ChargeCategory)> {
    prop_oneof![
        Just(("Usage", "ordinary", ChargeCategory::Usage)),
        Just(("DiscountedUsage", "ordinary", ChargeCategory::Usage)),
        Just(("SavingsPlanCoveredUsage", "ordinary", ChargeCategory::Usage)),
        Just(("Credit", "ordinary", ChargeCategory::Credit)),
        Just(("Refund", "ordinary", ChargeCategory::Refund)),
        Just(("Tax", "ordinary", ChargeCategory::Tax)),
        Just(("Fee", "ordinary", ChargeCategory::Fee)),
        Just(("Fee", "RIFee", ChargeCategory::Commitment)),
        Just(("Fee", "RIFeeX", ChargeCategory::Fee)),
        Just(("Discount", "ordinary", ChargeCategory::Discount)),
        Just(("EdpDiscount", "ordinary", ChargeCategory::Discount)),
        Just(("RIFee", "ordinary", ChargeCategory::Commitment)),
        Just(("SavingsPlanRecurringFee", "ordinary", ChargeCategory::Commitment)),
    ]
}

proptest! {
    #[test]
    fn accepted_charge_remains_exact_and_unknown_afterward_is_unclassified(
        (accepted, usage_type, expected) in valid_charge_case(),
        suffix in "[a-z0-9]{1,32}",
    ) {
        let unknown = format!("unrecognized-{suffix}");
        let first = classify_charge_category(accepted, usage_type);
        let adverse = classify_charge_category(&unknown, usage_type);
        let repeated = classify_charge_category(accepted, usage_type);
        prop_assert_eq!(first, expected);
        prop_assert_eq!(adverse, ChargeCategory::Unclassified);
        prop_assert_eq!(repeated, expected);
    }
}
