use super::{InventoryError, ResourceId, ResourceKey};

pub const MAX_RESOURCE_TAGS: usize = 100;
pub const MAX_TAG_KEY_CHARS: usize = 128;
pub const MAX_TAG_VALUE_CHARS: usize = 256;

const _: () = assert!(MAX_RESOURCE_TAGS > 0);
const _: () = assert!(MAX_TAG_KEY_CHARS > 0);
const _: () = assert!(MAX_TAG_KEY_CHARS <= MAX_TAG_VALUE_CHARS);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Tag {
    key: String,
    value: String,
}

impl Tag {
    pub fn new(key: impl Into<String>, value: impl Into<String>) -> Result<Self, InventoryError> {
        let inner_key: String = key.into();
        check_key(&inner_key)?;
        let inner_value: String = value.into();
        if inner_value.chars().count() > MAX_TAG_VALUE_CHARS || inner_value.contains('\0') {
            return Err(InventoryError::TagValue);
        }
        Ok(Self {
            key: inner_key,
            value: inner_value,
        })
    }
}

pub fn check_key(key: &str) -> Result<(), InventoryError> {
    if key.is_empty()
        || key.chars().count() > MAX_TAG_KEY_CHARS
        || key.chars().any(char::is_control)
    {
        return Err(InventoryError::TagKey);
    }
    Ok(())
}

impl Tag {
    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }

    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TagCoverage {
    Complete,
    Partial,
    Failed,
    Unobserved,
}

impl TagCoverage {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Complete => "complete",
            Self::Partial => "partial",
            Self::Failed => "failed",
            Self::Unobserved => "unobserved",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TagSource {
    Inline,
    Dedicated,
}

impl TagSource {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Inline => "inline",
            Self::Dedicated => "dedicated",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagObservation {
    resource: ResourceKey,
    coverage: TagCoverage,
    tags: Vec<Tag>,
    source: TagSource,
    observed_at_ms: Option<i64>,
    observed_sweep: Option<ResourceId>,
}

impl TagObservation {
    pub fn new(
        resource: ResourceKey,
        coverage: TagCoverage,
        tags: Vec<Tag>,
    ) -> Result<Self, InventoryError> {
        Self::with_source(resource, coverage, tags, TagSource::Inline)
    }

    pub fn dedicated(
        resource: ResourceKey,
        coverage: TagCoverage,
        tags: Vec<Tag>,
    ) -> Result<Self, InventoryError> {
        Self::with_source(resource, coverage, tags, TagSource::Dedicated)
    }

    fn with_source(
        resource: ResourceKey,
        coverage: TagCoverage,
        mut tags: Vec<Tag>,
        source: TagSource,
    ) -> Result<Self, InventoryError> {
        if tags.len() > MAX_RESOURCE_TAGS {
            return Err(InventoryError::TagCount);
        }
        tags.sort_unstable_by(|left, right| left.key.cmp(&right.key));
        if tags.windows(2).any(|pair| match pair {
            [left, right] => left.key == right.key,
            _ => false,
        }) {
            return Err(InventoryError::DuplicateTag);
        }
        Ok(Self {
            resource,
            coverage,
            tags,
            source,
            observed_at_ms: None,
            observed_sweep: None,
        })
    }

    #[must_use]
    pub const fn resource(&self) -> &ResourceKey {
        &self.resource
    }

    #[must_use]
    pub const fn coverage(&self) -> TagCoverage {
        self.coverage
    }

    #[must_use]
    pub const fn source(&self) -> TagSource {
        self.source
    }

    #[must_use]
    pub fn tags(&self) -> &[Tag] {
        &self.tags
    }

    pub fn with_observed_at_ms(mut self, observed_at_ms: i64) -> Result<Self, InventoryError> {
        if observed_at_ms < 0 {
            return Err(InventoryError::Time);
        }
        self.observed_at_ms = Some(observed_at_ms);
        Ok(self)
    }

    #[must_use]
    pub const fn observed_at_ms(&self) -> Option<i64> {
        self.observed_at_ms
    }

    #[must_use]
    pub fn with_observed_sweep(mut self, sweep: ResourceId) -> Self {
        self.observed_sweep = Some(sweep);
        self
    }

    #[must_use]
    pub const fn observed_sweep(&self) -> Option<&ResourceId> {
        self.observed_sweep.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key() -> Result<ResourceKey, InventoryError> {
        Ok(ResourceKey {
            account: super::super::AccountId::parse("123456789012")?,
            region: super::super::Region::parse("us-east-1")?,
            kind: super::super::Kind::parse("AWS::Example::Instance")?,
            id: super::super::ResourceId::parse("i-123")?,
        })
    }

    #[test]
    fn observed_event_time_is_validated_and_survives_cloning() -> Result<(), InventoryError> {
        let observation = TagObservation::new(key()?, TagCoverage::Complete, Vec::new())?;
        assert_eq!(observation.observed_at_ms(), None);
        assert!(matches!(
            observation.clone().with_observed_at_ms(-1),
            Err(InventoryError::Time)
        ));
        let observed = observation.with_observed_at_ms(99)?;
        assert_eq!(observed.observed_at_ms(), Some(99));
        assert_eq!(observed.clone().observed_at_ms(), Some(99));
        Ok(())
    }
}
