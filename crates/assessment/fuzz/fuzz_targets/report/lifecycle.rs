use inventory_assessment::evidence::fact::Eligibility;
use inventory_assessment::evidence::view::{
    ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput, SectionStatus,
    ViewBuilder,
};
use inventory_assessment::report::csv::lifecycle::{
    LifecycleCoverageAssertion, LifecycleObservation, LifecycleState, encode_lifecycle_csv,
};
use inventory_assessment::report::redaction::{RedactionPolicy, share_view};
use inventory_core::inventory::{AccountId, EpochMillis, Kind, Region, ResourceId, ResourceKey};

const MAX_STATE_INPUT_BYTES: usize = 128;
const RESOURCE_ID: &str = "fuzz-resource";

fn expected_field(value: &str) -> String {
    let marker = value.chars().find(|character| !character.is_whitespace());
    let leading_tab_or_cr = value
        .chars()
        .take_while(|character| character.is_whitespace())
        .any(|character| matches!(character, '\t' | '\r'));
    let formula_like = leading_tab_or_cr
        || marker.is_some_and(|character| matches!(character, '=' | '+' | '-' | '@'));
    let mut protected = String::new();
    if formula_like {
        protected.push('\'');
    }
    protected.push_str(value);
    let needs_quotes = protected
        .bytes()
        .any(|byte| matches!(byte, b',' | b'"' | b'\r' | b'\n'));
    if !needs_quotes {
        return protected;
    }
    let mut encoded = String::new();
    encoded.push('"');
    for character in protected.chars() {
        if character == '"' {
            encoded.push('"');
        }
        encoded.push(character);
    }
    encoded.push('"');
    encoded
}

fn resource() -> Option<ResourceKey> {
    Some(ResourceKey {
        account: AccountId::parse("123456789012").ok()?,
        region: Region::parse("us-east-1").ok()?,
        kind: Kind::parse("AWS::EC2::Instance").ok()?,
        id: ResourceId::parse(RESOURCE_ID).ok()?,
    })
}

fn expected_csv(state: &str, timestamp: &str, coverage: &str) -> String {
    format!(
        "resource_id,state,observed_at,coverage\r\n{RESOURCE_ID},{},{timestamp},{coverage}\r\n",
        expected_field(state),
    )
}

pub(super) fn inspect(input: &[u8]) {
    if input.len() > MAX_STATE_INPUT_BYTES {
        return;
    }
    let Some((&mode, input)) = input.split_first() else {
        return;
    };
    let source_time = u64::from(mode);
    let (assertion, projected) = match mode % 3 {
        0 => (LifecycleCoverageAssertion::Unknown, "unknown"),
        1 => (LifecycleCoverageAssertion::Partial, "partial"),
        _ => (LifecycleCoverageAssertion::Complete, "partial"),
    };
    let Ok(state_text) = std::str::from_utf8(input) else {
        return;
    };
    let Ok(state) = LifecycleState::new(state_text) else {
        return;
    };
    let Some(key) = resource() else {
        return;
    };
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        b"lifecycle-fuzz",
    )];
    let source_links = [(&key, b"lifecycle-fuzz".as_slice())];
    let mut builder = ViewBuilder::new();
    if builder
        .add_section(SectionInput {
            id: "inventory",
            status: SectionStatus::Partial,
            findings: &[],
            eligible_resources: ResourceDenominator::Known {
                eligible: 1,
                observed: 1,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Unknown,
            scope_outcomes: &[],
            source_links: &source_links,
            scope_explanations: &[],
            observed_at_ms: source_time,
        })
        .is_err()
    {
        panic!("valid lifecycle section");
    }
    let timestamp =
        (mode & 4 != 0).then(|| EpochMillis::new(i64::from(mode)).expect("bounded time"));
    let time_text = timestamp
        .map(|time| time.value().to_string())
        .unwrap_or_default();
    let observation = LifecycleObservation::new(
        &key,
        b"lifecycle-fuzz",
        source_time,
        Some(state),
        timestamp,
        assertion,
    )
    .expect("valid bounded observation");
    let observation = [observation];
    let view = builder.finish();
    let safe = share_view(&view, &RedactionPolicy::new(&[], &[], &[]));
    let Ok(safe) = safe else {
        panic!("valid share-safe lifecycle fixture must encode");
    };
    let Ok(actual) = encode_lifecycle_csv(&view, &observation, &safe) else {
        panic!("valid bounded lifecycle fixture must encode");
    };
    assert_eq!(actual, expected_csv(state_text, &time_text, projected));
}
