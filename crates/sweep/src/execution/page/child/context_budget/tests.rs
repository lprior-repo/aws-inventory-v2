use super::*;
use inventory_core::{
    catalog::runtime::ContextProjectionPlan,
    inventory::{AccountId, DiscoveryFrame, OperationId, Region, ScopeKey, ServiceId},
    record::{FieldId, Key, Value},
};
use std::collections::BTreeMap;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn aggregate_context_budget_accepts_exact_limit_and_rejects_one_more_byte_atomically() -> TestResult
{
    let mut budget = PageContextBudget::new(&DiscoveryContext::empty(), 3)?;
    budget.charge(MAX_PAGE_CONTEXT_BYTES - 1)?;
    budget.charge(1)?;
    assert_eq!(budget.used, MAX_PAGE_CONTEXT_BYTES);
    assert!(matches!(
        budget.charge(1),
        Err(SweepError::Operation(
            "page discovery contexts exceed the aggregate byte bound"
        ))
    ));
    assert_eq!(budget.used, MAX_PAGE_CONTEXT_BYTES);
    Ok(())
}

#[test]
fn page_projection_cache_is_reused_across_row_chunks_and_skips_empty_chunks() -> TestResult {
    let catalog = crate::record::policy_dfgk_tests::fixture::catalog()?;
    let plan = catalog
        .lookup("global-accelerator", "ListAccelerators")
        .ok_or("Global Accelerator fixture plan absent")?;
    let scope = ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::Global,
        ServiceId::parse("global-accelerator")?,
        OperationId::parse("ListAccelerators")?,
        None,
    )?;
    let empty = Record::encode(&Value::Map(BTreeMap::new()))?;
    let first_row = empty.clone();
    let second_row = empty.clone();
    let rows = [first_row.clone(), second_row.clone()];
    let ancestry = DiscoveryContext::empty();
    let mut budget = PageContextBudget::new(&ancestry, rows.len())?;
    let mut cache = None;
    let first = super::super::contexts_at_projected(
        [(0, &first_row)].into_iter(),
        &super::super::PageSources::new(plan, &empty, &empty, &ancestry, &scope),
        &mut budget,
        &mut cache,
        true,
    )?;
    assert!(cache.is_some());
    let second = super::super::contexts_at_projected(
        [(1, &second_row)].into_iter(),
        &super::super::PageSources::new(plan, &empty, &empty, &ancestry, &scope),
        &mut budget,
        &mut cache,
        true,
    )?;
    let expected = [(0, &first_row), (1, &second_row)]
        .into_iter()
        .map(|(ordinal, row)| {
            let frame = super::super::project_frame(
                ordinal,
                row,
                &super::super::FrameSources::new(
                    plan,
                    &empty,
                    &empty,
                    (scope.service(), scope.operation(), scope.branch()),
                ),
            )?;
            ancestry
                .push(frame)
                .map_err(|_| SweepError::Operation("discovery ancestry exceeds bounds"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    assert_eq!(
        first.into_iter().chain(second).collect::<Vec<_>>(),
        expected
    );

    let mut empty_cache = None;
    let mut empty_budget = PageContextBudget::new(&ancestry, 0)?;
    let empty_contexts = super::super::contexts_at_projected(
        std::iter::empty::<(usize, &Record)>(),
        &super::super::PageSources::new(plan, &empty, &empty, &ancestry, &scope),
        &mut empty_budget,
        &mut empty_cache,
        true,
    )?;
    assert!(empty_contexts.is_empty());
    assert!(empty_cache.is_none());
    Ok(())
}

#[test]
fn large_inherited_context_rejects_many_tiny_rows_before_projecting_a_page() -> TestResult {
    let selected = Record::encode(&Value::Map(BTreeMap::from([(
        Key::Field(FieldId::new(1)?),
        Value::Text("x".repeat(512 * 1024)),
    )])))?;
    let empty = Record::encode(&Value::Map(BTreeMap::new()))?;
    let projection = ContextProjectionPlan {
        selected: vec![vec![FieldId::new(1)?].into_boxed_slice()].into_boxed_slice(),
        response: Box::new([]),
        request: Box::new([]),
    };
    let ancestry = DiscoveryContext::empty().push(DiscoveryFrame::project(
        &inventory_core::inventory::DiscoveryFrameIdentity {
            service: ServiceId::parse("transfer")?,
            operation: OperationId::parse("ListServers")?,
            ordinal: 0,
            branch: None,
        },
        &projection,
        &selected,
        &empty,
        &empty,
    )?)?;
    let rows = vec![empty.clone(); MAX_PAGE_CONTEXT_BYTES / ancestry.encoded_len()? + 1];
    let catalog = crate::record::policy_dfgk_tests::fixture::catalog()?;
    let plan = catalog
        .lookup("global-accelerator", "ListAccelerators")
        .ok_or("GA fixture plan absent")?;
    let scope = ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::Global,
        ServiceId::parse(plan.service_name())?,
        OperationId::parse(plan.operation_name())?,
        None,
    )?;
    let result = super::super::contexts(
        &rows,
        &super::super::PageSources::new(plan, &empty, &empty, &ancestry, &scope),
    );
    assert!(matches!(
        result,
        Err(SweepError::Operation(
            "page discovery contexts exceed the aggregate byte bound"
        ))
    ));
    assert!(PageContextBudget::new(&ancestry, usize::MAX).is_err());
    Ok(())
}
