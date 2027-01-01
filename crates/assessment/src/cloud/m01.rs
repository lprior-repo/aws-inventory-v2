use std::{
    cmp::Ordering,
    collections::BTreeMap,
    fmt,
    hash::{Hash, Hasher},
    marker::PhantomData,
    sync::Arc,
};

use crate::snapshot::s03::ResourceIdentity;
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;

#[path = "m01/decision.rs"]
mod decision;
pub use decision::{CloudKeyError, CloudProvider, ResourceCategory, decide_provider, id_len_ok};

pub const MAX_RESOURCE_ID_BYTES: usize = 4096;

pub struct CloudPart<T> {
    value: Arc<str>,
    marker: PhantomData<fn() -> T>,
}

impl<T> Clone for CloudPart<T> {
    fn clone(&self) -> Self {
        Self {
            value: Arc::clone(&self.value),
            marker: PhantomData,
        }
    }
}

impl<T> std::fmt::Debug for CloudPart<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.value.fmt(formatter)
    }
}

impl<T> PartialEq for CloudPart<T> {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}

impl<T> Eq for CloudPart<T> {}

impl<T> PartialOrd for CloudPart<T> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<T> Ord for CloudPart<T> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.value.cmp(&other.value)
    }
}

impl<T> Hash for CloudPart<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.value.hash(state);
    }
}

impl<T> CloudPart<T> {
    fn new(value: &str) -> Self {
        Self {
            value: Arc::from(value),
            marker: PhantomData,
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.value
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AzureScopeTag;
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AzureLocationTag;
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AzureKindTag;
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AzureIdTag;
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GcpScopeTag;
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GcpLocationTag;
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GcpKindTag;
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GcpIdTag;

pub type AzureSubscription = CloudPart<AzureScopeTag>;
pub type AzureLocation = CloudPart<AzureLocationTag>;
pub type AzureKind = CloudPart<AzureKindTag>;
pub type AzureResourceId = CloudPart<AzureIdTag>;
pub type GcpProjectNumber = CloudPart<GcpScopeTag>;
pub type GcpLocation = CloudPart<GcpLocationTag>;
pub type GcpKind = CloudPart<GcpKindTag>;
pub type GcpResourceId = CloudPart<GcpIdTag>;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AzureResourceKey {
    scope: AzureSubscription,
    location: AzureLocation,
    kind: AzureKind,
    id: AzureResourceId,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GcpResourceKey {
    scope: GcpProjectNumber,
    location: GcpLocation,
    kind: GcpKind,
    id: GcpResourceId,
}

record! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct CloudResourceRef<'a> {
        provider: CloudProvider => take,
        partition: Partition => take,
        scope: &'a str => take,
        location: &'a str => take,
        kind: &'a str => take,
        id: &'a str => take,
    }
}

impl<'a> PartialOrd for CloudResourceRef<'a> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl<'a> Ord for CloudResourceRef<'a> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.provider
            .cmp(&other.provider)
            .then_with(|| self.partition.as_str().cmp(other.partition.as_str()))
            .then_with(|| self.scope.cmp(other.scope))
            .then_with(|| self.location.cmp(other.location))
            .then_with(|| self.kind.cmp(other.kind))
            .then_with(|| self.id.cmp(other.id))
    }
}

impl<'a> CloudResourceRef<'a> {
    pub(crate) fn from_validated_legacy_parts(
        partition: Partition,
        scope: &'a str,
        location: &'a str,
        kind: &'a str,
        id: &'a str,
    ) -> Self {
        Self {
            provider: CloudProvider::Aws,
            partition,
            scope,
            location,
            kind,
            id,
        }
    }

    pub(crate) fn from_legacy_parts(
        partition: Partition,
        scope: &'a str,
        location: &'a str,
        kind: &'a str,
        id: &'a str,
    ) -> Result<Self, CloudKeyError> {
        if !decision::aws_scope_valid(scope) {
            return Err(CloudKeyError::Scope);
        }
        if !decision::aws_partition_region_valid(partition.as_str(), location) {
            return Err(CloudKeyError::Location);
        }
        if !decision::aws_kind_valid(kind) {
            return Err(CloudKeyError::Kind);
        }
        if !decision::id_valid(id) {
            return Err(CloudKeyError::Id);
        }
        Ok(Self::from_validated_legacy_parts(
            partition, scope, location, kind, id,
        ))
    }
}

impl fmt::Display for CloudKeyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingProvider => formatter.write_str("MissingProvider"),
            Self::UnknownProvider => formatter.write_str("UnknownProvider"),
            Self::Scope => formatter.write_str("Scope"),
            Self::Location => formatter.write_str("Location"),
            Self::Kind => formatter.write_str("Kind"),
            Self::Id => formatter.write_str("Id"),
            Self::TokenEmpty => formatter.write_str("TokenEmpty"),
            Self::TokenCycle => formatter.write_str("TokenCycle"),
            Self::TokenTooLong => formatter.write_str("TokenTooLong"),
            Self::ScopeMismatch => formatter.write_str("ScopeMismatch"),
            Self::RowShape => formatter.write_str("RowShape"),
        }
    }
}

impl std::error::Error for CloudKeyError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CloudResourceKey(CloudResourceKeyKind);

impl PartialOrd for CloudResourceKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for CloudResourceKey {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.cmp(&other.0)
    }
}

impl Hash for CloudResourceKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum CloudResourceKeyKind {
    Aws(ResourceKey),
    AwsPartitioned {
        partition: Partition,
        key: ResourceKey,
    },
    Azure(AzureResourceKey),
    Gcp(GcpResourceKey),
}

impl PartialOrd for CloudResourceKeyKind {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for CloudResourceKeyKind {
    fn cmp(&self, other: &Self) -> Ordering {
        let rank = |key: &Self| match key {
            Self::Aws(_) => 0_u8,
            Self::AwsPartitioned { .. } => 1,
            Self::Azure(_) => 2,
            Self::Gcp(_) => 3,
        };
        match rank(self).cmp(&rank(other)) {
            Ordering::Equal => match (self, other) {
                (Self::Aws(left), Self::Aws(right)) => left.cmp(right),
                (
                    Self::AwsPartitioned {
                        partition: left_partition,
                        key: left,
                    },
                    Self::AwsPartitioned {
                        partition: right_partition,
                        key: right,
                    },
                ) => left_partition
                    .as_str()
                    .cmp(right_partition.as_str())
                    .then_with(|| left.cmp(right)),
                (Self::Azure(left), Self::Azure(right)) => left.cmp(right),
                (Self::Gcp(left), Self::Gcp(right)) => left.cmp(right),
                _ => Ordering::Equal,
            },
            ordering @ (Ordering::Less | Ordering::Greater) => ordering,
        }
    }
}

impl Hash for CloudResourceKeyKind {
    fn hash<H: Hasher>(&self, state: &mut H) {
        match self {
            Self::Aws(key) => {
                0_u8.hash(state);
                key.hash(state);
            }
            Self::AwsPartitioned { partition, key } => {
                1_u8.hash(state);
                partition.as_str().hash(state);
                key.hash(state);
            }
            Self::Azure(key) => {
                2_u8.hash(state);
                key.hash(state);
            }
            Self::Gcp(key) => {
                3_u8.hash(state);
                key.hash(state);
            }
        }
    }
}

impl CloudResourceKey {
    fn aws(key: ResourceKey) -> Self {
        if key.region.as_str() == "global" {
            Self(CloudResourceKeyKind::AwsPartitioned {
                partition: Partition::Aws,
                key,
            })
        } else {
            Self(CloudResourceKeyKind::Aws(key))
        }
    }

    fn aws_partitioned(partition: Partition, key: ResourceKey) -> Self {
        Self(CloudResourceKeyKind::AwsPartitioned { partition, key })
    }

    pub fn from_parts_in_partition(
        provider: Option<&str>,
        partition: Partition,
        scope: &str,
        location: &str,
        kind: &str,
        id: &str,
    ) -> Result<Self, CloudKeyError> {
        let resolved_provider = decide_provider(provider)?;
        let key = match resolved_provider {
            CloudProvider::Aws => {
                if !decision::aws_partition_region_valid(partition.as_str(), location) {
                    return Err(CloudKeyError::Location);
                }
                aws_key_in_partition(partition, scope, location, kind, id)
            }
            CloudProvider::Azure => azure_key(scope, location, kind, id),
            CloudProvider::Gcp => gcp_key(scope, location, kind, id),
        };
        admit_typed_key(resolved_provider, key)
    }
    #[must_use]
    pub fn from_legacy_aws(key: ResourceKey) -> Self {
        Self::aws(key)
    }

    #[must_use]
    pub fn partition(&self) -> Option<Partition> {
        match &self.0 {
            CloudResourceKeyKind::Aws(_)
            | CloudResourceKeyKind::Azure(_)
            | CloudResourceKeyKind::Gcp(_) => None,
            CloudResourceKeyKind::AwsPartitioned { partition, .. } => Some(*partition),
        }
    }

    pub fn from_legacy_snapshot(
        partition: Partition,
        identity: &ResourceIdentity<'_>,
    ) -> Result<Self, CloudKeyError> {
        Self::from_parts_in_partition(
            Some("aws"),
            partition,
            identity.account(),
            identity.region(),
            identity.kind(),
            identity.id(),
        )
    }

    #[must_use]
    pub fn provider(&self) -> CloudProvider {
        match &self.0 {
            CloudResourceKeyKind::Aws(_) | CloudResourceKeyKind::AwsPartitioned { .. } => {
                CloudProvider::Aws
            }
            CloudResourceKeyKind::Azure(_) => CloudProvider::Azure,
            CloudResourceKeyKind::Gcp(_) => CloudProvider::Gcp,
        }
    }

    #[must_use]
    pub fn scope(&self) -> &str {
        match &self.0 {
            CloudResourceKeyKind::Aws(key) | CloudResourceKeyKind::AwsPartitioned { key, .. } => {
                key.account.as_str()
            }
            CloudResourceKeyKind::Azure(key) => key.scope.as_str(),
            CloudResourceKeyKind::Gcp(key) => key.scope.as_str(),
        }
    }

    #[must_use]
    pub fn location(&self) -> &str {
        match &self.0 {
            CloudResourceKeyKind::Aws(key) | CloudResourceKeyKind::AwsPartitioned { key, .. } => {
                key.region.as_str()
            }
            CloudResourceKeyKind::Azure(key) => key.location.as_str(),
            CloudResourceKeyKind::Gcp(key) => key.location.as_str(),
        }
    }

    #[must_use]
    pub fn kind(&self) -> &str {
        match &self.0 {
            CloudResourceKeyKind::Aws(key) | CloudResourceKeyKind::AwsPartitioned { key, .. } => {
                key.kind.as_str()
            }
            CloudResourceKeyKind::Azure(key) => key.kind.as_str(),
            CloudResourceKeyKind::Gcp(key) => key.kind.as_str(),
        }
    }

    #[must_use]
    pub fn id(&self) -> &str {
        match &self.0 {
            CloudResourceKeyKind::Aws(key) | CloudResourceKeyKind::AwsPartitioned { key, .. } => {
                key.id.as_str()
            }
            CloudResourceKeyKind::Azure(key) => key.id.as_str(),
            CloudResourceKeyKind::Gcp(key) => key.id.as_str(),
        }
    }

    #[must_use]
    pub fn digest(&self) -> [u8; 32] {
        match &self.0 {
            CloudResourceKeyKind::Aws(key) => *key.digest().as_bytes(),
            CloudResourceKeyKind::AwsPartitioned { partition, key } => {
                partitioned_aws_digest(*partition, *key.digest().as_bytes())
            }
            CloudResourceKeyKind::Azure(key) => digest_parts(
                CloudProvider::Azure,
                key.scope.as_str(),
                key.location.as_str(),
                key.kind.as_str(),
                key.id.as_str(),
            ),
            CloudResourceKeyKind::Gcp(key) => digest_parts(
                CloudProvider::Gcp,
                key.scope.as_str(),
                key.location.as_str(),
                key.kind.as_str(),
                key.id.as_str(),
            ),
        }
    }
}

fn partitioned_aws_digest(partition: Partition, legacy_digest: [u8; 32]) -> [u8; 32] {
    if partition == Partition::Aws {
        return legacy_digest;
    }
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"aws-inventory/cloud-partition-resource-key/v1\0");
    hasher.update(partition.as_str().as_bytes());
    hasher.update(b"\0");
    hasher.update(&legacy_digest);
    *hasher.finalize().as_bytes()
}

fn digest_parts(
    provider: CloudProvider,
    scope: &str,
    location: &str,
    kind: &str,
    id: &str,
) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"aws-inventory/cloud-resource-key/v1\0");
    for part in [provider.as_str(), scope, location, kind, id] {
        hasher.update(part.as_bytes());
        hasher.update(b"\0");
    }
    *hasher.finalize().as_bytes()
}

pub fn key_from_parts(
    provider: Option<&str>,
    scope: &str,
    location: &str,
    kind: &str,
    id: &str,
) -> Result<CloudResourceKey, CloudKeyError> {
    CloudResourceKey::from_parts_in_partition(provider, Partition::Aws, scope, location, kind, id)
}

fn admit_typed_key(
    expected: CloudProvider,
    key: Result<CloudResourceKey, CloudKeyError>,
) -> Result<CloudResourceKey, CloudKeyError> {
    let resolved_key = key?;
    decision::admit_provider_pair(expected, resolved_key.provider())?;
    Ok(resolved_key)
}

fn aws_key_in_partition(
    partition: Partition,
    scope: &str,
    location: &str,
    kind: &str,
    id: &str,
) -> Result<CloudResourceKey, CloudKeyError> {
    if !decision::aws_scope_valid(scope) {
        return Err(CloudKeyError::Scope);
    }
    if !decision::aws_location_valid(location) {
        return Err(CloudKeyError::Location);
    }
    if !decision::aws_kind_valid(kind) {
        return Err(CloudKeyError::Kind);
    }
    if !decision::id_valid(id) {
        return Err(CloudKeyError::Id);
    }
    let account = AccountId::parse(scope).map_err(|_| CloudKeyError::Scope)?;
    let region = Region::parse(location).map_err(|_| CloudKeyError::Location)?;
    let parsed_kind = Kind::parse(kind).map_err(|_| CloudKeyError::Kind)?;
    let parsed_id = ResourceId::parse(id).map_err(|_| CloudKeyError::Id)?;
    let key = ResourceKey {
        account,
        region,
        kind: parsed_kind,
        id: parsed_id,
    };
    if location == "global" {
        Ok(CloudResourceKey::aws_partitioned(partition, key))
    } else {
        Ok(CloudResourceKey::aws(key))
    }
}

fn azure_key(
    scope: &str,
    location: &str,
    kind: &str,
    id: &str,
) -> Result<CloudResourceKey, CloudKeyError> {
    if !decision::azure_scope_valid(scope) {
        return Err(CloudKeyError::Scope);
    }
    if !decision::azure_location_valid(location) {
        return Err(CloudKeyError::Location);
    }
    if !decision::azure_kind_valid(kind) {
        return Err(CloudKeyError::Kind);
    }
    if !decision::id_valid(id) {
        return Err(CloudKeyError::Id);
    }
    Ok(CloudResourceKey(CloudResourceKeyKind::Azure(
        AzureResourceKey {
            scope: CloudPart::new(scope),
            location: CloudPart::new(location),
            kind: CloudPart::new(kind),
            id: CloudPart::new(id),
        },
    )))
}

fn gcp_key(
    scope: &str,
    location: &str,
    kind: &str,
    id: &str,
) -> Result<CloudResourceKey, CloudKeyError> {
    if !decision::gcp_scope_valid(scope) {
        return Err(CloudKeyError::Scope);
    }
    if !decision::gcp_location_valid(location) {
        return Err(CloudKeyError::Location);
    }
    if !decision::gcp_kind_valid(kind) {
        return Err(CloudKeyError::Kind);
    }
    if !decision::id_valid(id) {
        return Err(CloudKeyError::Id);
    }
    Ok(CloudResourceKey(CloudResourceKeyKind::Gcp(
        GcpResourceKey {
            scope: CloudPart::new(scope),
            location: CloudPart::new(location),
            kind: CloudPart::new(kind),
            id: CloudPart::new(id),
        },
    )))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CloudResourceParts<'a> {
    pub provider: Option<&'a str>,
    pub partition: Partition,
    pub scope: &'a str,
    pub location: &'a str,
    pub kind: &'a str,
    pub id: &'a str,
}

#[derive(Debug, PartialEq, Eq)]
pub struct CloudIndexInsertError<V> {
    error: CloudKeyError,
    value: V,
}

impl<V> CloudIndexInsertError<V> {
    pub fn error(&self) -> CloudKeyError {
        self.error
    }

    pub fn into_parts(self) -> (CloudKeyError, V) {
        (self.error, self.value)
    }
}

pub struct CloudResourceIndex<V> {
    entries: BTreeMap<CloudResourceKey, V>,
}

impl<V> Default for CloudResourceIndex<V> {
    fn default() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }
}

impl<V> CloudResourceIndex<V> {
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    #[must_use]
    pub fn get(&self, key: &CloudResourceKey) -> Option<&V> {
        self.entries.get(key)
    }
    pub fn get_parts(
        &self,
        provider: Option<&str>,
        partition: Partition,
        scope: &str,
        location: &str,
        kind: &str,
        id: &str,
    ) -> Result<Option<&V>, CloudKeyError> {
        let key = CloudResourceKey::from_parts_in_partition(
            provider, partition, scope, location, kind, id,
        )?;
        Ok(self.entries.get(&key))
    }

    pub fn insert(&mut self, key: CloudResourceKey, value: V) -> Option<V> {
        self.entries.insert(key, value)
    }

    pub fn insert_parts(
        &mut self,
        parts: CloudResourceParts<'_>,
        value: V,
    ) -> Result<Option<V>, CloudIndexInsertError<V>> {
        let key = match CloudResourceKey::from_parts_in_partition(
            parts.provider,
            parts.partition,
            parts.scope,
            parts.location,
            parts.kind,
            parts.id,
        ) {
            Ok(key) => key,
            Err(error) => return Err(CloudIndexInsertError { error, value }),
        };
        Ok(self.entries.insert(key, value))
    }

    pub fn insert_legacy_aws(&mut self, key: ResourceKey, value: V) -> Option<V> {
        self.insert(CloudResourceKey::from_legacy_aws(key), value)
    }

    pub fn insert_legacy_snapshot(
        &mut self,
        partition: Partition,
        identity: &ResourceIdentity<'_>,
        value: V,
    ) -> Result<Option<V>, CloudKeyError> {
        let key = CloudResourceKey::from_legacy_snapshot(partition, identity)?;
        Ok(self.insert(key, value))
    }

    pub fn get_legacy_snapshot(
        &self,
        partition: Partition,
        identity: &ResourceIdentity<'_>,
    ) -> Result<Option<&V>, CloudKeyError> {
        let key = CloudResourceKey::from_legacy_snapshot(partition, identity)?;
        Ok(self.get(&key))
    }
}

#[cfg(test)]
#[path = "m01/tests.rs"]
mod tests;
