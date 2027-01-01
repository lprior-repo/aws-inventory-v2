use serde::{Deserialize, Serialize};

use crate::{Error, Result, Target};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "ShardSpec", into = "ShardSpec")]
pub struct Shard {
    index: u16,
    count: u16,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ShardSpec {
    index: u16,
    count: u16,
}

impl Default for Shard {
    fn default() -> Self {
        Self { index: 0, count: 1 }
    }
}

impl Shard {
    pub fn new(index: u16, count: u16) -> Result<Self> {
        if !(1..=1_024).contains(&count) || index >= count {
            return Err(Error::Setting(
                "shard count must be 1..=1024 and index below count",
            ));
        }
        Ok(Self { index, count })
    }
    #[must_use]
    pub const fn index(self) -> u16 {
        self.index
    }
    #[must_use]
    pub const fn count(self) -> u16 {
        self.count
    }
    #[must_use]
    pub fn contains(self, target: &Target) -> bool {
        target.account_number().checked_rem(u64::from(self.count)) == Some(u64::from(self.index))
    }
}

impl TryFrom<ShardSpec> for Shard {
    type Error = Error;
    fn try_from(value: ShardSpec) -> Result<Self> {
        Self::new(value.index, value.count)
    }
}

impl From<Shard> for ShardSpec {
    fn from(value: Shard) -> Self {
        Self {
            index: value.index,
            count: value.count,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::PLAN_VERSION;
    use crate::budget::BudgetSpec;
    use crate::host::{FALLBACK_PAGE_MEMORY, Host, HostMemory, MemorySource, Parallelism};
    use crate::plan::FleetPlan;
    use crate::plan::{PlanSpec, TargetSpec};

    fn fallback_host() -> Host {
        Host {
            memory: HostMemory {
                bytes: FALLBACK_PAGE_MEMORY,
                source: MemorySource::Fallback,
            },
            parallelism: Parallelism::Unavailable,
        }
    }

    fn plan_for_numbers(numbers: &[u64]) -> Result<FleetPlan> {
        let targets = numbers
            .iter()
            .map(|number| TargetSpec {
                account: format!("{number:012}"),
                home_region: "us-east-1".into(),
                partition: Default::default(),
                regions: None,
                credentials: Default::default(),
            })
            .collect();
        let spec = PlanSpec {
            version: PLAN_VERSION,
            services: Vec::new(),
            budget: BudgetSpec::default(),
            targets,
        };
        FleetPlan::new(spec, &fallback_host())
    }

    #[test]
    fn new_accepts_boundary_counts() -> Result<()> {
        let lowest = Shard::new(0, 1)?;
        assert_eq!(lowest.index(), 0);
        assert_eq!(lowest.count(), 1);
        let middle = Shard::new(7, 8)?;
        assert_eq!((middle.index(), middle.count()), (7, 8));
        let highest = Shard::new(1_023, 1_024)?;
        assert_eq!((highest.index(), highest.count()), (1_023, 1_024));
        Ok(())
    }

    #[test]
    fn new_refuses_out_of_range_counts() {
        assert!(matches!(Shard::new(0, 0), Err(Error::Setting(_))));
        assert!(matches!(Shard::new(0, 1_025), Err(Error::Setting(_))));
        assert!(matches!(Shard::new(0, u16::MAX), Err(Error::Setting(_))));
    }

    #[test]
    fn new_refuses_index_at_or_above_count() {
        assert!(matches!(Shard::new(1, 1), Err(Error::Setting(_))));
        assert!(matches!(Shard::new(4, 4), Err(Error::Setting(_))));
    }

    #[test]
    fn deserialize_refuses_out_of_range_shard() {
        let result = serde_json::from_str::<Shard>(r#"{"index":5,"count":4}"#);
        assert!(matches!(result, Err(_)));
        let next_result = serde_json::from_str::<Shard>(r#"{"index":0,"count":0}"#);
        assert!(matches!(next_result, Err(_)));
    }

    #[test]
    fn deserialize_refuses_unknown_field() {
        let result = serde_json::from_str::<Shard>(r#"{"index":0,"count":1,"extra":1}"#);
        assert!(result.is_err());
    }

    #[test]
    fn shard_round_trips() -> Result<()> {
        let shard = Shard::new(3, 16)?;
        let text = serde_json::to_string(&shard).map_err(|_| Error::Setting("serialize"))?;
        assert_eq!(text, r#"{"index":3,"count":16}"#);
        let round = serde_json::from_str::<Shard>(&text).map_err(|_| Error::Setting("parse"))?;
        assert_eq!(round, shard);
        Ok(())
    }

    #[test]
    fn every_account_belongs_to_exactly_one_shard() -> Result<()> {
        let numbers: Vec<u64> = (0..=1_023).collect();
        let plan = plan_for_numbers(&numbers)?;
        assert_eq!(plan.targets().len(), 1_024);
        for count in [1u16, 2, 3, 7, 16, 1_024] {
            let shards: Vec<Shard> = (0..count)
                .map(|index| Shard::new(index, count))
                .collect::<Result<_>>()?;
            for target in plan.targets() {
                let owners = shards.iter().filter(|shard| shard.contains(target)).count();
                assert_eq!(owners, 1, "count {count} target {}", target.account());
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod invariant_tests;
