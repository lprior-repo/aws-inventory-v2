use super::*;
use crate::overlay::{Origin, builtin::MODEL_DEFERRALS};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const PINNED: &[(&str, &str, usize, &str)] = &[
    (
        "api-gateway",
        "2015-07-09",
        105,
        "d8806a30b48f08dd54ce696daa2885b3731280766c733981b10ffd8a94143594",
    ),
    (
        "apigatewayv2",
        "2018-11-29",
        92,
        "99f381897b55444a3d1251ac4c4c54f6e9f7a1554c9b130a10a3c01604a5c90d",
    ),
    (
        "bedrock-agentcore",
        "2024-02-28",
        63,
        "38fb5f6d8c43683b2973b7ebbad79c27a2cb08eb81fa18b4481afce7fd6e07c8",
    ),
    (
        "cloudwatchomni",
        "2025-01-01",
        51,
        "9df2caaea6750b625d1d28649e73368d6def4a483dda616f109b0397f303768e",
    ),
];

#[test]
fn model_deferrals_keep_every_review_decision_and_exact_pinned_reason() -> TestResult {
    let policies = crate::overlay::embedded()?;
    assert_eq!(MODEL_DEFERRALS.len(), PINNED.len());
    for ((service, names), (expected, version, count, digest)) in MODEL_DEFERRALS.iter().zip(PINNED)
    {
        assert_eq!(service, expected);
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!(
            "../../.local/aws-models/models/{service}/service/{version}/{service}-{version}.json"
        ));
        let value = crate::model_source::read_value(&path)?;
        let original = policies
            .iter()
            .find(|policy| policy.service() == *service)
            .ok_or_else(|| format!("review policy not found: {service}"))?;
        let mut policy = original.clone();
        add_diagnostics(&mut policy, &value, names)?;
        assert_parity(original, &policy, *count, digest)?;
    }
    Ok(())
}

fn assert_parity(
    original: &ServiceOverlay,
    policy: &ServiceOverlay,
    expected_count: usize,
    digest: &str,
) -> TestResult {
    assert_eq!(policy.operations().len(), original.operations().len());
    let mut reasons = Sha256::new();
    let mut count = 0;
    for (name, old) in original.operations() {
        let Some(entry) = policy.operations().get(name) else {
            return Err(format!("lost reviewed operation {name}").into());
        };
        let mut expected = old.clone();
        if old.defer_reason.as_deref() == Some(REASON) {
            assert_eq!(old.class, Some(OverlayClass::Defer));
            assert_eq!(old.generation_blocker, None);
            assert_eq!(policy.origin_of(name), Origin::Hand);
            let reason = entry.defer_reason.as_deref().ok_or("missing reason")?;
            reasons.update(format!("{name}\t{reason}\n"));
            expected.defer_reason.clone_from(&entry.defer_reason);
            count += 1;
        }
        assert_eq!(entry, &expected, "review policy changed for {name}");
    }
    assert_eq!(count, expected_count);
    assert_eq!(
        reasons
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>(),
        digest,
        "legacy diagnostic bytes changed for {}",
        policy.service()
    );
    Ok(())
}

#[test]
fn documentation_is_single_line_and_truncated_at_a_unicode_boundary() -> Result<(), regex::Error> {
    let tags = Regex::new(r"<[^>]*>")?;
    assert_eq!(
        excerpt(&tags, "<p>API <code>key</code>\nmetadata</p>").as_deref(),
        Some("API key metadata")
    );
    assert_eq!(excerpt(&tags, "<p>\n</p>"), None);
    let long_word = "é".repeat(EXCERPT_LIMIT);
    assert_eq!(
        excerpt(&tags, &long_word).as_deref(),
        Some(long_word.as_str())
    );
    assert_eq!(
        excerpt(&tags, &format!("{long_word}é")),
        Some(format!("{long_word}…"))
    );
    Ok(())
}
