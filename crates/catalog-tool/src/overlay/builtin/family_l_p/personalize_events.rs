use crate::classes::DenyReason;

define_overlay! { "personalize-events";
    deny(DenyReason::Mutating) => [PutActionInteractions, PutActions, PutEvents, PutItems, PutUsers],
}
