use vstd::prelude::*;

use super::{DeclarationAssociation, SourceKey, SourceKind};

verus! {
    pub open spec fn source_identity_matches(
        expected: SourceKey<'_>,
        expected_kind: SourceKind,
        actual: SourceKey<'_>,
        actual_kind: SourceKind,
    ) -> bool {
        expected.repository@ == actual.repository@
            && expected.revision@ == actual.revision@
            && expected.path@ == actual.path@
            && expected_kind == actual_kind
    }

    pub closed spec fn linked_matches<'declaration, 'path, 'source, D>(
        result: DeclarationAssociation<'declaration, 'path, 'source, D>,
        declaration: &'declaration D,
        source: SourceKey<'source>,
        kind: SourceKind,
    ) -> bool {
        match result {
            DeclarationAssociation::SourceLinked(linked) =>
                linked.payload().0 == declaration
                    && source_identity_matches(linked.payload().1, linked.payload().2, source, kind),
            DeclarationAssociation::SourceUnknown { .. } => false,
        }
    }

    pub closed spec fn unknown_matches<'declaration, 'path, 'source, D>(
        result: DeclarationAssociation<'declaration, 'path, 'source, D>,
        declaration: &'declaration D,
        artifact_path: &'path str,
    ) -> bool {
        match result {
            DeclarationAssociation::SourceLinked(_) => false,
            DeclarationAssociation::SourceUnknown {
                declaration: found,
                artifact_path: found_path,
            } => found == declaration && found_path@ == artifact_path@,
        }
    }
}
