use super::*;
use crate::overlay::{Origin, builtin::API_GATEWAY_MODEL_DEFERRALS};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

#[test]
fn api_gateway_retains_every_review_decision_and_exact_pinned_reason()
-> Result<(), Box<dyn std::error::Error>> {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../.local/aws-models/models/api-gateway/service/2015-07-09/api-gateway-2015-07-09.json",
    );
    let value = crate::model_source::read_value(&source)?;
    let original = crate::overlay::embedded()?
        .into_iter()
        .find(|policy| policy.service() == "api-gateway")
        .ok_or("API Gateway policy not found")?;
    let mut policy = original.clone();
    add_diagnostics(&mut policy, &value, API_GATEWAY_MODEL_DEFERRALS)?;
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
    assert_eq!(count, 105);
    assert_eq!(
        reasons
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>(),
        "d8806a30b48f08dd54ce696daa2885b3731280766c733981b10ffd8a94143594"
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
