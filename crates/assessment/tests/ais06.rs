use inventory_assessment::snapshot::s06::{
    AuthorityCodecError, AuthorityScope, AuthoritySnapshot, ParentLink, RecordOutcome,
};
use proptest::prelude::*;
use std::error::Error;
use std::io::{Error as IoError, ErrorKind};

fn fixture() -> Result<AuthoritySnapshot, AuthorityCodecError> {
    let snapshot = AuthoritySnapshot {
        resource_count: 3,
        scopes: vec![
            AuthorityScope {
                outcome: RecordOutcome::Complete,
                members: vec![0, 1],
                selected_prefixes: vec!["arn:aws:s3:::bucket/".to_owned()],
                generation: 17,
                authority_generation: 8,
                observed_sweep_ids: vec![[0x11; 16], [0x12; 16]],
                completed_sweep_ids: vec![[0x11; 16]],
                missing_complete: 2,
            },
            AuthorityScope {
                outcome: RecordOutcome::Partial,
                members: vec![2],
                selected_prefixes: vec!["arn:aws:s3:::bucket/child/".to_owned()],
                generation: 18,
                authority_generation: 9,
                observed_sweep_ids: vec![[0x13; 16]],
                completed_sweep_ids: Vec::new(),
                missing_complete: 0,
            },
        ],
        parent_links: vec![ParentLink {
            parent_scope: 0,
            child_scope: 1,
        }],
        retirement_members: vec![0, 1],
    };
    snapshot.validate()?;
    Ok(snapshot)
}

fn fixture_bytes() -> Result<Vec<u8>, AuthorityCodecError> {
    fixture()?.encode()
}

fn require(condition: bool, message: &'static str) -> Result<(), Box<dyn Error>> {
    if condition {
        Ok(())
    } else {
        Err(IoError::new(ErrorKind::InvalidData, message).into())
    }
}

#[test]
fn authority_roundtrip_preserves_links_generations_and_retirement_scope()
-> Result<(), Box<dyn Error>> {
    let original = fixture()?;
    let encoded = original.encode()?;
    let decoded = AuthoritySnapshot::decode(&encoded)?;
    require(decoded == original, "roundtrip changed authority evidence")?;
    require(
        decoded
            .parent_links
            .first()
            .map(|link| (link.parent_scope, link.child_scope))
            == Some((0, 1)),
        "parent-child link changed",
    )?;
    require(
        decoded.retirement_members == vec![0, 1],
        "retirement evidence changed",
    )?;
    require(
        decoded.scopes.first().map(|scope| {
            (
                scope.generation,
                scope.authority_generation,
                scope.missing_complete,
            )
        }) == Some((17, 8, 2)),
        "scope generations or missing counter changed",
    )?;
    Ok(())
}

#[test]
fn failed_empty_and_completed_empty_preserve_exact_decoded_evidence() -> Result<(), Box<dyn Error>>
{
    let mut failed = fixture()?;
    let failed_scope = failed
        .scopes
        .first_mut()
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "fixture scope missing"))?;
    failed_scope.members.clear();
    failed_scope.outcome = RecordOutcome::Failed;

    let mut complete = failed.clone();
    let complete_scope = complete
        .scopes
        .first_mut()
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "fixture scope missing"))?;
    complete_scope.outcome = RecordOutcome::Complete;

    let failed_decoded = AuthoritySnapshot::decode(&failed.encode()?)?;
    let complete_decoded = AuthoritySnapshot::decode(&complete.encode()?)?;
    require(
        failed_decoded.scopes.first()
            == Some(&AuthorityScope {
                outcome: RecordOutcome::Failed,
                members: Vec::new(),
                selected_prefixes: vec!["arn:aws:s3:::bucket/".to_owned()],
                generation: 17,
                authority_generation: 8,
                observed_sweep_ids: vec![[0x11; 16], [0x12; 16]],
                completed_sweep_ids: vec![[0x11; 16]],
                missing_complete: 2,
            }),
        "failed-empty decode did not preserve exact scope evidence",
    )?;
    require(
        complete_decoded.scopes.first()
            == Some(&AuthorityScope {
                outcome: RecordOutcome::Complete,
                members: Vec::new(),
                selected_prefixes: vec!["arn:aws:s3:::bucket/".to_owned()],
                generation: 17,
                authority_generation: 8,
                observed_sweep_ids: vec![[0x11; 16], [0x12; 16]],
                completed_sweep_ids: vec![[0x11; 16]],
                missing_complete: 2,
            }),
        "complete-empty decode did not preserve exact scope evidence",
    )?;
    Ok(())
}

#[test]
fn invalid_scope_link_after_valid_decode_is_rejected_without_stale_success()
-> Result<(), Box<dyn Error>> {
    let valid = fixture_bytes()?;
    require(
        AuthoritySnapshot::decode(&valid).is_ok(),
        "valid authority fixture did not decode",
    )?;

    let mut invalid_bytes = valid.clone();
    let locator = [0x81, 0x82, 0, 1];
    let occurrences = invalid_bytes
        .windows(locator.len())
        .filter(|window| *window == locator)
        .count();
    require(occurrences == 1, "parent-child locator was not unique")?;
    let link_offset = invalid_bytes
        .windows(locator.len())
        .position(|window| *window == locator)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "parent-child locator missing"))?;
    let child_offset = link_offset
        .checked_add(3)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "child offset overflow"))?;
    let child_byte = invalid_bytes
        .get_mut(child_offset)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "child byte missing"))?;
    *child_byte = 2;
    require(
        AuthoritySnapshot::decode(&invalid_bytes)
            == Err(AuthorityCodecError::Invalid(
                "parent link scope index out of range",
            )),
        "decoder accepted dangling child scope index",
    )?;

    let mut invalid_parent_bytes = valid.clone();
    let parent_offset = invalid_parent_bytes
        .windows(locator.len())
        .position(|window| *window == locator)
        .and_then(|offset| offset.checked_add(2))
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "parent byte offset missing"))?;
    let parent_byte = invalid_parent_bytes
        .get_mut(parent_offset)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "parent byte missing"))?;
    *parent_byte = 2;
    require(
        AuthoritySnapshot::decode(&invalid_parent_bytes)
            == Err(AuthorityCodecError::Invalid(
                "parent link scope index out of range",
            )),
        "decoder accepted dangling parent scope index",
    )?;

    let mut invalid = fixture()?;
    let link = invalid
        .parent_links
        .first_mut()
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "fixture parent link missing"))?;
    *link = ParentLink {
        parent_scope: 0,
        child_scope: 2,
    };
    require(
        invalid.encode()
            == Err(AuthorityCodecError::Invalid(
                "parent link scope index out of range",
            )),
        "encoder accepted dangling child scope index",
    )?;

    let mut invalid_parent = fixture()?;
    let link = invalid_parent
        .parent_links
        .first_mut()
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "fixture parent link missing"))?;
    *link = ParentLink {
        parent_scope: 2,
        child_scope: 1,
    };
    require(
        invalid_parent.encode()
            == Err(AuthorityCodecError::Invalid(
                "parent link scope index out of range",
            )),
        "encoder accepted dangling parent scope index",
    )?;
    require(
        AuthoritySnapshot::decode(&valid).is_ok(),
        "invalid decode altered later valid decode",
    )?;
    Ok(())
}

#[test]
fn invalid_member_and_unobserved_completion_are_rejected() -> Result<(), Box<dyn Error>> {
    let mut invalid_member = fixture()?;
    let resource_count = invalid_member.resource_count;
    let member = invalid_member
        .scopes
        .first_mut()
        .and_then(|scope| scope.members.first_mut())
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "fixture member missing"))?;
    *member = resource_count;
    require(
        invalid_member.validate() == Err(AuthorityCodecError::Invalid("invalid scope evidence")),
        "out-of-range resource membership accepted",
    )?;

    let mut unobserved_completion = fixture()?;
    let scope = unobserved_completion
        .scopes
        .first_mut()
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "fixture scope missing"))?;
    scope.completed_sweep_ids = vec![[0x99; 16]];
    require(
        unobserved_completion.validate()
            == Err(AuthorityCodecError::Invalid("invalid scope evidence")),
        "unobserved sweep marked complete",
    )?;
    Ok(())
}

#[test]
fn decoder_rejects_trailing_and_wrong_version_data() -> Result<(), Box<dyn Error>> {
    let mut encoded = fixture_bytes()?;
    encoded.push(0);
    require(
        AuthoritySnapshot::decode(&encoded) == Err(AuthorityCodecError::TrailingBytes),
        "trailing bytes accepted",
    )?;
    require(
        AuthoritySnapshot::decode(&[0x85, 0x02, 0, 0x80, 0x80, 0x80])
            == Err(AuthorityCodecError::Invalid("unsupported version")),
        "unknown version accepted",
    )?;
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(7391),
        ..ProptestConfig::default()
    })]

    #[test]
    fn every_truncation_and_varied_invalid_scope_indices_are_rejected(
        endpoint in 0usize..2,
        invalid_index in 2u8..24,
    ) {
        let encoded = fixture_bytes()
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        if encoded.is_empty() {
            return Err(TestCaseError::fail("encoded fixture unexpectedly empty"));
        }
        for end in 0..encoded.len() {
            let prefix = encoded
                .get(..end)
                .ok_or_else(|| TestCaseError::fail("truncation range invalid"))?;
            if AuthoritySnapshot::decode(prefix).is_ok() {
                return Err(TestCaseError::fail("truncated fixture decoded successfully"));
            }
        }

        let mut invalid = encoded;
        let locator = [0x81, 0x82, 0, 1];
        let occurrences = invalid
            .windows(locator.len())
            .filter(|window| *window == locator)
            .count();
        if occurrences != 1 {
            return Err(TestCaseError::fail("parent-child locator was not unique"));
        }
        let link_offset = invalid
            .windows(locator.len())
            .position(|window| *window == locator)
            .ok_or_else(|| TestCaseError::fail("parent-child locator missing"))?;
        let index_offset = link_offset
            .checked_add(2)
            .and_then(|offset| offset.checked_add(endpoint))
            .ok_or_else(|| TestCaseError::fail("scope index offset overflow"))?;
        let scope_index = invalid
            .get_mut(index_offset)
            .ok_or_else(|| TestCaseError::fail("scope index byte missing"))?;
        *scope_index = invalid_index;
        if AuthoritySnapshot::decode(&invalid)
            != Err(AuthorityCodecError::Invalid("parent link scope index out of range"))
        {
            return Err(TestCaseError::fail("decoder accepted an invalid scope index"));
        }
    }
}
