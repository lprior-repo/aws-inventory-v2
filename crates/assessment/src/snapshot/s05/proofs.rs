use super::decision::{
    MAX_CANDIDATES, MAX_EVIDENCE_KEYS, ambiguous_admitted, candidate_kind_admitted,
    endpoint_matches, evidence_admitted, evidence_count_admitted, path_admitted,
    resolution_admitted, resolution_shape_admitted, resolved_outcome_admitted, status_admitted,
    traceable_sources,
};

#[kani::proof]
#[kani::unwind(8)]
fn ambiguous_target_stays_unresolved_across_adjacent_and_invalid_codes() {
    let status: u8 = kani::any();
    let candidates: usize = kani::any();
    let valid: bool = kani::any();
    let shape = resolution_shape_admitted(status, candidates);
    let admitted = resolution_admitted(status, candidates, valid);
    assert!(admitted == (shape && valid));
    assert!(
        shape
            == ((status == 1 && candidates == 1)
                || (status == 2 && candidates >= 2 && candidates <= MAX_CANDIDATES)
                || (status == 3 && candidates == 0))
    );
    if admitted {
        assert!(status_admitted(status));
        assert!(valid);
    }
    if admitted && status == 2 {
        assert!(candidates >= 2);
        assert!(ambiguous_admitted(candidates, valid));
        assert!(!resolution_admitted(1, candidates, valid));
        assert!(!resolution_shape_admitted(1, candidates));
    }
    kani::cover!(admitted && status == 1 && candidates == 1 && valid);
    kani::cover!(admitted && status == 2 && candidates == 2 && valid);
    kani::cover!(admitted && status == 2 && candidates == MAX_CANDIDATES && valid);
    kani::cover!(admitted && status == 3 && candidates == 0 && valid);
    kani::cover!(!admitted && status == 2 && candidates == 1 && valid);
    kani::cover!(!admitted && status == 0 && candidates == 1 && valid);
    kani::cover!(!admitted && status == 4 && candidates == 2 && valid);
    kani::cover!(!admitted && status == 2 && candidates == 65 && valid);
    kani::cover!(!admitted && status == 1 && candidates == 2 && valid);
    kani::cover!(!admitted && status == 3 && candidates == 1 && valid);
    kani::cover!(!admitted && status == 2 && candidates == 2 && !valid);
    kani::cover!(!admitted && status == 1 && candidates == 1 && !valid);
}

#[kani::proof]
#[kani::unwind(8)]
fn broken_endpoint_cannot_resolve_and_two_sources_remain_traceable() {
    let target_valid: bool = kani::any();
    let endpoint_valid: bool = kani::any();
    let account: bool = kani::any();
    let region: bool = kani::any();
    let kind: bool = kani::any();
    let canonical: bool = kani::any();
    let mode: u8 = kani::any();

    let matches = endpoint_matches(mode, account, region, kind, canonical);
    assert!(matches == (account && region && kind && (mode != 4 || canonical)));
    let resolved = resolved_outcome_admitted(
        target_valid,
        endpoint_valid,
        account,
        region,
        kind,
        mode,
        canonical,
    );
    assert!(
        resolved
            == (target_valid
                && endpoint_valid
                && account
                && region
                && kind
                && (mode != 4 || canonical))
    );
    if !endpoint_valid {
        assert!(!resolved);
    }
    if !target_valid {
        assert!(!resolved);
    }
    if !kind {
        assert!(!resolved);
    }
    if mode == 4 && !canonical {
        assert!(!resolved);
    }
    if resolved {
        assert!(endpoint_valid && target_valid);
        assert!(matches);
    }
    kani::cover!(resolved && target_valid && endpoint_valid && account && region && kind);
    kani::cover!(
        resolved
            && target_valid
            && endpoint_valid
            && mode == 4
            && canonical
            && account
            && region
            && kind
    );
    kani::cover!(!resolved && !endpoint_valid && target_valid && account && region && kind);
    kani::cover!(!resolved && !target_valid && endpoint_valid && account && region && kind);
    kani::cover!(
        !resolved
            && endpoint_valid
            && target_valid
            && mode == 4
            && !canonical
            && account
            && region
            && kind
    );
    kani::cover!(matches && mode == 0 && !canonical && account && region && kind);
    kani::cover!(!matches && !account && region && kind);
    kani::cover!(!matches && account && !region && kind);
    kani::cover!(!matches && account && region && !kind);

    let count: usize = kani::any();
    let ordered: bool = kani::any();
    let evidence = evidence_admitted(count, ordered);
    let count_admitted = evidence_count_admitted(count);
    let traceable = traceable_sources(count, ordered);
    assert!(count_admitted == (count >= 1 && count <= MAX_EVIDENCE_KEYS));
    assert!(evidence == (count_admitted && ordered));
    assert!(traceable == (count >= 2 && count <= MAX_EVIDENCE_KEYS && ordered));
    assert!(traceable ==> count >= 2);
    assert!(traceable ==> evidence);
    kani::cover!(traceable && ordered && count == 2);
    kani::cover!(traceable && ordered && count == MAX_EVIDENCE_KEYS);
    kani::cover!(evidence && !traceable && ordered && count == 1);
    kani::cover!(!evidence && count == 0 && ordered);
    kani::cover!(!evidence && ordered && count == 65);
    kani::cover!(!evidence && !ordered && count == 2);
    kani::cover!(!evidence && ordered && count == 255);
}

#[kani::proof]
#[kani::unwind(8)]
fn path_candidate_and_evidence_bounds_reject_adjacent_values() {
    let mode: u8 = kani::any();
    let length: usize = kani::any();
    let path_ok = path_admitted(mode, length);
    assert!(
        path_ok
            == (((mode == 0 || mode == 2) && length >= 1 && length <= 8)
                || ((mode == 1 || mode == 3 || mode == 4) && length == 0))
    );
    kani::cover!(path_ok && mode == 0 && length == 1);
    kani::cover!(path_ok && mode == 0 && length == 8);
    kani::cover!(!path_ok && mode == 0 && length == 9);
    kani::cover!(path_ok && mode == 4 && length == 0);
    kani::cover!(!path_ok && mode == 4 && length == 1);
    kani::cover!(!path_ok && mode == 5 && length == 0);
    kani::cover!(!path_ok && mode == 255 && length == 8);

    let count: usize = kani::any();
    let ordered: bool = kani::any();
    let primary: bool = kani::any();
    let kinds_ok = candidate_kind_admitted(count, ordered, primary);
    assert!(kinds_ok == (count >= 1 && count <= MAX_CANDIDATES && ordered && primary));
    kani::cover!(kinds_ok && count == 1 && ordered && primary);
    kani::cover!(kinds_ok && count == MAX_CANDIDATES && ordered && primary);
    kani::cover!(!kinds_ok && count == 0 && ordered && primary);
    kani::cover!(!kinds_ok && count == 65 && ordered && primary);
    kani::cover!(!kinds_ok && count == 1 && !ordered && primary);
    kani::cover!(!kinds_ok && count == 1 && ordered && !primary);
    kani::cover!(!kinds_ok && count == 255 && ordered && primary);

    let keys_ok = evidence_admitted(count, ordered);
    assert!(keys_ok == (count >= 1 && count <= MAX_EVIDENCE_KEYS && ordered));
    kani::cover!(keys_ok && count == 1 && ordered);
    kani::cover!(keys_ok && count == MAX_EVIDENCE_KEYS && ordered);
    kani::cover!(!keys_ok && count == 0 && ordered);
    kani::cover!(!keys_ok && count == 65 && ordered);
    kani::cover!(!keys_ok && count == 1 && !ordered);
    kani::cover!(!keys_ok && count == 255 && ordered);
}
