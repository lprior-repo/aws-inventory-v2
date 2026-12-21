#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::{verus_spec, verus_verify};

use super::{
    AcceleratorState, AttachmentState, CheckId, CoreSignal, EvidenceState, NetworkEvidence,
    NetworkKind, ObservationEvidence, ScopeState, Signal, SignalState, Subject,
};

#[cfg_attr(inventory_verus, verus_verify)]
const fn accelerator_path_present(subject: Subject<'_>) -> bool {
    subject.related.listener_id.is_some()
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(super) fn related_path_valid(check_id: CheckId, subject: Subject<'_>) -> bool {
    match check_id {
        CheckId::Accelerator => {
            subject.related.listener_id.is_some() || subject.related.endpoint_group_id.is_none()
        }
        _ => true,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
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
                AcceleratorState::Unknown => SignalState::Unknown,
            },
        },
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(super) fn effective_signal(
    evidence: &NetworkEvidence<'_>,
    source: EvidenceState,
    provenance: EvidenceState,
    scope: Option<ScopeState>,
) -> Option<Signal> {
    let present = match evidence.subject {
        Some(subject) => accelerator_path_present(subject),
        None => false,
    };
    if evidence.check_id == CheckId::FirewallEndpoint
        && source == EvidenceState::Valid
        && provenance == EvidenceState::Valid
        && scope == Some(ScopeState::Complete)
    {
        if let Some(ObservationEvidence::Bound(observation)) = evidence.observation {
            if observation.provenance_valid {
                return Some(Signal::Firewall(
                    observation
                        .observed_attachment
                        .unwrap_or(AttachmentState::Unknown),
                ));
            }
        }
    }
    if evidence.check_id == CheckId::Accelerator
        && present
        && source == EvidenceState::Valid
        && provenance == EvidenceState::Valid
        && scope == Some(ScopeState::Complete)
        && matches!(
            evidence.signal,
            Some(Signal::Accelerator(AcceleratorState::Unused))
        )
    {
        Some(Signal::Accelerator(AcceleratorState::Active))
    } else {
        evidence.signal
    }
}
