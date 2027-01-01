use serde::{Deserialize, Serialize};

use crate::{Budget, BudgetSpec, CredentialSpec, Error, Host, Partition, Result, Shard, bounds};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanSpec {
    pub version: u32,
    #[serde(default)]
    pub services: Vec<String>,
    #[serde(default)]
    pub budget: BudgetSpec,
    pub targets: Vec<TargetSpec>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TargetSpec {
    pub account: String,
    pub home_region: String,
    #[serde(default)]
    pub partition: Partition,
    #[serde(default)]
    pub regions: Option<Vec<String>>,
    #[serde(default)]
    pub credentials: CredentialSpec,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TargetId(u32);

impl TargetId {
    #[must_use]
    pub const fn ordinal(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Debug)]
pub struct Target {
    id: TargetId,
    number: u64,
    spec: TargetSpec,
}

impl Target {
    #[must_use]
    pub const fn id(&self) -> TargetId {
        self.id
    }
    #[must_use]
    pub fn account(&self) -> &str {
        &self.spec.account
    }
    #[must_use]
    pub const fn account_number(&self) -> u64 {
        self.number
    }
    #[must_use]
    pub fn home_region(&self) -> &str {
        &self.spec.home_region
    }
    #[must_use]
    pub const fn partition(&self) -> Partition {
        self.spec.partition
    }
    #[must_use]
    pub fn regions(&self) -> Option<&[String]> {
        self.spec.regions.as_deref()
    }
    #[must_use]
    pub const fn credentials(&self) -> &CredentialSpec {
        &self.spec.credentials
    }
    #[must_use]
    pub const fn spec(&self) -> &TargetSpec {
        &self.spec
    }
}

pub struct FleetPlan {
    targets: Vec<Target>,
    services: Vec<String>,
    budget: Budget,
    fingerprint: [u8; 32],
}

impl FleetPlan {
    pub fn from_toml(bytes: &[u8], host: &Host) -> Result<Self> {
        if bytes.len() > bounds::MAX_PLAN_BYTES {
            return Err(Error::PlanBytes {
                maximum: bounds::MAX_PLAN_BYTES,
            });
        }
        let text = std::str::from_utf8(bytes)
            .map_err(|_| Error::Setting("fleet plan must be UTF-8 TOML"))?;
        Self::new(toml::from_str(text)?, host)
    }

    pub fn new(mut spec: PlanSpec, host: &Host) -> Result<Self> {
        if spec.version != bounds::PLAN_VERSION {
            return Err(Error::Version(spec.version));
        }
        if !(1..=bounds::MAX_ACCOUNTS).contains(&spec.targets.len()) {
            return Err(Error::Setting("target count must be 1..=100000"));
        }
        if spec.services.len() > bounds::MAX_SELECTORS
            || spec.services.iter().any(|value| !bounds::selector(value))
        {
            return Err(Error::Setting(
                "invalid or excessive service/operation selectors",
            ));
        }
        spec.services.sort_unstable();
        spec.services.dedup();
        let budget = Budget::new(spec.budget.clone(), host)?;
        for (index, target) in spec.targets.iter_mut().enumerate() {
            validate_target(target, index)?;
        }
        spec.targets
            .sort_unstable_by(|left, right| left.account.cmp(&right.account));
        for pair in spec.targets.windows(2) {
            if let [left, right] = pair
                && left.account == right.account
            {
                return Err(Error::DuplicateAccount(left.account.clone()));
            }
        }
        let fingerprint = fingerprint(&spec)?;
        let mut targets = Vec::new();
        targets.try_reserve_exact(spec.targets.len())?;
        for (index, current_spec) in spec.targets.into_iter().enumerate() {
            let number = bounds::account(&current_spec.account).ok_or(Error::Target {
                index,
                field: "account ID",
            })?;
            let id = TargetId(u32::try_from(index).map_err(|_| Error::Overflow("target ID"))?);
            targets.push(Target {
                id,
                number,
                spec: current_spec,
            });
        }
        Ok(Self {
            targets,
            services: spec.services,
            budget,
            fingerprint,
        })
    }

    #[must_use]
    pub fn targets(&self) -> &[Target] {
        &self.targets
    }
    #[must_use]
    pub fn services(&self) -> &[String] {
        &self.services
    }
    #[must_use]
    pub const fn budget(&self) -> &Budget {
        &self.budget
    }
    #[must_use]
    pub const fn fingerprint(&self) -> &[u8; 32] {
        &self.fingerprint
    }
    #[must_use]
    pub fn fingerprint_hex(&self) -> String {
        blake3::Hash::from(self.fingerprint).to_hex().to_string()
    }
    #[must_use]
    pub fn target(&self, id: TargetId) -> Option<&Target> {
        usize::try_from(id.0)
            .ok()
            .and_then(|index| self.targets.get(index))
    }
    pub fn selected(&self, shard: Shard) -> impl Iterator<Item = &Target> {
        self.targets
            .iter()
            .filter(move |target| shard.contains(target))
    }
    #[must_use]
    pub fn selected_count(&self, shard: Shard) -> usize {
        self.selected(shard).count()
    }
    #[must_use]
    pub fn spec(&self) -> PlanSpec {
        PlanSpec {
            version: bounds::PLAN_VERSION,
            services: self.services.clone(),
            budget: self.budget.spec().clone(),
            targets: self
                .targets
                .iter()
                .map(|target| target.spec.clone())
                .collect(),
        }
    }

    pub fn account_contract(&self, id: TargetId, catalog_hash: &[u8; 32]) -> Result<[u8; 32]> {
        let target = self.target(id).ok_or(Error::UnknownTarget)?;
        let mut hash = blake3::Hasher::new();
        hash.update(b"inventory-fleet-account-contract-v1\0");
        hash.update(catalog_hash);
        let bytes = serde_json::to_vec(&(target.spec(), self.services()))?;
        hash.update(&bytes);
        Ok(*hash.finalize().as_bytes())
    }
}

fn validate_target(spec: &mut TargetSpec, index: usize) -> Result<()> {
    bounds::target(
        index,
        bounds::account(&spec.account).is_some(),
        "account ID",
    )?;
    bounds::target(
        index,
        spec.partition.accepts_region(&spec.home_region),
        "home region/partition",
    )?;
    if let Some(regions) = &mut spec.regions {
        bounds::target(
            index,
            (1..=bounds::MAX_REGIONS).contains(&regions.len()),
            "region count",
        )?;
        bounds::target(
            index,
            regions
                .iter()
                .all(|region| spec.partition.accepts_region(region)),
            "requested region/partition",
        )?;
        regions.sort_unstable();
        regions.dedup();
    }
    spec.credentials
        .validate(&spec.account, spec.partition, index)
}

struct BoundedWriter {
    bytes: Vec<u8>,
    maximum: usize,
    crossed: bool,
}

impl std::io::Write for BoundedWriter {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        if data.len() > self.maximum.saturating_sub(self.bytes.len()) {
            self.crossed = true;
            return Err(std::io::Error::other("fleet plan exceeds the byte limit"));
        }
        self.bytes.extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn fingerprint(spec: &PlanSpec) -> Result<[u8; 32]> {
    let mut writer = BoundedWriter {
        bytes: Vec::new(),
        maximum: bounds::MAX_PLAN_BYTES,
        crossed: false,
    };
    let mut serializer = serde_json::Serializer::new(&mut writer);
    if let Err(error) = spec.serialize(&mut serializer) {
        if writer.crossed {
            return Err(Error::PlanBytes {
                maximum: bounds::MAX_PLAN_BYTES,
            });
        }
        return Err(Error::Json(error));
    }
    let mut hash = blake3::Hasher::new();
    hash.update(b"inventory-fleet-plan-v1\0");
    hash.update(&writer.bytes);
    Ok(*hash.finalize().as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FALLBACK_PAGE_MEMORY, HostMemory, MemorySource, Parallelism};

    type TestResult = std::result::Result<(), Box<dyn std::error::Error>>;

    const HOST: Host = Host {
        memory: HostMemory {
            bytes: FALLBACK_PAGE_MEMORY,
            source: MemorySource::Fallback,
        },
        parallelism: Parallelism::Unavailable,
    };

    fn target(account: &str) -> TargetSpec {
        TargetSpec {
            account: account.to_owned(),
            home_region: "us-east-1".to_owned(),
            partition: Partition::Aws,
            regions: None,
            credentials: CredentialSpec::Default,
        }
    }

    fn spec(targets: Vec<TargetSpec>) -> PlanSpec {
        PlanSpec {
            version: bounds::PLAN_VERSION,
            targets,
            services: Vec::new(),
            budget: BudgetSpec::default(),
        }
    }

    fn regions(count: usize) -> Vec<String> {
        (0..count)
            .map(|index| format!("region-{index}-x"))
            .collect()
    }

    fn strings(values: &[String]) -> Vec<&str> {
        values.iter().map(String::as_str).collect()
    }

    #[test]
    fn repeated_services_are_sorted_and_stored_once() -> TestResult {
        let mut spec = spec(vec![target("111111111111")]);
        spec.services = vec![
            "s3:ListBuckets".to_owned(),
            "ec2".to_owned(),
            "ec2".to_owned(),
        ];
        let plan = FleetPlan::new(spec, &HOST)?;
        assert_eq!(strings(plan.services()), ["ec2", "s3:ListBuckets"]);
        Ok(())
    }

    #[test]
    fn repeated_regions_are_sorted_and_stored_once() -> TestResult {
        let mut target = target("111111111111");
        target.regions = Some(vec![
            "eu-west-1".to_owned(),
            "us-east-1".to_owned(),
            "eu-west-1".to_owned(),
        ]);
        let plan = FleetPlan::new(spec(vec![target]), &HOST)?;
        let resolved_target = plan.targets().first().ok_or("missing target")?;
        let regions = resolved_target.regions().ok_or("missing regions")?;
        assert_eq!(strings(regions), ["eu-west-1", "us-east-1"]);
        Ok(())
    }

    #[test]
    fn fingerprint_ignores_service_region_and_target_order() -> TestResult {
        let mut first = spec(vec![target("222222222222"), target("111111111111")]);
        first.services = vec!["ec2".to_owned(), "s3:ListBuckets".to_owned()];
        for target in first.targets.iter_mut() {
            target.regions = Some(vec!["us-east-1".to_owned(), "eu-west-1".to_owned()]);
        }
        let mut second = first.clone();
        second.services.reverse();
        second.targets.reverse();
        for target in second.targets.iter_mut() {
            if let Some(regions) = &mut target.regions {
                regions.reverse();
            }
        }
        let left = FleetPlan::new(first, &HOST)?;
        let right = FleetPlan::new(second, &HOST)?;
        assert_eq!(left.fingerprint(), right.fingerprint());
        let accounts: Vec<&str> = left.targets().iter().map(Target::account).collect();
        assert_eq!(accounts, ["111111111111", "222222222222"]);
        Ok(())
    }

    #[test]
    fn region_count_limit_is_enforced() -> TestResult {
        let mut accepted = target("111111111111");
        accepted.regions = Some(regions(bounds::MAX_REGIONS));
        assert!(FleetPlan::new(spec(vec![accepted]), &HOST).is_ok());
        let mut refused = target("111111111111");
        refused.regions = Some(regions(bounds::MAX_REGIONS + 1));
        let error = FleetPlan::new(spec(vec![refused]), &HOST)
            .err()
            .ok_or("expected a region count error")?;
        match error {
            Error::Target { field, .. } => assert_eq!(field, "region count"),
            other => return Err(format!("unexpected error: {other:?}").into()),
        }
        Ok(())
    }

    #[test]
    fn empty_region_list_is_refused() -> TestResult {
        let mut target = target("111111111111");
        target.regions = Some(Vec::new());
        let error = FleetPlan::new(spec(vec![target]), &HOST)
            .err()
            .ok_or("expected a region count error")?;
        match error {
            Error::Target { field, .. } => assert_eq!(field, "region count"),
            other => return Err(format!("unexpected error: {other:?}").into()),
        }
        Ok(())
    }

    #[test]
    fn oversized_plan_bytes_are_refused_before_parsing() -> TestResult {
        let bytes = vec![b' '; bounds::MAX_PLAN_BYTES + 1];
        let error = FleetPlan::from_toml(&bytes, &HOST)
            .err()
            .ok_or("expected a plan bytes error")?;
        match error {
            Error::PlanBytes { maximum } => assert_eq!(maximum, bounds::MAX_PLAN_BYTES),
            other => return Err(format!("unexpected error: {other:?}").into()),
        }
        Ok(())
    }

    #[test]
    fn non_utf8_plan_bytes_are_refused() -> TestResult {
        let error = FleetPlan::from_toml(&[0xff, 0xfe, 0xfd], &HOST)
            .err()
            .ok_or("expected a UTF-8 error")?;
        match error {
            Error::Setting(message) => assert!(message.contains("UTF-8")),
            other => return Err(format!("unexpected error: {other:?}").into()),
        }
        Ok(())
    }
}

#[cfg(test)]
mod invariant_tests;
