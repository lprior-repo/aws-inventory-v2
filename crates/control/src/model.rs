use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{Error, Result};

pub const MAX_PAGE: u16 = 64;
pub const MAX_FRAME_BYTES: usize = 65_536;
pub const PROTOCOL_VERSION_BYTE: u8 = 2;
pub const PROTOCOL_VERSION: u16 = 2;

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ServiceName(String);

impl ServiceName {
    pub fn parse(value: &str) -> Result<Self> {
        if value.is_empty()
            || value.len() > 64
            || !value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        {
            return Err(Error::Invalid("service name"));
        }
        Ok(Self(value.to_owned()))
    }
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ServiceName {
    type Error = Error;
    fn try_from(value: String) -> Result<Self> {
        Self::parse(&value)
    }
}
impl From<ServiceName> for String {
    fn from(value: ServiceName) -> Self {
        value.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Id(String);

impl Id {
    #[must_use]
    pub fn new() -> Self {
        Self(uuid::Uuid::new_v4().to_string())
    }
    pub fn parse(value: &str) -> Result<Self> {
        if value.len() != 36 {
            return Err(Error::Invalid("UUID"));
        }
        let uuid = uuid::Uuid::parse_str(value).map_err(|_| Error::Invalid("UUID"))?;
        if uuid.is_nil() || uuid.hyphenated().to_string() != value {
            return Err(Error::Invalid("canonical nonzero UUID"));
        }
        Ok(Self(value.to_owned()))
    }
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
impl Default for Id {
    fn default() -> Self {
        Self::new()
    }
}
impl TryFrom<String> for Id {
    type Error = Error;
    fn try_from(value: String) -> Result<Self> {
        Self::parse(&value)
    }
}
impl From<Id> for String {
    fn from(value: Id) -> Self {
        value.0
    }
}
impl std::fmt::Display for Id {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Contract([u8; 32]);

impl Contract {
    pub fn new(
        plan: &[u8; 32],
        catalog: &[u8; 32],
        shard_index: u16,
        shard_count: u16,
    ) -> Result<Self> {
        if shard_count == 0 || shard_index >= shard_count {
            return Err(Error::Invalid("shard"));
        }
        let mut hash = Sha256::new();
        hash.update(b"inventory-warm-service-v1\0");
        hash.update(plan);
        hash.update(catalog);
        hash.update(shard_index.to_be_bytes());
        hash.update(shard_count.to_be_bytes());
        Ok(Self(hash.finalize().into()))
    }
    #[must_use]
    pub const fn bytes(self) -> [u8; 32] {
        self.0
    }
    #[must_use]
    pub fn hex(self) -> String {
        hex(&self.0)
    }
}

pub fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut result = String::with_capacity(bytes.len().saturating_mul(2));
    for byte in bytes {
        if let Some(digit) = DIGITS.get(usize::from(byte >> 4)) {
            result.push(char::from(*digit));
        }
        if let Some(digit) = DIGITS.get(usize::from(byte & 15)) {
            result.push(char::from(*digit));
        }
    }
    result
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobState {
    Queued,
    Running,
    Complete,
    Partial,
    Cancelled,
    Failed,
}

impl JobState {
    #[must_use]
    pub const fn terminal(self) -> bool {
        !matches!(self, Self::Queued | Self::Running)
    }
    pub(crate) const fn code(self) -> i16 {
        match self {
            Self::Queued => 0,
            Self::Running => 1,
            Self::Complete => 2,
            Self::Partial => 3,
            Self::Cancelled => 4,
            Self::Failed => 5,
        }
    }
    pub(crate) const fn from_code(code: i16) -> Result<Self> {
        match code {
            0 => Ok(Self::Queued),
            1 => Ok(Self::Running),
            2 => Ok(Self::Complete),
            3 => Ok(Self::Partial),
            4 => Ok(Self::Cancelled),
            5 => Ok(Self::Failed),
            _ => Err(Error::Protocol("stored job state")),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Job {
    pub id: Id,
    pub sequence: i64,
    pub idempotency_key: Id,
    pub label: String,
    pub state: JobState,
    pub attempt: u8,
    pub cancellation_requested: bool,
    pub submitted_ms: i64,
    pub started_ms: Option<i64>,
    pub finished_ms: Option<i64>,
    pub error_code: Option<String>,
    pub report_bytes: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Event {
    pub sequence: i64,
    pub job: Id,
    pub at_ms: i64,
    pub kind: String,
    pub attempt: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Status {
    pub version: u16,
    pub service: ServiceName,
    pub contract: String,
    pub owner_epoch: i64,
    pub lease_remaining_ms: i64,
    pub accepting: bool,
    pub queued: u32,
    pub running: u32,
    pub retained: u32,
    pub report_bytes: i64,
}

struct NoFields;

impl<'de> serde::de::Visitor<'de> for NoFields {
    type Value = ();

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("no fields")
    }

    fn visit_seq<A: serde::de::SeqAccess<'de>>(
        self,
        mut seq: A,
    ) -> std::result::Result<(), A::Error> {
        if seq.next_element::<serde::de::IgnoredAny>()?.is_some() {
            return Err(serde::de::Error::invalid_length(1, &self));
        }
        Ok(())
    }

    fn visit_map<A: serde::de::MapAccess<'de>>(
        self,
        mut map: A,
    ) -> std::result::Result<(), A::Error> {
        map.next_key::<String>()?.map_or_else(
            || Ok(()),
            |key| Err(serde::de::Error::unknown_field(&key, &[])),
        )
    }
}

fn no_fields<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<(), D::Error> {
    deserializer.deserialize_any(NoFields)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    #[serde(deserialize_with = "no_fields")]
    Ping {},
    Submit {
        idempotency_key: Id,
        #[serde(default)]
        label: String,
    },
    Job {
        id: Id,
    },
    List {
        #[serde(default)]
        after: i64,
        limit: u16,
    },
    Cancel {
        id: Id,
    },
    Events {
        #[serde(default)]
        after: i64,
        limit: u16,
    },
    Report {
        id: Id,
    },
    #[serde(deserialize_with = "no_fields")]
    Drain {},
    Prune {
        through: i64,
        limit: u16,
    },
}

impl Request {
    pub fn validate(&self) -> Result<()> {
        match self {
            Self::Submit { label, .. } => validate_label(label),
            Self::List { after, limit } | Self::Events { after, limit } => {
                validate_page(*after, *limit)
            }
            Self::Prune { through, limit } => validate_page(*through, *limit),
            Self::Ping { .. }
            | Self::Job { .. }
            | Self::Cancel { .. }
            | Self::Report { .. }
            | Self::Drain { .. } => Ok(()),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case", deny_unknown_fields)]
pub enum Response {
    Status(Status),
    Submitted {
        job: Job,
        deduplicated: bool,
    },
    Job(Job),
    Jobs {
        jobs: Vec<Job>,
        next: Option<i64>,
    },
    Events {
        events: Vec<Event>,
        next: Option<i64>,
    },
    Report {
        bytes: u32,
        sha256: String,
    },
    Draining,
    Pruned {
        removed: u64,
    },
    Error {
        code: String,
    },
}

pub fn validate_label(label: &str) -> Result<()> {
    if label.len() > 128 || label.chars().any(char::is_control) {
        return Err(Error::Invalid("job label"));
    }
    Ok(())
}

pub fn validate_page(after: i64, limit: u16) -> Result<()> {
    if after < 0 || !(1..=MAX_PAGE).contains(&limit) {
        return Err(Error::Invalid("page cursor or limit"));
    }
    Ok(())
}
