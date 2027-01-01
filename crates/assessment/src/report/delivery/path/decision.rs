#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::refined_by(code: int))]
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathDecision {
    #[cfg_attr(flux, flux::variant(PathDecision[0]))]
    Accepted,
    #[cfg_attr(flux, flux::variant(PathDecision[1]))]
    AbsolutePath,
    #[cfg_attr(flux, flux::variant(PathDecision[2]))]
    ParentTraversal,
    #[cfg_attr(flux, flux::variant(PathDecision[3]))]
    InvalidComponent,
    #[cfg_attr(flux, flux::variant(PathDecision[4]))]
    DisallowedExtension,
    #[cfg_attr(flux, flux::variant(PathDecision[5]))]
    EmptyStem,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(decision => ensures
    (decision == PathDecision::Accepted) == (!absolute && !parent_traversal && components_valid && extension_allowed && stem_nonempty),
    (decision == PathDecision::AbsolutePath) == absolute,
    (decision == PathDecision::ParentTraversal) == (!absolute && parent_traversal),
    (decision == PathDecision::InvalidComponent) == (!absolute && !parent_traversal && !components_valid),
    (decision == PathDecision::DisallowedExtension) == (!absolute && !parent_traversal && components_valid && !extension_allowed),
    (decision == PathDecision::EmptyStem) == (!absolute && !parent_traversal && components_valid && extension_allowed && !stem_nonempty),
))]
#[cfg_attr(flux, flux::sig(fn(absolute: bool, parent_traversal: bool, components_valid: bool, extension_allowed: bool, stem_nonempty: bool) -> PathDecision[if absolute { 1 } else if parent_traversal { 2 } else if !components_valid { 3 } else if !extension_allowed { 4 } else if !stem_nonempty { 5 } else { 0 }]))]
#[must_use]
pub fn classify_path_facts(
    absolute: bool,
    parent_traversal: bool,
    components_valid: bool,
    extension_allowed: bool,
    stem_nonempty: bool,
) -> PathDecision {
    if absolute {
        return PathDecision::AbsolutePath;
    }
    if parent_traversal {
        return PathDecision::ParentTraversal;
    }
    if !components_valid {
        return PathDecision::InvalidComponent;
    }
    if !extension_allowed {
        return PathDecision::DisallowedExtension;
    }
    if !stem_nonempty {
        return PathDecision::EmptyStem;
    }
    PathDecision::Accepted
}
