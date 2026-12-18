use super::{NativePageError, decision, publish, retained_bytes};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey, TagCoverage};
use inventory_core::record::{ContentHash, Record, Value};
use inventory_read::model::{ResourceTag, StoredResource, StoredTagObservation};
use proptest::prelude::*;
use proptest::test_runner::RngSeed;

fn tagged_row(name: String, value: String) -> Result<StoredResource, Box<dyn std::error::Error>> {
    Ok(StoredResource {
        key: ResourceKey {
            account: AccountId::parse("111111111111")?,
            region: Region::parse("global")?,
            kind: Kind::parse("AWS::Example::Thing")?,
            id: ResourceId::parse("id")?,
        },
        name: Some(name),
        content_hash: ContentHash::from_bytes([7; 32]),
        record: Record::encode(&Value::Map(Default::default()))?,
        first_seen_ms: 1,
        last_changed_ms: 2,
        tags: vec![ResourceTag {
            key: "team".into(),
            value,
        }],
        tags_truncated: false,
        tag_observation: Some(StoredTagObservation {
            coverage: TagCoverage::Complete,
            observed_at_ms: 3,
            last_complete_at_ms: Some(3),
            sweep_id: "test-sweep".into(),
            scope_key: Some(inventory_core::inventory::page_charge::encode_scope_key(
                &inventory_core::inventory::ScopeKey::new(
                    AccountId::parse("111111111111")?,
                    Region::parse("global")?,
                    inventory_core::inventory::ServiceId::parse("example")?,
                    inventory_core::inventory::OperationId::parse("Test")?,
                    None,
                )?,
            )?),
        }),
    })
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, rng_seed: RngSeed::Fixed(1010), ..ProptestConfig::default() })]
    #[test]
    fn tagged_bytes_count_utf8_and_reject_one_byte_short(name in "[a-zé]{750,900}", value in "[a-z界]{0,60}") {
        let variable = name.len() + value.len();
        let row = tagged_row(name, value).map_err(|e| TestCaseError::fail(e.to_string()))?;
        let expected = row.record.as_bytes().len() + 12 + 6 + 19 + 2 + 256 + 4 + 64 + variable;
        prop_assert_eq!(retained_bytes(&row), Some(expected));
        prop_assert!(decision::page_admitted(1, 1, expected, expected, true));
        prop_assert!(decision::page_admitted(1, 1, expected, expected + 1, true));
        let cursor = row.key.clone();
        let rejected = publish(vec![row], 1, Some(cursor), expected, expected - 1, true);
        prop_assert!(matches!(rejected, Err(NativePageError::Budget { budget }) if budget + 1 == expected), "wrong rejection: {rejected:?}");
    }
}

#[test]
fn missing_details_are_incomplete_within_budget() {
    assert!(matches!(
        publish(Vec::new(), 1, None, 0, 1024, true),
        Err(NativePageError::Incomplete)
    ));
}
