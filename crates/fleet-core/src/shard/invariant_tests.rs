use super::Shard;
use crate::bounds::PLAN_VERSION;
use crate::budget::BudgetSpec;
use crate::plan::{FleetPlan, PlanSpec, Target, TargetSpec};
use crate::{Error, FALLBACK_PAGE_MEMORY, Host, HostMemory, MemorySource, Parallelism};

const HOST: Host = Host {
    memory: HostMemory {
        bytes: FALLBACK_PAGE_MEMORY,
        source: MemorySource::Fallback,
    },
    parallelism: Parallelism::Unavailable,
};

const REJECTION: &str = "shard count must be 1..=1024 and index below count";

fn plan_for(numbers: &[u64]) -> crate::Result<FleetPlan> {
    let targets = numbers
        .iter()
        .map(|number| TargetSpec {
            account: format!("{number:012}"),
            home_region: "us-east-1".to_owned(),
            partition: Default::default(),
            regions: None,
            credentials: Default::default(),
        })
        .collect::<Vec<_>>();
    let spec = PlanSpec {
        version: PLAN_VERSION,
        services: Vec::new(),
        budget: BudgetSpec::default(),
        targets,
    };
    FleetPlan::new(spec, &HOST)
}

#[test]
fn constructor_table_accepts_only_specified_pairs() -> crate::Result<()> {
    let cases = [
        (0, 0, false),
        (3, 0, false),
        (1_023, 0, false),
        (1_024, 0, false),
        (65_535, 0, false),
        (0, 1, true),
        (3, 1, false),
        (1_023, 1, false),
        (1_024, 1, false),
        (65_535, 1, false),
        (0, 4, true),
        (3, 4, true),
        (1_023, 4, false),
        (1_024, 4, false),
        (65_535, 4, false),
        (0, 1_024, true),
        (3, 1_024, true),
        (1_023, 1_024, true),
        (1_024, 1_024, false),
        (65_535, 1_024, false),
        (0, 1_025, false),
        (3, 1_025, false),
        (1_023, 1_025, false),
        (1_024, 1_025, false),
        (65_535, 1_025, false),
    ];
    for (index, count, accepted) in cases {
        let outcome = Shard::new(index, count);
        if accepted {
            let shard = outcome?;
            assert_eq!((shard.index(), shard.count()), (index, count));
        } else {
            assert!(
                matches!(outcome, Err(Error::Setting(REJECTION))),
                "index {index} count {count}"
            );
        }
    }
    Ok(())
}

#[test]
fn membership_matches_modulo_oracle_at_boundary_accounts() -> crate::Result<()> {
    let numbers = [
        0,
        1,
        1_023,
        1_024,
        65_535,
        65_536,
        999_999_999_998,
        999_999_999_999,
    ];
    let plan = plan_for(&numbers)?;
    for count in [1u16, 2, 16, 1_024] {
        for index in 0..count {
            let shard = Shard::new(index, count)?;
            let actual: Vec<_> = plan
                .targets()
                .iter()
                .filter(|target| shard.contains(target))
                .map(Target::account_number)
                .collect();
            let expected: Vec<_> = numbers
                .iter()
                .copied()
                .filter(|number| number % u64::from(count) == u64::from(index))
                .collect();
            assert_eq!(actual, expected, "count {count} index {index}");
        }
    }
    Ok(())
}

#[test]
fn selected_shards_match_oracle_lists_and_sum_to_plan() -> crate::Result<()> {
    let mut numbers: Vec<u64> = (0u64..=30).collect();
    numbers.extend(999_999_999_990u64..=999_999_999_999);
    let plan = plan_for(&numbers)?;
    for count in [2u16, 7, 16] {
        let mut total = 0usize;
        for index in 0..count {
            let shard = Shard::new(index, count)?;
            let oracle: Vec<u64> = numbers
                .iter()
                .copied()
                .filter(|number| number % u64::from(count) == u64::from(index))
                .collect();
            let actual: Vec<u64> = plan.selected(shard).map(Target::account_number).collect();
            assert_eq!(actual, oracle, "count {count} index {index}");
            assert_eq!(
                plan.selected_count(shard),
                oracle.len(),
                "count {count} index {index}"
            );
            total += plan.selected_count(shard);
        }
        assert_eq!(total, numbers.len(), "count {count}");
    }
    Ok(())
}

#[test]
fn default_and_boundary_shards_round_trip_through_json()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let lowest = Shard::new(0, 1)?;
    assert_eq!(lowest, Shard::default());
    assert_eq!((lowest.index(), lowest.count()), (0, 1));
    let lowest_text = serde_json::to_string(&lowest)?;
    assert_eq!(lowest_text, r#"{"index":0,"count":1}"#);
    assert_eq!(serde_json::from_str::<Shard>(&lowest_text)?, lowest);
    let highest = Shard::new(1_023, 1_024)?;
    let highest_text = serde_json::to_string(&highest)?;
    assert_eq!(highest_text, r#"{"index":1023,"count":1024}"#);
    assert_eq!(serde_json::from_str::<Shard>(&highest_text)?, highest);
    Ok(())
}

#[test]
fn deserialization_pins_invariant_message_at_boundaries()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    for text in [
        r#"{"index":1024,"count":1024}"#,
        r#"{"index":65535,"count":4}"#,
        r#"{"index":0,"count":1025}"#,
    ] {
        let error = serde_json::from_str::<Shard>(text)
            .err()
            .ok_or("expected rejection")?;
        assert!(
            error.to_string().contains(REJECTION),
            "text {text} error {error}"
        );
    }
    Ok(())
}

#[test]
fn shard_json_rejects_missing_duplicate_unknown_and_out_of_range_fields() {
    for text in [
        r#"{"index":0}"#,
        r#"{"index":0,"count":1,"count":2}"#,
        r#"{"index":0,"count":1,"extra":0}"#,
        r#"{"index":0,"count":65536}"#,
        r#"{"index":0,"count":0}"#,
    ] {
        assert!(
            matches!(serde_json::from_str::<Shard>(text),Err(error) if error.is_data()),
            "{text}"
        );
    }
}
