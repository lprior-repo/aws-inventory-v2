#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::finance::{
    charge_category::{ChargeCategory, classify_cur_line},
    cur2_adapter::{
        Cur2AdapterError, Cur2ExportRow, FieldState, RequiredField, adapt_cur2_row, adapt_cur2_rows,
    },
};
use inventory_assessment::prices::p01::Currency;
use proptest::prelude::*;

fn row(kind: &str) -> Cur2ExportRow<'_> {
    Cur2ExportRow {
        row_number: 17,
        line_item_type: Some(kind),
        reservation_arn: None,
        bill_billing_period_start_date: Some("2026-10-01T00:00:00Z"),
        payer_account: Some("123456789012"),
        usage_account: Some("210987654321"),
        region: Some("us-east-1"),
        service: Some("AmazonEC2"),
        usage: Some("USE1-BoxUsage:m7i.large"),
        usage_start: Some("2026-10-03T00:00:00Z"),
        usage_end: Some("2026-10-03T01:00:00Z"),
        usage_amount: Some("2"),
        amount: Some("12.34"),
        currency: Some("USD"),
        resource_id: Some("i-123"),
        bedrock_model: None,
    }
}

#[test]
fn ordered_priced_rows_survive_unknown_and_replay() -> Result<(), Box<dyn std::error::Error>> {
    let usage = row("Usage");
    let unknown = Cur2ExportRow {
        row_number: 2,
        amount: Some("-5.5"),
        resource_id: None,
        ..row("UsageX")
    };
    let zero = Cur2ExportRow {
        row_number: 83,
        amount: Some("0"),
        resource_id: Some("i-888"),
        ..usage
    };
    let rows = [usage, unknown, zero];
    let first = adapt_cur2_rows(&rows)?;
    assert_eq!(first.len(), 3);
    let first_lines: &[_; 3] = first.as_slice().try_into()?;
    let snapshot = first_lines.each_ref().map(classify_cur_line);
    let expected = [
        (
            17,
            "Usage",
            ChargeCategory::Usage,
            123_400_000_000,
            Some("i-123"),
        ),
        (
            2,
            "UsageX",
            ChargeCategory::Unclassified,
            -55_000_000_000,
            None,
        ),
        (83, "Usage", ChargeCategory::Usage, 0, Some("i-888")),
    ];
    for (result, (number, kind, category, amount, id)) in snapshot.iter().zip(expected) {
        assert_eq!(result.category(), category);
        let retained = result.line();
        assert_eq!(retained.row_number(), number);
        assert_eq!(retained.line_item_type(), kind);
        assert_eq!(retained.amount().scaled_units(), amount);
        assert_eq!(retained.currency(), Currency::USD);
        assert_eq!(retained.resource_id(), id);
        assert_eq!(retained.normalized().payer_account(), "123456789012");
        assert_eq!(retained.normalized().usage_account(), Some("210987654321"));
        assert_eq!(retained.normalized().usage(), "USE1-BoxUsage:m7i.large");
    }
    let missing = Cur2ExportRow {
        line_item_type: None,
        ..unknown
    };
    assert_eq!(
        adapt_cur2_rows(&[usage, missing, zero]),
        Err(Cur2AdapterError::InvalidRequiredField {
            row_number: 2,
            field: RequiredField::LineItemType,
            state: FieldState::Missing,
        })
    );
    let replay = adapt_cur2_rows(&rows)?;
    assert_eq!(replay, first);
    assert!(replay.iter().map(classify_cur_line).eq(snapshot));
    Ok(())
}

const EC2_RESERVATION: &str = "arn:aws:ec2:us-east-1:123456789012:reserved-instances/ri-123";

#[test]
fn singleton_batches_preserve_usage_across_unknown_only_replay()
-> Result<(), Box<dyn std::error::Error>> {
    let usage = Cur2ExportRow {
        row_number: 1,
        amount: Some("12"),
        usage: Some("BoxUsage:t3.micro"),
        ..row("Usage")
    };
    let unknown = Cur2ExportRow {
        row_number: 9,
        amount: Some("-5"),
        currency: Some("EUR"),
        usage: Some("RIFee"),
        usage_start: Some("2026-10-04T00:00:00Z"),
        usage_end: Some("2026-10-04T02:00:00Z"),
        usage_amount: Some("7"),
        resource_id: None,
        ..row("UnknownCharge")
    };
    let expected_usage = adapt_cur2_row(&usage)?;
    let expected_unknown = adapt_cur2_row(&unknown)?;
    let singleton = |input| -> Result<[_; 1], Box<dyn std::error::Error>> {
        Ok(adapt_cur2_rows(&[input])?
            .try_into()
            .map_err(|_| "expected one priced row")?)
    };
    let [baseline] = singleton(usage)?;
    let accepted = classify_cur_line(&baseline);
    assert_eq!(accepted.category(), ChargeCategory::Usage);
    assert_eq!(accepted.line(), &expected_usage);
    assert_eq!(accepted.line().row_number(), 1);
    assert_eq!(accepted.line().line_item_type(), "Usage");
    assert_eq!(
        accepted.line().usage_amount().scaled_units(),
        20_000_000_000
    );
    assert_eq!(accepted.line().amount().scaled_units(), 120_000_000_000);
    assert_eq!(accepted.line().normalized().usage(), "BoxUsage:t3.micro");
    let [replay] = singleton(usage)?;
    assert_eq!(classify_cur_line(&replay), accepted);
    let [other] = singleton(unknown)?;
    let rejected = classify_cur_line(&other);
    assert_eq!(rejected.category(), ChargeCategory::Unclassified);
    assert_eq!(rejected.line(), &expected_unknown);
    assert_eq!(rejected.line().row_number(), 9);
    assert_eq!(rejected.line().line_item_type(), "UnknownCharge");
    assert_eq!(rejected.line().normalized().usage(), "RIFee");
    assert_eq!(
        rejected.line().usage_interval().start(),
        "2026-10-04T00:00:00Z"
    );
    assert_eq!(
        rejected.line().usage_interval().end(),
        "2026-10-04T02:00:00Z"
    );
    assert_eq!(
        rejected.line().usage_amount().scaled_units(),
        70_000_000_000
    );
    assert_eq!(rejected.line().amount().scaled_units(), -50_000_000_000);
    assert_eq!(rejected.line().currency(), Currency::EUR);
    assert_eq!(rejected.line().resource_id(), None);
    let [recovery] = singleton(usage)?;
    assert_eq!(classify_cur_line(&recovery), accepted);
    Ok(())
}

#[test]
fn reservation_never_promotes_discounted_usage_to_a_fee() -> Result<(), Cur2AdapterError> {
    let ordinary = row("DiscountedUsage");
    let reserved = Cur2ExportRow {
        row_number: 18,
        reservation_arn: Some(EC2_RESERVATION),
        ..ordinary
    };
    let rows = [ordinary, reserved];
    let batch = adapt_cur2_rows(&rows)?;
    assert_eq!(batch.len(), rows.len());
    for (input, line) in rows.iter().zip(&batch) {
        let single = adapt_cur2_row(input)?;
        assert_eq!(&single, line);
        assert_eq!(classify_cur_line(line).category(), ChargeCategory::Usage);
        assert_eq!(line.line_item_type(), "DiscountedUsage");
        assert_eq!(line.reservation_arn(), input.reservation_arn);
        assert_eq!(line.amount().scaled_units(), 123_400_000_000);
    }
    Ok(())
}

#[test]
fn singleton_classification_recovers_after_unknown_only_calls() -> Result<(), Cur2AdapterError> {
    let accepted = Cur2ExportRow {
        amount: Some("-12.34"),
        ..row("Usage")
    };
    let unknown = Cur2ExportRow {
        row_number: 18,
        usage: Some("RIFee"),
        amount: Some("-5.5"),
        ..row("UsageX")
    };
    let distinct = Cur2ExportRow {
        row_number: 19,
        usage: Some("USE1-BoxUsage:m7i.xlarge"),
        amount: Some("-1.25"),
        ..accepted
    };

    let first = adapt_cur2_row(&accepted)?;
    let first_classification = classify_cur_line(&first);
    assert_eq!(first_classification.line(), &first);
    assert_eq!(first_classification.category(), ChargeCategory::Usage);
    assert_eq!(first.line_item_type(), "Usage");
    assert_eq!(
        first_classification.line().normalized().usage(),
        "USE1-BoxUsage:m7i.large"
    );
    assert_eq!(first.amount().scaled_units(), -123_400_000_000);

    let unknown_only = adapt_cur2_row(&unknown)?;
    let unknown_classification = classify_cur_line(&unknown_only);
    assert_eq!(unknown_classification.line(), &unknown_only);
    assert_eq!(
        unknown_classification.category(),
        ChargeCategory::Unclassified
    );
    assert_eq!(unknown_only.line_item_type(), "UsageX");
    assert_eq!(unknown_classification.line().normalized().usage(), "RIFee");
    assert_eq!(unknown_only.amount().scaled_units(), -55_000_000_000);

    let identical_recovery = adapt_cur2_row(&accepted)?;
    assert_eq!(identical_recovery, first);
    let identical_classification = classify_cur_line(&identical_recovery);
    assert_eq!(identical_classification, first_classification);
    assert_eq!(identical_classification.category(), ChargeCategory::Usage);
    assert_eq!(identical_recovery.line_item_type(), "Usage");
    assert_eq!(
        identical_classification.line().normalized().usage(),
        "USE1-BoxUsage:m7i.large"
    );
    assert_eq!(identical_recovery.amount().scaled_units(), -123_400_000_000);

    let unknown_only_again = adapt_cur2_row(&unknown)?;
    assert_eq!(unknown_only_again, unknown_only);
    assert_eq!(
        classify_cur_line(&unknown_only_again),
        unknown_classification
    );
    assert_eq!(unknown_only_again.line_item_type(), "UsageX");
    assert_eq!(unknown_only_again.amount().scaled_units(), -55_000_000_000);

    let distinct_recovery = adapt_cur2_row(&distinct)?;
    let distinct_classification = classify_cur_line(&distinct_recovery);
    assert_eq!(distinct_classification.line(), &distinct_recovery);
    assert_eq!(distinct_classification.category(), ChargeCategory::Usage);
    assert_eq!(distinct_recovery.line_item_type(), "Usage");
    assert_eq!(
        distinct_classification.line().normalized().usage(),
        "USE1-BoxUsage:m7i.xlarge"
    );
    assert_eq!(distinct_recovery.amount().scaled_units(), -12_500_000_000);
    Ok(())
}

const RDS_RESERVATION: &str = "arn:aws:rds:us-east-1:123456789012:ri:myreservedinstance";

#[test]
fn only_an_explicit_reservation_promotes_an_ordinary_fee() -> Result<(), Cur2AdapterError> {
    let upfront = Cur2ExportRow {
        reservation_arn: Some(EC2_RESERVATION),
        ..row("Fee")
    };
    let parsed = adapt_cur2_row(&upfront)?;
    assert_eq!(
        classify_cur_line(&parsed).category(),
        ChargeCategory::Commitment
    );
    assert_eq!(parsed.reservation_arn(), Some(EC2_RESERVATION));

    let reservation_usage_pair = [
        upfront,
        Cur2ExportRow {
            usage: Some("RIFee"),
            ..upfront
        },
    ];
    for (input, expected_usage) in reservation_usage_pair
        .iter()
        .zip(["USE1-BoxUsage:m7i.large", "RIFee"])
    {
        let line = adapt_cur2_row(input)?;
        let assessment = classify_cur_line(&line);
        assert_eq!(assessment.category(), ChargeCategory::Commitment);
        assert_eq!(assessment.line().line_item_type(), "Fee");
        assert_eq!(assessment.line().reservation_arn(), Some(EC2_RESERVATION));
        assert_eq!(assessment.line().normalized().usage(), expected_usage);
    }

    let ordinary_usage = Cur2ExportRow {
        usage: Some("USE1-DataTransfer-Out-Bytes"),
        ..row("Fee")
    };
    let fee_with_reservation_usage = Cur2ExportRow {
        usage: Some("RIFee"),
        ..ordinary_usage
    };
    let usage_pair = [ordinary_usage, fee_with_reservation_usage];
    let expected_usages = ["USE1-DataTransfer-Out-Bytes", "RIFee"];
    for (input, expected_usage) in usage_pair.iter().zip(expected_usages) {
        let line = adapt_cur2_row(input)?;
        let assessment = classify_cur_line(&line);
        assert_eq!(assessment.category(), ChargeCategory::Fee);
        assert_eq!(assessment.line().line_item_type(), "Fee");
        assert_eq!(assessment.line().normalized().usage(), expected_usage);
    }
    let batch = adapt_cur2_rows(&usage_pair)?;
    assert_eq!(batch.len(), usage_pair.len());
    for (line, expected_usage) in batch.iter().zip(expected_usages) {
        let assessment = classify_cur_line(line);
        assert_eq!(assessment.category(), ChargeCategory::Fee);
        assert_eq!(assessment.line().line_item_type(), "Fee");
        assert_eq!(assessment.line().normalized().usage(), expected_usage);
    }

    for usage in [
        "RIFee",
        " RIFee ",
        "RIFeeX",
        "SavingsPlanRecurringFee",
        "USE1-DataTransfer-Out-Bytes",
    ] {
        let ordinary = Cur2ExportRow {
            usage: Some(usage),
            ..row("Fee")
        };
        let line = adapt_cur2_row(&ordinary)?;
        let assessment = classify_cur_line(&line);
        assert_eq!(assessment.category(), ChargeCategory::Fee);
        assert_eq!(assessment.line().normalized().usage(), usage);
        let unknown = Cur2ExportRow {
            usage: Some(usage),
            line_item_type: Some("UnrecognizedCharge"),
            ..upfront
        };
        assert_eq!(
            classify_cur_line(&adapt_cur2_row(&unknown)?).category(),
            ChargeCategory::Unclassified
        );
    }
    let subscription = Cur2ExportRow {
        line_item_type: Some("FlatRateSubscription"),
        ..upfront
    };
    let subscription_line = adapt_cur2_row(&subscription)?;
    assert_eq!(subscription_line.reservation_arn(), Some(EC2_RESERVATION));
    assert_eq!(
        classify_cur_line(&subscription_line).category(),
        ChargeCategory::Fee
    );
    for forged in [
        " ",
        "arn:aws:ec2:us-east-1:123456789012:reserved-instances/*",
        "arn:aws:rds:us-east-1:123456789012:ri:purchase?",
        "RIFee",
        "arn:aws:ec2:us-east-1:123456789012:instance/i-123",
        "arn:aws:ec2:us-east-1:123456789012:reserved-instances/",
    ] {
        assert_eq!(
            adapt_cur2_row(&Cur2ExportRow {
                reservation_arn: Some(forged),
                ..upfront
            }),
            Err(Cur2AdapterError::InvalidReservation { row_number: 17 })
        );
    }
    let replay = adapt_cur2_row(&upfront)?;
    assert_eq!(replay, parsed);
    assert_eq!(
        classify_cur_line(&replay).category(),
        ChargeCategory::Commitment
    );
    Ok(())
}

#[test]
fn cross_service_reservations_are_rejected_by_both_adapters() -> Result<(), Cur2AdapterError> {
    let rds_fee = Cur2ExportRow {
        service: Some("AmazonRDS"),
        reservation_arn: Some(RDS_RESERVATION),
        ..row("Fee")
    };
    let rds_line = adapt_cur2_row(&rds_fee)?;
    assert_eq!(rds_line.reservation_arn(), Some(RDS_RESERVATION));
    assert_eq!(
        classify_cur_line(&rds_line).category(),
        ChargeCategory::Commitment
    );

    for (service, arn) in [
        ("AmazonEC2", RDS_RESERVATION),
        ("AmazonS3", EC2_RESERVATION),
    ] {
        let mismatched = Cur2ExportRow {
            row_number: 29,
            service: Some(service),
            reservation_arn: Some(arn),
            ..row("Fee")
        };
        let expected = Cur2AdapterError::InvalidReservation { row_number: 29 };
        assert_eq!(
            adapt_cur2_row(&mismatched),
            Err(expected),
            "{service}: {arn}"
        );
        assert_eq!(
            adapt_cur2_rows(&[rds_fee, mismatched]),
            Err(expected),
            "{service}: {arn}"
        );
    }
    Ok(())
}

#[test]
fn commitment_batch_replays_after_bad_reservations() -> Result<(), Box<dyn std::error::Error>> {
    let upfront_arn = "arn:aws:ec2:us-east-1:123456789012:reserved-instances/b41d1f7f-755b-4808-ae26-835659e08d9e";
    let upfront = Cur2ExportRow {
        row_number: 8,
        reservation_arn: Some(upfront_arn),
        amount: Some("10"),
        ..row("Fee")
    };
    let commitment_fee = Cur2ExportRow {
        row_number: 11,
        amount: Some("2"),
        ..row("CommitmentFee")
    };
    let batch = [upfront, commitment_fee];
    let first = adapt_cur2_rows(&batch)?;
    let first_lines: &[_; 2] = first.as_slice().try_into()?;
    let snapshot = first_lines.each_ref().map(classify_cur_line);
    let expected = [
        (8, "Fee", Some(upfront_arn), 100_000_000_000),
        (11, "CommitmentFee", None, 20_000_000_000),
    ];
    for (result, (number, kind, arn, amount)) in snapshot.iter().zip(expected) {
        assert_eq!(result.category(), ChargeCategory::Commitment);
        let retained = result.line();
        assert_eq!(retained.row_number(), number);
        assert_eq!(retained.line_item_type(), kind);
        assert_eq!(retained.reservation_arn(), arn);
        assert_eq!(retained.amount().scaled_units(), amount);
    }

    for malformed_arn in [
        "arn:aws:ec2:us-east-1:123456789012:reserved-instances/*",
        "arn:aws-cn:ec2:us-east-1:123456789012:reserved-instances/ri-123",
    ] {
        let malformed = Cur2ExportRow {
            row_number: 10,
            reservation_arn: Some(malformed_arn),
            ..upfront
        };
        assert_eq!(
            adapt_cur2_rows(&[upfront, malformed]),
            Err(Cur2AdapterError::InvalidReservation { row_number: 10 }),
            "{malformed_arn}"
        );
        let replay = adapt_cur2_rows(&batch)?;
        assert_eq!(replay, first);
        assert!(
            replay.iter().map(classify_cur_line).eq(snapshot),
            "{malformed_arn}"
        );
    }
    Ok(())
}

#[test]
fn canonical_reservation_aliases_classify_and_unsupported_evidence_is_rejected()
-> Result<(), Box<dyn std::error::Error>> {
    for &(service, arn) in &[
        ("ec2", EC2_RESERVATION),
        ("EC2", EC2_RESERVATION),
        ("AmazonEC2", EC2_RESERVATION),
        ("Amazon Elastic Compute Cloud", EC2_RESERVATION),
        ("Amazon Elastic Compute Cloud - Compute", EC2_RESERVATION),
        ("rds", RDS_RESERVATION),
        ("AmazonRDS", RDS_RESERVATION),
        ("Amazon Relational Database Service", RDS_RESERVATION),
    ] {
        let fee = Cur2ExportRow {
            row_number: 40,
            service: Some(service),
            reservation_arn: Some(arn),
            ..row("Fee")
        };
        let line = adapt_cur2_row(&fee)?;
        let charge = classify_cur_line(&line);
        assert_eq!(charge.category(), ChargeCategory::Commitment, "{service}");
        assert_eq!(charge.line().reservation_arn(), Some(arn), "{service}");
    }

    let accepted = Cur2ExportRow {
        row_number: 54,
        reservation_arn: Some(EC2_RESERVATION),
        ..row("Fee")
    };
    let unsupported = Cur2ExportRow {
        row_number: 55,
        service: Some("AmazonDynamoDB"),
        reservation_arn: Some("arn:aws:dynamodb:us-east-1:123456789012:table/orders"),
        ..row("Fee")
    };
    let rejection = Cur2AdapterError::InvalidReservation { row_number: 55 };
    assert_eq!(adapt_cur2_row(&unsupported), Err(rejection));
    assert_eq!(adapt_cur2_rows(&[accepted, unsupported]), Err(rejection));

    let replay = adapt_cur2_row(&accepted)?;
    assert_eq!(
        classify_cur_line(&replay).category(),
        ChargeCategory::Commitment
    );
    assert_eq!(replay.reservation_arn(), Some(EC2_RESERVATION));
    Ok(())
}

#[test]
fn non_usage_charges_accept_equal_instants_but_not_reversed_periods() -> Result<(), Cur2AdapterError>
{
    let tax = Cur2ExportRow {
        usage_start: Some("2026-10-03T01:00:00Z"),
        ..row("Tax")
    };
    assert_eq!(
        classify_cur_line(&adapt_cur2_row(&tax)?).category(),
        ChargeCategory::Tax
    );
    let reversed = Cur2ExportRow {
        usage_start: Some("2026-10-03T01:00:00.000000001Z"),
        row_number: 98,
        ..tax
    };
    assert_eq!(
        adapt_cur2_rows(&[tax, reversed]),
        Err(Cur2AdapterError::InvalidValue {
            row_number: 98,
            field: RequiredField::UsageEnd
        })
    );
    Ok(())
}

const CHARGES: &[(&str, ChargeCategory)] = &[
    ("Usage", ChargeCategory::Usage),
    ("DiscountedUsage", ChargeCategory::Usage),
    ("SavingsPlanCoveredUsage", ChargeCategory::Usage),
    ("Credit", ChargeCategory::Credit),
    ("Refund", ChargeCategory::Refund),
    ("Tax", ChargeCategory::Tax),
    ("Fee", ChargeCategory::Fee),
    ("FlatRateSubscription", ChargeCategory::Fee),
    ("FlateRateSubscription", ChargeCategory::Fee),
    ("Discount", ChargeCategory::Discount),
    ("EdpDiscount", ChargeCategory::Discount),
    ("PrivateRateDiscount", ChargeCategory::Discount),
    ("BundledDiscount", ChargeCategory::Discount),
    ("SavingsPlanNegation", ChargeCategory::Discount),
    ("RIFee", ChargeCategory::Commitment),
    ("SavingsPlanRecurringFee", ChargeCategory::Commitment),
    ("SavingsPlanUpfrontFee", ChargeCategory::Commitment),
    ("CommitmentFee", ChargeCategory::Commitment),
];

#[test]
fn classification_preserves_charge_polarity_in_both_directions() -> Result<(), Cur2AdapterError> {
    for (kind, category) in [
        ("Fee", ChargeCategory::Fee),
        ("Credit", ChargeCategory::Credit),
        ("Refund", ChargeCategory::Refund),
        ("Tax", ChargeCategory::Tax),
    ] {
        for (amount, units) in [("-2.125", -21_250_000_000), ("2.125", 21_250_000_000)] {
            let input = Cur2ExportRow {
                amount: Some(amount),
                ..row(kind)
            };
            let line = adapt_cur2_row(&input)?;
            let charge = classify_cur_line(&line);
            assert_eq!(charge.category(), category, "{kind} {amount}");
            assert_eq!(
                charge.line().amount().scaled_units(),
                units,
                "{kind} {amount}"
            );
        }
    }
    Ok(())
}

#[test]
fn line_item_vocabulary_is_exact_even_on_long_usage_fields() -> Result<(), Cur2AdapterError> {
    let usage = "x".repeat(4096);
    for &(label, expected) in CHARGES {
        let input = Cur2ExportRow {
            usage: Some(&usage),
            ..row(label)
        };
        let line = adapt_cur2_row(&input)?;
        let assessment = classify_cur_line(&line);
        assert_eq!(assessment.category(), expected, "{label}");
        assert_eq!(assessment.line().line_item_type(), label);
        for near in [
            format!("X{label}"),
            format!(" {label}"),
            format!("{label} "),
            format!("{label}X"),
            label.to_ascii_lowercase(),
            label.to_ascii_uppercase(),
        ] {
            let candidate = adapt_cur2_row(&row(&near))?;
            let next_assessment = classify_cur_line(&candidate);
            assert_eq!(next_assessment.line().line_item_type(), near);
            assert_eq!(
                next_assessment.category(),
                ChargeCategory::Unclassified,
                "{near:?}"
            );
        }
    }
    for label in ["Expense", &"x".repeat(129), &"x".repeat(128)] {
        let line = adapt_cur2_row(&row(label))?;
        assert_eq!(
            classify_cur_line(&line).category(),
            ChargeCategory::Unclassified
        );
    }
    let rows = [row("Fee"), row("Expense"), row("Credit")];
    let batch = adapt_cur2_rows(&rows)?;
    let mut classified = batch.iter().map(classify_cur_line);
    for (label, category) in [
        ("Fee", ChargeCategory::Fee),
        ("Expense", ChargeCategory::Unclassified),
        ("Credit", ChargeCategory::Credit),
    ] {
        let charge = classified.next();
        assert_eq!(
            charge.map(|value| (value.line().line_item_type(), value.category())),
            Some((label, category))
        );
    }
    assert!(classified.next().is_none());
    assert_eq!(
        adapt_cur2_row(&row("Fee\n")).err(),
        Some(Cur2AdapterError::InvalidValue {
            row_number: 17,
            field: RequiredField::LineItemType,
        })
    );
    assert!(matches!(
        adapt_cur2_row(&row("")),
        Err(Cur2AdapterError::InvalidRequiredField {
            field: RequiredField::LineItemType,
            state: FieldState::Empty,
            ..
        })
    ));
    Ok(())
}

proptest! {
    #[test]
    fn adjacent_unknown_does_not_poison_a_different_charge(
        (known, expected) in prop::sample::select(CHARGES),
        (other, other_expected) in prop::sample::select(CHARGES),
        suffix in "[a-z0-9]{1,32}",
    ) {
        prop_assume!(expected != other_expected);
        let near = format!("{known}{suffix}");
        let input = [
            row(known),
            Cur2ExportRow { row_number: 18, ..row(&near) },
            Cur2ExportRow { row_number: 19, usage: Some("other"), ..row(other) },
        ];
        let rows = adapt_cur2_rows(&input)?;
        let mut assessments = rows.iter().map(classify_cur_line);
        for (row_number, label, category, usage) in [
            (17, known, expected, "USE1-BoxUsage:m7i.large"),
            (18, near.as_str(), ChargeCategory::Unclassified, "USE1-BoxUsage:m7i.large"),
            (19, other, other_expected, "other"),
        ] {
            let assessment = assessments.next()
                .ok_or_else(|| TestCaseError::fail("missing classified row"))?;
            prop_assert_eq!(assessment.line().row_number(), row_number);
            prop_assert_eq!(assessment.line().line_item_type(), label);
            prop_assert_eq!(assessment.category(), category);
            prop_assert_eq!(assessment.line().normalized().usage(), usage);
        }
        prop_assert!(assessments.next().is_none());
    }
}
