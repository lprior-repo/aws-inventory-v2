use super::{FmtWrite, RenderError};
use crate::evidence::fact::{CoverageClass, NextAction, ReasonCode};
use crate::snapshot::s05::ResolutionStatus;

pub(super) fn status_label(status: ResolutionStatus) -> &'static str {
    match status {
        ResolutionStatus::Unresolved => "unresolved",
        ResolutionStatus::UnverifiedClaim => "unverified claim",
        ResolutionStatus::VerifiedResolved => "verified resolved",
        ResolutionStatus::VerifiedAmbiguous => "verified ambiguous",
    }
}

pub(super) fn status_class(status: ResolutionStatus) -> &'static str {
    match status {
        ResolutionStatus::Unresolved => "unresolved",
        ResolutionStatus::UnverifiedClaim => "unverified-claim",
        ResolutionStatus::VerifiedResolved => "verified-resolved",
        ResolutionStatus::VerifiedAmbiguous => "verified-ambiguous",
    }
}

pub(super) fn coverage_label(value: CoverageClass) -> &'static str {
    match value {
        CoverageClass::Fresh => "fresh",
        CoverageClass::Stale => "stale",
        CoverageClass::Partial => "partial",
        CoverageClass::NoCoverage => "no-coverage",
        CoverageClass::Unreadable => "unreadable",
    }
}

pub(super) fn reason_label(value: ReasonCode) -> &'static str {
    match value {
        ReasonCode::FieldAbsent => "field-absent",
        ReasonCode::PartialCoverage => "partial-coverage",
        ReasonCode::StaleWindow => "stale-window",
        ReasonCode::SourceUnreadable => "source-unreadable",
        ReasonCode::RuleVersionMismatch => "rule-version-mismatch",
        ReasonCode::SuppressionExpired => "suppression-expired",
        ReasonCode::None => "none",
    }
}

pub(super) fn next_action_label(value: NextAction) -> &'static str {
    match value {
        NextAction::Assess => "assess",
        NextAction::Refresh => "refresh",
        NextAction::CollectMissing => "collect-missing",
        NextAction::RestoreAccess => "restore-access",
        NextAction::ReviewRule => "review-rule",
        NextAction::ReviewSuppression => "review-suppression",
        NextAction::ReviewEligibility => "review-eligibility",
        NextAction::ResolveScope => "resolve-scope",
    }
}

pub(super) fn hex_digit(value: u8) -> Result<char, RenderError> {
    const HEX_DIGITS: &[u8; 16] = b"0123456789abcdef";
    HEX_DIGITS
        .get(usize::from(value))
        .copied()
        .map(char::from)
        .ok_or(RenderError::SizeOverflow)
}

pub(super) fn escaped_bytes(output: &mut impl FmtWrite, value: &[u8]) -> Result<(), RenderError> {
    for byte in value {
        output
            .write_char(hex_digit(byte >> 4)?)
            .map_err(|_| RenderError::SizeOverflow)?;
        output
            .write_char(hex_digit(byte & 0x0f)?)
            .map_err(|_| RenderError::SizeOverflow)?;
    }
    Ok(())
}

pub(super) fn write_hex(output: &mut impl FmtWrite, value: &[u8]) -> Result<(), RenderError> {
    escaped_bytes(output, value)
}
