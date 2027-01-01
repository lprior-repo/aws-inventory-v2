use super::super::{CaseMetadata, SuiteResult};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(
    tag = "operation",
    content = "parameters",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub(crate) enum Case {
    Write(WriteCase),
    Grouped { rows: u16, barrier: Barrier },
    Read(ReadCase),
    Export(ExportCase),
    Ready(Shape),
    ReadyCurrent(Shape),
    Retirement(RetirementCase),
    Overlap(OverlapCase),
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Shape {
    pub rows: u16,
    pub pages: u16,
    pub scopes: u16,
}

impl Shape {
    pub fn resources(self) -> SuiteResult<usize> {
        usize::from(self.rows)
            .checked_mul(usize::from(self.pages))
            .and_then(|value| value.checked_mul(usize::from(self.scopes)))
            .ok_or_else(|| "database fixture size overflow".into())
    }
    pub fn per_scope(self) -> SuiteResult<usize> {
        usize::from(self.rows)
            .checked_mul(usize::from(self.pages))
            .ok_or_else(|| "database scope size overflow".into())
    }
    pub fn id(self) -> String {
        format!("r{}-p{}-s{}", self.rows, self.pages, self.scopes)
    }
    pub fn validate(self) -> SuiteResult {
        if self.rows > 1_000
            || !(1..=32).contains(&self.pages)
            || !(1..=64).contains(&self.scopes)
            || self.resources()? > 1_000_000
        {
            return Err("database fixture exceeds row/page/scope bounds".into());
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Barrier {
    None,
    Tags,
    Fanout,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Phase {
    Insert,
    TagUpdate,
    Replay,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum SweepLayout {
    PerScope,
    OneSweep,
}

impl SweepLayout {
    pub fn name(self) -> &'static str {
        match self {
            Self::PerScope => "per-scope-sweeps",
            Self::OneSweep => "one-sweep",
        }
    }
}

impl Phase {
    pub fn name(self) -> &'static str {
        match self {
            Self::Insert => "insert",
            Self::TagUpdate => "tag-update",
            Self::Replay => "replay",
        }
    }
    pub fn pipeline(self) -> crate::pipeline::Phase {
        match self {
            Self::Insert => crate::pipeline::Phase::Initial,
            Self::TagUpdate => crate::pipeline::Phase::TagUpdate,
            Self::Replay => crate::pipeline::Phase::Replay,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Strategy {
    Direct {
        concurrency: u16,
        pool: u16,
    },
    Batch {
        batch_pages: u16,
    },
    Buffered {
        concurrency: u16,
        lanes: u8,
        batch_pages: u16,
        flush_us: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        arrival_us: Option<u64>,
    },
}

impl Strategy {
    pub fn id(self) -> String {
        match self {
            Self::Direct { concurrency, pool } => format!("direct-c{concurrency}-pool{pool}"),
            Self::Batch { batch_pages } => format!("batch{batch_pages}"),
            Self::Buffered {
                concurrency,
                lanes,
                batch_pages,
                flush_us,
                arrival_us,
            } => {
                let id = format!("buffered-c{concurrency}-l{lanes}-b{batch_pages}-f{flush_us}");
                arrival_us.map_or_else(|| id.clone(), |us| format!("{id}-scheduled{us}us"))
            }
        }
    }
    pub fn pool(self) -> u16 {
        match self {
            Self::Direct { pool, .. } => pool,
            Self::Batch { .. } => 1,
            Self::Buffered { lanes, .. } => u16::from(lanes).saturating_add(2),
        }
    }
    pub fn validate(self, shape: Shape) -> SuiteResult {
        let valid = match self {
            Self::Direct { concurrency, pool } => {
                (1..=shape.scopes).contains(&concurrency) && (1..=64).contains(&pool)
            }
            Self::Batch { batch_pages } => valid_batch(batch_pages, shape),
            Self::Buffered {
                concurrency,
                lanes,
                batch_pages,
                flush_us,
                arrival_us,
            } => {
                (1..=shape.scopes).contains(&concurrency)
                    && (1..=4).contains(&lanes)
                    && valid_batch(batch_pages, shape)
                    && flush_us <= 1_000_000
                    && arrival_us.is_none_or(|us| {
                        us <= 100_000 && shape.pages == 1 && concurrency == shape.scopes
                    })
            }
        };
        if !valid {
            return Err("invalid database writer strategy".into());
        }
        Ok(())
    }
}

fn valid_batch(pages: u16, shape: Shape) -> bool {
    (1..=shape.scopes).contains(&pages)
        && u32::from(pages)
            .checked_mul(u32::from(shape.rows))
            .is_some_and(|rows| rows <= 25_000)
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct WriteCase {
    pub shape: Shape,
    pub phase: Phase,
    pub strategy: Strategy,
    pub copy_min_rows: u16,
    pub pool: u16,
    pub layout: SweepLayout,
    pub tagged: bool,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum State {
    Loaded,
    Analyzed,
    Vacuumed,
}

impl State {
    pub fn name(self) -> &'static str {
        match self {
            Self::Loaded => "loaded",
            Self::Analyzed => "analyzed",
            Self::Vacuumed => "vacuumed",
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Filter {
    All,
    Account,
    Tag,
    Name,
}

impl Filter {
    pub fn name(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Account => "account",
            Self::Tag => "tag-all-match",
            Self::Name => "name-selective",
        }
    }
    pub fn expected(self, shape: Shape) -> SuiteResult<usize> {
        match self {
            Self::All | Self::Tag => shape.resources(),
            Self::Account => shape.per_scope(),
            Self::Name => Ok(if shape.per_scope()? > 1 {
                usize::from(shape.scopes)
            } else {
                0
            }),
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Access {
    First,
    Deep,
    All,
}

impl Access {
    pub fn name(self) -> &'static str {
        match self {
            Self::First => "first",
            Self::Deep => "deep",
            Self::All => "all",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct ReadCase {
    pub shape: Shape,
    pub page_rows: u16,
    pub state: State,
    pub filter: Filter,
    pub access: Access,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct ExportCase {
    pub shape: Shape,
    pub page_rows: u16,
    pub state: State,
    pub records: bool,
    pub live: bool,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Terminal {
    EmptyOnce,
    EmptyTwice,
    Failed,
    Inaccessible,
}

impl Terminal {
    pub fn name(self) -> &'static str {
        match self {
            Self::EmptyOnce => "empty-once",
            Self::EmptyTwice => "empty-twice",
            Self::Failed => "failed",
            Self::Inaccessible => "inaccessible",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct RetirementCase {
    pub shape: Shape,
    pub terminal: Terminal,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct OverlapCase {
    pub shape: Shape,
    pub readers: u8,
    pub page_rows: u16,
    pub writer_concurrency: u16,
}

impl Case {
    pub(crate) fn max_latency_observations(&self) -> SuiteResult<usize> {
        self.validate()?;
        match self {
            Self::Grouped { .. } => Ok(5),
            Self::Write(case) => {
                let calls = match case.strategy {
                    Strategy::Batch { batch_pages } => {
                        usize::from(case.shape.scopes).div_ceil(usize::from(batch_pages))
                    }
                    Strategy::Direct { .. } | Strategy::Buffered { .. } => {
                        usize::from(case.shape.scopes)
                    }
                };
                calls
                    .checked_mul(usize::from(case.shape.pages))
                    .ok_or_else(|| "write latency observation count overflow".into())
            }
            Self::Read(case) if case.access == Access::All => Ok(case
                .filter
                .expected(case.shape)?
                .div_ceil(usize::from(case.page_rows))),
            Self::Read(_) | Self::Export(_) | Self::Ready(_) | Self::ReadyCurrent(_) => Ok(1),
            Self::Retirement(case) => Ok(usize::from(case.shape.scopes)),
            Self::Overlap(case) => case
                .shape
                .resources()?
                .div_ceil(usize::from(case.page_rows))
                .checked_mul(usize::from(case.readers))
                .ok_or_else(|| "overlap latency observation count overflow".into()),
        }
    }

    pub(super) fn shape(&self) -> Shape {
        match self {
            Self::Grouped { rows, .. } => Shape {
                rows: rows.saturating_sub(170),
                pages: 1,
                scopes: 3,
            },
            Self::Write(case) => case.shape,
            Self::Read(case) => case.shape,
            Self::Export(case) => case.shape,
            Self::Ready(shape) | Self::ReadyCurrent(shape) => *shape,
            Self::Retirement(case) => case.shape,
            Self::Overlap(case) => case.shape,
        }
    }
    pub(super) fn validate(&self) -> SuiteResult {
        let shape = self.shape();
        shape.validate()?;
        match self {
            Self::Grouped { rows, .. } => {
                if !(255..=257).contains(rows) {
                    return Err("grouped fixture requires 255..257 observations".into());
                }
            }
            Self::Write(case) => {
                if case.copy_min_rows == 0 || !(1..=64).contains(&case.pool) {
                    return Err("COPY threshold or PostgreSQL pool size is outside bounds".into());
                }
                if matches!(case.strategy, Strategy::Direct { pool, .. } if pool != case.pool) {
                    return Err("direct writer and database pool sizes disagree".into());
                }
                if shape.resources()? == 0 && case.phase != Phase::Insert {
                    return Err("update/replay benchmark needs initial resources".into());
                }
                case.strategy.validate(shape)?;
            }
            Self::Read(case) => {
                valid_page(case.page_rows)?;
                if case.filter.expected(shape)? == 0 {
                    return Err("read benchmark needs at least one matching resource".into());
                }
                if case.access == Access::Deep
                    && case.filter.expected(shape)? <= usize::from(case.page_rows)
                {
                    return Err("deep page requires at least two result pages".into());
                }
            }
            Self::Export(case) => {
                valid_page(case.page_rows)?;
                if shape.resources()? == 0 {
                    return Err("export benchmark needs at least one resource".into());
                }
            }
            Self::Ready(_) | Self::ReadyCurrent(_) => {
                if shape.resources()? == 0 {
                    return Err("readiness benchmark needs at least one resource".into());
                }
            }
            Self::Retirement(_) => {
                if !(1..=32_768).contains(&shape.resources()?) {
                    return Err("tombstone retirement fixture needs 1..32768 resources".into());
                }
            }
            Self::Overlap(case) => {
                valid_page(case.page_rows)?;
                if !(1..=8).contains(&case.readers)
                    || !(1..=shape.scopes).contains(&case.writer_concurrency)
                    || shape.resources()? == 0
                    || shape
                        .resources()?
                        .checked_mul(usize::from(case.readers))
                        .is_none_or(|rows| rows > 1_000_000)
                {
                    return Err("invalid reader/writer overlap bound".into());
                }
            }
        }
        Ok(())
    }
    pub(crate) fn metadata(&self) -> CaseMetadata {
        let (id, description, timing) = match self {
            Self::Grouped {rows, barrier} => (
                format!("grouped-{rows}-{}", match barrier { Barrier::None => "untagged", Barrier::Tags => "mixed-tags", Barrier::Fanout => "tag-fanout" }),
                "Three independent nested pages against single-page reference transactions. Kind upserts checked when pg_stat_statements is preloaded".to_owned(),
                "Five atomic commit_pages calls for insert, change, replay and two misses. Fixtures, claims, WAL probes, SQL state checks and reference commits excluded"),
            Self::Write(case) => (
                format!("write-{}-{}-{}-pool{}-{}-{}-copy{}", case.phase.name(), case.shape.id(), case.strategy.id(), case.pool, case.layout.name(), if case.tagged { "tagged" } else { "untagged" }, case.copy_min_rows),
                "Production claims, typed record decode, paginated durable commits and final scope completion; bytes count logical variable-length input payload".to_owned(),
                if matches!(case.strategy, Strategy::Buffered { arrival_us: Some(_), .. }) {
                    "after work seeding through writer drain including scheduled arrivals, claims and decode. Latencies measure enqueue acceptance to acknowledgement. Due-to-ack over 50ms counted separately"
                } else {
                    "after work seeding through all acknowledgements and buffered-worker drain; schema/setup/oracles excluded; claim, decode, commit and drain component times are reported; latency samples are page calls or atomic batch calls"
                }),
            Self::Read(case) => (
                format!("read-{}-{}-page{}-{}-{}", case.access.name(), case.shape.id(), case.page_rows, case.state.name(), case.filter.name()),
                "Production reader with a bounded repeatable-read keyset cursor and exact ordered-content oracle".to_owned(),
                "prepared snapshot page fetch(es), full row consumption and snapshot finish; deep-cursor priming/setup/oracles excluded; latencies are individual page calls"),
            Self::Export(case) => (
                format!("export-{}-page{}-{}-{}-{}", case.shape.id(), case.page_rows, case.state.name(), if case.live { "live" } else { "snapshot" }, if case.records { "records" } else { "headers" }),
                "Production export verified against ordered fixture contents and whole-file SHA-256".to_owned(),
                "Reader::export from invocation through flush, sync and atomic output publication; fixture/setup/file-validation excluded; latency is one complete export"),
            Self::Ready(shape) => (
                format!("ready-{}", shape.id()),
                "Full schema/index creation, paginated ingestion, ANALYZE and first queryable page".to_owned(),
                "before schema registry/create_fresh through ingestion, final commits, explicit ANALYZE and first consumed reader page; database provisioning/catalog parse and final oracle excluded"),
            Self::ReadyCurrent(shape) => (
                format!("ready-current-{}", shape.id()),
                "Open an empty current schema, ingest, ANALYZE and consume the first page".to_owned(),
                "PgStore::open through first consumed page; preinstallation, provisioning, catalog parse and final oracle excluded"),
            Self::Retirement(case) => (
                format!("retire-{}-{}", case.terminal.name(), case.shape.id()),
                "Production empty/failed scope completion and two-miss retirement with tombstone and retained-state checks".to_owned(),
                "after seeding terminal work through all claim/completion acknowledgements; initial load and first authoritative miss (for empty-twice) excluded; latencies are individual terminal calls"),
            Self::Overlap(case) => (
                format!("overlap-{}-readers{}-page{}-writers{}", case.shape.id(), case.readers, case.page_rows, case.writer_concurrency),
                "Pinned reader snapshots traverse original tagged rows while production writers update and remove tags".to_owned(),
                "simultaneous writer claims/decode/commits and bounded reader traversals through both sides settling; snapshots/seed/oracles excluded; latencies contain reader page calls only"),
        };
        let unit = match self {
            Self::Write(_) | Self::Grouped { .. } => "pages",
            Self::Ready(_) | Self::ReadyCurrent(_) => "accounts",
            Self::Retirement(_) => "scope_finishes",
            Self::Read(_) | Self::Export(_) | Self::Overlap(_) => "resources",
        };
        CaseMetadata {
            id: format!("database/v1/{id}"),
            family: "database".into(),
            description,
            timing_boundary: timing.into(),
            unit: unit.into(),
        }
    }
}

fn valid_page(rows: u16) -> SuiteResult {
    if !(1..=1_000).contains(&rows) {
        return Err("reader page rows must be 1..1000".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests;
