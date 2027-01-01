use super::row;
use inventory_assessment::finance::charge_category::{ChargeCategory, classify_cur_line};
use inventory_assessment::finance::cur_line::{CurField, CurParseError};
use inventory_assessment::finance::cur2_adapter::{
    Cur2AdapterError, Cur2ExportRow, Cur2Line, FieldState, MAX_CUR2_IDENTITY_BYTES, RequiredField,
    adapt_cur2_row, adapt_cur2_rows,
};
use inventory_assessment::finance::resource_identity::{
    CurResourceIdentity, UnmatchedReason, normalize_cur_line,
};
use inventory_assessment::prices::p01::{Currency, Money, PriceError};

#[test]
fn rds_snapshot_charge_identity_join_recovers_to_a_distinct_resource() {
    let first_arn = "arn:aws:rds:us-east-1:210987654321:snapshot:rds:Orders-2026-01-01";
    let malformed_arn = "arn:aws:rds:us-east-1:210987654321:snapshot:rds:";
    let distinct_arn = "arn:aws:rds:us-east-1:210987654321:snapshot:rds:Orders-2026-01-02";
    let rows = [
        Cur2ExportRow {
            service: Some("AmazonRDS"),
            region: Some("us-east-1"),
            usage: Some("SnapshotUsage"),
            resource_id: Some(first_arn),
            ..row(701, Some(first_arn), "1", "1.25")
        },
        Cur2ExportRow {
            service: Some("AmazonRDS"),
            region: Some("us-east-1"),
            usage: Some("SnapshotUsage"),
            resource_id: Some(malformed_arn),
            ..row(702, Some(malformed_arn), "2", "2.50")
        },
        Cur2ExportRow {
            service: Some("AmazonRDS"),
            region: Some("us-east-1"),
            usage: Some("SnapshotUsage"),
            resource_id: Some(distinct_arn),
            ..row(703, Some(distinct_arn), "3", "3.75")
        },
    ];
    let observations = observe_cur2_rows(&rows).expect("priced rows remain publicly observable");
    let [first, malformed, distinct] = observations.as_slice() else {
        panic!("expected one charge and identity observation per input row");
    };

    assert_eq!(first.0, ChargeCategory::Usage);
    assert_matched_identity(&first.1, first_arn, "210987654321", "us-east-1", "rds");
    assert_eq!(first.2, Money::new(12_500_000_000, Currency::USD));

    assert_eq!(malformed.0, ChargeCategory::Usage);
    assert_eq!(
        malformed.1,
        CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService)
    );
    assert_eq!(malformed.2, Money::new(25_000_000_000, Currency::USD));

    assert_eq!(distinct.0, ChargeCategory::Usage);
    assert_matched_identity(
        &distinct.1,
        distinct_arn,
        "210987654321",
        "us-east-1",
        "rds",
    );
    assert_ne!(first.1, distinct.1);
    assert_eq!(distinct.2, Money::new(37_500_000_000, Currency::USD));
}

#[test]
fn recovery_replays_charge_and_identity_observations_after_row_rejection() {
    let accepted = Cur2ExportRow {
        reservation_arn: Some(""),
        ..row(303, Some("i-0123456789abcdef0"), "1", "1.25")
    };
    let tail = row(302, None, "2", "3");
    let accepted_rows = [accepted, tail];
    let published = adapt_cur2_rows(&accepted_rows).expect("valid batch is published");
    let assert_observations = || {
        let observations = observe_cur2_rows(&accepted_rows).expect("expected valid usage rows");
        let [first, second] = observations.as_slice() else {
            panic!("expected the matched and unmatched usage observations");
        };
        assert_eq!(first.0, ChargeCategory::Usage);
        assert_matched_identity(
            &first.1,
            "i-0123456789abcdef0",
            "210987654321",
            "us-east-1",
            "ec2",
        );
        assert_eq!(first.2, Money::new(12_500_000_000, Currency::USD));
        assert_eq!(
            *second,
            (
                ChargeCategory::Usage,
                CurResourceIdentity::Unmatched(UnmatchedReason::MissingResourceId),
                Money::new(30_000_000_000, Currency::USD),
            )
        );
    };
    assert_observations();
    assert_recovered_usage_batch(&published);

    for (usage_amount, source) in [
        ("1e3", PriceError::InvalidDecimal),
        ("0.00000000001", PriceError::TooPrecise),
    ] {
        let invalid = Cur2ExportRow {
            row_number: 308,
            usage_amount: Some(usage_amount),
            ..accepted
        };
        let rejection = Cur2AdapterError::InvalidUsageAmount {
            row_number: 308,
            source,
        };
        assert_eq!(observe_cur2_charge_and_identity(&invalid), Err(rejection));
        assert_eq!(
            observe_cur2_rows(&[accepted, invalid, tail]),
            Err(rejection)
        );
        assert_observations();
    }

    for (row_number, amount, line_item_type, rejection) in [
        (
            304,
            None,
            Some("Usage"),
            Cur2AdapterError::InvalidRequiredField {
                row_number: 304,
                field: RequiredField::Amount,
                state: FieldState::Missing,
            },
        ),
        (
            305,
            accepted.amount,
            Some("   "),
            Cur2AdapterError::InvalidValue {
                row_number: 305,
                field: RequiredField::LineItemType,
            },
        ),
        (
            306,
            accepted.amount,
            Some("Us\nage"),
            Cur2AdapterError::InvalidValue {
                row_number: 306,
                field: RequiredField::LineItemType,
            },
        ),
        (
            307,
            Some("1e3"),
            accepted.line_item_type,
            Cur2AdapterError::Normalization {
                row_number: 307,
                source: CurParseError::InvalidAmount(PriceError::InvalidDecimal),
            },
        ),
    ] {
        let invalid = Cur2ExportRow {
            row_number,
            amount,
            line_item_type,
            ..accepted
        };
        let rejected_rows = [accepted, invalid, tail];
        for _ in 0..2 {
            assert_eq!(observe_cur2_charge_and_identity(&invalid), Err(rejection));
            assert_eq!(adapt_cur2_rows(&rejected_rows), Err(rejection));
            assert_eq!(observe_cur2_rows(&rejected_rows), Err(rejection));
        }
        let recovered = adapt_cur2_rows(&accepted_rows).expect("valid batch recovers");
        assert_eq!(recovered, published);
        assert_observations();
        assert_recovered_usage_batch(&recovered);
    }
}

#[test]
fn public_consumer_replays_row_303_after_blank_and_control_rejections() {
    let accepted = Cur2ExportRow {
        reservation_arn: Some(""),
        ..row(303, Some("i-0123456789abcdef0"), "1", "1.25")
    };
    let accepted_rows = [accepted];
    let published = adapt_cur2_rows(&accepted_rows).expect("valid batch is published");
    assert_eq!(published.len(), 1);
    assert_usage_resource_observation(&published[0]);

    for (row_number, line_item_type) in [(304, " \t"), (305, "Usage\n")] {
        let invalid = Cur2ExportRow {
            row_number,
            line_item_type: Some(line_item_type),
            ..accepted
        };
        let rejection = Cur2AdapterError::InvalidValue {
            row_number,
            field: RequiredField::LineItemType,
        };
        for _ in 0..2 {
            assert_eq!(observe_cur2_charge_and_identity(&invalid), Err(rejection));
            assert_eq!(adapt_cur2_rows(&[accepted, invalid]), Err(rejection));
            assert_eq!(observe_cur2_rows(&[accepted, invalid]), Err(rejection));
        }
        let recovered = adapt_cur2_rows(&accepted_rows).expect("valid batch recovers");
        assert_eq!(recovered, published);
        assert_eq!(recovered.len(), 1);
        assert_usage_resource_observation(&recovered[0]);
    }
}

#[test]
fn billed_resource_limit_rejects_one_byte_over_and_recovers_row_identity_and_charge() {
    let retained_resource = "x".repeat(MAX_CUR2_IDENTITY_BYTES);
    let one_byte_over = format!("x{retained_resource}");
    let retained = row(401, Some(&retained_resource), "2.5", "17.25");
    let invalid = Cur2ExportRow {
        row_number: 402,
        service: Some("AmazonRDS"),
        region: Some("eu-west-1"),
        usage_account: Some("012345678901"),
        resource_id: Some(&one_byte_over),
        ..row(402, None, "7", "99.00")
    };
    let recovery_resource = "arn:aws:rds:eu-west-1:012345678901:snapshot:rds:recovered";
    let recovered = Cur2ExportRow {
        service: Some("AmazonRDS"),
        region: Some("eu-west-1"),
        usage_account: Some("012345678901"),
        usage: Some("SnapshotUsage"),
        ..row(403, Some(recovery_resource), "3", "4.50")
    };
    let rejection = Cur2AdapterError::Normalization {
        row_number: 402,
        source: CurParseError::FieldTooLong(CurField::ResourceId),
    };

    let (category, identity, amount) =
        observe_cur2_charge_and_identity(&retained).expect("limit-sized resource is retained");
    assert_eq!(category, ChargeCategory::Usage);
    assert_matched_identity(
        &identity,
        &retained_resource,
        "210987654321",
        "us-east-1",
        "ec2",
    );
    assert_eq!(amount, Money::new(172_500_000_000, Currency::USD));
    assert_eq!(adapt_cur2_row(&invalid), Err(rejection));
    assert_eq!(
        adapt_cur2_rows(&[retained, invalid, recovered]),
        Err(rejection)
    );
    assert_eq!(
        observe_cur2_rows(&[retained, invalid, recovered]),
        Err(rejection)
    );

    let replay =
        adapt_cur2_rows(&[retained, recovered]).expect("valid rows replay after rejection");
    let [retained_line, recovered_line]: &[_; 2] =
        replay.as_slice().try_into().expect("two replayed rows");
    assert_eq!(retained_line.row_number(), 401);
    assert_eq!(
        retained_line.resource_id(),
        Some(retained_resource.as_str())
    );
    assert_eq!(
        retained_line.amount(),
        Money::new(172_500_000_000, Currency::USD)
    );
    let (next_category, next_identity, next_amount) = observe_cur2_line(recovered_line);
    assert_eq!(next_category, ChargeCategory::Usage);
    assert_matched_identity(
        &next_identity,
        recovery_resource,
        "012345678901",
        "eu-west-1",
        "rds",
    );
    assert_eq!(next_amount, Money::new(45_000_000_000, Currency::USD));
}

fn observe_cur2_charge_and_identity(
    row: &Cur2ExportRow<'_>,
) -> Result<(ChargeCategory, CurResourceIdentity, Money), Cur2AdapterError> {
    let line = adapt_cur2_row(row)?;
    Ok(observe_cur2_line(&line))
}

fn observe_cur2_line(line: &Cur2Line<'_>) -> (ChargeCategory, CurResourceIdentity, Money) {
    let charge = classify_cur_line(line);
    (
        charge.category(),
        normalize_cur_line(charge.line().normalized()),
        charge.line().amount(),
    )
}

fn observe_cur2_rows(
    rows: &[Cur2ExportRow<'_>],
) -> Result<Vec<(ChargeCategory, CurResourceIdentity, Money)>, Cur2AdapterError> {
    adapt_cur2_rows(rows).map(|lines| lines.iter().map(observe_cur2_line).collect())
}

fn assert_usage_resource_observation(line: &Cur2Line<'_>) {
    assert_eq!(line.row_number(), 303);
    let (category, identity, amount) = observe_cur2_line(line);
    assert_eq!(category, ChargeCategory::Usage);
    assert_eq!(amount, Money::new(12_500_000_000, Currency::USD));
    assert_matched_identity(
        &identity,
        "i-0123456789abcdef0",
        "210987654321",
        "us-east-1",
        "ec2",
    );
}

fn assert_recovered_usage_batch(lines: &[Cur2Line<'_>]) {
    let [matched, unmatched] = lines else {
        panic!("expected exactly two published lines");
    };
    assert_eq!([matched.row_number(), unmatched.row_number()], [303, 302]);
    assert_usage_resource_observation(matched);
    let (category, identity, amount) = observe_cur2_line(unmatched);
    assert_eq!(category, ChargeCategory::Usage);
    assert_eq!(amount, Money::new(30_000_000_000, Currency::USD));
    assert_eq!(
        identity,
        CurResourceIdentity::Unmatched(UnmatchedReason::MissingResourceId)
    );
}

fn assert_matched_identity(
    identity: &CurResourceIdentity,
    resource_id: &str,
    account: &str,
    region: &str,
    service: &str,
) {
    assert!(matches!(
        identity,
        CurResourceIdentity::Matched(key)
            if key.resource_id().as_str() == resource_id
                && key.account().as_str() == account
                && key.region().as_str() == region
                && key.service().as_str() == service
    ));
}

#[test]
fn cross_month_mixed_currency_batch_replays() -> Result<(), Box<dyn std::error::Error>> {
    let usd = Cur2ExportRow {
        bill_billing_period_start_date: Some("2026-02-01T00:00:00Z"),
        usage_start: Some("2026-01-31T23:59:59.012345678Z"),
        usage_end: Some("2026-02-01T00:00:00.123456789Z"),
        ..row(
            90,
            Some("i-0123456789abcdef0"),
            "1.0000000001",
            "0.1234567891",
        )
    };
    let eur = Cur2ExportRow {
        line_item_type: Some("SavingsPlanNegation"),
        bill_billing_period_start_date: Some("2026-02-01T00:00:00Z"),
        usage_start: Some("2026-01-31T20:00:00Z"),
        usage_end: Some("2026-01-31T21:00:00Z"),
        currency: Some("EUR"),
        ..row(12, None, "-2.0000000001", "-0.9876543219")
    };
    let rows = [usd, eur];
    let accepted = adapt_cur2_rows(&rows)?;
    assert_cross_month_consumers(accepted.as_slice().try_into()?);

    let invalid = Cur2ExportRow {
        row_number: 2,
        amount: None,
        ..eur
    };
    let rejection = Cur2AdapterError::InvalidRequiredField {
        row_number: 2,
        field: RequiredField::Amount,
        state: FieldState::Missing,
    };
    assert_eq!(adapt_cur2_row(&invalid), Err(rejection));
    assert_eq!(adapt_cur2_rows(&[usd, invalid, eur]), Err(rejection));

    let replay = adapt_cur2_rows(&rows)?;
    assert_eq!(replay, accepted);
    assert_cross_month_consumers(replay.as_slice().try_into()?);
    Ok(())
}

#[test]
fn negative_eur_exchange_consumer_replays_after_precision_and_overflow_rejections() {
    let usd = Cur2ExportRow {
        bill_billing_period_start_date: Some("2026-02-01T00:00:00Z"),
        usage_start: Some("2026-01-31T23:00:00Z"),
        usage_end: Some("2026-02-01T00:00:00Z"),
        ..row(30, Some("res-alpha"), "1", "12.34")
    };
    let exchange = Cur2ExportRow {
        line_item_type: Some("Fee"),
        bill_billing_period_start_date: Some("2026-02-01T00:00:00Z"),
        usage_start: Some("2026-02-01T00:00:00Z"),
        usage_end: Some("2026-02-01T00:00:00Z"),
        region: Some("eu-west-1"),
        service: Some("Amazon Elastic Compute Cloud - Compute"),
        reservation_arn: Some(
            "arn:aws:ec2:eu-west-1:012345678901:reserved-instance-exchange/riex-f8c204c1-5d71-4215-886f-17a3f64ea972",
        ),
        currency: Some("EUR"),
        ..row(31, Some("i-0123456789abcdef0"), "1", "-7.5")
    };
    let rows = [usd, exchange];
    let accepted = adapt_cur2_rows(&rows).expect("valid USD and EUR exchange rows");
    let [usd_line, _exchange_line]: &[_; 2] = accepted.as_slice().try_into().expect("two rows");
    assert_negative_eur_exchange_consumers(accepted.as_slice().try_into().expect("two rows"));
    assert_eq!(usd_line.resource_id(), Some("res-alpha"));

    let maximum_usage = Cur2ExportRow {
        usage_amount: Some("17014118346046923173168730371.5884105727"),
        ..usd
    };
    let (category, _, amount) =
        observe_cur2_charge_and_identity(&maximum_usage).expect("i128::MAX usage is accepted");
    assert_eq!(category, ChargeCategory::Usage);
    assert_eq!(amount, Money::new(123_400_000_000, Currency::USD));
    assert_eq!(
        adapt_cur2_row(&maximum_usage)
            .expect("maximum usage normalizes")
            .usage_amount()
            .scaled_units(),
        i128::MAX
    );

    for (invalid, rejection) in [
        (
            Cur2ExportRow {
                row_number: 32,
                amount: Some("0.00000000001"),
                ..exchange
            },
            Cur2AdapterError::Normalization {
                row_number: 32,
                source: CurParseError::InvalidAmount(PriceError::TooPrecise),
            },
        ),
        (
            Cur2ExportRow {
                row_number: 33,
                amount: Some("17014118346046923173168730371.5884105728"),
                ..exchange
            },
            Cur2AdapterError::Normalization {
                row_number: 33,
                source: CurParseError::InvalidAmount(PriceError::Overflow),
            },
        ),
        (
            Cur2ExportRow {
                row_number: 34,
                usage_amount: Some("0.00000000001"),
                ..exchange
            },
            Cur2AdapterError::InvalidUsageAmount {
                row_number: 34,
                source: PriceError::TooPrecise,
            },
        ),
        (
            Cur2ExportRow {
                row_number: 35,
                usage_amount: Some("17014118346046923173168730371.5884105728"),
                ..exchange
            },
            Cur2AdapterError::InvalidUsageAmount {
                row_number: 35,
                source: PriceError::Overflow,
            },
        ),
    ] {
        assert_eq!(adapt_cur2_row(&invalid), Err(rejection));
        assert_eq!(observe_cur2_charge_and_identity(&invalid), Err(rejection));
        assert_eq!(adapt_cur2_rows(&[usd, invalid, exchange]), Err(rejection));
        assert_eq!(observe_cur2_rows(&[usd, invalid, exchange]), Err(rejection));

        let recovered = adapt_cur2_rows(&rows).expect("accepted mixed-currency batch recovers");
        assert_eq!(recovered, accepted);
        assert_negative_eur_exchange_consumers(
            recovered.as_slice().try_into().expect("two recovered rows"),
        );
    }
}

fn assert_negative_eur_exchange_consumers([usd, exchange]: &[Cur2Line<'_>; 2]) {
    let inner_usd = classify_cur_line(usd);
    assert_eq!(inner_usd.category(), ChargeCategory::Usage);
    assert_eq!(inner_usd.line().row_number(), 30);
    assert_eq!(
        inner_usd.line().normalized().payer_account(),
        "123456789012"
    );
    assert_eq!(
        inner_usd.line().normalized().usage_account(),
        Some("210987654321")
    );
    assert_eq!(inner_usd.line().resource_id(), Some("res-alpha"));
    assert_matched_identity(
        &normalize_cur_line(inner_usd.line().normalized()),
        "res-alpha",
        "210987654321",
        "us-east-1",
        "ec2",
    );
    assert_eq!(inner_usd.line().normalized().region(), "us-east-1");
    assert_eq!(inner_usd.line().normalized().service(), "AmazonEC2");
    assert_eq!(inner_usd.line().normalized().usage(), "BoxUsage:m7i.large");
    assert_eq!(inner_usd.line().normalized().period(), "2026-02");
    assert_eq!(
        inner_usd.line().usage_interval().start(),
        "2026-01-31T23:00:00Z"
    );
    assert_eq!(
        inner_usd.line().usage_interval().end(),
        "2026-02-01T00:00:00Z"
    );
    assert_eq!(
        inner_usd.line().usage_amount().scaled_units(),
        10_000_000_000
    );
    assert_eq!(
        inner_usd.line().amount(),
        Money::new(123_400_000_000, Currency::USD)
    );

    let inner_exchange = classify_cur_line(exchange);
    assert_eq!(inner_exchange.category(), ChargeCategory::Commitment);
    assert_eq!(inner_exchange.line().row_number(), 31);
    assert_eq!(inner_exchange.line().line_item_type(), "Fee");
    assert_eq!(
        inner_exchange.line().reservation_arn(),
        Some(
            "arn:aws:ec2:eu-west-1:012345678901:reserved-instance-exchange/riex-f8c204c1-5d71-4215-886f-17a3f64ea972"
        )
    );
    assert_eq!(
        inner_exchange.line().normalized().payer_account(),
        "123456789012"
    );
    assert_eq!(
        inner_exchange.line().normalized().usage_account(),
        Some("210987654321")
    );
    assert_eq!(inner_exchange.line().normalized().region(), "eu-west-1");
    assert_eq!(
        inner_exchange.line().normalized().service(),
        "Amazon Elastic Compute Cloud - Compute"
    );
    assert_eq!(
        inner_exchange.line().normalized().usage(),
        "BoxUsage:m7i.large"
    );
    assert_eq!(inner_exchange.line().normalized().period(), "2026-02");
    assert_eq!(
        inner_exchange.line().usage_interval().start(),
        "2026-02-01T00:00:00Z"
    );
    assert_eq!(
        inner_exchange.line().usage_interval().end(),
        "2026-02-01T00:00:00Z"
    );
    assert_eq!(
        inner_exchange.line().usage_amount().scaled_units(),
        10_000_000_000
    );
    assert_eq!(
        inner_exchange.line().amount(),
        Money::new(-75_000_000_000, Currency::EUR)
    );
    assert_eq!(
        inner_exchange.line().resource_id(),
        Some("i-0123456789abcdef0")
    );
    assert_matched_identity(
        &normalize_cur_line(inner_exchange.line().normalized()),
        "i-0123456789abcdef0",
        "210987654321",
        "eu-west-1",
        "ec2",
    );
}

fn assert_cross_month_consumers([usd, eur]: &[Cur2Line<'_>; 2]) {
    let inner_usd = classify_cur_line(usd);
    let inner_eur = classify_cur_line(eur);
    assert_eq!(inner_usd.category(), ChargeCategory::Usage);
    assert_eq!(inner_eur.category(), ChargeCategory::Discount);
    let (inner_usd_2, inner_eur_2) = (inner_usd.line(), inner_eur.line());
    assert_eq!(inner_usd_2.row_number(), 90);
    assert_eq!(inner_eur_2.row_number(), 12);
    assert_eq!(inner_usd_2.line_item_type(), "Usage");
    assert_eq!(inner_eur_2.line_item_type(), "SavingsPlanNegation");
    assert_eq!(inner_usd_2.normalized().period(), "2026-02");
    assert_eq!(inner_eur_2.normalized().period(), "2026-02");
    assert_eq!(
        inner_usd_2.usage_interval().start(),
        "2026-01-31T23:59:59.012345678Z"
    );
    assert_eq!(
        inner_usd_2.usage_interval().end(),
        "2026-02-01T00:00:00.123456789Z"
    );
    assert_eq!(inner_eur_2.usage_interval().start(), "2026-01-31T20:00:00Z");
    assert_eq!(inner_eur_2.usage_interval().end(), "2026-01-31T21:00:00Z");
    assert_eq!(inner_usd_2.usage_amount().scaled_units(), 10_000_000_001);
    assert_eq!(inner_eur_2.usage_amount().scaled_units(), -20_000_000_001);
    assert_eq!(
        inner_usd_2.amount(),
        Money::new(1_234_567_891, Currency::USD)
    );
    assert_eq!(
        inner_eur_2.amount(),
        Money::new(-9_876_543_219, Currency::EUR)
    );
    assert_eq!(inner_usd_2.resource_id(), Some("i-0123456789abcdef0"));
    assert_eq!(inner_eur_2.resource_id(), None);
    assert_matched_identity(
        &normalize_cur_line(inner_usd_2.normalized()),
        "i-0123456789abcdef0",
        "210987654321",
        "us-east-1",
        "ec2",
    );
    assert_eq!(
        normalize_cur_line(inner_eur_2.normalized()),
        CurResourceIdentity::Unmatched(UnmatchedReason::MissingResourceId)
    );
}

#[test]
fn mixed_fee_batch_recovers_after_malformed_last_reservation_without_stale_capture() {
    let captured_rds = Cur2ExportRow {
        line_item_type: Some("Fee"),
        service: Some("AmazonRDS"),
        usage: Some("HeavyUsage:db.r6g.large"),
        reservation_arn: Some("arn:aws:rds:us-east-1:123456789012:ri:myreservedinstance"),
        ..row(91, None, "0", "1")
    };
    let captured_exchange = Cur2ExportRow {
        line_item_type: Some("Fee"),
        region: Some("eu-west-1"),
        usage_account: Some("012345678901"),
        usage: Some("EU-HeavyUsage:m5.large"),
        resource_id: Some("i-0123456789abcdef0"),
        reservation_arn: Some(
            "arn:aws:ec2:eu-west-1:012345678901:reserved-instance-exchange/riex-f8c204c1-5d71-4215-886f-17a3f64ea972",
        ),
        ..row(92, None, "0", "42.50")
    };
    let captured_rows = [captured_rds, captured_exchange];
    let captured = adapt_cur2_rows(&captured_rows).expect("initial mixed fee batch is captured");
    assert_eq!(captured.len(), 2);
    assert_eq!(captured[0].row_number(), 91);
    assert_eq!(captured[1].row_number(), 92);

    let malformed_last = Cur2ExportRow {
        row_number: 93,
        service: Some("AmazonEC2"),
        ..captured_rds
    };
    let rejection = Cur2AdapterError::InvalidReservation { row_number: 93 };
    let rejected_rows = [captured_rds, captured_exchange, malformed_last];
    assert_eq!(adapt_cur2_rows(&rejected_rows), Err(rejection));
    assert_eq!(observe_cur2_rows(&rejected_rows), Err(rejection));

    let search_arn = "arn:aws:es:eu-central-1:123456789012:reservedInstance/438012d3-4052-4cc7-b2e3-8d3372e0e706";
    let search_fee = Cur2ExportRow {
        line_item_type: Some("Fee"),
        region: Some("eu-central-1"),
        service: Some("opensearch"),
        reservation_arn: Some(search_arn),
        currency: Some("EUR"),
        ..row(94, None, "0", "2.75")
    };
    let exchange_fee = Cur2ExportRow {
        row_number: 95,
        amount: Some("-9.5"),
        ..captured_exchange
    };
    let recovered_rows = [search_fee, exchange_fee];
    let recovered = adapt_cur2_rows(&recovered_rows).expect("different mixed fee batch recovers");
    assert_ne!(recovered, captured);
    let [search_line, exchange_line]: &[_; 2] = recovered
        .as_slice()
        .try_into()
        .expect("two recovered fee rows");
    assert_eq!(
        [search_line.row_number(), exchange_line.row_number()],
        [94, 95]
    );
    assert_eq!(search_line.line_item_type(), "Fee");
    assert_eq!(search_line.reservation_arn(), Some(search_arn));
    assert_eq!(search_line.resource_id(), None);
    assert_eq!(search_line.currency(), Currency::EUR);
    assert_eq!(
        search_line.amount(),
        Money::new(27_500_000_000, Currency::EUR)
    );
    assert_eq!(exchange_line.line_item_type(), "Fee");
    assert_eq!(
        exchange_line.reservation_arn(),
        captured_exchange.reservation_arn
    );
    assert_eq!(exchange_line.resource_id(), Some("i-0123456789abcdef0"));
    assert_eq!(exchange_line.currency(), Currency::USD);
    assert_eq!(
        exchange_line.amount(),
        Money::new(-95_000_000_000, Currency::USD)
    );

    let (category, identity, amount) = observe_cur2_line(search_line);
    assert_eq!(category, ChargeCategory::Commitment);
    assert_eq!(amount, Money::new(27_500_000_000, Currency::EUR));
    assert_eq!(
        identity,
        CurResourceIdentity::Unmatched(UnmatchedReason::MissingResourceId)
    );
    let (next_category, next_identity, next_amount) = observe_cur2_line(exchange_line);
    assert_eq!(next_category, ChargeCategory::Commitment);
    assert_eq!(next_amount, Money::new(-95_000_000_000, Currency::USD));
    assert_matched_identity(
        &next_identity,
        "i-0123456789abcdef0",
        "012345678901",
        "eu-west-1",
        "ec2",
    );
}

#[test]
fn reservation_evidence_must_match_row_service() -> Result<(), Cur2AdapterError> {
    let rds_fee = Cur2ExportRow {
        line_item_type: Some("Fee"),
        service: Some("AmazonRDS"),
        usage: Some("HeavyUsage:db.r6g.large"),
        reservation_arn: Some("arn:aws:rds:us-east-1:123456789012:ri:myreservedinstance"),
        ..row(91, None, "0", "1")
    };
    let true_up = Cur2ExportRow {
        line_item_type: Some("Fee"),
        region: Some("eu-west-1"),
        usage_account: Some("012345678901"),
        usage: Some("EU-HeavyUsage:m5.large"),
        resource_id: Some("i-0123456789abcdef0"),
        reservation_arn: Some(
            "arn:aws:ec2:eu-west-1:012345678901:reserved-instance-exchange/riex-f8c204c1-5d71-4215-886f-17a3f64ea972",
        ),
        ..row(92, None, "0", "42.50")
    };
    let dynamodb_capacity = Cur2ExportRow {
        line_item_type: Some("Fee"),
        service: Some("AmazonDynamoDB"),
        usage: Some("ReadCapacityUnit-Hrs"),
        reservation_arn: Some(
            "arn:aws:dynamodb:us-east-1:123456789012:reserved-capacity/438012d3-4052-4cc7-b2e3-8d3372e0e706",
        ),
        ..rds_fee
    };
    let fees = [rds_fee, true_up];
    let lines = adapt_cur2_rows(&fees)?;
    let [rds_line, true_up_line]: &[_; 2] = lines.as_slice().try_into().expect("two fee lines");
    assert_eq!(rds_line.row_number(), 91);
    assert_eq!(true_up_line.row_number(), 92);
    for (line, expected_arn) in [
        (
            rds_line,
            "arn:aws:rds:us-east-1:123456789012:ri:myreservedinstance",
        ),
        (
            true_up_line,
            "arn:aws:ec2:eu-west-1:012345678901:reserved-instance-exchange/riex-f8c204c1-5d71-4215-886f-17a3f64ea972",
        ),
    ] {
        let charge = classify_cur_line(line);
        assert_eq!(charge.category(), ChargeCategory::Commitment);
        assert_eq!(charge.line().reservation_arn(), Some(expected_arn));
    }
    let (category, identity, amount) = observe_cur2_line(rds_line);
    assert_eq!(category, ChargeCategory::Commitment);
    assert_eq!(amount, Money::new(10_000_000_000, Currency::USD));
    assert_eq!(
        identity,
        CurResourceIdentity::Unmatched(UnmatchedReason::MissingResourceId)
    );
    let (next_category, next_identity, next_amount) = observe_cur2_line(true_up_line);
    assert_eq!(next_category, ChargeCategory::Commitment);
    assert_eq!(next_amount, Money::new(425_000_000_000, Currency::USD));
    assert_matched_identity(
        &next_identity,
        "i-0123456789abcdef0",
        "012345678901",
        "eu-west-1",
        "ec2",
    );

    for invalid in [
        Cur2ExportRow {
            row_number: 11,
            ..dynamodb_capacity
        },
        Cur2ExportRow {
            row_number: 5,
            service: Some("AmazonEC2"),
            ..rds_fee
        },
        Cur2ExportRow {
            row_number: 6,
            reservation_arn: Some(
                "arn:aws:ec2:eu-west-1:012345678901:reserved-instance-exchange/\
                 f8c204c1-5d71-4215-886f-17a3f64ea972",
            ),
            ..true_up
        },
        Cur2ExportRow {
            row_number: 8,
            service: Some("AmazonDynamoDB"),
            usage: Some("ReadCapacityUnit-Hrs"),
            reservation_arn: Some("arn:aws:dynamodb:us-east-1:123456789012:table/orders"),
            ..rds_fee
        },
        Cur2ExportRow {
            row_number: 10,
            reservation_arn: Some(
                "arn:aws:dynamodb:us-east-1:123456789012:reserved-capacity/rc-123",
            ),
            ..dynamodb_capacity
        },
        Cur2ExportRow {
            row_number: 12,
            reservation_arn: Some("rc-123"),
            ..dynamodb_capacity
        },
    ] {
        let row_number = invalid.row_number;
        let rejection = Cur2AdapterError::InvalidReservation { row_number };
        let rejected_rows = [rds_fee, invalid];
        for _ in 0..2 {
            assert_eq!(adapt_cur2_row(&invalid), Err(rejection));
            assert_eq!(observe_cur2_charge_and_identity(&invalid), Err(rejection));
            assert_eq!(adapt_cur2_rows(&rejected_rows), Err(rejection));
            assert_eq!(observe_cur2_rows(&rejected_rows), Err(rejection));
        }
        let recovered = adapt_cur2_rows(&fees).expect("valid fee batch recovers");
        assert_eq!(recovered, lines);
        let [recovered_rds, recovered_true_up]: &[_; 2] = recovered
            .as_slice()
            .try_into()
            .expect("two recovered fee lines");
        assert_eq!(
            observe_cur2_line(recovered_rds).0,
            ChargeCategory::Commitment
        );
        assert_eq!(
            observe_cur2_line(recovered_rds).1,
            CurResourceIdentity::Unmatched(UnmatchedReason::MissingResourceId)
        );
        assert_eq!(
            observe_cur2_line(recovered_rds).2,
            Money::new(10_000_000_000, Currency::USD)
        );
        let (line_category, row_identity, ledger_amount) = observe_cur2_line(recovered_true_up);
        assert_eq!(line_category, ChargeCategory::Commitment);
        assert_eq!(ledger_amount, Money::new(425_000_000_000, Currency::USD));
        assert_matched_identity(
            &row_identity,
            "i-0123456789abcdef0",
            "012345678901",
            "eu-west-1",
            "ec2",
        );
    }
    Ok(())
}

#[test]
fn opensearch_fee_aliases_classify_and_replay_with_reservation_evidence() {
    let reservation_arn = "arn:aws:es:eu-central-1:123456789012:reservedInstance/438012d3-4052-4cc7-b2e3-8d3372e0e706";
    for (row_number, service) in [(41, "opensearch"), (42, "AmazonES")] {
        let accepted = Cur2ExportRow {
            line_item_type: Some("Fee"),
            region: Some("eu-central-1"),
            service: Some(service),
            reservation_arn: Some(reservation_arn),
            ..row(row_number, None, "0", "1")
        };
        let accepted_line = adapt_cur2_row(&accepted).expect("valid OpenSearch reservation fee");
        let accepted_observation =
            observe_cur2_charge_and_identity(&accepted).expect("fee is publicly observable");
        assert_eq!(accepted_observation.0, ChargeCategory::Commitment);
        assert_eq!(
            accepted_observation.1,
            CurResourceIdentity::Unmatched(UnmatchedReason::MissingResourceId)
        );
        assert_eq!(
            accepted_observation.2,
            Money::new(10_000_000_000, Currency::USD)
        );
        assert_eq!(accepted_line.reservation_arn(), Some(reservation_arn));
        assert_eq!(
            classify_cur_line(&accepted_line).category(),
            ChargeCategory::Commitment
        );

        let invalid = Cur2ExportRow {
            row_number: 43,
            service: Some("AmazonESx"),
            ..accepted
        };
        let rejection = Cur2AdapterError::InvalidReservation { row_number: 43 };
        assert_eq!(adapt_cur2_row(&invalid), Err(rejection));
        assert_eq!(observe_cur2_charge_and_identity(&invalid), Err(rejection));
        assert_eq!(adapt_cur2_rows(&[accepted, invalid]), Err(rejection));
        assert_eq!(observe_cur2_rows(&[accepted, invalid]), Err(rejection));

        let recovered = adapt_cur2_row(&accepted).expect("fee replays after rejected row");
        assert_eq!(recovered, accepted_line);
        assert_eq!(
            observe_cur2_charge_and_identity(&accepted),
            Ok(accepted_observation)
        );
        assert_eq!(
            classify_cur_line(&recovered).category(),
            ChargeCategory::Commitment
        );
    }
}
