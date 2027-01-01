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

use inventory_assessment::snapshot::s16::{
    FacetGrant, MAX_AUTHORIZED_PATHS, MAX_FACETS, MAX_MERGE_EXCLUSIONS, MAX_SOURCE_KEY_BYTES,
    MergeError, RecordFacet, merge_facets,
};
use inventory_core::{
    inventory::{AccountId, Kind, Observation, Region, ResourceId, ResourceKey},
    record::{Exclusions, FieldId, Key, MapKeyExclusion, Record, Value, ValueRef},
};
use proptest::prelude::*;
use std::collections::BTreeMap;

fn resource() -> Result<ResourceKey, Box<dyn std::error::Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-west-2")?,
        kind: Kind::parse("AWS::EC2::Instance")?,
        id: ResourceId::parse("i-0123456789abcdef0")?,
    })
}

fn id(value: u32) -> Result<FieldId, Box<dyn std::error::Error>> {
    Ok(FieldId::new(value)?)
}

fn observation(
    key: &ResourceKey,
    fields: BTreeMap<Key, Value>,
    precedence: u16,
) -> Result<Observation, Box<dyn std::error::Error>> {
    Ok(Observation::new(
        key.clone(),
        Record::encode(&Value::Map(fields))?,
        &Exclusions::none(),
        None,
    )?
    .with_facet_precedence(precedence))
}

fn nested(entries: impl IntoIterator<Item = (&'static str, Value)>) -> Value {
    Value::Map(
        entries
            .into_iter()
            .map(|(key, value)| (Key::Name(key.to_owned()), value))
            .collect(),
    )
}

fn get_text(
    record: &Record,
    field: FieldId,
    name: &str,
) -> Result<Option<String>, Box<dyn std::error::Error>> {
    let value = record.root().get_field(field)?;
    let Some(ValueRef::Map(map)) = value else {
        return Ok(None);
    };
    match map.get_name(name)? {
        Some(ValueRef::Text(text_value)) => Ok(Some(text_value.to_owned())),
        _ => Ok(None),
    }
}

#[test]
fn late_detail_enriches_list_independent_of_delivery_order()
-> Result<(), Box<dyn std::error::Error>> {
    let key = resource()?;
    let list = observation(
        &key,
        BTreeMap::from([(
            Key::Field(id(1)?),
            nested([
                ("name", Value::Text("worker".to_owned())),
                ("state", Value::Text("listed".to_owned())),
            ]),
        )]),
        2,
    )?;
    let detail = observation(
        &key,
        BTreeMap::from([(
            Key::Field(id(1)?),
            nested([
                ("image", Value::Text("ami-0123456789abcdef0".to_owned())),
                ("state", Value::Text("running".to_owned())),
            ]),
        )]),
        8,
    )?;
    let list_authority = [1; 32];
    let detail_authority = [2; 32];
    let list_grant = FacetGrant::new(
        &list,
        b"ec2:list-instances",
        list_authority,
        vec![vec![Key::Field(id(1)?)]],
    )?;
    let detail_grant = FacetGrant::new(
        &detail,
        b"ec2:describe-instances",
        detail_authority,
        vec![vec![Key::Field(id(1)?)]],
    )?;
    let list_facet = RecordFacet::new(
        &list,
        b"ec2:list-instances",
        Some(&list_authority),
        &list_grant,
    );
    let detail_facet = RecordFacet::new(
        &detail,
        b"ec2:describe-instances",
        Some(&detail_authority),
        &detail_grant,
    );

    let forward = merge_facets(&[list_facet, detail_facet])?;
    let reverse = merge_facets(&[detail_facet, list_facet])?;
    let merged = forward.observation().record();
    assert_eq!(merged, reverse.observation().record());
    assert_eq!(
        forward.observation().content_hash(),
        reverse.observation().content_hash()
    );
    assert_eq!(get_text(merged, id(1)?, "name")?, Some("worker".to_owned()));
    assert_eq!(
        get_text(merged, id(1)?, "image")?,
        Some("ami-0123456789abcdef0".to_owned())
    );
    assert_eq!(
        get_text(merged, id(1)?, "state")?,
        Some("running".to_owned())
    );
    assert_eq!(forward.provenance().len(), 2);
    Ok(())
}

#[test]
fn replaying_the_same_accepted_record_is_idempotent() -> Result<(), Box<dyn std::error::Error>> {
    let key = resource()?;
    let observation = observation(
        &key,
        BTreeMap::from([(
            Key::Field(id(1)?),
            nested([("state", Value::Text("running".to_owned()))]),
        )]),
        7,
    )?;
    let authority = [7; 32];
    let grant = FacetGrant::new(
        &observation,
        b"ec2:describe-instances",
        authority,
        vec![vec![Key::Field(id(1)?)]],
    )?;
    let facet = RecordFacet::new(
        &observation,
        b"ec2:describe-instances",
        Some(&authority),
        &grant,
    );

    let once = merge_facets(&[facet])?;
    let repeated = merge_facets(&[facet, facet])?;
    assert_eq!(once.observation().record(), repeated.observation().record());
    assert_eq!(
        once.observation().content_hash(),
        repeated.observation().content_hash()
    );
    assert_eq!(repeated.provenance().len(), 1);
    assert_eq!(
        get_text(repeated.observation().record(), id(1)?, "state")?,
        Some("running".to_owned()),
    );
    Ok(())
}

#[test]
fn partial_same_source_update_preserves_omitted_name_but_complete_replacement_clears_it()
-> Result<(), Box<dyn std::error::Error>> {
    let key = resource()?;
    let source = b"ec2:describe-instances";
    let authority = [24; 32];
    let named = Observation::new(
        key.clone(),
        Record::encode(&Value::Map(BTreeMap::from([(
            Key::Field(id(1)?),
            nested([("state", Value::Text("running".to_owned()))]),
        )])))?,
        &Exclusions::none(),
        Some("worker".into()),
    )?
    .with_facet_precedence(1);
    let partial = observation(
        &key,
        BTreeMap::from([(
            Key::Field(id(1)?),
            nested([("state", Value::Text("stopped".to_owned()))]),
        )]),
        2,
    )?;
    let complete = observation(&key, BTreeMap::new(), 3)?;
    let path = vec![Key::Field(id(1)?)];
    let named_grant = FacetGrant::new(&named, source, authority, vec![path.clone()])?;
    let partial_grant = FacetGrant::new(&partial, source, authority, vec![path.clone()])?;
    let complete_grant = FacetGrant::new_complete(&complete, source, authority, vec![path])?;
    let named_facet = RecordFacet::new(&named, source, Some(&authority), &named_grant);
    let partial_facet = RecordFacet::new(&partial, source, Some(&authority), &partial_grant);
    let complete_facet = RecordFacet::new(&complete, source, Some(&authority), &complete_grant);

    let partially_updated = merge_facets(&[named_facet, partial_facet])?;
    assert_eq!(partially_updated.observation().name(), Some("worker"));
    assert_eq!(
        get_text(partially_updated.observation().record(), id(1)?, "state")?,
        Some("stopped".to_owned()),
    );

    let completely_replaced = merge_facets(&[named_facet, complete_facet])?;
    assert_eq!(completely_replaced.observation().name(), None);
    assert_eq!(
        get_text(completely_replaced.observation().record(), id(1)?, "state")?,
        None,
    );
    Ok(())
}

#[test]
fn partial_same_source_update_preserves_omitted_map_key_exclusion()
-> Result<(), Box<dyn std::error::Error>> {
    let key = resource()?;
    let source = b"ec2:describe-instances";
    let authority = [27; 32];
    let previous_exclusions =
        Exclusions::none().with_map_keys(vec![MapKeyExclusion::new(vec![id(1)?], "state")?])?;
    let previous = Observation::new(
        key.clone(),
        Record::encode(&Value::Map(BTreeMap::from([(
            Key::Field(id(1)?),
            nested([
                ("state", Value::Text("excluded".to_owned())),
                ("image", Value::Text("ami-old".to_owned())),
            ]),
        )])))?,
        &previous_exclusions,
        None,
    )?
    .with_facet_precedence(1);
    let partial_exclusions =
        Exclusions::none().with_map_keys(vec![MapKeyExclusion::new(vec![id(1)?], "image")?])?;
    let partial = Observation::new(
        key.clone(),
        Record::encode(&Value::Map(BTreeMap::from([(
            Key::Field(id(1)?),
            nested([("image", Value::Text("ami-new".to_owned()))]),
        )])))?,
        &partial_exclusions,
        None,
    )?
    .with_facet_precedence(2);
    let previous_grant =
        FacetGrant::new(&previous, source, authority, vec![vec![Key::Field(id(1)?)]])?;
    let partial_grant = FacetGrant::new(
        &partial,
        source,
        authority,
        vec![vec![Key::Field(id(1)?), Key::Name("image".to_owned())]],
    )?;
    let previous_facet = RecordFacet::new(&previous, source, Some(&authority), &previous_grant);
    let partial_facet = RecordFacet::new(&partial, source, Some(&authority), &partial_grant);
    let expected_record = Record::encode(&Value::Map(BTreeMap::from([(
        Key::Field(id(1)?),
        nested([
            ("state", Value::Text("excluded".to_owned())),
            ("image", Value::Text("ami-new".to_owned())),
        ]),
    )])))?;
    let expected_exclusions = Exclusions::none().with_map_keys(vec![
        MapKeyExclusion::new(vec![id(1)?], "image")?,
        MapKeyExclusion::new(vec![id(1)?], "state")?,
    ])?;
    let expected_hash = expected_record.content_hash(&expected_exclusions)?;

    let forward = merge_facets(&[previous_facet, partial_facet])?;
    let reverse = merge_facets(&[partial_facet, previous_facet])?;
    for merged in [&forward, &reverse] {
        assert_eq!(merged.observation().record(), &expected_record);
        assert_eq!(
            merged.observation().hash_exclusions().map_keys(),
            expected_exclusions.map_keys(),
        );
        assert_eq!(merged.observation().content_hash(), expected_hash);
    }
    Ok(())
}

#[test]
fn partial_same_source_map_update_preserves_excluded_nested_sibling_hashes()
-> Result<(), Box<dyn std::error::Error>> {
    let key = resource()?;
    let source = b"ec2:describe-instances";
    let authority = [28; 32];
    let previous_exclusions =
        Exclusions::none().with_map_keys(vec![MapKeyExclusion::new(vec![id(1)?], "state")?])?;
    let previous = Observation::new(
        key.clone(),
        Record::encode(&Value::Map(BTreeMap::from([(
            Key::Field(id(1)?),
            nested([
                (
                    "state",
                    nested([
                        ("message", Value::Text("unverified".to_owned())),
                        ("status", Value::Text("old".to_owned())),
                    ]),
                ),
                ("image", Value::Text("ami-old".to_owned())),
            ]),
        )])))?,
        &previous_exclusions,
        None,
    )?
    .with_facet_precedence(1);
    let partial = observation(
        &key,
        BTreeMap::from([(
            Key::Field(id(1)?),
            nested([(
                "state",
                nested([("status", Value::Text("running".to_owned()))]),
            )]),
        )]),
        2,
    )?;
    let previous_grant =
        FacetGrant::new(&previous, source, authority, vec![vec![Key::Field(id(1)?)]])?;
    let partial_grant =
        FacetGrant::new(&partial, source, authority, vec![vec![Key::Field(id(1)?)]])?;
    let previous_facet = RecordFacet::new(&previous, source, Some(&authority), &previous_grant);
    let partial_facet = RecordFacet::new(&partial, source, Some(&authority), &partial_grant);
    let expected_record = Record::encode(&Value::Map(BTreeMap::from([(
        Key::Field(id(1)?),
        nested([
            (
                "state",
                nested([
                    ("message", Value::Text("unverified".to_owned())),
                    ("status", Value::Text("running".to_owned())),
                ]),
            ),
            ("image", Value::Text("ami-old".to_owned())),
        ]),
    )])))?;
    let expected_exclusions =
        Exclusions::none().with_map_keys(vec![MapKeyExclusion::new(vec![id(1)?], "state")?])?;
    let expected_hash = expected_record.content_hash(&expected_exclusions)?;
    let forward = merge_facets(&[previous_facet, partial_facet])?;
    let reverse = merge_facets(&[partial_facet, previous_facet])?;
    for merged in [&forward, &reverse] {
        assert_eq!(merged.observation().record(), &expected_record);
        assert_eq!(
            merged.observation().hash_exclusions().map_keys(),
            expected_exclusions.map_keys(),
        );
        assert_eq!(merged.observation().content_hash(), expected_hash);
    }
    assert_ne!(
        expected_hash,
        expected_record.content_hash(&Exclusions::none())?
    );
    Ok(())
}

#[test]
fn partial_same_source_map_field_preserves_exclusion_over_omitted_nested_siblings()
-> Result<(), Box<dyn std::error::Error>> {
    let key = resource()?;
    let source = b"ec2:describe-instances";
    let authority = [29; 32];
    let previous_exclusions = Exclusions::new([vec![id(1)?]])?;
    let previous = Observation::new(
        key.clone(),
        Record::encode(&Value::Map(BTreeMap::from([(
            Key::Field(id(1)?),
            nested([
                (
                    "state",
                    nested([
                        ("message", Value::Text("unverified".to_owned())),
                        ("status", Value::Text("old".to_owned())),
                    ]),
                ),
                ("image", Value::Text("ami-old".to_owned())),
            ]),
        )])))?,
        &previous_exclusions,
        None,
    )?
    .with_facet_precedence(1);
    let partial = observation(
        &key,
        BTreeMap::from([(
            Key::Field(id(1)?),
            nested([(
                "state",
                nested([("status", Value::Text("running".to_owned()))]),
            )]),
        )]),
        2,
    )?;
    let previous_grant =
        FacetGrant::new(&previous, source, authority, vec![vec![Key::Field(id(1)?)]])?;
    let partial_grant =
        FacetGrant::new(&partial, source, authority, vec![vec![Key::Field(id(1)?)]])?;
    let previous_facet = RecordFacet::new(&previous, source, Some(&authority), &previous_grant);
    let partial_facet = RecordFacet::new(&partial, source, Some(&authority), &partial_grant);
    let expected_record = Record::encode(&Value::Map(BTreeMap::from([(
        Key::Field(id(1)?),
        nested([
            (
                "state",
                nested([
                    ("message", Value::Text("unverified".to_owned())),
                    ("status", Value::Text("running".to_owned())),
                ]),
            ),
            ("image", Value::Text("ami-old".to_owned())),
        ]),
    )])))?;
    let expected_exclusions = Exclusions::new([vec![id(1)?]])?;
    let expected_hash = expected_record.content_hash(&expected_exclusions)?;
    let forward = merge_facets(&[previous_facet, partial_facet])?;
    let reverse = merge_facets(&[partial_facet, previous_facet])?;
    for merged in [&forward, &reverse] {
        assert_eq!(merged.observation().record(), &expected_record);
        assert_eq!(
            merged.observation().hash_exclusions().paths(),
            expected_exclusions.paths(),
        );
        assert_eq!(merged.observation().content_hash(), expected_hash);
    }
    assert_ne!(
        expected_hash,
        expected_record.content_hash(&Exclusions::none())?
    );
    Ok(())
}

#[test]
fn same_source_replacement_replaces_stale_hash_exclusions() -> Result<(), Box<dyn std::error::Error>>
{
    let key = resource()?;
    let masked_exclusion = Exclusions::new([vec![id(1)?]])?
        .with_map_keys(vec![MapKeyExclusion::new(vec![id(1)?], "state")?])?;
    let previous = Observation::new(
        key.clone(),
        Record::encode(&Value::Map(BTreeMap::from([(
            Key::Field(id(1)?),
            nested([("state", Value::Text("running".to_owned()))]),
        )])))?,
        &masked_exclusion,
        None,
    )?;
    let replacement = observation(
        &key,
        BTreeMap::from([(
            Key::Field(id(1)?),
            nested([("state", Value::Text("stopped".to_owned()))]),
        )]),
        2,
    )?;
    let authority = [23; 32];
    let source = b"ec2:describe-instances";
    let previous_grant =
        FacetGrant::new(&previous, source, authority, vec![vec![Key::Field(id(1)?)]])?;
    let replacement_grant = FacetGrant::new_complete(
        &replacement,
        source,
        authority,
        vec![vec![Key::Field(id(1)?)]],
    )?;
    let previous_facet = RecordFacet::new(&previous, source, Some(&authority), &previous_grant);
    let replacement_facet =
        RecordFacet::new(&replacement, source, Some(&authority), &replacement_grant);

    let expected_record = Record::encode(&Value::Map(BTreeMap::from([(
        Key::Field(id(1)?),
        nested([("state", Value::Text("stopped".to_owned()))]),
    )])))?;
    let expected_hash = expected_record.content_hash(&Exclusions::none())?;
    let forward = merge_facets(&[previous_facet, replacement_facet])?;
    let reverse = merge_facets(&[replacement_facet, previous_facet])?;
    for merged in [&forward, &reverse] {
        assert_eq!(merged.observation().record(), &expected_record);
        assert!(merged.observation().hash_exclusions().paths().is_empty());
        assert!(merged.observation().hash_exclusions().map_keys().is_empty());
        assert_eq!(merged.observation().content_hash(), expected_hash);
    }
    Ok(())
}

#[test]
fn cross_source_partial_grant_replaces_only_overlapping_hash_exclusion()
-> Result<(), Box<dyn std::error::Error>> {
    let key = resource()?;
    let list_source = b"ec2:list-instances";
    let detail_source = b"ec2:describe-instances";
    let list_authority = [41; 32];
    let detail_authority = [42; 32];
    let previous_exclusions = Exclusions::none().with_map_keys(vec![
        MapKeyExclusion::new(vec![id(1)?], "image")?,
        MapKeyExclusion::new(vec![id(1)?], "state")?,
    ])?;
    let listed = Observation::new(
        key.clone(),
        Record::encode(&Value::Map(BTreeMap::from([(
            Key::Field(id(1)?),
            nested([
                ("image", Value::Text("ami-old".to_owned())),
                ("state", Value::Text("listed".to_owned())),
            ]),
        )])))?,
        &previous_exclusions,
        None,
    )?
    .with_facet_precedence(1);
    let detail = observation(
        &key,
        BTreeMap::from([(
            Key::Field(id(1)?),
            nested([("image", Value::Text("ami-new".to_owned()))]),
        )]),
        2,
    )?;
    let listed_grant = FacetGrant::new(
        &listed,
        list_source,
        list_authority,
        vec![vec![Key::Field(id(1)?)]],
    )?;
    let detail_grant = FacetGrant::new(
        &detail,
        detail_source,
        detail_authority,
        vec![vec![Key::Field(id(1)?), Key::Name("image".to_owned())]],
    )?;
    let listed_facet = RecordFacet::new(&listed, list_source, Some(&list_authority), &listed_grant);
    let detail_facet = RecordFacet::new(
        &detail,
        detail_source,
        Some(&detail_authority),
        &detail_grant,
    );
    let expected_record = Record::encode(&Value::Map(BTreeMap::from([(
        Key::Field(id(1)?),
        nested([
            ("image", Value::Text("ami-new".to_owned())),
            ("state", Value::Text("listed".to_owned())),
        ]),
    )])))?;
    let expected_exclusions =
        Exclusions::none().with_map_keys(vec![MapKeyExclusion::new(vec![id(1)?], "state")?])?;
    let expected_hash = expected_record.content_hash(&expected_exclusions)?;

    let forward = merge_facets(&[listed_facet, detail_facet])?;
    let reverse = merge_facets(&[detail_facet, listed_facet])?;
    for merged in [&forward, &reverse] {
        assert_eq!(merged.observation().record(), &expected_record);
        assert_eq!(
            merged.observation().hash_exclusions().map_keys(),
            expected_exclusions.map_keys(),
        );
        assert_eq!(merged.observation().content_hash(), expected_hash);
    }
    assert_ne!(
        expected_hash,
        expected_record.content_hash(&previous_exclusions)?,
    );
    Ok(())
}

#[test]
fn cross_source_facet_without_excluded_path_grant_preserves_hash_exclusion()
-> Result<(), Box<dyn std::error::Error>> {
    let key = resource()?;
    let list_source = b"ec2:list-instances";
    let detail_source = b"ec2:describe-instances";
    let list_authority = [43; 32];
    let detail_authority = [44; 32];
    let previous_exclusions =
        Exclusions::none().with_map_keys(vec![MapKeyExclusion::new(vec![id(1)?], "image")?])?;
    let listed = Observation::new(
        key.clone(),
        Record::encode(&Value::Map(BTreeMap::from([(
            Key::Field(id(1)?),
            nested([("image", Value::Text("ami-listed".to_owned()))]),
        )])))?,
        &previous_exclusions,
        None,
    )?
    .with_facet_precedence(1);
    let detail = observation(
        &key,
        BTreeMap::from([(
            Key::Field(id(2)?),
            nested([("status", Value::Text("available".to_owned()))]),
        )]),
        2,
    )?;
    let listed_grant = FacetGrant::new(
        &listed,
        list_source,
        list_authority,
        vec![vec![Key::Field(id(1)?)]],
    )?;
    let detail_grant = FacetGrant::new(
        &detail,
        detail_source,
        detail_authority,
        vec![vec![Key::Field(id(2)?)]],
    )?;
    let listed_facet = RecordFacet::new(&listed, list_source, Some(&list_authority), &listed_grant);
    let detail_facet = RecordFacet::new(
        &detail,
        detail_source,
        Some(&detail_authority),
        &detail_grant,
    );
    let ungranted_detail = observation(
        &key,
        BTreeMap::from([(
            Key::Field(id(1)?),
            nested([("image", Value::Text("ami-forged".to_owned()))]),
        )]),
        3,
    )?;
    let ungranted_grant = FacetGrant::new(
        &ungranted_detail,
        detail_source,
        detail_authority,
        vec![vec![Key::Field(id(2)?)]],
    )?;
    let ungranted_facet = RecordFacet::new(
        &ungranted_detail,
        detail_source,
        Some(&detail_authority),
        &ungranted_grant,
    );
    let expected_record = Record::encode(&Value::Map(BTreeMap::from([
        (
            Key::Field(id(1)?),
            nested([("image", Value::Text("ami-listed".to_owned()))]),
        ),
        (
            Key::Field(id(2)?),
            nested([("status", Value::Text("available".to_owned()))]),
        ),
    ])))?;
    let expected_hash = expected_record.content_hash(&previous_exclusions)?;

    let forward = merge_facets(&[listed_facet, detail_facet])?;
    let reverse = merge_facets(&[detail_facet, listed_facet])?;
    for merged in [&forward, &reverse] {
        assert_eq!(merged.observation().record(), &expected_record);
        assert_eq!(
            merged.observation().hash_exclusions().map_keys(),
            previous_exclusions.map_keys(),
        );
        assert_eq!(merged.observation().content_hash(), expected_hash);
    }
    assert_ne!(
        expected_hash,
        expected_record.content_hash(&Exclusions::none())?,
    );
    assert!(matches!(
        merge_facets(&[listed_facet, detail_facet, ungranted_facet]),
        Err(MergeError::Unauthorized),
    ));
    assert!(matches!(
        merge_facets(&[ungranted_facet, detail_facet, listed_facet]),
        Err(MergeError::Unauthorized),
    ));
    Ok(())
}

#[test]
fn partial_same_source_update_preserves_omitted_hash_exclusion()
-> Result<(), Box<dyn std::error::Error>> {
    let key = resource()?;
    let source = b"ec2:describe-instances";
    let authority = [25; 32];
    let previous_exclusions = Exclusions::new([vec![id(1)?]])?
        .with_map_keys(vec![MapKeyExclusion::new(vec![id(1)?], "state")?])?;
    let previous = Observation::new(
        key.clone(),
        Record::encode(&Value::Map(BTreeMap::from([
            (
                Key::Field(id(1)?),
                nested([("state", Value::Text("excluded".to_owned()))]),
            ),
            (
                Key::Field(id(2)?),
                nested([("state", Value::Text("old".to_owned()))]),
            ),
        ])))?,
        &previous_exclusions,
        None,
    )?
    .with_facet_precedence(1);
    let replacement = observation(
        &key,
        BTreeMap::from([(
            Key::Field(id(2)?),
            nested([("state", Value::Text("updated".to_owned()))]),
        )]),
        2,
    )?;
    let previous_grant = FacetGrant::new(
        &previous,
        source,
        authority,
        vec![vec![Key::Field(id(1)?)], vec![Key::Field(id(2)?)]],
    )?;
    let replacement_grant = FacetGrant::new(
        &replacement,
        source,
        authority,
        vec![vec![Key::Field(id(2)?)]],
    )?;
    let previous_facet = RecordFacet::new(&previous, source, Some(&authority), &previous_grant);
    let replacement_facet =
        RecordFacet::new(&replacement, source, Some(&authority), &replacement_grant);
    let expected_record = Record::encode(&Value::Map(BTreeMap::from([
        (
            Key::Field(id(1)?),
            nested([("state", Value::Text("excluded".to_owned()))]),
        ),
        (
            Key::Field(id(2)?),
            nested([("state", Value::Text("updated".to_owned()))]),
        ),
    ])))?;
    let expected_exclusions = Exclusions::new([vec![id(1)?]])?
        .with_map_keys(vec![MapKeyExclusion::new(vec![id(1)?], "state")?])?;
    let expected_hash = expected_record.content_hash(&expected_exclusions)?;

    let forward = merge_facets(&[previous_facet, replacement_facet])?;
    let reverse = merge_facets(&[replacement_facet, previous_facet])?;
    for merged in [&forward, &reverse] {
        assert_eq!(merged.observation().record(), &expected_record);
        assert_eq!(
            merged.observation().hash_exclusions().paths(),
            expected_exclusions.paths(),
        );
        assert_eq!(
            merged.observation().hash_exclusions().map_keys(),
            expected_exclusions.map_keys(),
        );
        assert_eq!(merged.observation().content_hash(), expected_hash);
    }
    Ok(())
}

#[test]
fn complete_same_source_deletion_prunes_nested_scaffolds() -> Result<(), Box<dyn std::error::Error>>
{
    let key = resource()?;
    let source = b"ec2:describe-instances";
    let authority = [26; 32];
    let previous = observation(
        &key,
        BTreeMap::from([(
            Key::Field(id(1)?),
            nested([("x", nested([("leaf", Value::Text("remove-me".to_owned()))]))]),
        )]),
        1,
    )?;
    let replacement = observation(&key, BTreeMap::new(), 2)?;
    let previous_grant = FacetGrant::new(
        &previous,
        source,
        authority,
        vec![vec![
            Key::Field(id(1)?),
            Key::Name("x".to_owned()),
            Key::Name("leaf".to_owned()),
        ]],
    )?;
    let replacement_grant = FacetGrant::new_complete(
        &replacement,
        source,
        authority,
        vec![vec![Key::Field(id(1)?)]],
    )?;
    let previous_facet = RecordFacet::new(&previous, source, Some(&authority), &previous_grant);
    let replacement_facet =
        RecordFacet::new(&replacement, source, Some(&authority), &replacement_grant);
    let expected_record = Record::encode(&Value::Map(BTreeMap::new()))?;
    let expected_hash = expected_record.content_hash(&Exclusions::none())?;

    let forward = merge_facets(&[previous_facet, replacement_facet])?;
    let reverse = merge_facets(&[replacement_facet, previous_facet])?;
    for merged in [&forward, &reverse] {
        assert_eq!(merged.observation().record(), &expected_record);
        assert!(merged.observation().hash_exclusions().paths().is_empty());
        assert_eq!(merged.observation().content_hash(), expected_hash);
    }
    Ok(())
}

#[test]
fn same_source_replacement_removes_stale_owned_fields() -> Result<(), Box<dyn std::error::Error>> {
    let key = resource()?;
    let old = observation(
        &key,
        BTreeMap::from([(
            Key::Field(id(1)?),
            nested([
                ("image", Value::Text("ami-old".to_owned())),
                ("state", Value::Text("running".to_owned())),
            ]),
        )]),
        1,
    )?;
    let replacement = observation(
        &key,
        BTreeMap::from([(
            Key::Field(id(1)?),
            nested([("state", Value::Text("stopped".to_owned()))]),
        )]),
        2,
    )?;
    let authority = [21; 32];
    let old_grant = FacetGrant::new_complete(
        &old,
        b"ec2:describe-instances",
        authority,
        vec![vec![Key::Field(id(1)?)]],
    )?;
    let replacement_grant = FacetGrant::new_complete(
        &replacement,
        b"ec2:describe-instances",
        authority,
        vec![vec![Key::Field(id(1)?)]],
    )?;
    let old_facet = RecordFacet::new(
        &old,
        b"ec2:describe-instances",
        Some(&authority),
        &old_grant,
    );
    let replacement_facet = RecordFacet::new(
        &replacement,
        b"ec2:describe-instances",
        Some(&authority),
        &replacement_grant,
    );

    let merged = merge_facets(&[old_facet, replacement_facet])?;
    assert_eq!(
        get_text(merged.observation().record(), id(1)?, "state")?,
        Some("stopped".to_owned()),
    );
    assert_eq!(
        get_text(merged.observation().record(), id(1)?, "image")?,
        None
    );
    assert_eq!(merged.provenance().len(), 1);
    assert!(
        merged
            .field_owners()
            .iter()
            .all(|owner| { owner.provenance().source_key() == b"ec2:describe-instances" })
    );
    Ok(())
}

#[test]
fn partial_same_source_observation_does_not_remove_omitted_fields()
-> Result<(), Box<dyn std::error::Error>> {
    let key = resource()?;
    let old = observation(
        &key,
        BTreeMap::from([(
            Key::Field(id(1)?),
            nested([
                ("image", Value::Text("ami-known".to_owned())),
                ("state", Value::Text("running".to_owned())),
            ]),
        )]),
        1,
    )?;
    let partial = observation(
        &key,
        BTreeMap::from([(
            Key::Field(id(1)?),
            nested([("state", Value::Text("stopped".to_owned()))]),
        )]),
        2,
    )?;
    let authority = [22; 32];
    let source = b"ec2:describe-instances";
    let old_grant = FacetGrant::new(&old, source, authority, vec![vec![Key::Field(id(1)?)]])?;
    let partial_grant =
        FacetGrant::new(&partial, source, authority, vec![vec![Key::Field(id(1)?)]])?;
    let old_facet = RecordFacet::new(&old, source, Some(&authority), &old_grant);
    let partial_facet = RecordFacet::new(&partial, source, Some(&authority), &partial_grant);

    let merged = merge_facets(&[old_facet, partial_facet])?;
    assert_eq!(
        get_text(merged.observation().record(), id(1)?, "state")?,
        Some("stopped".to_owned()),
    );
    assert_eq!(
        get_text(merged.observation().record(), id(1)?, "image")?,
        Some("ami-known".to_owned()),
    );
    Ok(())
}

#[test]
fn late_partial_observation_does_not_promote_omitted_field_ownership()
-> Result<(), Box<dyn std::error::Error>> {
    let key = resource()?;
    let listed = observation(
        &key,
        BTreeMap::from([(
            Key::Field(id(1)?),
            nested([("state", Value::Text("listed".to_owned()))]),
        )]),
        1,
    )?;
    let detail = observation(
        &key,
        BTreeMap::from([(
            Key::Field(id(1)?),
            nested([("state", Value::Text("running".to_owned()))]),
        )]),
        2,
    )?;
    let late_list = observation(
        &key,
        BTreeMap::from([(
            Key::Field(id(1)?),
            nested([("image", Value::Text("ami-late".to_owned()))]),
        )]),
        3,
    )?;
    let list_authority = [31; 32];
    let detail_authority = [32; 32];
    let list_source = b"ec2:list-instances";
    let detail_source = b"ec2:describe-instances";
    let listed_grant = FacetGrant::new(
        &listed,
        list_source,
        list_authority,
        vec![vec![Key::Field(id(1)?)]],
    )?;
    let detail_grant = FacetGrant::new(
        &detail,
        detail_source,
        detail_authority,
        vec![vec![Key::Field(id(1)?)]],
    )?;
    let late_list_grant = FacetGrant::new(
        &late_list,
        list_source,
        list_authority,
        vec![vec![Key::Field(id(1)?)]],
    )?;
    let listed_facet = RecordFacet::new(&listed, list_source, Some(&list_authority), &listed_grant);
    let detail_facet = RecordFacet::new(
        &detail,
        detail_source,
        Some(&detail_authority),
        &detail_grant,
    );
    let late_list_facet = RecordFacet::new(
        &late_list,
        list_source,
        Some(&list_authority),
        &late_list_grant,
    );

    let merged = merge_facets(&[late_list_facet, listed_facet, detail_facet])?;
    let record = merged.observation().record();
    assert_eq!(
        get_text(record, id(1)?, "state")?,
        Some("running".to_owned())
    );
    assert_eq!(
        get_text(record, id(1)?, "image")?,
        Some("ami-late".to_owned())
    );
    let state_path = [Key::Field(id(1)?), Key::Name("state".to_owned())];
    let image_path = [Key::Field(id(1)?), Key::Name("image".to_owned())];
    assert!(merged.field_owners().iter().any(|owner| {
        owner.path() == state_path
            && owner.provenance().source_key() == detail_source
            && owner.provenance().authority() == &detail_authority
    }));
    assert!(merged.field_owners().iter().any(|owner| {
        owner.path() == image_path
            && owner.provenance().source_key() == list_source
            && owner.provenance().authority() == &list_authority
    }));
    Ok(())
}

#[test]
fn complete_grant_does_not_remove_another_sources_ungranted_field()
-> Result<(), Box<dyn std::error::Error>> {
    let key = resource()?;
    let old_list = observation(
        &key,
        BTreeMap::from([(
            Key::Field(id(1)?),
            nested([("state", Value::Text("listed".to_owned()))]),
        )]),
        1,
    )?;
    let detail = observation(
        &key,
        BTreeMap::from([(
            Key::Field(id(1)?),
            nested([("state", Value::Text("running".to_owned()))]),
        )]),
        2,
    )?;
    let complete_list = observation(
        &key,
        BTreeMap::from([(
            Key::Field(id(2)?),
            nested([("image", Value::Text("ami-current".to_owned()))]),
        )]),
        3,
    )?;
    let list_authority = [33; 32];
    let detail_authority = [34; 32];
    let list_source = b"ec2:list-instances";
    let detail_source = b"ec2:describe-instances";
    let old_list_grant = FacetGrant::new_complete(
        &old_list,
        list_source,
        list_authority,
        vec![vec![Key::Field(id(1)?)]],
    )?;
    let detail_grant = FacetGrant::new(
        &detail,
        detail_source,
        detail_authority,
        vec![vec![Key::Field(id(1)?)]],
    )?;
    let complete_list_grant = FacetGrant::new_complete(
        &complete_list,
        list_source,
        list_authority,
        vec![vec![Key::Field(id(2)?)]],
    )?;
    let old_list_facet = RecordFacet::new(
        &old_list,
        list_source,
        Some(&list_authority),
        &old_list_grant,
    );
    let detail_facet = RecordFacet::new(
        &detail,
        detail_source,
        Some(&detail_authority),
        &detail_grant,
    );
    let complete_list_facet = RecordFacet::new(
        &complete_list,
        list_source,
        Some(&list_authority),
        &complete_list_grant,
    );

    let merged = merge_facets(&[complete_list_facet, old_list_facet, detail_facet])?;
    let record = merged.observation().record();
    assert_eq!(
        get_text(record, id(1)?, "state")?,
        Some("running".to_owned())
    );
    assert_eq!(
        get_text(record, id(2)?, "image")?,
        Some("ami-current".to_owned())
    );
    let state_path = [Key::Field(id(1)?), Key::Name("state".to_owned())];
    let image_path = [Key::Field(id(2)?), Key::Name("image".to_owned())];
    assert!(merged.field_owners().iter().any(|owner| {
        owner.path() == state_path
            && owner.provenance().source_key() == detail_source
            && owner.provenance().authority() == &detail_authority
    }));
    assert!(merged.field_owners().iter().any(|owner| {
        owner.path() == image_path
            && owner.provenance().source_key() == list_source
            && owner.provenance().authority() == &list_authority
    }));
    Ok(())
}

#[test]
fn unauthorized_late_facet_cannot_overwrite_a_valid_publication()
-> Result<(), Box<dyn std::error::Error>> {
    let key = resource()?;
    let valid = observation(
        &key,
        BTreeMap::from([(
            Key::Field(id(1)?),
            nested([("state", Value::Text("running".to_owned()))]),
        )]),
        1,
    )?;
    let spoofed = observation(
        &key,
        BTreeMap::from([(
            Key::Field(id(1)?),
            nested([("state", Value::Text("terminated".to_owned()))]),
        )]),
        99,
    )?;
    let authority = [3; 32];
    let valid_grant = FacetGrant::new(
        &valid,
        b"ec2:describe-instances",
        authority,
        vec![vec![Key::Field(id(1)?)]],
    )?;
    let valid_facet = RecordFacet::new(
        &valid,
        b"ec2:describe-instances",
        Some(&authority),
        &valid_grant,
    );
    let accepted = merge_facets(&[valid_facet])?;
    let before = accepted.observation().record().clone();
    let unauthorized = RecordFacet::new(
        &spoofed,
        b"ec2:describe-instances",
        Some(&authority),
        &valid_grant,
    );
    let rejected = merge_facets(&[valid_facet, unauthorized]);
    assert!(matches!(rejected, Err(MergeError::Unauthorized)));
    assert_eq!(&before, accepted.observation().record());
    assert_eq!(
        get_text(&before, id(1)?, "state")?,
        Some("running".to_owned())
    );

    let accepted_again = merge_facets(&[valid_facet])?;
    assert_eq!(accepted_again.observation().record(), &before);
    assert_eq!(
        accepted_again.observation().content_hash(),
        accepted.observation().content_hash(),
    );
    assert_eq!(accepted_again.provenance(), accepted.provenance());
    assert_eq!(accepted_again.field_owners(), accepted.field_owners());
    Ok(())
}

#[test]
fn empty_detail_does_not_erase_list_fields() -> Result<(), Box<dyn std::error::Error>> {
    let key = resource()?;
    let listed = observation(
        &key,
        BTreeMap::from([(
            Key::Field(id(1)?),
            nested([("state", Value::Text("running".to_owned()))]),
        )]),
        1,
    )?;
    let empty_detail = observation(
        &key,
        BTreeMap::from([(Key::Field(id(1)?), Value::Map(BTreeMap::new()))]),
        2,
    )?;
    let authority = [5; 32];
    let listed_grant = FacetGrant::new(
        &listed,
        b"ec2:list-instances",
        authority,
        vec![vec![Key::Field(id(1)?)]],
    )?;
    let empty_grant = FacetGrant::new_complete(
        &empty_detail,
        b"ec2:describe-instances",
        authority,
        vec![vec![Key::Field(id(1)?)]],
    )?;
    let listed_facet = RecordFacet::new(
        &listed,
        b"ec2:list-instances",
        Some(&authority),
        &listed_grant,
    );
    let empty_facet = RecordFacet::new(
        &empty_detail,
        b"ec2:describe-instances",
        Some(&authority),
        &empty_grant,
    );

    let merged = merge_facets(&[listed_facet, empty_facet])?;
    assert_eq!(
        get_text(merged.observation().record(), id(1)?, "state")?,
        Some("running".to_owned())
    );
    Ok(())
}

#[test]
fn grant_cannot_authorize_an_unlisted_nested_facet() -> Result<(), Box<dyn std::error::Error>> {
    let key = resource()?;
    let observation = observation(
        &key,
        BTreeMap::from([(
            Key::Field(id(1)?),
            nested([
                ("state", Value::Text("terminated".to_owned())),
                ("private", Value::Text("spoofed".to_owned())),
            ]),
        )]),
        1,
    )?;
    let authority = [6; 32];
    let grant = FacetGrant::new(
        &observation,
        b"ec2:describe-instances",
        authority,
        vec![vec![Key::Field(id(1)?), Key::Name("state".to_owned())]],
    )?;
    let facet = RecordFacet::new(
        &observation,
        b"ec2:describe-instances",
        Some(&authority),
        &grant,
    );

    assert!(matches!(
        merge_facets(&[facet]),
        Err(MergeError::Unauthorized)
    ));
    Ok(())
}

#[test]
fn conflicting_same_source_facets_at_equal_precedence_are_rejected()
-> Result<(), Box<dyn std::error::Error>> {
    let key = resource()?;
    let first = observation(
        &key,
        BTreeMap::from([(
            Key::Field(id(1)?),
            nested([("state", Value::Text("running".to_owned()))]),
        )]),
        4,
    )?;
    let second = observation(
        &key,
        BTreeMap::from([(
            Key::Field(id(1)?),
            nested([("state", Value::Text("stopped".to_owned()))]),
        )]),
        4,
    )?;
    let authority = [24; 32];
    let source = b"ec2:describe-instances";
    let first_grant = FacetGrant::new(&first, source, authority, vec![vec![Key::Field(id(1)?)]])?;
    let second_grant = FacetGrant::new(&second, source, authority, vec![vec![Key::Field(id(1)?)]])?;
    let first_facet = RecordFacet::new(&first, source, Some(&authority), &first_grant);
    let second_facet = RecordFacet::new(&second, source, Some(&authority), &second_grant);

    assert!(matches!(
        merge_facets(&[first_facet, second_facet]),
        Err(MergeError::DuplicateSource),
    ));
    Ok(())
}

#[test]
fn an_empty_ungranted_facet_cannot_hide_another_sources_field()
-> Result<(), Box<dyn std::error::Error>> {
    let key = resource()?;
    let published = observation(
        &key,
        BTreeMap::from([(
            Key::Field(id(1)?),
            nested([("state", Value::Text("running".to_owned()))]),
        )]),
        1,
    )?;
    let authority = [14; 32];
    let published_grant = FacetGrant::new(
        &published,
        b"trusted-source",
        authority,
        vec![vec![Key::Field(id(1)?)]],
    )?;
    let published_facet = RecordFacet::new(
        &published,
        b"trusted-source",
        Some(&authority),
        &published_grant,
    );
    let exclusion = Exclusions::new([vec![id(1)?]])?;
    let masked = Observation::new(
        key,
        Record::encode(&Value::Map(BTreeMap::new()))?,
        &exclusion,
        None,
    )?;
    let empty_grant = FacetGrant::new(&masked, b"untrusted-source", authority, Vec::new())?;
    let empty_facet =
        RecordFacet::new(&masked, b"untrusted-source", Some(&authority), &empty_grant);

    assert!(matches!(
        merge_facets(&[published_facet, empty_facet]),
        Err(MergeError::Unauthorized),
    ));
    Ok(())
}

#[test]
fn child_authority_cannot_replace_an_ungranted_parent_value()
-> Result<(), Box<dyn std::error::Error>> {
    let key = resource()?;
    let parent = observation(
        &key,
        BTreeMap::from([(Key::Field(id(1)?), Value::Text("protected".to_owned()))]),
        1,
    )?;
    let child = observation(
        &key,
        BTreeMap::from([(
            Key::Field(id(1)?),
            nested([("image", Value::Text("ami-forged".to_owned()))]),
        )]),
        2,
    )?;
    let authority = [15; 32];
    let parent_grant = FacetGrant::new(
        &parent,
        b"parent-source",
        authority,
        vec![vec![Key::Field(id(1)?)]],
    )?;
    let child_grant = FacetGrant::new(
        &child,
        b"child-source",
        authority,
        vec![vec![Key::Field(id(1)?), Key::Name("image".to_owned())]],
    )?;
    let parent_facet = RecordFacet::new(&parent, b"parent-source", Some(&authority), &parent_grant);
    let child_facet = RecordFacet::new(&child, b"child-source", Some(&authority), &child_grant);

    assert!(matches!(
        merge_facets(&[parent_facet, child_facet]),
        Err(MergeError::Unauthorized),
    ));
    Ok(())
}

#[test]
fn empty_facets_and_resource_mismatch_are_rejected() -> Result<(), Box<dyn std::error::Error>> {
    assert!(matches!(merge_facets(&[]), Err(MergeError::Empty)));
    let key = resource()?;
    let other_key = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::EC2::Instance")?,
        id: ResourceId::parse("i-0123456789abcdef0")?,
    };
    let first = observation(&key, BTreeMap::new(), 0)?;
    let second = observation(&other_key, BTreeMap::new(), 0)?;
    let authority = [12; 32];
    let first_grant = FacetGrant::new(&first, b"source", authority, Vec::new())?;
    let first_facet = RecordFacet::new(&first, b"source", Some(&authority), &first_grant);
    let second_grant = FacetGrant::new(&second, b"source", authority, Vec::new())?;
    let second_facet = RecordFacet::new(&second, b"source", Some(&authority), &second_grant);
    assert!(matches!(
        merge_facets(&[first_facet, second_facet]),
        Err(MergeError::ResourceMismatch),
    ));
    Ok(())
}

#[test]
fn exclusion_limits_accept_exact_and_reject_aggregate_excess()
-> Result<(), Box<dyn std::error::Error>> {
    let key = resource()?;
    let authority = [13; 32];
    let paths = (1..=u32::try_from(MAX_MERGE_EXCLUSIONS)?)
        .map(|index| FieldId::new(index).map(|field| vec![field]))
        .collect::<Result<Vec<_>, _>>()?;
    let exclusions = Exclusions::new(paths.clone())?;
    let record = Observation::new(
        key.clone(),
        Record::encode(&Value::Map(BTreeMap::new()))?,
        &exclusions,
        None,
    )?;
    let fields = paths
        .iter()
        .filter_map(|path| path.first().copied())
        .map(|field| vec![Key::Field(field)])
        .collect();
    let grant = FacetGrant::new(&record, b"source", authority, fields)?;
    let facet = RecordFacet::new(&record, b"source", Some(&authority), &grant);
    assert!(merge_facets(&[facet]).is_ok());
    let adjacent = Observation::new(
        key.clone(),
        Record::encode(&Value::Map(BTreeMap::new()))?,
        &Exclusions::new([vec![FieldId::new(u32::try_from(MAX_MERGE_EXCLUSIONS)?)?]])?,
        None,
    )?;
    let adjacent_fields = vec![vec![Key::Field(FieldId::new(u32::try_from(
        MAX_MERGE_EXCLUSIONS,
    )?)?)]];
    let adjacent_grant =
        FacetGrant::new(&adjacent, b"source-adjacent", authority, adjacent_fields)?;
    let excess_facet = RecordFacet::new(&record, b"source", Some(&authority), &grant);
    let adjacent_facet = RecordFacet::new(
        &adjacent,
        b"source-adjacent",
        Some(&authority),
        &adjacent_grant,
    );
    assert!(matches!(
        merge_facets(&[excess_facet, adjacent_facet]),
        Err(MergeError::ExclusionLimit),
    ));

    let two_exclusions = Exclusions::new([vec![FieldId::new(1)?], vec![FieldId::new(2)?]])?;
    let two = Observation::new(
        key.clone(),
        Record::encode(&Value::Map(BTreeMap::new()))?,
        &two_exclusions,
        None,
    )?;
    let empty = Observation::new(
        key.clone(),
        Record::encode(&Value::Map(BTreeMap::new()))?,
        &Exclusions::none(),
        None,
    )?;
    let two_grant = FacetGrant::new(
        &two,
        b"source-two",
        authority,
        vec![
            vec![Key::Field(FieldId::new(1)?)],
            vec![Key::Field(FieldId::new(2)?)],
        ],
    )?;
    let empty_grant = FacetGrant::new(&empty, b"source-empty", authority, Vec::new())?;
    let two_facet = RecordFacet::new(&two, b"source-two", Some(&authority), &two_grant);
    let empty_facet = RecordFacet::new(&empty, b"source-empty", Some(&authority), &empty_grant);
    merge_facets(&[two_facet, empty_facet])?;
    Ok(())
}

#[test]
fn grant_cannot_authorize_empty_source_or_invalid_paths() -> Result<(), Box<dyn std::error::Error>>
{
    let key = resource()?;
    let record = observation(
        &key,
        BTreeMap::from([(
            Key::Field(id(1)?),
            nested([("state", Value::Text("running".to_owned()))]),
        )]),
        0,
    )?;
    assert!(matches!(
        FacetGrant::new_complete(&record, b"source", [8; 32], Vec::new()),
        Err(MergeError::Unauthorized),
    ));
    assert!(matches!(
        FacetGrant::new(&record, b"", [8; 32], Vec::new()),
        Err(MergeError::SourceKey),
    ));
    assert!(matches!(
        FacetGrant::new(&record, b"source", [8; 32], vec![Vec::new()]),
        Err(MergeError::FieldPath),
    ));
    let too_deep = (0..=inventory_core::record::MAX_DEPTH)
        .map(|index| Key::Name(format!("level-{index}")))
        .collect();
    assert!(matches!(
        FacetGrant::new(&record, b"source", [8; 32], vec![too_deep]),
        Err(MergeError::FieldPath),
    ));
    Ok(())
}

#[test]
fn mismatched_source_resource_and_missing_authority_are_rejected()
-> Result<(), Box<dyn std::error::Error>> {
    let key = resource()?;
    let record = observation(
        &key,
        BTreeMap::from([(
            Key::Field(id(1)?),
            nested([("state", Value::Text("running".to_owned()))]),
        )]),
        1,
    )?;
    let authority = [10; 32];
    let grant = FacetGrant::new(
        &record,
        b"trusted-source",
        authority,
        vec![vec![Key::Field(id(1)?)]],
    )?;
    let wrong_source = RecordFacet::new(&record, b"other-source", Some(&authority), &grant);
    assert!(matches!(
        merge_facets(&[wrong_source]),
        Err(MergeError::SourceKey)
    ));
    let absent_authority = RecordFacet::new(&record, b"trusted-source", None, &grant);
    assert!(matches!(
        merge_facets(&[absent_authority]),
        Err(MergeError::Unauthorized)
    ));
    let wrong_authority = [11; 32];
    let wrong_authority_facet =
        RecordFacet::new(&record, b"trusted-source", Some(&wrong_authority), &grant);
    assert!(matches!(
        merge_facets(&[wrong_authority_facet]),
        Err(MergeError::Unauthorized)
    ));
    Ok(())
}

#[test]
fn grant_bounds_accept_exact_limits_and_reject_adjacent_values()
-> Result<(), Box<dyn std::error::Error>> {
    let key = resource()?;
    let empty = observation(&key, BTreeMap::new(), 0)?;
    let exact_observations = (0..MAX_FACETS)
        .map(|index| observation(&key, BTreeMap::new(), u16::try_from(index)?))
        .collect::<Result<Vec<_>, _>>()?;
    let exact_sources = (0..MAX_FACETS)
        .map(|index| format!("source-{index:03}"))
        .collect::<Vec<_>>();
    let exact_grants = exact_observations
        .iter()
        .zip(&exact_sources)
        .map(|(observation, source)| {
            FacetGrant::new(observation, source.as_bytes(), [9; 32], Vec::new())
        })
        .collect::<Result<Vec<_>, _>>()?;
    let exact_facets = exact_observations
        .iter()
        .zip(&exact_grants)
        .zip(&exact_sources)
        .map(|((observation, grant), source)| {
            RecordFacet::new(observation, source.as_bytes(), Some(&[9; 32]), grant)
        })
        .collect::<Vec<_>>();
    assert!(merge_facets(&exact_facets).is_ok());
    assert!(
        FacetGrant::new(
            &empty,
            &vec![b'x'; MAX_SOURCE_KEY_BYTES],
            [4; 32],
            vec![vec![Key::Field(id(1)?)]; MAX_AUTHORIZED_PATHS],
        )
        .is_ok()
    );
    assert!(matches!(
        FacetGrant::new(
            &empty,
            &vec![b'x'; MAX_SOURCE_KEY_BYTES + 1],
            [4; 32],
            Vec::new(),
        ),
        Err(MergeError::SourceKey)
    ));
    assert!(matches!(
        FacetGrant::new(
            &empty,
            b"source",
            [4; 32],
            vec![vec![Key::Field(id(1)?)]; MAX_AUTHORIZED_PATHS + 1],
        ),
        Err(MergeError::AuthorizedPaths)
    ));
    let observations = (0..=MAX_FACETS)
        .map(|_| observation(&key, BTreeMap::new(), 0))
        .collect::<Result<Vec<_>, _>>()?;
    let authority = [9; 32];
    let sources = (0..=MAX_FACETS)
        .map(|index| format!("source-{index:03}"))
        .collect::<Vec<_>>();
    let grants = observations
        .iter()
        .zip(&sources)
        .map(|(observation, source)| {
            FacetGrant::new(observation, source.as_bytes(), authority, Vec::new())
        })
        .collect::<Result<Vec<_>, _>>()?;
    let facets = observations
        .iter()
        .zip(&grants)
        .zip(&sources)
        .map(|((observation, grant), source)| {
            RecordFacet::new(observation, source.as_bytes(), Some(&authority), grant)
        })
        .collect::<Vec<_>>();
    assert!(merge_facets(&facets[..MAX_FACETS]).is_ok());
    assert!(matches!(merge_facets(&facets), Err(MergeError::FacetLimit)));
    Ok(())
}

proptest! {
    #[test]
    fn accepted_overlapping_facets_respect_generated_grants_precedence_and_shapes(
        list_precedence in 0u16..=(u16::MAX - 10),
        detail_increment in 1u16..=10,
        field_number in 1u32..=4,
        broad_grant in any::<bool>(),
        nested_image in any::<bool>(),
        listed in "[a-z]{1,8}",
        detail in "[a-z]{1,8}",
        image in "[a-z]{1,8}",
    ) {
        let key = resource().map_err(|error| TestCaseError::fail(error.to_string()))?;
        let field = FieldId::new(field_number)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let state_key = Key::Name("state".to_owned());
        let image_key = Key::Name("image".to_owned());
        let image_value = if nested_image {
            nested([("id", Value::Text(image.clone()))])
        } else {
            Value::Text(image.clone())
        };
        let list = observation(
            &key,
            BTreeMap::from([(
                Key::Field(field),
                nested([("state", Value::Text(listed)),]),
            )]),
            list_precedence,
        ).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let detail_observation = observation(
            &key,
            BTreeMap::from([(
                Key::Field(field),
                nested([
                    ("state", Value::Text(detail.clone())),
                    ("image", image_value.clone()),
                ]),
            )]),
            list_precedence + detail_increment,
        ).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let list_source = b"generated-list";
        let detail_source = b"generated-detail";
        let list_authority = [41; 32];
        let detail_authority = [42; 32];
        let list_paths = if broad_grant {
            vec![vec![Key::Field(field)]]
        } else {
            vec![vec![Key::Field(field), state_key.clone()]]
        };
        let detail_paths = if broad_grant {
            vec![vec![Key::Field(field)]]
        } else if nested_image {
            vec![
                vec![Key::Field(field), state_key.clone()],
                vec![
                    Key::Field(field),
                    image_key.clone(),
                    Key::Name("id".to_owned()),
                ],
            ]
        } else {
            vec![
                vec![Key::Field(field), state_key.clone()],
                vec![Key::Field(field), image_key.clone()],
            ]
        };
        let list_grant = FacetGrant::new(&list, list_source, list_authority, list_paths)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let detail_grant = FacetGrant::new(
            &detail_observation,
            detail_source,
            detail_authority,
            detail_paths,
        ).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let list_facet = RecordFacet::new(&list, list_source, Some(&list_authority), &list_grant);
        let detail_facet = RecordFacet::new(
            &detail_observation,
            detail_source,
            Some(&detail_authority),
            &detail_grant,
        );
        let forward = merge_facets(&[list_facet, detail_facet])
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let reverse = merge_facets(&[detail_facet, list_facet])
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let expected_record = Record::encode(&Value::Map(BTreeMap::from([(
            Key::Field(field),
            nested([
                ("state", Value::Text(detail)),
                ("image", image_value),
            ]),
        )]))).map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(forward.observation().record(), &expected_record);
        prop_assert_eq!(forward.observation().record(), reverse.observation().record());
        prop_assert_eq!(forward.observation().content_hash(), reverse.observation().content_hash());
        let state_path = [Key::Field(field), state_key];
        let image_path = [Key::Field(field), image_key];
        prop_assert!(forward.field_owners().iter().any(|owner| {
            owner.path() == state_path && owner.provenance().source_key() == detail_source
        }), "detail must own the merged state");
        prop_assert!(forward.field_owners().iter().any(|owner| {
            owner.path().starts_with(&image_path) && owner.provenance().source_key() == detail_source
        }), "detail must own the merged image");
    }

    #[test]
    fn accepted_list_detail_facets_merge_deterministically(
        listed in "[a-z]{1,20}",
        detail in "[a-z]{1,20}",
        extra in "[a-z]{1,20}",
    ) {
        let key = resource().map_err(|error| TestCaseError::fail(error.to_string()))?;
        let field = FieldId::new(1).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let list = observation(&key, BTreeMap::from([(
            Key::Field(field), nested([("name", Value::Text(listed.clone()))]),
        )]), 1).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let detail_observation = observation(&key, BTreeMap::from([(
            Key::Field(field), nested([
                ("name", Value::Text(detail.clone())),
                ("image", Value::Text(extra.clone())),
            ]),
        )]), 2).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let list_authority = [11; 32];
        let detail_authority = [12; 32];
        let list_grant = FacetGrant::new(&list, b"list", list_authority, vec![vec![Key::Field(field)]])
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let detail_grant = FacetGrant::new(&detail_observation, b"detail", detail_authority, vec![vec![Key::Field(field)]])
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let list_facet = RecordFacet::new(&list, b"list", Some(&list_authority), &list_grant);
        let detail_facet = RecordFacet::new(&detail_observation, b"detail", Some(&detail_authority), &detail_grant);
        let forward = merge_facets(&[list_facet, detail_facet])
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let reverse = merge_facets(&[detail_facet, list_facet])
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(forward.observation().record(), reverse.observation().record());
        prop_assert_eq!(get_text(forward.observation().record(), field, "name").map_err(|error| TestCaseError::fail(error.to_string()))?, Some(detail));
        prop_assert_eq!(get_text(forward.observation().record(), field, "image").map_err(|error| TestCaseError::fail(error.to_string()))?, Some(extra));
    }
}
