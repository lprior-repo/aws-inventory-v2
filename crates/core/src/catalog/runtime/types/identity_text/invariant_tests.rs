use super::{
    CompiledTextConstraints, ContextSource, IdentityPatternCache, IdentityTextOperand,
    IdentityTextPlan,
};
use crate::catalog::{ValueConstraints, runtime::RuntimeCatalogError};
use crate::record::FieldId;

type TestResult = Result<(), RuntimeCatalogError>;

fn compile_operand<'a>(
    source: ContextSource,
    path: &[FieldId],
    member: Option<&ValueConstraints<'a>>,
    cache: &mut IdentityPatternCache<'a>,
) -> Result<IdentityTextOperand<'a>, RuntimeCatalogError> {
    IdentityTextOperand::compile(source, path, None, member.copied(), cache)
}

fn plan_with<'a>(operand: IdentityTextOperand<'a>) -> IdentityTextPlan<'a> {
    IdentityTextPlan::new(vec![operand])
}

#[test]
fn given_unconstrained_operand_when_any_text_is_validated_then_every_text_accepts() -> TestResult {
    let path = [FieldId::new(1)?];
    let mut cache = IdentityPatternCache::default();
    let operand = compile_operand(ContextSource::SelectedItem, &path, None, &mut cache)?;
    let plan = plan_with(operand);
    let long = "x".repeat(64);
    for text in ["", "a", "hello world", "éβ", "a b c", long.as_str()] {
        assert!(
            plan.accepts(ContextSource::SelectedItem, &path, text)?,
            "{text:?}"
        );
    }
    Ok(())
}

#[test]
fn given_response_or_request_source_when_compiled_then_only_modeled_sources_pass_the_gate()
-> TestResult {
    let path = [FieldId::new(1)?];
    let mut request_cache = IdentityPatternCache::default();
    let request = compile_operand(ContextSource::Request, &path, None, &mut request_cache)?;
    assert!(plan_with(request).accepts(ContextSource::Request, &path, "value")?);
    let mut response_cache = IdentityPatternCache::default();
    assert!(matches!(
        compile_operand(ContextSource::Response, &path, None, &mut response_cache),
        Err(RuntimeCatalogError::Capability)
    ));
    Ok(())
}

#[test]
fn given_length_bounds_when_validated_then_acceptance_matches_the_exact_character_interval()
-> TestResult {
    let mut bounded_cache = IdentityPatternCache::default();
    let bounded = CompiledTextConstraints::compile(
        ValueConstraints {
            min_length: Some(2),
            max_length: Some(3),
            ..ValueConstraints::default()
        },
        None,
        &mut bounded_cache,
    )?;
    for length in 0..=6 {
        let text = "x".repeat(length);
        assert_eq!(
            bounded.accepts(&text),
            (2..=3).contains(&length),
            "length {length}"
        );
    }
    let mut empty_cache = IdentityPatternCache::default();
    let empty = CompiledTextConstraints::compile(
        ValueConstraints {
            min_length: Some(0),
            max_length: Some(0),
            ..ValueConstraints::default()
        },
        None,
        &mut empty_cache,
    )?;
    assert!(empty.accepts(""));
    assert!(!empty.accepts("a"));
    assert!(!empty.accepts("ab"));
    Ok(())
}

#[test]
fn given_distinct_shape_and_member_patterns_when_validated_then_acceptance_requires_both()
-> TestResult {
    let mut cache = IdentityPatternCache::default();
    let rules = CompiledTextConstraints::compile(
        ValueConstraints {
            pattern: Some("^[a-z]+$"),
            ..ValueConstraints::default()
        },
        Some(ValueConstraints {
            pattern: Some("^a.*z$"),
            ..ValueConstraints::default()
        }),
        &mut cache,
    )?;
    for (text, expected) in [
        ("az", true),
        ("abz", true),
        ("a", false),
        ("z", false),
        ("abc", false),
        ("AZ", false),
        ("a9z", false),
        ("", false),
    ] {
        assert_eq!(rules.accepts(text), expected, "{text:?}");
    }
    assert_eq!(rules.patterns.len(), 2);
    assert_eq!(cache.patterns.len(), 2);
    Ok(())
}

#[test]
fn given_pattern_lengths_around_the_byte_bound_then_only_within_bounds_patterns_compile()
-> TestResult {
    let exact = format!("^{}$", "a".repeat(super::MAX_PATTERN_BYTES - 2));
    let over = format!("^{}$", "a".repeat(super::MAX_PATTERN_BYTES - 1));
    assert_eq!(exact.len(), super::MAX_PATTERN_BYTES);
    assert_eq!(over.len(), super::MAX_PATTERN_BYTES + 1);
    let mut cache = IdentityPatternCache::default();
    let compiled = cache.pattern(exact.as_str())?;
    assert!(compiled.is_match(&"a".repeat(super::MAX_PATTERN_BYTES - 2)));
    assert_eq!(cache.patterns.len(), 1);
    assert!(matches!(
        cache.pattern(over.as_str()),
        Err(RuntimeCatalogError::Bounds)
    ));
    assert_eq!(cache.patterns.len(), 1);
    Ok(())
}

#[test]
fn given_multi_source_plan_when_resolved_then_lookups_follow_source_order_and_dedup_collapses_clones()
-> TestResult {
    let path = [FieldId::new(1)?];
    let other = [FieldId::new(2)?];
    let mut selected_cache = IdentityPatternCache::default();
    let selected = compile_operand(
        ContextSource::SelectedItem,
        &path,
        None,
        &mut selected_cache,
    )?;
    let mut request_cache = IdentityPatternCache::default();
    let request = compile_operand(
        ContextSource::Request,
        &path,
        Some(&ValueConstraints {
            min_length: Some(1),
            ..ValueConstraints::default()
        }),
        &mut request_cache,
    )?;
    let plan = IdentityTextPlan::new(vec![request, selected]);
    assert!(
        matches!(plan.operands.as_ref(), [first, second] if first.source == ContextSource::SelectedItem && second.source == ContextSource::Request)
    );
    assert!(plan.accepts(ContextSource::SelectedItem, &path, "")?);
    assert!(!plan.accepts(ContextSource::Request, &path, "")?);
    assert!(plan.accepts(ContextSource::SelectedItem, &path, "value")?);
    assert!(plan.accepts(ContextSource::Request, &path, "value")?);
    assert!(matches!(
        plan.accepts(ContextSource::Response, &path, "value"),
        Err(RuntimeCatalogError::Capability)
    ));
    assert!(matches!(
        plan.accepts(ContextSource::SelectedItem, &other, "value"),
        Err(RuntimeCatalogError::Capability)
    ));
    let mut duplicate_cache = IdentityPatternCache::default();
    let duplicate = compile_operand(
        ContextSource::SelectedItem,
        &path,
        None,
        &mut duplicate_cache,
    )?;
    let duplicate_plan = IdentityTextPlan::new(vec![duplicate.clone(), duplicate]);
    assert_eq!(duplicate_plan.operands.len(), 1);
    Ok(())
}
