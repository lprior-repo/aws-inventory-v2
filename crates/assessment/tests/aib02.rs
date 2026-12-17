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
        assert_eq!(retained.normalized().usage_account(), "210987654321");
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
    for usage in [
        "RIFee",
        "RIFeeX",
        "SavingsPlanRecurringFee",
        "USE1-DataTransfer-Out-Bytes",
    ] {
        let ordinary = Cur2ExportRow {
            usage: Some(usage),
            ..row("Fee")
        };
        assert_eq!(
            classify_cur_line(&adapt_cur2_row(&ordinary)?).category(),
            ChargeCategory::Fee
        );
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
    assert_eq!(classify_cur_line(&rds_line).category(), ChargeCategory::Commitment);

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
        assert_eq!(adapt_cur2_row(&mismatched), Err(expected), "{service}: {arn}");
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
    let upfront_arn =
        "arn:aws:ec2:us-east-1:123456789012:reserved-instances/b41d1f7f-755b-4808-ae26-835659e08d9e";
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
        assert!(replay.iter().map(classify_cur_line).eq(snapshot), "{malformed_arn}");
    }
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
fn line_item_vocabulary_is_exact_even_on_long_usage_fields() -> Result<(), Cur2AdapterError> {
    let usage = "x".repeat(4096);
    for &(label, expected) in CHARGES {
        let input = Cur2ExportRow {
            usage: Some(&usage),
            ..row(label)
        };
        let line = adapt_cur2_row(&input)?;
        assert_eq!(classify_cur_line(&line).category(), expected, "{label}");
    }
    for label in [
        "usage",
        " Usage",
        "Usage ",
        "USAGE",
        "Fee\n",
        &"x".repeat(129),
    ] {
        let line = adapt_cur2_row(&row(label))?;
        assert_eq!(
            classify_cur_line(&line).category(),
            ChargeCategory::Unclassified
        );
    }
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
    fn adjacent_unknown_does_not_poison_the_next_charge(
        (known, expected) in prop::sample::select(CHARGES),
        suffix in "[a-z0-9]{1,32}",
    ) {
        let near = format!("{known}{suffix}");
        let rows = adapt_cur2_rows(&[row(known), row(&near), row(known)]).expect("valid export");
        let actual: Vec<_> = rows.iter().map(|line| classify_cur_line(line).category()).collect();
        prop_assert_eq!(actual, [expected, ChargeCategory::Unclassified, expected]);
    }
}
