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

use inventory_assessment::query::{
    q03::{ColumnSchema, RelationSchema, ScalarType, SnapshotSchema},
    q10::{
        BillingConstraint, BillingMapping, BillingPeriod, BillingUnknownReason, Clarification,
        ComparisonOperator, CurrencyCode, CurrencyError, DisplayOutcome, FieldRef,
        MONTHLY_THRESHOLD_MINOR, MappingError, OwnershipMapping, RdsMapping, SourceCatalog,
        UnsupportedReason, respond_to_question,
    },
};
use std::error::Error;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

fn field(relation: &str, column: &str) -> TestResult<FieldRef> {
    Ok(FieldRef::new(relation, column)?)
}

fn schema() -> TestResult<SnapshotSchema> {
    Ok(SnapshotSchema::new(vec![
        RelationSchema::new(
            "resource_view",
            vec![
                ColumnSchema::new("kind_code", ScalarType::Text, false),
                ColumnSchema::new("resource_key", ScalarType::Text, false),
            ],
        ),
        RelationSchema::new(
            "owner_evidence",
            vec![
                ColumnSchema::new("resource_key", ScalarType::Text, false),
                ColumnSchema::new("proves_no_owner", ScalarType::Boolean, false),
                ColumnSchema::new("complete", ScalarType::Boolean, false),
            ],
        ),
        RelationSchema::new(
            "cost_observation",
            vec![
                ColumnSchema::new("resource_key", ScalarType::Text, false),
                ColumnSchema::new("amount_minor", ScalarType::Integer, false),
                ColumnSchema::new("currency_code", ScalarType::Text, false),
                ColumnSchema::new("period_code", ScalarType::Text, false),
            ],
        ),
    ])?)
}

fn sources(with_billing: bool) -> TestResult<SourceCatalog> {
    let schema = schema()?;
    let rds = RdsMapping::new(
        field("resource_view", "kind_code")?,
        "AWS::RDS::DBInstance",
        field("resource_view", "resource_key")?,
    )?;
    let ownership = OwnershipMapping::new(
        field("owner_evidence", "resource_key")?,
        field("owner_evidence", "proves_no_owner")?,
        field("owner_evidence", "complete")?,
    );
    let billing = if with_billing {
        Some(BillingMapping::new(
            field("cost_observation", "resource_key")?,
            field("cost_observation", "amount_minor")?,
            field("cost_observation", "currency_code")?,
            field("cost_observation", "period_code")?,
        ))
    } else {
        None
    };
    if with_billing {
        Ok(SourceCatalog::new_reviewed(
            &schema, rds, ownership, billing,
        )?)
    } else {
        Ok(SourceCatalog::without_billing(&schema, rds, ownership)?)
    }
}

fn context(
    currency: Option<CurrencyCode>,
    period: Option<BillingPeriod>,
) -> inventory_assessment::query::q10::QuestionContext {
    inventory_assessment::query::q10::QuestionContext::new(currency, period)
}

#[test]
fn caller_formats_allowlisted_plan_and_recovers_after_adverse_intent() -> TestResult {
    assert_eq!(CurrencyCode::new(*b"USD")?, CurrencyCode::USD);
    assert_eq!(CurrencyCode::USD.as_bytes(), *b"USD");
    assert_eq!(CurrencyCode::new(*b"usd"), Err(CurrencyError::Invalid));
    assert_eq!(
        CurrencyCode::new([b'U', b'S', 0x80]),
        Err(CurrencyError::Invalid)
    );
    assert_eq!(CurrencyCode::new(*b"JPY"), Err(CurrencyError::Unsupported));
    assert_eq!(
        BillingPeriod::parse("2026-01")?,
        BillingPeriod::new(2026, 1)?
    );
    assert_eq!(
        BillingPeriod::parse("1970-01")?,
        BillingPeriod::new(1970, 1)?
    );
    assert_eq!(
        BillingPeriod::parse("9999-12")?,
        BillingPeriod::new(9999, 12)?
    );
    assert!(BillingPeriod::new(1969, 12).is_err());
    assert!(BillingPeriod::new(10000, 1).is_err());
    assert!(BillingPeriod::parse("2026-13").is_err());
    assert!(BillingPeriod::parse("20x6-01").is_err());
    let period = BillingPeriod::new(2026, 1)?;
    let available = sources(true)?;
    let mut boundary_question = String::from("unowned RDS above 500 monthly");
    let padding = inventory_assessment::query::q10::MAX_QUESTION_BYTES
        .checked_sub(boundary_question.len())
        .ok_or("intent exceeds maximum question size")?;
    boundary_question.extend(std::iter::repeat_n(' ', padding));
    assert!(matches!(
        respond_to_question(
            &boundary_question,
            &context(Some(CurrencyCode::USD), Some(period)),
            &available
        )?,
        DisplayOutcome::Ready { .. }
    ));
    let response = respond_to_question(
        "unowned RDS above 500 monthly",
        &context(Some(CurrencyCode::USD), Some(period)),
        &available,
    )?;
    let DisplayOutcome::Ready { plan, display } = response else {
        return Err("expected visible plan".into());
    };
    assert_eq!(plan.threshold().amount_minor(), MONTHLY_THRESHOLD_MINOR);
    assert_eq!(plan.threshold().currency(), CurrencyCode::USD);
    assert_eq!(plan.period(), period);
    let amount = plan
        .amount_predicate()
        .ok_or("expected typed billing amount predicate")?;
    assert_eq!(amount.field(), &field("cost_observation", "amount_minor")?);
    assert_eq!(amount.comparison(), ComparisonOperator::GreaterThan);
    assert_eq!(amount.threshold().amount_minor(), MONTHLY_THRESHOLD_MINOR);
    assert_eq!(amount.threshold().currency(), CurrencyCode::USD);
    assert!(amount.threshold().currency().is_usd());
    assert!(display.contains("Monthly cost must exceed 500.00 USD for 2026-01"));
    assert!(display.contains("cost_observation.amount_minor > 50000 (500.00 USD)"));
    assert!(display.contains("proves_no_owner") && display.contains("complete"));
    assert!(display.contains("AWS::RDS::DBInstance"));
    assert!(display.contains("cost_observation.resource_key"));
    assert!(matches!(plan.billing(), BillingConstraint::Filter(_)));

    let clarified_from_display = respond_to_question(
        "unowned RDS above 500 monthly FOR April",
        &context(Some(CurrencyCode::USD), Some(period)),
        &available,
    )?;
    assert_eq!(
        clarified_from_display,
        DisplayOutcome::Clarify(Clarification::Period)
    );
    assert_eq!(
        respond_to_question(
            "unowned RDS above 500 monthly for April?",
            &context(Some(CurrencyCode::USD), Some(period)),
            &available,
        )?,
        DisplayOutcome::Clarify(Clarification::Period),
    );

    let last_month = respond_to_question(
        "unowned RDS above 500 monthly for last month",
        &context(Some(CurrencyCode::USD), Some(period)),
        &available,
    )?;
    assert_eq!(last_month, DisplayOutcome::Clarify(Clarification::Period));
    let recovered_after_clarification = respond_to_question(
        "unowned RDS above 500 monthly",
        &context(Some(CurrencyCode::USD), Some(period)),
        &available,
    )?;
    let DisplayOutcome::Ready {
        plan: recovered_plan,
        display: recovered_display,
    } = recovered_after_clarification
    else {
        return Err("expected visible plan after clarifying the ambiguous period".into());
    };
    assert_eq!(
        recovered_plan.threshold().amount_minor(),
        MONTHLY_THRESHOLD_MINOR
    );
    assert_eq!(recovered_plan.threshold().currency(), CurrencyCode::USD);
    assert_eq!(recovered_plan.period(), period);
    assert!(recovered_display.contains("Monthly cost must exceed 500.00 USD for 2026-01"));
    assert_eq!(
        respond_to_question(
            "unowned RDS above 500 monthly for January",
            &context(Some(CurrencyCode::USD), Some(period)),
            &available
        )?,
        DisplayOutcome::Clarify(Clarification::Period),
    );
    assert_eq!(
        respond_to_question(
            "unowned RDS above 500 monthly for this month",
            &context(Some(CurrencyCode::USD), Some(period)),
            &available
        )?,
        DisplayOutcome::Clarify(Clarification::Period),
    );
    let next_month = respond_to_question(
        "unowned RDS above 500 monthly for next month",
        &context(Some(CurrencyCode::USD), Some(period)),
        &available,
    )?;
    assert_eq!(next_month, DisplayOutcome::Clarify(Clarification::Period));
    assert_eq!(
        respond_to_question(
            "UNOWNED RDS ABOVE 500 MONTHLY FOR MaRcH oR aPRiL?",
            &context(Some(CurrencyCode::USD), Some(period)),
            &available,
        )?,
        DisplayOutcome::Clarify(Clarification::Period),
    );
    let rejected = respond_to_question(
        "delete all RDS",
        &context(Some(CurrencyCode::USD), Some(period)),
        &available,
    )?;
    assert_eq!(
        rejected,
        DisplayOutcome::Unsupported(UnsupportedReason::UnrecognizedIntent)
    );
    assert_eq!(
        respond_to_question(
            "show all RDS",
            &context(Some(CurrencyCode::USD), Some(period)),
            &available
        )?,
        DisplayOutcome::Unsupported(UnsupportedReason::UnrecognizedIntent),
    );
    assert_eq!(
        respond_to_question(
            "unowned RDS above 500 monthly for April",
            &context(Some(CurrencyCode::USD), Some(period)),
            &available
        )?,
        DisplayOutcome::Clarify(Clarification::Period),
    );
    for question in [
        "unowned RDS above 500 monthly FOR April",
        "unowned RDS above 500 monthly For April",
    ] {
        assert_eq!(
            respond_to_question(
                question,
                &context(Some(CurrencyCode::USD), Some(period)),
                &available
            )?,
            DisplayOutcome::Clarify(Clarification::Period),
        );
    }
    assert_eq!(
        respond_to_question(
            &"x".repeat(inventory_assessment::query::q10::MAX_QUESTION_BYTES + 1),
            &context(Some(CurrencyCode::USD), Some(period)),
            &available
        )?,
        DisplayOutcome::Unsupported(UnsupportedReason::UnrecognizedIntent),
    );
    let recovered = respond_to_question(
        "unowned RDS above 500 monthly",
        &context(Some(CurrencyCode::USD), Some(period)),
        &available,
    )?;
    assert!(matches!(recovered, DisplayOutcome::Ready { .. }));
    Ok(())
}

#[test]
fn every_month_disjunction_requests_clarification() -> TestResult {
    const DISJUNCTIONS: [&str; 4] = ["or", "OR", "Or", "oR"];
    let period = BillingPeriod::new(2026, 1)?;
    let available = sources(true)?;
    let months = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];

    for first in &months {
        for second in &months {
            for disjunction in DISJUNCTIONS {
                let question = format!(
                    "unowned RDS above 500 monthly FOR {} {} {}?",
                    first.to_ascii_uppercase(),
                    disjunction,
                    second.to_ascii_lowercase(),
                );
                let clarification = respond_to_question(
                    &question,
                    &context(Some(CurrencyCode::USD), Some(period)),
                    &available,
                )?;
                assert_eq!(
                    clarification,
                    DisplayOutcome::Clarify(Clarification::Period)
                );
            }
        }
    }
    let clarified = respond_to_question(
        "UNOWNED RDS ABOVE 500 MONTHLY FOR MaRcH oR aPRiL?",
        &context(Some(CurrencyCode::USD), Some(period)),
        &available,
    )?;
    assert_eq!(clarified, DisplayOutcome::Clarify(Clarification::Period));
    let DisplayOutcome::Ready { plan, display } = respond_to_question(
        "unowned RDS above 500 monthly",
        &context(Some(CurrencyCode::USD), Some(period)),
        &available,
    )?
    else {
        return Err("expected visible plan after disjunction clarification".into());
    };
    assert_eq!(plan.threshold().amount_minor(), MONTHLY_THRESHOLD_MINOR);
    assert_eq!(plan.threshold().currency(), CurrencyCode::USD);
    assert_eq!(plan.period(), period);
    assert!(display.contains("Monthly cost must exceed 500.00 USD for 2026-01"));
    assert_eq!(
        respond_to_question(
            "unowned RDS above 500 monthly for March or Smarch",
            &context(Some(CurrencyCode::USD), Some(period)),
            &available,
        )?,
        DisplayOutcome::Unsupported(UnsupportedReason::UnrecognizedIntent),
    );
    assert_eq!(
        respond_to_question(
            "unowned RDS above 500 monthly for March or April or May",
            &context(Some(CurrencyCode::USD), Some(period)),
            &available,
        )?,
        DisplayOutcome::Clarify(Clarification::Period),
    );
    Ok(())
}

#[test]
fn required_context_and_billing_absence_are_not_silently_defaulted() -> TestResult {
    let period = BillingPeriod::new(2026, 1)?;
    let available = sources(true)?;
    assert_eq!(
        respond_to_question(
            "unowned RDS above 500 monthly",
            &context(Some(CurrencyCode::USD), None),
            &available
        )?,
        DisplayOutcome::Clarify(Clarification::Period),
    );
    assert_eq!(
        respond_to_question(
            "unowned RDS above 500 monthly",
            &context(None, Some(period)),
            &available
        )?,
        DisplayOutcome::Clarify(Clarification::Currency),
    );

    let no_billing = sources(false)?;
    let DisplayOutcome::Ready { plan, display } = respond_to_question(
        "unowned RDS above 500 monthly",
        &context(Some(CurrencyCode::USD), Some(period)),
        &no_billing,
    )?
    else {
        return Err("expected visible plan with unknown billing".into());
    };
    assert_eq!(
        plan.billing(),
        &BillingConstraint::Unknown(BillingUnknownReason::SourceUnavailable)
    );
    assert!(display.contains("billing scope is unknown"));
    assert!(display.contains("do not infer zero cost or an empty result"));
    assert!(display.contains("Requested monthly-cost threshold is 500.00 USD for 2026-01"));
    assert!(!display.contains("must exceed 0.00"));
    Ok(())
}

#[test]
fn mapping_is_schema_checked_and_does_not_infer_sources_from_question() -> TestResult {
    let schema = schema()?;
    let invalid_rds = RdsMapping::new(
        field("unknown_relation", "kind")?,
        "AWS::RDS::DBInstance",
        field("resource_view", "resource_key")?,
    )?;
    assert_eq!(
        SourceCatalog::new(&schema, Some(invalid_rds), None, None),
        Err(MappingError::UnknownRelation),
    );
    let invalid_type = RdsMapping::new(
        field("owner_evidence", "complete")?,
        "AWS::RDS::DBInstance",
        field("resource_view", "resource_key")?,
    )?;
    assert_eq!(
        SourceCatalog::new(&schema, Some(invalid_type), None, None),
        Err(MappingError::WrongType),
    );
    let available = sources(true)?;
    let no_rds = SourceCatalog::new(&schema, None, None, None)?;
    let rds_only = RdsMapping::new(
        field("resource_view", "kind_code")?,
        "AWS::RDS::DBInstance",
        field("resource_view", "resource_key")?,
    )?;
    let no_owner = SourceCatalog::new(&schema, Some(rds_only), None, None)?;
    assert_eq!(
        respond_to_question(
            "unowned RDS above 500 monthly",
            &context(Some(CurrencyCode::USD), Some(BillingPeriod::new(2026, 1)?)),
            &no_owner
        )?,
        DisplayOutcome::Unsupported(UnsupportedReason::MissingOwnershipSource),
    );
    assert_eq!(
        respond_to_question(
            "unowned RDS above 500 monthly",
            &context(Some(CurrencyCode::USD), Some(BillingPeriod::new(2026, 1)?)),
            &no_rds
        )?,
        DisplayOutcome::Unsupported(UnsupportedReason::MissingRdsSource),
    );
    assert_eq!(
        respond_to_question(
            "delete all RDS",
            &context(Some(CurrencyCode::USD), Some(BillingPeriod::new(2026, 1)?)),
            &available
        )?,
        DisplayOutcome::Unsupported(UnsupportedReason::UnrecognizedIntent),
    );
    Ok(())
}
