use super::*;
use parquet::schema::parser::parse_message_type;

const STRING: &str = "BYTE_ARRAY";

fn cur_schema(overrides: &[(&str, &str)], drop: &[&str]) -> Result<SchemaDescriptor, String> {
    let mut lines = Vec::new();
    lines.push("OPTIONAL BYTE_ARRAY identity_line_item_id (STRING);".to_owned());
    for column in COLUMNS {
        if drop.contains(&column.name) {
            continue;
        }
        let declared = match overrides.iter().find(|(name, _)| *name == column.name) {
            Some((_, declared)) => (*declared).to_owned(),
            None => match column.expected {
                Expected::String => format!("OPTIONAL {STRING} {} (STRING)", column.name),
                Expected::Double => format!("OPTIONAL DOUBLE {}", column.name),
                Expected::Timestamp => {
                    format!("OPTIONAL INT64 {} (TIMESTAMP(MILLIS,true))", column.name)
                }
            },
        };
        lines.push(if declared.ends_with('}') {
            declared
        } else {
            format!("{declared};")
        });
    }
    lines.push(
        "OPTIONAL group product (MAP) { REPEATED group key_value { REQUIRED BYTE_ARRAY key (STRING); OPTIONAL BYTE_ARRAY value (STRING); } }"
            .to_owned(),
    );
    lines.push("OPTIONAL DOUBLE line_item_net_unblended_cost;".to_owned());
    let message = format!("message schema {{ {} }}", lines.join(" "));
    let schema = parse_message_type(&message).map_err(|error| error.to_string())?;
    Ok(SchemaDescriptor::new(Arc::new(schema)))
}

fn plan(overrides: &[(&str, &str)], drop: &[&str]) -> Result<Projection, Reason> {
    let schema = cur_schema(overrides, drop).map_err(|_| Reason::UnreadablePart)?;
    plan_projection(&schema).map_err(|refusal| refusal.reason)
}

#[test]
fn the_documented_cur2_types_project_every_needed_column() -> Result<(), Reason> {
    let projection = plan(&[], &[])?;
    assert_eq!(projection.columns.len(), COLUMNS.len());
    assert_eq!(projection.schema.get_fields().len(), COLUMNS.len());
    for (projected, column) in projection.columns.iter().zip(COLUMNS) {
        assert_eq!(projected.name, column.name);
        assert_eq!(projected.slot, column.slot);
    }
    Ok(())
}

#[test]
fn microsecond_and_legacy_converted_timestamps_are_accepted() -> Result<(), Reason> {
    let projection = plan(
        &[
            (
                "line_item_usage_start_date",
                "OPTIONAL INT64 line_item_usage_start_date (TIMESTAMP(MICROS,true))",
            ),
            (
                "line_item_usage_end_date",
                "OPTIONAL INT64 line_item_usage_end_date (TIMESTAMP_MILLIS)",
            ),
            (
                "bill_billing_period_start_date",
                "OPTIONAL INT64 bill_billing_period_start_date (TIMESTAMP_MICROS)",
            ),
            (
                "line_item_currency_code",
                "REQUIRED BYTE_ARRAY line_item_currency_code (UTF8)",
            ),
        ],
        &[],
    )?;
    let kind = |name: &str| {
        projection
            .columns
            .iter()
            .find(|column| column.name == name)
            .map(|column| column.kind)
    };
    assert_eq!(
        kind("line_item_usage_start_date"),
        Some(Kind::Timestamp(TimeUnit::Micros))
    );
    assert_eq!(
        kind("line_item_usage_end_date"),
        Some(Kind::Timestamp(TimeUnit::Millis))
    );
    assert_eq!(
        kind("bill_billing_period_start_date"),
        Some(Kind::Timestamp(TimeUnit::Micros))
    );
    assert_eq!(kind("line_item_currency_code"), Some(Kind::String));
    Ok(())
}

#[test]
fn optional_columns_may_be_absent_but_required_ones_may_not() -> Result<(), Reason> {
    let projection = plan(
        &[],
        &["line_item_resource_id", "reservation_reservation_a_r_n"],
    )?;
    assert_eq!(projection.columns.len(), COLUMNS.len() - 2);
    for column in COLUMNS.iter().filter(|column| column.required) {
        assert_eq!(
            plan(&[], &[column.name]).err(),
            Some(Reason::MissingColumn),
            "{}",
            column.name
        );
    }
    Ok(())
}

#[test]
fn unexpected_types_are_bad_column_type() {
    for (name, declared) in [
        (
            "line_item_unblended_cost",
            "OPTIONAL BYTE_ARRAY line_item_unblended_cost (STRING)",
        ),
        (
            "line_item_unblended_cost",
            "OPTIONAL FLOAT line_item_unblended_cost",
        ),
        (
            "line_item_unblended_cost",
            "OPTIONAL INT64 line_item_unblended_cost (DECIMAL(18,10))",
        ),
        (
            "line_item_usage_amount",
            "REPEATED DOUBLE line_item_usage_amount",
        ),
        (
            "bill_payer_account_id",
            "OPTIONAL BYTE_ARRAY bill_payer_account_id",
        ),
        (
            "bill_payer_account_id",
            "OPTIONAL INT64 bill_payer_account_id",
        ),
        (
            "bill_payer_account_id",
            "OPTIONAL BYTE_ARRAY bill_payer_account_id (JSON)",
        ),
        (
            "line_item_usage_start_date",
            "OPTIONAL INT96 line_item_usage_start_date",
        ),
        (
            "line_item_usage_start_date",
            "OPTIONAL INT64 line_item_usage_start_date",
        ),
        (
            "line_item_usage_start_date",
            "OPTIONAL INT64 line_item_usage_start_date (TIMESTAMP(NANOS,true))",
        ),
        (
            "line_item_usage_start_date",
            "OPTIONAL INT64 line_item_usage_start_date (TIMESTAMP(MILLIS,false))",
        ),
        (
            "line_item_usage_start_date",
            "OPTIONAL INT32 line_item_usage_start_date (DATE)",
        ),
        (
            "line_item_resource_id",
            "OPTIONAL group line_item_resource_id { OPTIONAL BYTE_ARRAY x (STRING); }",
        ),
    ] {
        assert_eq!(
            plan(&[(name, declared)], &[]).err(),
            Some(Reason::BadColumnType),
            "{declared}"
        );
    }
}

#[test]
fn a_column_name_that_occurs_twice_is_refused() -> Result<(), String> {
    let mut message = String::from("message schema {");
    for column in COLUMNS {
        message.push_str(&match column.expected {
            Expected::String => format!(" OPTIONAL BYTE_ARRAY {} (STRING);", column.name),
            Expected::Double => format!(" OPTIONAL DOUBLE {};", column.name),
            Expected::Timestamp => {
                format!(" OPTIONAL INT64 {} (TIMESTAMP(MILLIS,true));", column.name)
            }
        });
    }
    message.push_str(" OPTIONAL DOUBLE line_item_unblended_cost; }");
    let schema = SchemaDescriptor::new(Arc::new(
        parse_message_type(&message).map_err(|error| error.to_string())?,
    ));
    assert_eq!(
        plan_projection(&schema)
            .map(|_| ())
            .map_err(|refusal| refusal.reason),
        Err(Reason::BadColumnType)
    );
    Ok(())
}

const JAN: i64 = 1_767_225_600_000;
const FEB: i64 = 1_769_904_000_000;

fn value(column: Column) -> Field {
    match column.slot {
        Slot::PeriodStart | Slot::UsageStart => Field::TimestampMillis(JAN),
        Slot::UsageEnd => Field::TimestampMillis(JAN + 3_600_000),
        Slot::PayerAccount | Slot::UsageAccount => Field::Str("123456789012".to_owned()),
        Slot::LineItemType => Field::Str("Usage".to_owned()),
        Slot::Currency => Field::Str("USD".to_owned()),
        Slot::Usage => Field::Str("BoxUsage:m7i.large".to_owned()),
        Slot::Service => Field::Str("AmazonEC2".to_owned()),
        Slot::Region => Field::Str("us-east-1".to_owned()),
        Slot::UsageAmount => Field::Double(1.0),
        Slot::Amount => Field::Double(0.1),
        Slot::ReservationArn => Field::Null,
        Slot::ResourceId => Field::Str("i-0abc".to_owned()),
    }
}

fn row_with(changes: &[(Slot, Field)]) -> Row {
    Row::new(
        COLUMNS
            .iter()
            .map(|column| {
                let field = changes
                    .iter()
                    .find(|(slot, _)| *slot == column.slot)
                    .map_or_else(|| value(*column), |(_, field)| field.clone());
                (column.name.to_owned(), field)
            })
            .collect(),
    )
}

fn project(changes: &[(Slot, Field)]) -> Result<OwnedRow, Reason> {
    let projection = plan(&[], &[])?;
    project_row(&row_with(changes), &projection, "2026-01", 9, "part")
        .map_err(|refusal| refusal.reason)
}

#[test]
fn a_row_becomes_cur2_export_text() -> Result<(), Reason> {
    let row = project(&[])?;
    let view = row.view();
    assert_eq!(view.row_number, 9);
    assert_eq!(
        view.bill_billing_period_start_date,
        Some("2026-01-01T00:00:00Z")
    );
    assert_eq!(view.usage_end, Some("2026-01-01T01:00:00Z"));
    assert_eq!(view.amount, Some("0.1"));
    assert_eq!(view.usage_amount, Some("1"));
    assert_eq!(view.payer_account, Some("123456789012"));
    assert_eq!(view.region, Some("us-east-1"));
    assert_eq!(view.reservation_arn, None);
    assert_eq!(view.resource_id, Some("i-0abc"));
    assert_eq!(view.bedrock_model, None);
    assert!(!row.cost_rounded);
    Ok(())
}

#[test]
fn nulls_stay_none_for_the_library_to_judge() -> Result<(), Reason> {
    let row = project(&[
        (Slot::Amount, Field::Null),
        (Slot::UsageAmount, Field::Null),
        (Slot::PeriodStart, Field::Null),
        (Slot::Region, Field::Null),
    ])?;
    assert_eq!(row.amount, None);
    assert_eq!(row.usage_amount, None);
    assert_eq!(row.period_start, None);
    assert_eq!(row.region, None);
    Ok(())
}

#[test]
fn row_refusals_follow_the_spec_order() {
    assert_eq!(
        project(&[(Slot::PeriodStart, Field::TimestampMillis(FEB))]).err(),
        Some(Reason::WrongPeriod)
    );

    assert_eq!(
        project(&[
            (Slot::PeriodStart, Field::TimestampMillis(FEB)),
            (Slot::Amount, Field::Double(f64::NAN))
        ])
        .err(),
        Some(Reason::WrongPeriod)
    );
    assert_eq!(
        project(&[(Slot::Amount, Field::Double(f64::NAN))]).err(),
        Some(Reason::Nonfinite)
    );
    assert_eq!(
        project(&[(Slot::Amount, Field::Double(f64::NEG_INFINITY))]).err(),
        Some(Reason::Nonfinite)
    );
    assert_eq!(
        project(&[(Slot::Amount, Field::Double(2e15))]).err(),
        Some(Reason::OutOfRange)
    );
    assert_eq!(
        project(&[(Slot::UsageAmount, Field::Double(f64::NAN))]).err(),
        Some(Reason::Nonfinite)
    );
    assert_eq!(
        project(&[(Slot::UsageAmount, Field::Double(f64::INFINITY))]).err(),
        Some(Reason::Nonfinite)
    );

    assert!(project(&[(Slot::UsageAmount, Field::Double(1e300))]).is_ok());
    assert_eq!(
        project(&[(Slot::Amount, Field::Str("1".to_owned()))]).err(),
        Some(Reason::UnreadablePart)
    );
    assert_eq!(
        project(&[(Slot::Region, Field::Long(1))]).err(),
        Some(Reason::UnreadablePart)
    );
    assert_eq!(
        project(&[(Slot::UsageStart, Field::TimestampMicros(JAN * 1000))]).err(),
        Some(Reason::UnreadablePart)
    );
}

#[test]
fn rounded_costs_are_flagged_and_timestamps_read_from_plain_int64() -> Result<(), Reason> {
    let row = project(&[
        (Slot::Amount, Field::Double(0.000_000_000_15)),
        (Slot::UsageStart, Field::Long(JAN + 500)),
    ])?;
    assert_eq!(row.amount.as_deref(), Some("0.0000000002"));
    assert!(row.cost_rounded);
    assert_eq!(row.usage_start.as_deref(), Some("2026-01-01T00:00:00.500Z"));
    let negative_zero = project(&[(Slot::Amount, Field::Double(-0.0))])?;
    assert_eq!(negative_zero.amount.as_deref(), Some("0"));
    Ok(())
}

#[test]
fn only_cost_rounding_sets_the_cost_rounded_flag() -> Result<(), Reason> {
    let row = project(&[
        (Slot::Amount, Field::Double(-12.34)),
        (
            Slot::UsageAmount,
            Field::Double(0.000_000_953_674_316_406_25),
        ),
    ])?;
    assert_eq!(row.amount.as_deref(), Some("-12.34"));
    assert_eq!(row.usage_amount.as_deref(), Some("0.0000009537"));
    assert!(!row.cost_rounded);

    let next_row = project(&[
        (Slot::Amount, Field::Double(-2.5e-10)),
        (Slot::UsageAmount, Field::Double(123.25)),
    ])?;
    assert_eq!(next_row.amount.as_deref(), Some("-0.0000000002"));
    assert_eq!(next_row.usage_amount.as_deref(), Some("123.25"));
    assert!(next_row.cost_rounded);
    Ok(())
}

#[test]
fn a_row_with_the_wrong_shape_is_unreadable() -> Result<(), Reason> {
    let projection = plan(&[], &[])?;
    let short = Row::new(vec![(
        "bill_billing_period_start_date".to_owned(),
        Field::TimestampMillis(JAN),
    )]);
    assert_eq!(
        project_row(&short, &projection, "2026-01", 1, "p")
            .map(|_| ())
            .map_err(|refusal| refusal.reason),
        Err(Reason::UnreadablePart)
    );
    let mut long = row_with(&[]).into_columns();
    long.push(("extra".to_owned(), Field::Null));
    assert_eq!(
        project_row(&Row::new(long), &projection, "2026-01", 1, "p")
            .map(|_| ())
            .map_err(|refusal| refusal.reason),
        Err(Reason::UnreadablePart)
    );
    Ok(())
}

#[test]
fn the_period_check_compares_the_start_month_only() {
    assert!(check_period(Some("2026-01-01T00:00:00Z"), "2026-01", "p", 1).is_ok());
    assert!(check_period(None, "2026-01", "p", 1).is_ok());
    for start in [
        "2026-02-01T00:00:00Z",
        "2025-01-01T00:00:00Z",
        "-2026-01",
        "2026-0",
        "",
    ] {
        assert_eq!(
            check_period(Some(start), "2026-01", "p", 1).map_err(|refusal| refusal.reason),
            Err(Reason::WrongPeriod),
            "{start}"
        );
    }
}

#[test]
fn values_must_carry_the_unit_their_column_declares() -> Result<(), Reason> {
    let micros = [
        "bill_billing_period_start_date",
        "line_item_usage_start_date",
        "line_item_usage_end_date",
    ]
    .map(|name| {
        (
            name,
            format!("OPTIONAL INT64 {name} (TIMESTAMP(MICROS,true))"),
        )
    });
    let overrides: Vec<(&str, &str)> = micros
        .iter()
        .map(|(name, declared)| (*name, declared.as_str()))
        .collect();
    let projection = plan(&overrides, &[])?;
    let row = |start: Field| {
        row_with(&[
            (Slot::PeriodStart, Field::TimestampMicros(JAN * 1000)),
            (Slot::UsageStart, start),
            (
                Slot::UsageEnd,
                Field::TimestampMicros((JAN + 3_600_000) * 1000 + 1),
            ),
        ])
    };
    let read = |next_row: Row| {
        project_row(&next_row, &projection, "2026-01", 1, "p").map_err(|refusal| refusal.reason)
    };
    let owned = read(row(Field::TimestampMicros(JAN * 1000 + 7)))?;
    assert_eq!(owned.period_start.as_deref(), Some("2026-01-01T00:00:00Z"));
    assert_eq!(
        owned.usage_start.as_deref(),
        Some("2026-01-01T00:00:00.000007Z")
    );
    assert_eq!(
        owned.usage_end.as_deref(),
        Some("2026-01-01T01:00:00.000001Z")
    );
    assert_eq!(
        read(row(Field::TimestampMillis(JAN))).map(|_| ()),
        Err(Reason::UnreadablePart)
    );
    Ok(())
}

#[test]
fn misordered_same_type_fields_are_unreadable() -> Result<(), Reason> {
    let projection = plan(&[], &[])?;
    let mut fields = row_with(&[]).into_columns();
    let amount = fields
        .iter()
        .position(|(name, _)| name == "line_item_unblended_cost")
        .ok_or(Reason::UnreadablePart)?;
    let usage = fields
        .iter()
        .position(|(name, _)| name == "line_item_usage_amount")
        .ok_or(Reason::UnreadablePart)?;
    fields.swap(amount, usage);
    assert_eq!(
        project_row(&Row::new(fields), &projection, "2026-01", 9, "part")
            .map(|_| ())
            .map_err(|refusal| refusal.reason),
        Err(Reason::UnreadablePart)
    );
    Ok(())
}
