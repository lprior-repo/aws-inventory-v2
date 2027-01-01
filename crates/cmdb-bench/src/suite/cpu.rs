use super::{CaseMetadata, Observation, Profile, RunContext, SuiteResult};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, hint::black_box, time::Instant};

mod catalog;
mod fixtures;
mod graph;
mod records;
mod semantic;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum RecordOperation {
    Encode,
    Validate,
    Materialize,
    Hash,
    HashExcludeOne,
    HashExcludeHalf,
    RejectTruncated,
}

impl RecordOperation {
    fn name(self) -> &'static str {
        match self {
            Self::Encode => "encode",
            Self::Validate => "validate",
            Self::Materialize => "materialize",
            Self::Hash => "hash",
            Self::HashExcludeOne => "hash_exclude_one",
            Self::HashExcludeHalf => "hash_exclude_half",
            Self::RejectTruncated => "reject_truncated",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Shape {
    Text,
    Mixed,
    Nested,
}

impl Shape {
    fn name(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Mixed => "mixed",
            Self::Nested => "nested",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Position {
    First,
    Middle,
    Last,
    Missing,
}

impl Position {
    fn name(self) -> &'static str {
        match self {
            Self::First => "first",
            Self::Middle => "middle",
            Self::Last => "last",
            Self::Missing => "missing",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Order {
    Sorted,
    Reverse,
    Permuted,
}

impl Order {
    fn name(self) -> &'static str {
        match self {
            Self::Sorted => "sorted",
            Self::Reverse => "reverse",
            Self::Permuted => "permuted",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CatalogOperation {
    Decode,
    ExecutionIndex,
    LookupAll,
    LookupMisses,
    ConsumersByName,
    ConsumersById,
}

impl CatalogOperation {
    fn name(self) -> &'static str {
        match self {
            Self::Decode => "decode",
            Self::ExecutionIndex => "execution_index",
            Self::LookupAll => "lookup_all",
            Self::LookupMisses => "lookup_misses",
            Self::ConsumersByName => "consumers_by_name",
            Self::ConsumersById => "consumers_by_id",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Case {
    Record {
        operation: RecordOperation,
        fields: u16,
        payload: u16,
        shape: Shape,
    },
    RecordBuilder {
        fields: u16,
        payload: u16,
    },
    Lookup {
        fields: u16,
        payload: u16,
        position: Position,
    },
    KeyDigest {
        id_bytes: u16,
    },
    Tags {
        count: u16,
        value_chars: u16,
        order: Order,
        unicode: bool,
    },
    Trust {
        statements: u16,
        principals: u16,
        encoded: bool,
    },
    GraphNode {
        id_bytes: u16,
        name_chars: u16,
        escaping: bool,
    },
    GraphEdges {
        edges: u16,
        id_bytes: u16,
    },
    Catalog {
        operation: CatalogOperation,
    },
    #[cfg(feature = "desktop")]
    Hierarchy {
        nodes: u32,
        accounts: u16,
        regions: u16,
    },
}

impl Case {
    pub(crate) fn metadata(&self) -> CaseMetadata {
        let (name, unit, description) = self.description();
        CaseMetadata {
            id: format!("cpu/{name}"),
            family: "cpu".to_owned(),
            description,
            timing_boundary: "Prepared-fixture operation batch, including intermediate output drops; fixture preparation, final oracle validation and final output drop excluded".to_owned(),
            unit: unit.to_owned(),
        }
    }

    fn description(&self) -> (String, &'static str, String) {
        let name = self.case_name();
        let (unit, description) = match self {
            Self::Record {
                operation,
                fields,
                payload,
                shape,
            } => (
                "records",
                format!(
                    "Production Record {} on {fields} {} fields with {payload}-byte payloads",
                    operation.name(),
                    shape.name()
                ),
            ),
            Self::RecordBuilder { .. } => (
                "records",
                "Production bounded RecordBuilder, compared with canonical Record::encode".into(),
            ),
            Self::Lookup { .. } => (
                "lookups",
                "Production MapRef::get_field; exact expected value or absence".into(),
            ),
            Self::KeyDigest { .. } => (
                "keys",
                "Production resource identity BLAKE3 digest on a validated key".into(),
            ),
            Self::Tags { .. } => (
                "snapshots",
                "Production tag validation, owned-input cloning, sorting and snapshot construction"
                    .into(),
            ),
            Self::Trust { .. } => (
                "policies",
                "Production IAM trust summary, including URL decoding and JSON parsing".into(),
            ),
            Self::GraphNode { .. } => (
                "queries",
                "Production graph node upsert query encoding, identity digest and escaping".into(),
            ),
            Self::GraphEdges { .. } => (
                "queries",
                "Production bounded incident-edge replacement query construction".into(),
            ),
            Self::Catalog { operation } => (
                "batches",
                format!(
                    "Production compiled runtime catalog {}; exact whole-catalog work counters",
                    operation.name()
                ),
            ),
            #[cfg(feature = "desktop")]
            Self::Hierarchy { .. } => (
                "layouts",
                "Production CMDB account/region/service/kind hierarchy layout".into(),
            ),
        };
        (name, unit, description)
    }

    fn case_name(&self) -> String {
        match self {
            Self::Record {
                operation,
                fields,
                payload,
                shape,
            } => format!(
                "record_{}/fields={fields}/payload={payload}/shape={}",
                operation.name(),
                shape.name()
            ),
            Self::RecordBuilder { fields, payload } => {
                format!("record_builder/fields={fields}/payload={payload}")
            }
            Self::Lookup {
                fields,
                payload,
                position,
            } => format!(
                "record_lookup/fields={fields}/payload={payload}/position={}",
                position.name()
            ),
            Self::KeyDigest { id_bytes } => format!("resource_key_digest/id_bytes={id_bytes}"),
            Self::Tags {
                count,
                value_chars,
                order,
                unicode,
            } => format!(
                "tag_normalize/count={count}/chars={value_chars}/order={}/unicode={unicode}",
                order.name()
            ),
            Self::Trust {
                statements,
                principals,
                encoded,
            } => format!(
                "iam_trust/statements={statements}/principals={principals}/encoded={encoded}"
            ),
            Self::GraphNode {
                id_bytes,
                name_chars,
                escaping,
            } => format!(
                "graph_node_query/id_bytes={id_bytes}/name_chars={name_chars}/escaping={escaping}"
            ),
            Self::GraphEdges { edges, id_bytes } => {
                format!("graph_edge_query/edges={edges}/id_bytes={id_bytes}")
            }
            Self::Catalog { operation } => format!("catalog/{}", operation.name()),
            #[cfg(feature = "desktop")]
            Self::Hierarchy {
                nodes,
                accounts,
                regions,
            } => format!("hierarchy/nodes={nodes}/accounts={accounts}/regions={regions}"),
        }
    }
}

pub(crate) fn cases(profile: Profile) -> Vec<Case> {
    let mut cases = record_cases(profile);
    cases.extend(semantic::cases(profile));
    cases.extend(graph::cases(profile));
    cases.extend(catalog::cases(profile));
    cases
}

fn record_cases(profile: Profile) -> Vec<Case> {
    let (fields, payloads, shapes) = dimensions(profile);
    let mut cases = Vec::new();
    for &current_fields in fields {
        for &payload in payloads {
            append_record_cases(&mut cases, current_fields, payload, shapes);
        }
    }
    cases
}

fn append_record_cases(cases: &mut Vec<Case>, fields: u16, payload: u16, shapes: &[Shape]) {
    for shape in shapes
        .iter()
        .copied()
        .filter(|&shape| shape != Shape::Mixed || fields >= 4)
    {
        for operation in record_operations()
            .into_iter()
            .filter(|operation| *operation != RecordOperation::HashExcludeHalf || fields >= 4)
        {
            cases.push(Case::Record {
                operation,
                fields,
                payload,
                shape,
            });
        }
    }
    cases.push(Case::RecordBuilder { fields, payload });
    let positions = [
        Position::First,
        Position::Middle,
        Position::Last,
        Position::Missing,
    ];
    for position in positions
        .into_iter()
        .filter(|position| fields >= 4 || !matches!(position, Position::Middle | Position::Last))
    {
        cases.push(Case::Lookup {
            fields,
            payload,
            position,
        });
    }
}

fn dimensions(profile: Profile) -> (&'static [u16], &'static [u16], &'static [Shape]) {
    match profile {
        Profile::Smoke => (&[4], &[16], &[Shape::Text]),
        Profile::Standard => (
            &[1, 8, 64],
            &[0, 64, 1024],
            &[Shape::Text, Shape::Mixed, Shape::Nested],
        ),
        Profile::Full => (
            &[1, 2, 4, 8, 16, 32, 64, 128],
            &[0, 8, 64, 256, 1024],
            &[Shape::Text, Shape::Mixed, Shape::Nested],
        ),
        Profile::Soak => (
            &[1, 2, 4, 8, 16, 32, 64, 128, 512],
            &[0, 8, 64, 256, 1024, 4096],
            &[Shape::Text, Shape::Mixed, Shape::Nested],
        ),
    }
}

fn record_operations() -> [RecordOperation; 7] {
    [
        RecordOperation::Encode,
        RecordOperation::Validate,
        RecordOperation::Materialize,
        RecordOperation::Hash,
        RecordOperation::HashExcludeOne,
        RecordOperation::HashExcludeHalf,
        RecordOperation::RejectTruncated,
    ]
}

pub(crate) fn run(case: &Case, context: &RunContext) -> SuiteResult<Observation> {
    match case {
        Case::Record {
            operation,
            fields,
            payload,
            shape,
        } => records::run(*operation, *fields, *payload, *shape, context.seed),
        Case::RecordBuilder { fields, payload } => {
            records::builder(*fields, *payload, context.seed)
        }
        Case::Lookup {
            fields,
            payload,
            position,
        } => records::lookup(*fields, *payload, *position, context.seed),
        Case::KeyDigest { .. } | Case::Tags { .. } | Case::Trust { .. } => {
            semantic::run(case, context.seed)
        }
        Case::GraphNode { .. } | Case::GraphEdges { .. } => graph::run(case, context.seed),
        #[cfg(feature = "desktop")]
        Case::Hierarchy { .. } => graph::run(case, context.seed),
        Case::Catalog { operation } => catalog::run(*operation, &context.catalog),
    }
}

fn measure<T>(
    iterations: u32,
    bytes: usize,
    mut operation: impl FnMut() -> SuiteResult<T>,
    verify: impl FnOnce(&T) -> SuiteResult<u64>,
) -> SuiteResult<Observation> {
    if iterations == 0 || iterations > 2048 {
        return Err("CPU iteration bound is 1..2048".into());
    }
    let mut last = None;
    let started = Instant::now();
    for _ in 0..iterations {
        last = Some(black_box(operation()?));
    }
    let elapsed_ns = u64::try_from(started.elapsed().as_nanos())?;
    let checks = verify(last.as_ref().ok_or("missing CPU benchmark output")?)?;
    let operations = u64::from(iterations);
    Ok(Observation {
        elapsed_ns,
        operations,
        bytes: u64::try_from(bytes)?
            .checked_mul(operations)
            .ok_or("CPU byte counter overflow")?,
        checks,
        latencies_ns: Vec::new(),
        counters: BTreeMap::from([
            ("batch_iterations".to_owned(), operations),
            (
                "input_bytes_per_iteration".to_owned(),
                u64::try_from(bytes)?,
            ),
        ]),
    })
}

fn iterations(bytes: usize) -> SuiteResult<u32> {
    let count = 262_144_usize
        .checked_div(bytes.max(1))
        .ok_or("CPU iteration division")?
        .clamp(4, 2048);
    Ok(u32::try_from(count)?)
}

fn ensure(condition: bool, reason: &'static str) -> SuiteResult {
    if condition {
        Ok(())
    } else {
        Err(reason.into())
    }
}
