use vstd::prelude::*;

verus! {
    pub open spec fn valid_expired_preview(
        deployed: bool,
        now_ms: int,
        expires_at_ms: int,
        ownership_complete: bool,
        owner_present: bool,
        references_complete: bool,
        retain: bool,
        legal_hold: bool,
    ) -> bool {
        deployed
            && now_ms >= expires_at_ms + 86_400_000
            && ownership_complete
            && owner_present
            && references_complete
            && !retain
            && !legal_hold
    }

    pub proof fn expired_preview_requires_complete_unprotected_stack(
        deployed: bool,
        now_ms: int,
        expires_at_ms: int,
        ownership_complete: bool,
        owner_present: bool,
        references_complete: bool,
        retain: bool,
        legal_hold: bool,
    )
        requires valid_expired_preview(
            deployed,
            now_ms,
            expires_at_ms,
            ownership_complete,
            owner_present,
            references_complete,
            retain,
            legal_hold,
        ),
        ensures deployed
            && now_ms >= expires_at_ms + 86_400_000
            && ownership_complete
            && owner_present
            && references_complete
            && !retain
            && !legal_hold,
    {
    }
}
