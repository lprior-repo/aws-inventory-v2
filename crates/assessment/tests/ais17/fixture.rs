use inventory_assessment::snapshot::s04::{TagCodecError, TagHistory, TagPair};
use inventory_core::inventory::{
    AccountId, Kind, Region, ResourceId, ResourceKey, TagCoverage, TagSource,
};

pub type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

pub fn resource() -> TestResult<ResourceKey> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("aws::ec2::instance")?,
        id: ResourceId::parse("i-0abc123")?,
    })
}

pub fn history<'tags>(
    resource: &ResourceKey,
    coverage: TagCoverage,
    source: TagSource,
    observed_at_ms: i64,
    last_complete_at_ms: Option<i64>,
    tags: &'tags [(&'tags str, &'tags str)],
) -> Result<TagHistory<'tags>, TagCodecError> {
    TagHistory::new(
        resource.clone(),
        coverage,
        source,
        observed_at_ms,
        last_complete_at_ms,
        tags.iter()
            .map(|&(key, value)| TagPair { key, value })
            .collect(),
    )
}
