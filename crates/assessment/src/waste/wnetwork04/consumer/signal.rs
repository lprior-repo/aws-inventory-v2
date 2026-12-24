#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::{proof, verus_spec, verus_verify};

#[cfg(not(inventory_verus))]
use super::super::decision::{CoreSignal, EvidenceState, NetworkKind, ScopeState, SignalState};
#[cfg(not(inventory_verus))]
use super::{
    AcceleratorState, AttachmentState, CheckId, NetworkEvidence, ObservationEvidence, Signal,
    Subject,
};
#[cfg(inventory_verus)]
use crate::wnetwork04::decision::{
    CoreSignal, EvidenceState, NetworkKind, ScopeState, SignalState,
};
#[cfg(inventory_verus)]
use crate::wnetwork04::{
    AcceleratorState, AttachmentState, BoundObservation, CheckId, NetworkEvidence,
    ObservationEvidence, Signal, Subject,
};

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == super::related_path_valid_spec(check_id, subject)))]
pub(super) fn related_path_valid(check_id: CheckId, subject: Subject<'_>) -> bool {
    match check_id {
        CheckId::Accelerator => {
            subject.related.listener_id.is_some() || subject.related.endpoint_group_id.is_none()
        }
        _ => true,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == super::core_signal_spec(signal)))]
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
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == super::effective_signal_spec(*evidence, source, provenance, scope)))]
pub(super) fn effective_signal(
    evidence: &NetworkEvidence<'_>,
    source: EvidenceState,
    provenance: EvidenceState,
    scope: Option<ScopeState>,
) -> Option<Signal> {
    if evidence.check_id == CheckId::FirewallEndpoint {
        let attachment = if source == EvidenceState::Valid
            && provenance == EvidenceState::Valid
            && scope == Some(ScopeState::Complete)
        {
            match evidence.observation {
                Some(ObservationEvidence::Bound(observation)) => observation
                    .observed_attachment()
                    .unwrap_or(AttachmentState::Unknown),
                _ => AttachmentState::Unknown,
            }
        } else {
            AttachmentState::Unknown
        };
        let result = Some(Signal::Firewall(attachment));
        #[cfg(inventory_verus)]
        proof! {
            reveal(super::effective_signal_spec);
            reveal(BoundObservation::observed_attachment_spec);
            assert(result == super::effective_signal_spec(*evidence, source, provenance, scope));
        }
        return result;
    }
    if evidence.check_id == CheckId::Accelerator {
        let state = if source == EvidenceState::Valid
            && provenance == EvidenceState::Valid
            && scope == Some(ScopeState::Complete)
        {
            match evidence.observation {
                Some(ObservationEvidence::Bound(observation)) => {
                    let has_listeners = observation.endpoint_group_inventory_has_listeners();
                    let has_items = observation.endpoint_group_inventory_has_items();
                    let empty = observation.endpoint_group_inventory_empty();
                    #[cfg(inventory_verus)]
                    proof! {
                        reveal(super::effective_signal_spec);
                        assert(has_listeners == observation.endpoint_inventory_has_listeners_spec());
                        assert(has_items == observation.endpoint_inventory_has_items_spec());
                        assert(empty == observation.endpoint_inventory_empty_spec());
                    }
                    if has_listeners || has_items {
                        AcceleratorState::Active
                    } else if empty {
                        AcceleratorState::Unused
                    } else {
                        AcceleratorState::Unknown
                    }
                }
                _ => AcceleratorState::Unknown,
            }
        } else {
            AcceleratorState::Unknown
        };
        let result = Some(Signal::Accelerator(state));
        #[cfg(inventory_verus)]
        proof! {
            reveal(super::effective_signal_spec);
            reveal(BoundObservation::endpoint_inventory_empty_spec);
            reveal(BoundObservation::endpoint_inventory_has_listeners_spec);
            reveal(BoundObservation::endpoint_inventory_has_items_spec);
            assert(result == super::effective_signal_spec(*evidence, source, provenance, scope));
        }
        return result;
    }
    let result = evidence.signal;
    #[cfg(inventory_verus)]
    proof! {
        reveal(super::effective_signal_spec);
        assert(result == super::effective_signal_spec(*evidence, source, provenance, scope));
    }
    result
}
