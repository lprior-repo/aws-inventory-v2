use super::{
    CaseMetadata, MAX_SCENARIOS, Profile, SCHEMA_VERSION, SuiteResult, Workload, args::Options,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    process::ExitCode,
};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Entry {
    pub metadata: CaseMetadata,
    pub workload: Workload,
    pub workload_sha256: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Manifest {
    pub schema_version: u32,
    pub profile: Profile,
    pub catalogued: usize,
    pub selected: usize,
    pub family_counts: BTreeMap<String, usize>,
    pub cases: Vec<Entry>,
}

pub(super) fn catalogue(profile: Profile) -> SuiteResult<Vec<Workload>> {
    let mut workloads: Vec<_> = super::cpu::cases(profile)
        .into_iter()
        .map(Workload::Cpu)
        .chain(
            super::network::cases(profile)
                .into_iter()
                .map(Workload::Network),
        )
        .chain(
            super::database::cases(profile)
                .into_iter()
                .map(Workload::Database),
        )
        .collect();
    if workloads.is_empty() || workloads.len() > MAX_SCENARIOS {
        return Err("scenario catalogue is empty or exceeds 50000 cases".into());
    }
    workloads.sort_by_key(|case| case.metadata().id);
    let mut names = BTreeSet::new();
    for workload in &workloads {
        let metadata = workload.metadata();
        if metadata.id.is_empty() || !names.insert(metadata.id.clone()) {
            return Err(format!("empty or duplicate scenario ID: {}", metadata.id).into());
        }
        if metadata.timing_boundary.is_empty() || metadata.unit.is_empty() {
            return Err(format!("missing measurement contract: {}", metadata.id).into());
        }
    }
    Ok(workloads)
}

pub(super) fn select(options: &Options) -> SuiteResult<Manifest> {
    super::args::validate(options)?;
    let catalogue = catalogue(options.profile)?;
    let catalogued = catalogue.len();
    let mut family_counts = BTreeMap::<String, usize>::new();
    let mut cases = Vec::new();
    for workload in catalogue {
        let metadata = workload.metadata();
        if selected(&workload, &metadata.id, options)? {
            let count = family_counts.entry(workload.family().into()).or_default();
            *count = count.checked_add(1).ok_or("family count overflow")?;
            let workload_sha256 = digest(&serde_json::to_vec(&(
                SCHEMA_VERSION,
                &metadata,
                &workload,
            ))?);
            cases.push(Entry {
                metadata,
                workload,
                workload_sha256,
            });
        }
    }
    if cases.is_empty() {
        return Err("selection matches zero scenarios".into());
    }
    Ok(Manifest {
        schema_version: SCHEMA_VERSION,
        profile: options.profile,
        catalogued,
        selected: cases.len(),
        family_counts,
        cases,
    })
}

pub(super) fn selected(workload: &Workload, id: &str, options: &Options) -> SuiteResult<bool> {
    if !options.families.contains(workload.family())
        || options
            .filter
            .as_ref()
            .is_some_and(|filter| !id.contains(filter))
    {
        return Ok(false);
    }
    let shard = hash64(id.as_bytes())?
        .checked_rem(u64::try_from(options.shard_count)?)
        .ok_or("shard count must be nonzero")?;
    Ok(shard == u64::try_from(options.shard_index)?)
}

pub(super) fn order(cases: &mut [Entry], seed: u64) {
    cases.sort_by_cached_key(|entry| digest(format!("{seed}:{}", entry.metadata.id).as_bytes()));
}

pub(super) fn digest(bytes: &[u8]) -> String {
    base16ct::lower::encode_string(&Sha256::digest(bytes))
}

fn hash64(bytes: &[u8]) -> SuiteResult<u64> {
    let digest = Sha256::digest(bytes);
    let prefix: [u8; 8] = digest.get(..8).ok_or("digest too short")?.try_into()?;
    Ok(u64::from_le_bytes(prefix))
}

pub(super) fn list(options: &Options) -> SuiteResult<ExitCode> {
    let manifest = select(options)?;
    std::fs::create_dir_all(&options.out)?;
    super::report::write_json(&options.out.join("manifest.json"), &manifest)?;
    serde_json::to_writer_pretty(std::io::stdout().lock(), &manifest)?;
    Ok(ExitCode::SUCCESS)
}
