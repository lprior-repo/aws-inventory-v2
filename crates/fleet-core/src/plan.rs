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
    pub fn ordinal(self) -> u32 {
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
    pub fn id(&self) -> TargetId {
        self.id
    }
    pub fn account(&self) -> &str {
        &self.spec.account
    }
    pub fn account_number(&self) -> u64 {
        self.number
    }
    pub fn home_region(&self) -> &str {
        &self.spec.home_region
    }
    pub fn partition(&self) -> Partition {
        self.spec.partition
    }
    pub fn regions(&self) -> Option<&[String]> {
        self.spec.regions.as_deref()
    }
    pub fn credentials(&self) -> &CredentialSpec {
        &self.spec.credentials
    }
    pub fn spec(&self) -> &TargetSpec {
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

    /// Validates `spec`; host-derived budget defaults resolve against `host`.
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
        for (index, spec) in spec.targets.into_iter().enumerate() {
            let number = bounds::account(&spec.account).ok_or(Error::Target {
                index,
                field: "account ID",
            })?;
            let id = TargetId(u32::try_from(index).map_err(|_| Error::Overflow("target ID"))?);
            targets.push(Target { id, number, spec });
        }
        Ok(Self {
            targets,
            services: spec.services,
            budget,
            fingerprint,
        })
    }

    pub fn targets(&self) -> &[Target] {
        &self.targets
    }
    pub fn services(&self) -> &[String] {
        &self.services
    }
    pub fn budget(&self) -> &Budget {
        &self.budget
    }
    pub fn fingerprint(&self) -> &[u8; 32] {
        &self.fingerprint
    }
    pub fn fingerprint_hex(&self) -> String {
        blake3::Hash::from(self.fingerprint).to_hex().to_string()
    }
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
    pub fn selected_count(&self, shard: Shard) -> usize {
        self.selected(shard).count()
    }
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

/// Serializes straight into a buffer that refuses to grow past `maximum`, so
/// an oversized direct `PlanSpec` fails as soon as the limit is crossed
/// instead of after a multi-megabyte allocation has already been built.
struct BoundedWriter {
    bytes: Vec<u8>,
    maximum: usize,
    crossed: bool,
}

impl std::io::Write for BoundedWriter {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        if data.len() > self.maximum.saturating_sub(self.bytes.len()) {
            self.crossed = true;
            return Err(std::io::Error::other(
                "fleet plan exceeds the byte limit",
            ));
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
