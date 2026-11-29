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
    pub fn index(self) -> u16 {
        self.index
    }
    pub fn count(self) -> u16 {
        self.count
    }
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
