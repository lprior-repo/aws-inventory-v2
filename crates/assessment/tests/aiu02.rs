#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::ownership::u01::{
    ConfiguredStrategy, OwnershipPolicy, OwnershipStrategy,
};
use inventory_assessment::ownership::u02::{
    ConflictReason, DirectError, DirectOverride, DirectOwnerQuery, OwnerId, OwnerResolution,
    SourceRef, TagCandidateProvenance, TagKey, TagObservationRef, UnknownReason,
    resolve_direct_owner,
};
use inventory_core::inventory::{
    AccountId, Kind, Region, ResourceId, ResourceKey, Tag, TagCoverage, TagObservation, TagSource,
};

fn policy() -> Result<OwnershipPolicy, Box<dyn std::error::Error>> {
    let strategies = [
        "ExplicitOverride",
        "Directory",
        "Iac",
        "Tags",
        "Stack",
        "Application",
        "DedicatedAccount",
        "OptInNaming",
    ];
    let configured: Vec<_> = strategies
        .iter()
        .enumerate()
        .map(|(rank, strategy)| {
            Ok(ConfiguredStrategy {
                strategy: (*strategy).to_owned(),
                priority: u8::try_from(rank)?,
            })
        })
        .collect::<Result<_, Box<dyn std::error::Error>>>()?;
    Ok(OwnershipPolicy::parse(&configured, "team")?)
}

fn resource(id: &str) -> Result<ResourceKey, Box<dyn std::error::Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("111122223333")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("aws::ec2::instance")?,
        id: ResourceId::parse(id)?,
    })
}

fn tag(key: &str, value: &str) -> Result<Tag, Box<dyn std::error::Error>> {
    Ok(Tag::new(key, value)?)
}

fn query<'a>(
    resource: &'a ResourceKey,
    keys: &[&str],
    observation: Option<&'a TagObservation>,
    explicit_override: Option<DirectOverride>,
) -> Result<DirectOwnerQuery<'a>, Box<dyn std::error::Error>> {
    Ok(DirectOwnerQuery {
        resource,
        configured_owner_tag_keys: keys
            .iter()
            .map(|key| TagKey::parse(key))
            .collect::<Result<Vec<_>, _>>()?
            .into_boxed_slice(),
        explicit_override,
        tag_observation: observation.map(TagObservationRef::from),
    })
}

fn override_for(owner: &str, source: &str) -> Result<DirectOverride, Box<dyn std::error::Error>> {
    Ok(DirectOverride {
        owner: OwnerId::parse(owner)?,
        source_ref: SourceRef::parse(source)?,
        priority: inventory_assessment::ownership::u01::StrategyPriority::new(0)?,
    })
}

#[test]
fn override_beats_tag_and_retains_tag_provenance() -> Result<(), Box<dyn std::error::Error>> {
    let key = resource("i-1")?;
    let observation = TagObservation::dedicated(
        key.clone(),
        TagCoverage::Complete,
        vec![tag("owner", "Team-Green")?],
    )?;
    let outcome = resolve_direct_owner(
        &query(
            &key,
            &["owner"],
            Some(&observation),
            Some(override_for("Team-Blue", "override:change-17")?),
        )?,
        &policy()?,
    )?;
    let OwnerResolution::Owner {
        selected,
        conflicts,
        coverage,
        source,
    } = outcome
    else {
        return Err("override did not resolve to an owner".into());
    };
    assert_eq!(selected.owner.as_str(), "Team-Blue");
    assert_eq!(selected.strategy, OwnershipStrategy::ExplicitOverride);
    assert_eq!(conflicts.len(), 1);
    assert_eq!(
        conflicts
            .first()
            .map(|conflict| conflict.lower_candidates.len()),
        Some(1)
    );
    assert_eq!(coverage, TagCoverage::Complete);
    assert_eq!(source, Some(TagSource::Dedicated));
    assert_eq!(
        selected.provenance.source_ref.as_str(),
        "override:change-17"
    );
    let lower = conflicts
        .first()
        .and_then(|conflict| conflict.lower_candidates.first())
        .ok_or("lower-precedence tag candidate was not retained")?;
    assert_eq!(lower.owner.as_str(), "Team-Green");
    let provenance = lower.provenance.tag.as_ref();
    assert!(matches!(
        provenance,
        Some(TagCandidateProvenance {
            original_case_key,
            original_case_value,
            source: TagSource::Dedicated,
            ..
        }) if original_case_key == "owner" && original_case_value == "Team-Green"
    ));
    Ok(())
}

#[test]
fn failed_tags_after_valid_result_return_unknown_without_stale_owner()
-> Result<(), Box<dyn std::error::Error>> {
    let key = resource("i-1")?;
    let accepted = TagObservation::dedicated(
        key.clone(),
        TagCoverage::Complete,
        vec![tag("owner", "Team-Blue")?],
    )?;
    let failed = TagObservation::dedicated(key.clone(), TagCoverage::Failed, Vec::new())?;
    let policy = policy()?;

    let valid = resolve_direct_owner(&query(&key, &["owner"], Some(&accepted), None)?, &policy)?;
    let OwnerResolution::Owner { selected, .. } = valid else {
        return Err("complete accepted tags did not select an owner".into());
    };
    assert_eq!(selected.owner.as_str(), "Team-Blue");

    let adverse = resolve_direct_owner(&query(&key, &["owner"], Some(&failed), None)?, &policy)?;
    assert!(matches!(
        adverse,
        OwnerResolution::Unknown {
            reason: UnknownReason::TagReadFailed,
            coverage: TagCoverage::Failed,
            ..
        }
    ));
    let explicit = resolve_direct_owner(
        &query(
            &key,
            &["owner"],
            Some(&failed),
            Some(override_for("Team-Blue", "override:change-18")?),
        )?,
        &policy,
    )?;
    assert!(matches!(
        explicit,
        OwnerResolution::Owner {
            selected: next_selected,
            coverage: TagCoverage::Failed,
            ..
        } if next_selected.owner.as_str() == "Team-Blue"
            && next_selected.strategy == OwnershipStrategy::ExplicitOverride
    ));

    let recovered = TagObservation::dedicated(
        key.clone(),
        TagCoverage::Complete,
        vec![tag("owner", "Team-Green")?],
    )?;
    let recovered_result =
        resolve_direct_owner(&query(&key, &["owner"], Some(&recovered), None)?, &policy)?;
    let OwnerResolution::Owner {
        selected: next_selected,
        ..
    } = recovered_result
    else {
        return Err("recovered complete tags did not select a new owner".into());
    };
    assert_eq!(next_selected.owner.as_str(), "Team-Green");
    Ok(())
}

#[test]
fn case_variants_do_not_match_and_ambiguous_tags_conflict() -> Result<(), Box<dyn std::error::Error>>
{
    let key = resource("I-1")?;
    let lower_key = resource("i-1")?;
    let observation = TagObservation::dedicated(
        lower_key.clone(),
        TagCoverage::Complete,
        vec![tag("owner", "Team-Green")?],
    )?;
    let missing = resolve_direct_owner(
        &query(&key, &["owner"], Some(&observation), None)?,
        &policy()?,
    )?;
    assert!(matches!(
        missing,
        OwnerResolution::Unknown {
            reason: UnknownReason::MissingResourceObservation,
            ..
        }
    ));

    let case_observation = TagObservation::dedicated(
        lower_key.clone(),
        TagCoverage::Complete,
        vec![tag("owner", "Team-Green")?],
    )?;
    let no_case_match = resolve_direct_owner(
        &query(&lower_key, &["Owner"], Some(&case_observation), None)?,
        &policy()?,
    )?;
    assert!(matches!(
        no_case_match,
        OwnerResolution::Unowned {
            coverage: TagCoverage::Complete,
            ..
        }
    ));

    let conflicting = TagObservation::dedicated(
        lower_key.clone(),
        TagCoverage::Complete,
        vec![tag("owner", "Team-Blue")?, tag("team", "Team-Green")?],
    )?;
    let result = resolve_direct_owner(
        &query(&lower_key, &["owner", "team"], Some(&conflicting), None)?,
        &policy()?,
    )?;
    assert!(
        matches!(result, OwnerResolution::Conflicting { candidates, reason: ConflictReason::EqualPriorityConflict, coverage: TagCoverage::Complete, source: Some(TagSource::Dedicated) } if candidates.len() == 2 && candidates.iter().any(|candidate| candidate.owner.as_str() == "Team-Blue") && candidates.iter().any(|candidate| candidate.owner.as_str() == "Team-Green"))
    );
    Ok(())
}

#[test]
fn partial_and_unobserved_tag_reads_are_unknown() -> Result<(), Box<dyn std::error::Error>> {
    let key = resource("i-1")?;
    let cases = [
        (TagCoverage::Partial, UnknownReason::TagReadPartial),
        (TagCoverage::Unobserved, UnknownReason::TagReadUnobserved),
    ];
    for (coverage, expected) in cases {
        let observation = TagObservation::dedicated(key.clone(), coverage, Vec::new())?;
        let outcome = resolve_direct_owner(
            &query(&key, &["owner"], Some(&observation), None)?,
            &policy()?,
        )?;
        assert!(
            matches!(outcome, OwnerResolution::Unknown { reason, coverage: actual, .. } if reason == expected && actual == coverage)
        );
    }
    Ok(())
}

#[test]
fn duplicate_configured_owner_keys_are_invalid() -> Result<(), Box<dyn std::error::Error>> {
    let key = resource("i-duplicate-config")?;
    let error = resolve_direct_owner(&query(&key, &["owner", "owner"], None, None)?, &policy()?)
        .err()
        .ok_or("duplicate owner keys unexpectedly accepted")?;
    assert!(matches!(error, DirectError::DuplicateTagKey));
    Ok(())
}
