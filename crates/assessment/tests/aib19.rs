use inventory_assessment::finance::cur2_adapter::{Cur2ExportRow, Cur2Line, adapt_cur2_row};
use inventory_assessment::finance::shared_cost::{OwnershipEvidence, ResourceScope};
use inventory_assessment::finance::shared_cost_allocation::{
    OwnerWeight, MAX_SHARED_COST_OWNER_ID_BYTES, MAX_SHARED_COST_OWNERS,
    SHARED_COST_WEIGHT_SCALE, SharedCostAllocation, SharedCostAllocationError,
    SharedCostAllocationFailure, allocate_shared_cost,
};
use inventory_assessment::prices::p01::{Currency, DecimalScaled, Money};

fn row(row_number: usize, amount: &'static str) -> Cur2ExportRow<'static> {
    Cur2ExportRow {
        row_number,
        line_item_type: Some("Usage"),
        reservation_arn: None,
        bill_billing_period_start_date: Some("2026-10-01T00:00:00Z"),
        payer_account: Some("123456789012"),
        usage_account: Some("210987654321"),
        region: Some("us-east-1"),
        service: Some("AmazonEC2"),
        usage: Some("USE1-BoxUsage:m7i.large"),
        usage_start: Some("2026-10-03T00:00:00Z"),
        usage_end: Some("2026-10-03T01:00:00Z"),
        usage_amount: Some("1"),
        amount: Some(amount),
        currency: Some("USD"),
        resource_id: Some("i-shared"),
    }
}

fn adapt(row: &Cur2ExportRow<'static>) -> Cur2Line<'static> {
    adapt_cur2_row(row).expect("valid CUR2 shared-cost fixture")
}

fn shared_evidence<'a>(source: &Cur2Line<'a>) -> OwnershipEvidence<'a> {
    let line = source.normalized();
    OwnershipEvidence::shared(ResourceScope::new(
        line.payer_account(),
        line.usage_account(),
        line.region(),
        line.service(),
        line.resource_id().unwrap_or(""),
        line.period(),
    ))
}

fn half<'a>(source: &Cur2Line<'a>, owner: &'a str) -> OwnerWeight<'a> {
    OwnerWeight::new(source, owner, DecimalScaled::from_scaled(SHARED_COST_WEIGHT_SCALE / 2))
}

fn allocation_for_consumer<'a>(
    source: &Cur2Line<'a>,
    evidence: OwnershipEvidence<'a>,
    owners: &[OwnerWeight<'a>],
) -> Result<SharedCostAllocation<'a>, SharedCostAllocationError> {
    allocate_shared_cost(source, evidence, owners)
}

#[test]
fn declared_weights_reconcile_exact_shares_and_preserve_rounding_remainder() {
    let raw = row(19, "0.0000000101");
    let source = adapt(&raw);
    let evidence = shared_evidence(&source);
    let weights = [half(&source, "team-beta"), half(&source, "team-alpha")];

    let allocation = allocation_for_consumer(&source, evidence, &weights)
        .expect("explicit complete owner weights allocate the shared cost");
    assert_eq!(allocation.source_row_number(), 19);
    assert_eq!(allocation.source().normalized().amount(), source.amount());
    assert_eq!(allocation.original_amount(), Money::new(101, Currency::USD));
    assert_eq!(allocation.shares().len(), 2);
    assert_eq!(allocation.shares()[0].owner_id(), "team-beta");
    assert_eq!(allocation.shares()[0].amount(), Money::new(50, Currency::USD));
    assert_eq!(allocation.shares()[1].owner_id(), "team-alpha");
    assert_eq!(allocation.shares()[1].amount(), Money::new(50, Currency::USD));
    assert_eq!(allocation.unallocated_remainder(), Money::new(1, Currency::USD));
    assert_eq!(
        allocation.shares()[0].amount().scaled_units()
            + allocation.shares()[1].amount().scaled_units()
            + allocation.unallocated_remainder().scaled_units(),
        allocation.original_amount().scaled_units(),
    );
}

#[test]
fn no_weights_after_success_leave_the_full_cost_shared_without_stale_publication() {
    let raw = row(20, "12.34");
    let source = adapt(&raw);
    let evidence = shared_evidence(&source);
    let valid_weights = [half(&source, "team-alpha"), half(&source, "team-beta")];
    let success = allocation_for_consumer(&source, evidence, &valid_weights)
        .expect("valid case establishes a successful result first");
    assert_eq!(success.unallocated_remainder(), Money::new(0, Currency::USD));

    let rejection = allocation_for_consumer(&source, evidence, &[])
        .expect_err("no owner weights cannot publish an allocation");
    assert_eq!(rejection.source_row_number(), 20);
    assert_eq!(rejection.original_amount(), source.amount());
    assert_eq!(rejection.shared_amount(), Some(source.amount()));
    assert_eq!(rejection.failure(), SharedCostAllocationFailure::NoWeights);

    assert_eq!(
        allocation_for_consumer(&source, evidence, &valid_weights)
            .expect("a fresh valid invocation succeeds after rejection"),
        success,
    );

    let unavailable = OwnershipEvidence::unavailable();
    let no_evidence = allocation_for_consumer(&source, unavailable, &valid_weights)
        .expect_err("caller assertion without scoped shared evidence cannot allocate");
    assert_eq!(no_evidence.failure(), SharedCostAllocationFailure::NotSharedEvidence);
    assert_eq!(no_evidence.shared_amount(), None);
}

#[test]
fn endpoint_weights_preserve_signed_money_boundaries_and_adjacent_invalid_values() {
    let minimum_raw = row(23, "-17014118346046923173168730371.5884105728");
    let minimum = adapt(&minimum_raw);
    let full_weight = [OwnerWeight::new(
        &minimum,
        "team-full",
        DecimalScaled::from_scaled(SHARED_COST_WEIGHT_SCALE),
    )];
    let allocation = allocation_for_consumer(&minimum, shared_evidence(&minimum), &full_weight)
        .expect("a full-unit decimal weight accepts the signed money endpoint");
    assert_eq!(allocation.shares()[0].amount(), Money::new(i128::MIN, Currency::USD));
    assert_eq!(allocation.unallocated_remainder(), Money::new(0, Currency::USD));

    let above_one = [OwnerWeight::new(
        &minimum,
        "team-over",
        DecimalScaled::from_scaled(SHARED_COST_WEIGHT_SCALE + 1),
    )];
    let error = allocation_for_consumer(&minimum, shared_evidence(&minimum), &above_one)
        .expect_err("weight just above one is rejected before any result is published");
    assert_eq!(
        error.failure(),
        SharedCostAllocationFailure::WeightOutOfRange {
            index: 0,
            units: SHARED_COST_WEIGHT_SCALE + 1,
        },
    );
    assert_eq!(error.shared_amount(), Some(minimum.amount()));
}

#[test]
fn owner_id_byte_length_boundaries_are_enforced() {
    let raw = row(24, "3.00");
    let source = adapt(&raw);
    let maximum_owner_id = "x".repeat(MAX_SHARED_COST_OWNER_ID_BYTES);
    let maximum_weight = [OwnerWeight::new(
        &source,
        &maximum_owner_id,
        DecimalScaled::from_scaled(SHARED_COST_WEIGHT_SCALE),
    )];
    let allocation = allocation_for_consumer(
        &source,
        shared_evidence(&source),
        &maximum_weight,
    )
    .expect("an owner ID at the byte limit is valid");
    assert_eq!(allocation.shares()[0].owner_id(), maximum_owner_id.as_str());

    let too_long_owner_id = "x".repeat(MAX_SHARED_COST_OWNER_ID_BYTES + 1);
    let too_long_multibyte_owner_id = "é".repeat(MAX_SHARED_COST_OWNER_ID_BYTES / 2 + 1);
    for owner_id in [
        "",
        " \t ",
        "team\u{0007}",
        too_long_owner_id.as_str(),
        too_long_multibyte_owner_id.as_str(),
    ] {
        let weights = [OwnerWeight::new(
            &source,
            owner_id,
            DecimalScaled::from_scaled(SHARED_COST_WEIGHT_SCALE),
        )];
        let error = allocation_for_consumer(&source, shared_evidence(&source), &weights)
            .expect_err("empty, whitespace, control, and oversized IDs are invalid");
        assert_eq!(
            error.failure(),
            SharedCostAllocationFailure::InvalidOwnerId { index: 0 },
        );
    }
}

#[test]
fn owner_count_boundaries_are_enforced_without_reordering_allocations() {
    let raw = row(25, "3.00");
    let source = adapt(&raw);
    let prefix = "x".repeat(MAX_SHARED_COST_OWNER_ID_BYTES - 4);
    let owners: Vec<String> = (0..MAX_SHARED_COST_OWNERS)
        .rev()
        .map(|index| format!("{prefix}{index:04}"))
        .collect();
    let mut weights: Vec<OwnerWeight<'_>> = owners
        .iter()
        .enumerate()
        .map(|(index, owner)| {
            OwnerWeight::new(
                &source,
                owner,
                DecimalScaled::from_scaled(if index == 0 {
                    SHARED_COST_WEIGHT_SCALE
                } else {
                    0
                }),
            )
        })
        .collect();

    let allocation = allocation_for_consumer(
        &source,
        shared_evidence(&source),
        &weights[..MAX_SHARED_COST_OWNERS],
    )
    .expect("the maximum owner count is accepted");
    assert_eq!(allocation.shares().len(), MAX_SHARED_COST_OWNERS);
    assert_eq!(allocation.shares()[0].owner_id(), owners[0]);
    assert_eq!(
        allocation.shares()[MAX_SHARED_COST_OWNERS - 1].owner_id(),
        owners[MAX_SHARED_COST_OWNERS - 1],
    );

    let extra_owner = format!("{prefix}{MAX_SHARED_COST_OWNERS:04}");
    weights.push(OwnerWeight::new(
        &source,
        &extra_owner,
        DecimalScaled::from_scaled(0),
    ));
    let error = allocation_for_consumer(&source, shared_evidence(&source), &weights)
        .expect_err("one owner beyond the maximum is rejected");
    assert_eq!(error.failure(), SharedCostAllocationFailure::TooManyWeights);
}

#[test]
fn incomplete_invalid_duplicate_and_out_of_scope_weights_reject_without_changing_source() {
    let raw = row(21, "7.50");
    let mut other_raw = row(21, "7.50");
    other_raw.bill_billing_period_start_date = Some("2026-11-01T00:00:00Z");
    let source = adapt(&raw);
    let other_source = adapt(&other_raw);
    let evidence = shared_evidence(&source);
    let incomplete = [OwnerWeight::new(
        &source,
        "team-alpha",
        DecimalScaled::from_scaled(SHARED_COST_WEIGHT_SCALE / 2),
    )];
    let negative = [
        OwnerWeight::new(&source, "team-alpha", DecimalScaled::from_scaled(-1)),
        OwnerWeight::new(
            &source,
            "team-beta",
            DecimalScaled::from_scaled(SHARED_COST_WEIGHT_SCALE + 1),
        ),
    ];
    let duplicate = [
        half(&source, "team-alpha"),
        half(&source, "team-beta"),
        half(&source, "team-alpha"),
    ];
    let out_of_scope = [half(&other_source, "team-alpha"), half(&other_source, "team-beta")];

    for (weights, expected) in [
        (&incomplete[..], SharedCostAllocationFailure::WeightTotalMismatch {
            actual_units: SHARED_COST_WEIGHT_SCALE / 2,
        }),
        (&negative[..], SharedCostAllocationFailure::WeightOutOfRange { index: 0, units: -1 }),
        (&duplicate[..], SharedCostAllocationFailure::DuplicateOwner {
            first_index: 0,
            second_index: 2,
        }),
        (&out_of_scope[..], SharedCostAllocationFailure::WeightSourceMismatch {
            index: 0,
            actual_row_number: 21,
        }),
    ] {
        let error = allocation_for_consumer(&source, evidence, weights)
            .expect_err("invalid or incomplete evidence must reject allocation");
        assert_eq!(error.original_amount(), source.amount());
        assert_eq!(error.shared_amount(), Some(source.amount()));
        assert_eq!(error.failure(), expected);
    }
}
