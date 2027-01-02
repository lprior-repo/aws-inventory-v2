use super::{Case, Observation, Profile, SuiteResult, ensure, fixtures, iterations, measure};
#[cfg(feature = "desktop")]
use cmdb_ui::hierarchy::{HierarchyInput, HierarchyLayout, layout};
use inventory_core::inventory::{Relation, ResourceId};
use inventory_graph::{EdgeRow, NodeRow, Provenance, cypher};
use std::{collections::BTreeSet, hint::black_box};

pub(super) fn cases(profile: Profile) -> Vec<Case> {
    let (lengths, names, edges) = dimensions(profile);
    let mut cases = Vec::new();
    for &id_bytes in lengths {
        append_node_cases(&mut cases, id_bytes, names);
        for &current_edges in edges {
            cases.push(Case::GraphEdges {
                edges: current_edges,
                id_bytes,
            });
        }
    }
    #[cfg(feature = "desktop")]
    cases.extend(hierarchy_cases(profile));
    cases
}

fn append_node_cases(cases: &mut Vec<Case>, id_bytes: u16, names: &[u16]) {
    for &name_chars in names {
        for escaping in [false, true]
            .into_iter()
            .filter(|&escaping| name_chars != 0 || !escaping)
        {
            cases.push(Case::GraphNode {
                id_bytes,
                name_chars,
                escaping,
            });
        }
    }
}

#[cfg(feature = "desktop")]
fn hierarchy_cases(profile: Profile) -> Vec<Case> {
    let (nodes, accounts, regions): (&[u32], &[u16], &[u16]) = match profile {
        Profile::Smoke => (&[64], &[1], &[1]),
        Profile::Standard => (&[64, 4096], &[1, 16], &[1, 3]),
        Profile::Full => (&[64, 4096, 65_536, 262_144], &[1, 16, 128], &[1, 3, 17]),
        Profile::Soak => (
            &[64, 4096, 65_536, 262_144, 1_048_576],
            &[1, 16, 128],
            &[1, 3, 17],
        ),
    };
    let mut cases = vec![Case::Hierarchy {
        nodes: 0,
        accounts: 1,
        regions: 1,
    }];
    for &current_nodes in nodes {
        append_hierarchy_cases(&mut cases, current_nodes, accounts, regions);
    }
    cases
}

#[cfg(feature = "desktop")]
fn append_hierarchy_cases(
    cases: &mut Vec<Case>,
    current_nodes: u32,
    accounts: &[u16],
    regions: &[u16],
) {
    for &current_accounts in accounts {
        append_hierarchy_region_cases(cases, current_nodes, current_accounts, regions);
    }
}

#[cfg(feature = "desktop")]
fn append_hierarchy_region_cases(
    cases: &mut Vec<Case>,
    current_nodes: u32,
    current_accounts: u16,
    regions: &[u16],
) {
    for &current_regions in regions {
        let groups = u32::from(current_accounts)
            .saturating_mul(u32::from(current_regions))
            .saturating_mul(3);
        if current_nodes >= groups {
            cases.push(Case::Hierarchy {
                nodes: current_nodes,
                accounts: current_accounts,
                regions: current_regions,
            });
        }
    }
}

type Dimensions = (&'static [u16], &'static [u16], &'static [u16]);

fn dimensions(profile: Profile) -> Dimensions {
    match profile {
        Profile::Smoke => (&[32], &[16], &[8]),
        Profile::Standard => (&[32, 256], &[0, 128], &[1, 32, 256]),
        Profile::Full => (
            &[16, 64, 256, 1024],
            &[0, 16, 128, 1024],
            &[0, 1, 8, 32, 128, 512, 1000],
        ),
        Profile::Soak => (
            &[16, 64, 256, 1024, 4096],
            &[0, 16, 128, 1024],
            &[0, 1, 8, 32, 128, 512, 1000],
        ),
    }
}

pub(super) fn run(case: &Case, seed: u64) -> SuiteResult<Observation> {
    match case {
        Case::GraphNode {
            id_bytes,
            name_chars,
            escaping,
        } => node(*id_bytes, *name_chars, *escaping, seed),
        Case::GraphEdges {
            edges: count,
            id_bytes,
        } => edges(*count, *id_bytes, seed),
        #[cfg(feature = "desktop")]
        Case::Hierarchy {
            nodes,
            accounts,
            regions,
        } => hierarchy(*nodes, *accounts, *regions),
        _ => Err("unexpected graph CPU case".into()),
    }
}

fn node(id_bytes: u16, name_chars: u16, escaping: bool, seed: u64) -> SuiteResult<Observation> {
    if name_chars > 1024 {
        return Err("graph name fixture exceeds 1024 characters".into());
    }
    let name = if escaping {
        escaping_name(name_chars)
    } else {
        fixtures::text(usize::from(name_chars), seed)?
    };
    let row = NodeRow {
        key: fixtures::key(id_bytes, seed)?,
        name: Some(name),
        content_hash: [7; 32],
    };
    let expected = node_oracle(&row)?;
    let bytes = row
        .key
        .account
        .as_str()
        .len()
        .checked_add(row.key.region.as_str().len())
        .and_then(|bytes| bytes.checked_add(row.key.kind.as_str().len()))
        .and_then(|bytes| bytes.checked_add(row.key.id.as_str().len()))
        .and_then(|bytes| bytes.checked_add(row.name.as_deref().map_or(0, str::len)))
        .and_then(|bytes| bytes.checked_add(row.content_hash.len()))
        .ok_or("graph node input byte overflow")?;
    measure(
        iterations(bytes)?,
        bytes,
        || Ok(cypher::node(black_box(&row))?),
        |actual| {
            ensure(
                actual == &expected,
                "graph node query differs from parameter/escaping oracle",
            )?;
            Ok(1)
        },
    )
}

fn escaping_name(name_chars: u16) -> String {
    const PATTERN: &str = "'\\\n\t";

    let name_chars = usize::from(name_chars);
    std::iter::repeat_n(PATTERN, name_chars.div_ceil(PATTERN.len()))
        .flat_map(str::chars)
        .take(name_chars)
        .collect()
}

fn node_oracle(row: &NodeRow) -> SuiteResult<String> {
    let name = row.name.as_ref().ok_or("node fixture name missing")?;
    let inner_name = name
        .replace('\\', "\\\\")
        .replace('\'', "\\'")
        .replace('\n', "\\n")
        .replace('\t', "\\t");
    let key = base16ct::lower::encode_string(row.key.digest().as_bytes());
    let hash = base16ct::lower::encode_string(&row.content_hash);
    Ok(format!(
        "CYPHER key='{key}' account='123456789012' region='us-east-1' kind='AWS::S3::Bucket' id='{}' name='{inner_name}' content_hash='{hash}' MERGE (n:Resource {{key:$key}}) SET n.account=$account,n.region=$region,n.kind=$kind,n.id=$id,n.name=$name,n.content_hash=$content_hash",
        row.key.id.as_str()
    ))
}

fn edges(count: u16, id_bytes: u16, seed: u64) -> SuiteResult<Observation> {
    if count > 1000 || !(16..=4096).contains(&id_bytes) {
        return Err("edge fixture exceeds 1000 edges or ID bounds".into());
    }
    let owner = fixtures::key(id_bytes, seed)?;
    let rows = (0..count)
        .map(|ordinal| {
            let mut target = owner.clone();
            let prefix = format!("{ordinal:016x}");
            let suffix = fixtures::text(usize::from(id_bytes).saturating_sub(prefix.len()), seed)?;
            target.id = ResourceId::parse(&format!("{prefix}{suffix}"))?;
            Ok(EdgeRow {
                from: owner.clone(),
                to: target,
                relation: Relation::parse("contains")?,
                provenance: Provenance::parse("benchmark")?,
            })
        })
        .collect::<SuiteResult<Vec<_>>>()?;
    let owner_key = base16ct::lower::encode_string(owner.digest().as_bytes());
    let expected_rows = rows
        .iter()
        .map(|row| {
            (
                owner_key.clone(),
                base16ct::lower::encode_string(row.to.digest().as_bytes()),
            )
        })
        .collect::<BTreeSet<_>>();
    ensure(
        expected_rows.len() == usize::from(count),
        "graph fixture target IDs were not unique",
    )?;
    let bytes = rows
        .iter()
        .try_fold(owner.id.as_str().len(), |bytes, row| {
            bytes
                .checked_add(row.from.id.as_str().len())
                .and_then(|item_bytes| item_bytes.checked_add(row.to.id.as_str().len()))
                .and_then(|item_bytes| item_bytes.checked_add(row.relation.as_str().len()))
                .and_then(|item_bytes| item_bytes.checked_add(row.provenance.as_str().len()))
                .ok_or("graph input byte overflow")
        })?;
    measure(
        iterations(bytes)?,
        bytes,
        || Ok(cypher::replace_edges(black_box(&owner), black_box(&rows))?),
        |actual| verify_edges(actual, count, &expected_rows, &owner_key),
    )
}

fn verify_edges(
    actual: &str,
    count: u16,
    expected_rows: &BTreeSet<(String, String)>,
    owner_key: &str,
) -> SuiteResult<u64> {
    ensure(
        actual.matches("{source:").count() == usize::from(count),
        "graph edge query row count mismatch",
    )?;
    ensure(
        expected_rows.iter().all(|(source, target)| {
            actual.contains(&format!(
                "{{source:'{source}',target:'{target}',relation:'contains',provenance:'benchmark'}}"
            ))
        }),
        "graph edge query changed an edge endpoint or metadata",
    )?;
    ensure(
        if count == 0 {
            actual.contains("OPTIONAL MATCH (owner)-[old]-(other:Resource) DELETE old")
        } else {
            actual.contains(
                "OPTIONAL MATCH (owner)-[old]-(other:Resource) FOREACH (_ IN CASE WHEN expected=merged AND old IS NOT NULL THEN [1] ELSE [] END | DELETE old)",
            )
        },
        "graph edge replacement did not clear old edges",
    )?;
    ensure(
        actual.ends_with(if count == 0 {
            " RETURN owner.key"
        } else {
            " RETURN owner.key, expected, merged"
        }),
        "graph edge replacement omitted completion result",
    )?;
    ensure(
        actual.contains(&format!("key='{owner_key}'")),
        "graph edge query used the wrong owner key",
    )?;
    ensure(
        if count == 0 {
            !actual.contains("MERGE ")
        } else {
            actual.contains(
                "MERGE (s)-[:`contains` {relation:row.relation,provenance:row.provenance}]->(t)",
            )
        },
        "graph edge query changed source-to-target orientation or emitted an empty merge",
    )?;
    Ok(6)
}

#[cfg(feature = "desktop")]
struct HierarchyFixture {
    kinds: [Box<str>; 3],
    accounts: Vec<u16>,
    regions: Vec<u16>,
    node_kinds: Vec<u32>,
}

#[cfg(feature = "desktop")]
impl HierarchyFixture {
    fn input(&self) -> HierarchyInput<'_> {
        HierarchyInput {
            kinds: &self.kinds,
            node_account: &self.accounts,
            node_region: &self.regions,
            node_kind: &self.node_kinds,
        }
    }
}

#[cfg(feature = "desktop")]
fn hierarchy(nodes: u32, accounts: u16, regions: u16) -> SuiteResult<Observation> {
    let fixture = hierarchy_fixture(nodes, accounts, regions)?;
    let bytes = usize::try_from(nodes)?
        .checked_mul(8)
        .ok_or("hierarchy byte count overflow")?;
    let mut observation = measure(
        iterations(bytes)?.min(32),
        bytes,
        || Ok(layout(black_box(fixture.input()))?),
        |actual| verify_layout(actual, nodes, accounts),
    )?;
    observation
        .counters
        .insert("nodes_per_layout".into(), u64::from(nodes));
    Ok(observation)
}

#[cfg(feature = "desktop")]
fn hierarchy_fixture(nodes: u32, accounts: u16, regions: u16) -> SuiteResult<HierarchyFixture> {
    if nodes > 1_048_576 || !(1..=128).contains(&accounts) || !(1..=17).contains(&regions) {
        return Err("hierarchy fixture exceeds node/account/region budget".into());
    }
    let capacity = usize::try_from(nodes)?;
    let mut fixture = HierarchyFixture {
        kinds: [
            "AWS::EC2::VPC".into(),
            "AWS::EC2::Subnet".into(),
            "AWS::S3::Bucket".into(),
        ],
        accounts: Vec::new(),
        regions: Vec::new(),
        node_kinds: Vec::new(),
    };
    fixture.accounts.try_reserve_exact(capacity)?;
    fixture.regions.try_reserve_exact(capacity)?;
    fixture.node_kinds.try_reserve_exact(capacity)?;
    let region_stride = u32::from(regions)
        .checked_mul(3)
        .ok_or("hierarchy stride overflow")?;
    for ordinal in 0..nodes {
        fixture.accounts.push(u16::try_from(
            ordinal
                .checked_div(region_stride)
                .and_then(|index| index.checked_rem(u32::from(accounts)))
                .ok_or("account distribution divisor")?,
        )?);
        fixture.regions.push(u16::try_from(
            ordinal
                .checked_div(3)
                .and_then(|index| index.checked_rem(u32::from(regions)))
                .ok_or("region distribution divisor")?,
        )?);
        fixture.node_kinds.push(ordinal.rem_euclid(3));
    }
    Ok(fixture)
}

#[cfg(feature = "desktop")]
fn verify_layout(actual: &HierarchyLayout, nodes: u32, accounts: u16) -> SuiteResult<u64> {
    ensure(
        actual.node_xy.len() == usize::try_from(nodes)?,
        "hierarchy node count mismatch",
    )?;
    ensure(
        actual
            .node_xy
            .iter()
            .flatten()
            .all(|coordinate| coordinate.is_finite()),
        "hierarchy contains non-finite coordinates",
    )?;
    let roots = actual
        .groups
        .iter()
        .filter(|group| group.level == 0)
        .collect::<Vec<_>>();
    let total = roots.iter().try_fold(0_u32, |sum, root| {
        sum.checked_add(root.node_count)
            .ok_or("hierarchy root count overflow")
    })?;
    ensure(
        total == nodes,
        "hierarchy roots omitted or duplicated nodes",
    )?;
    ensure(
        nodes == 0 || roots.len() == usize::from(accounts),
        "hierarchy account count mismatch",
    )?;
    Ok(4)
}
