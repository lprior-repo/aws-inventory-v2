use super::{FacetGrant, MergeError, RecordFacet, merge_facets};
use inventory_core::{
    inventory::{AccountId, Kind, Observation, Region, ResourceId, ResourceKey},
    record::{Exclusions, FieldId, Key, Record, Value},
};
use std::collections::BTreeMap;

fn resource_key() -> ResourceKey {
    ResourceKey {
        account: AccountId::parse("123456789012").unwrap(),
        region: Region::parse("us-west-2").unwrap(),
        kind: Kind::parse("AWS::EC2::Instance").unwrap(),
        id: ResourceId::parse("i-0123456789abcdef0").unwrap(),
    }
}

fn observation(
    key: &ResourceKey,
    state: &str,
    name: Option<&str>,
    image: Option<&str>,
    precedence: u16,
) -> Observation {
    let mut details = BTreeMap::new();
    if let Some(name) = name {
        details.insert(Key::Name("name".to_owned()), Value::Text(name.to_owned()));
    }
    if let Some(image) = image {
        details.insert(Key::Name("image".to_owned()), Value::Text(image.to_owned()));
    }
    details.insert(
        Key::Name("state".to_owned()),
        Value::Text(state.to_owned()),
    );
    let record = Record::encode(&Value::Map(BTreeMap::from([(
        Key::Field(FieldId::new(1).unwrap()),
        Value::Map(details),
    )])))
    .unwrap();
    Observation::new(key.clone(), record, &Exclusions::none(), None)
        .unwrap()
        .with_facet_precedence(precedence)
}

fn grant<'a>(
    observation: &'a Observation,
    source_key: &[u8],
    authority: [u8; 32],
) -> FacetGrant<'a> {
    FacetGrant::new(
        observation,
        source_key,
        authority,
        vec![vec![Key::Field(FieldId::new(1).unwrap())]],
    )
    .unwrap()
}

fn expected_record(state: &str, name: Option<&str>, image: Option<&str>) -> Record {
    observation(&resource_key(), state, name, image, 0)
        .record()
        .clone()
}

fn assert_canonical_preimage(observation: &Observation, expected: &Record) {
    assert_eq!(observation.record().as_bytes(), expected.as_bytes());
    assert_eq!(
        observation
            .record()
            .content_hash(observation.hash_exclusions())
            .unwrap(),
        observation.content_hash()
    );
}

#[kani::proof]
#[kani::unwind(64)]
fn reverse_merge_preserves_canonical_preimage_and_real_content_hash() {
    let list_precedence: u16 = kani::any();
    let detail_precedence: u16 = kani::any();
    kani::assume(list_precedence < detail_precedence);
    kani::cover!(
        detail_precedence.checked_sub(list_precedence) == Some(1),
        "adjacent precedence values retain detail ordering"
    );
    kani::cover!(
        list_precedence == 0 && detail_precedence == 1,
        "minimum adjacent precedence values"
    );
    kani::cover!(
        list_precedence == u16::MAX - 1 && detail_precedence == u16::MAX,
        "maximum adjacent precedence values"
    );

    let key = resource_key();
    let list = observation(
        &key,
        "listed",
        Some("worker"),
        None,
        list_precedence,
    );
    let detail = observation(
        &key,
        "running",
        None,
        Some("ami-0123456789abcdef0"),
        detail_precedence,
    );
    let list_authority = [1; 32];
    let detail_authority = [2; 32];
    let list_grant = grant(&list, b"ec2:list-instances", list_authority);
    let detail_grant = grant(&detail, b"ec2:describe-instances", detail_authority);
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

    let forward = merge_facets(&[list_facet, detail_facet]).unwrap();
    let reverse = merge_facets(&[detail_facet, list_facet]).unwrap();
    let expected = expected_record(
        "running",
        Some("worker"),
        Some("ami-0123456789abcdef0"),
    );
    assert_canonical_preimage(forward.observation(), &expected);
    assert_canonical_preimage(reverse.observation(), &expected);
    assert_eq!(
        forward.observation().content_hash(),
        reverse.observation().content_hash()
    );
}

#[kani::proof]
#[kani::unwind(64)]
fn reverse_delivery_of_identical_record_hash_preserves_the_real_merge() {
    let list_precedence: u16 = kani::any();
    let detail_precedence: u16 = kani::any();
    kani::assume(list_precedence < detail_precedence);
    kani::cover!(
        detail_precedence.checked_sub(list_precedence) == Some(1),
        "adjacent precedence values for identical records"
    );
    kani::cover!(
        list_precedence == 0 && detail_precedence == 1,
        "minimum precedence boundary"
    );
    kani::cover!(
        list_precedence == u16::MAX - 1 && detail_precedence == u16::MAX,
        "maximum precedence boundary"
    );

    let key = resource_key();
    let list = observation(
        &key,
        "running",
        Some("worker"),
        Some("ami-0123456789abcdef0"),
        list_precedence,
    );
    let detail = observation(
        &key,
        "running",
        Some("worker"),
        Some("ami-0123456789abcdef0"),
        detail_precedence,
    );
    assert_eq!(list.content_hash(), detail.content_hash());

    let list_authority = [7; 32];
    let detail_authority = [8; 32];
    let list_grant = grant(&list, b"ec2:list-instances", list_authority);
    let detail_grant = grant(&detail, b"ec2:describe-instances", detail_authority);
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

    let forward = merge_facets(&[list_facet, detail_facet]).unwrap();
    let reverse = merge_facets(&[detail_facet, list_facet]).unwrap();
    let expected = expected_record(
        "running",
        Some("worker"),
        Some("ami-0123456789abcdef0"),
    );
    assert_canonical_preimage(forward.observation(), &expected);
    assert_canonical_preimage(reverse.observation(), &expected);
    assert_eq!(
        forward.observation().content_hash(),
        reverse.observation().content_hash()
    );
}

#[kani::proof]
#[kani::unwind(64)]
fn stale_status_is_rejected_and_unauthorized_new_status_does_not_publish() {
    let stale_precedence: u16 = kani::any();
    let current_precedence: u16 = kani::any();
    kani::assume(stale_precedence < current_precedence);
    kani::cover!(
        current_precedence.checked_sub(stale_precedence) == Some(1),
        "adjacent stale and current status precedence"
    );
    kani::cover!(
        stale_precedence == 0 && current_precedence == 1,
        "minimum stale and current status precedence"
    );
    kani::cover!(
        stale_precedence == u16::MAX - 1 && current_precedence == u16::MAX,
        "maximum stale and current status precedence"
    );
    let key = resource_key();
    let current = observation(&key, "running", None, None, current_precedence);
    let stale = observation(&key, "pending", None, None, stale_precedence);
    let current_authority = [3; 32];
    let stale_authority = [4; 32];
    let current_grant = grant(&current, b"ec2:describe-instances", current_authority);
    let stale_grant = grant(&stale, b"ec2:list-instances", stale_authority);
    let current_facet = RecordFacet::new(
        &current,
        b"ec2:describe-instances",
        Some(&current_authority),
        &current_grant,
    );
    let stale_facet = RecordFacet::new(
        &stale,
        b"ec2:list-instances",
        Some(&stale_authority),
        &stale_grant,
    );

    let forward = merge_facets(&[stale_facet, current_facet]).unwrap();
    let reverse = merge_facets(&[current_facet, stale_facet]).unwrap();
    let expected = expected_record("running", None, None);
    assert_canonical_preimage(forward.observation(), &expected);
    assert_canonical_preimage(reverse.observation(), &expected);
    kani::cover!(
        forward.observation().record().as_bytes() == expected.as_bytes()
            && reverse.observation().record().as_bytes() == expected.as_bytes(),
        "stale status is rejected in both delivery orders"
    );

    let unverified = observation(&key, "stopped", None, None, u16::MAX);
    let grant_authority = [5; 32];
    let authority_matches: bool = kani::any();
    let supplied_authority = if authority_matches {
        grant_authority
    } else {
        [6; 32]
    };
    let unverified_grant = grant(&unverified, b"ec2:describe-instances", grant_authority);
    let unverified_facet = RecordFacet::new(
        &unverified,
        b"ec2:describe-instances",
        Some(&supplied_authority),
        &unverified_grant,
    );
    let attempted = merge_facets(&[current_facet, unverified_facet]);
    kani::cover!(authority_matches, "new status with matching authority");
    kani::cover!(!authority_matches, "new status with mismatched authority");
    if authority_matches {
        let accepted = attempted.unwrap();
        let accepted_expected = expected_record("stopped", None, None);
        assert_canonical_preimage(accepted.observation(), &accepted_expected);
    } else {
        assert!(matches!(
            &attempted,
            Err(MergeError::Unauthorized)
        ));
        kani::cover!(
            matches!(&attempted, Err(MergeError::Unauthorized)),
            "unauthorized newer status is rejected"
        );
        assert_canonical_preimage(forward.observation(), &expected);
    }
}
