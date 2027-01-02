#[cfg(not(inventory_verus))]
use super::super::decision::{CoreSignal, EvidenceState, NetworkKind, ScopeState, SignalState};
#[cfg(not(inventory_verus))]
use super::{
    AcceleratorState, AttachmentState, CheckId, NetworkEvidence, ObservationEvidence, Signal,
    Subject,
};

pub(super) fn related_path_valid(check_id: CheckId, subject: &Subject<'_>) -> bool {
    match check_id {
        CheckId::Accelerator => {
            subject.related.listener_id.is_some() || subject.related.endpoint_group_id.is_none()
        }
        _ => true,
    }
}

pub(super) fn core_signal(signal: Signal) -> CoreSignal {
    match signal {
        Signal::Firewall(state) => CoreSignal {
            kind: NetworkKind::FirewallEndpoint,
            state: match state {
                AttachmentState::Unattached => SignalState::Unattached,
                AttachmentState::Attached => SignalState::Attached,
                AttachmentState::Unknown => SignalState::Unknown,
            },
        },
        Signal::Accelerator(state) => CoreSignal {
            kind: NetworkKind::Accelerator,
            state: match state {
                AcceleratorState::Unused => SignalState::Unused,
                AcceleratorState::Active => SignalState::Active,
                AcceleratorState::Reserved => SignalState::Reserved,
                AcceleratorState::Unknown => SignalState::Unknown,
            },
        },
    }
}

fn evidence_complete(
    source: EvidenceState,
    provenance: EvidenceState,
    scope: Option<ScopeState>,
) -> bool {
    matches!(
        (source, provenance, scope),
        (
            EvidenceState::Valid,
            EvidenceState::Valid,
            Some(ScopeState::Complete)
        )
    )
}

pub(super) fn effective_signal(
    evidence: &NetworkEvidence<'_>,
    source: EvidenceState,
    provenance: EvidenceState,
    scope: Option<ScopeState>,
) -> Option<Signal> {
    if matches!(evidence.check_id, CheckId::FirewallEndpoint) {
        return Some(Signal::Firewall(firewall_attachment(
            evidence, source, provenance, scope,
        )));
    }
    if matches!(evidence.check_id, CheckId::Accelerator) {
        return Some(Signal::Accelerator(accelerator_state(
            evidence, source, provenance, scope,
        )));
    }
    evidence.signal
}

fn firewall_attachment(
    evidence: &NetworkEvidence<'_>,
    source: EvidenceState,
    provenance: EvidenceState,
    scope: Option<ScopeState>,
) -> AttachmentState {
    if !evidence_complete(source, provenance, scope) {
        return AttachmentState::Unknown;
    }
    let Some(ObservationEvidence::Bound(observation)) = evidence.observation else {
        return AttachmentState::Unknown;
    };
    match observation.observed_attachment() {
        Some(attachment) => attachment,
        None => AttachmentState::Unknown,
    }
}

fn accelerator_state(
    evidence: &NetworkEvidence<'_>,
    source: EvidenceState,
    provenance: EvidenceState,
    scope: Option<ScopeState>,
) -> AcceleratorState {
    if !evidence_complete(source, provenance, scope) {
        return AcceleratorState::Unknown;
    }
    match evidence.observation {
        Some(ObservationEvidence::Bound(observation)) => observation.accelerator_state(),
        _ => AcceleratorState::Unknown,
    }
}
