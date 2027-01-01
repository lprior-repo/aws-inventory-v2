use std::error::Error;

use inventory_core::inventory::{AccountId, ResourceId};
use serde_json::json;

use super::{RedactionPolicy, RedactionTracker, redact_text, redact_tree};

#[test]
fn an_amount_without_its_basis_needs_cost_consent() -> Result<(), Box<dyn Error>> {
    let policy = RedactionPolicy::new(&[], &[], &[]);
    for (current_policy, shared) in [
        (policy, json!({ "sections": [{}] })),
        (
            policy.with_cost_consent(),
            json!({ "sections": [{ "usd_micros": 125 }] }),
        ),
    ] {
        let mut tracker = RedactionTracker::new(&current_policy)?;
        let mut report = json!({ "sections": [{ "usd_micros": 125 }] });
        redact_tree(&mut report, &mut tracker)?;
        assert_eq!(report, shared);
    }
    Ok(())
}

#[test]
fn an_empty_identifier_matches_nothing() -> Result<(), Box<dyn Error>> {
    let accounts = [AccountId::parse("123456789012")?];
    for (current_accounts, text, shared) in [
        (&[][..], "account 123456789012", "account 123456789012"),
        (&accounts[..], "account 123456789012", "account [redacted]"),
        (&accounts[..], "", ""),
    ] {
        let policy = RedactionPolicy::new(current_accounts, &[], &[""]);
        let mut tracker = RedactionTracker::new(&policy)?;
        let mut value = text.to_owned();
        redact_text(&mut value, &mut tracker)?;
        assert_eq!(value, shared);
    }
    Ok(())
}

#[test]
fn overlapping_identifiers_become_one_redaction() -> Result<(), Box<dyn Error>> {
    let accounts = [AccountId::parse("123456789012")?];
    let resources = [
        ResourceId::parse("9012-disk")?,
        ResourceId::parse("disk-a")?,
        ResourceId::parse("sk")?,
    ];
    let policy = RedactionPolicy::new(&accounts, &resources, &[]);
    for (text, shared) in [
        ("x 123456789012-disk-a y", "x [redacted] y"),
        ("123456789012 disk-a", "[redacted] [redacted]"),
        ("sksk", "[redacted][redacted]"),
        ("disk", "di[redacted]"),
        ("9012-dis", "9012-dis"),
    ] {
        let mut tracker = RedactionTracker::new(&policy)?;
        let mut value = text.to_owned();
        redact_text(&mut value, &mut tracker)?;
        assert_eq!(value, shared);
    }
    Ok(())
}
