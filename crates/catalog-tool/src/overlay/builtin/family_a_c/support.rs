use super::super::empty;
pub(super) use super::super::{name, path, service};
pub(super) use crate::classes::DenyReason;
pub(super) use crate::overlay::{
    Binding, FixedValue, Identity, ItemSelector, NameError, OperationOverlay, OverlayClass,
    Paginator, Scope, ServiceOverlay, TokenPair,
};

pub(super) fn read(
    items: &str,
    identity: Identity,
    scope: Scope,
    paginator: Paginator,
) -> Result<OperationOverlay, NameError> {
    Ok(OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(scope),
        items: Some(ItemSelector::parse(items)?),
        identity: Some(identity),
        paginator: Some(paginator),
        ..empty()
    })
}

pub(super) fn token(input: &str, output: &str) -> Result<Paginator, NameError> {
    Ok(Paginator::Token(TokenPair::new(
        path(input)?,
        path(output)?,
    )))
}

pub(super) fn deferred(reason: &str) -> OperationOverlay {
    OperationOverlay {
        class: Some(OverlayClass::Defer),
        defer_reason: Some(reason.to_owned()),
        ..empty()
    }
}

/// A reviewed operation whose request/identity binding is not yet approved.
/// The rendered text is the operator-facing defer reason.
struct MissingBinding<'a> {
    requires: &'a [&'a str],
    model: &'a str,
}

impl MissingBinding<'_> {
    fn render(&self) -> String {
        let requires = self.requires.join(", ");
        let model = self.model;
        format!(
            "Model requires {requires}. No complete safe request/identity binding is approved for this operation; arbitrary identifiers, credentials, payloads, or a single fixed namespace are not supplied. Model: {model}"
        )
    }
}

pub(super) fn deferred_missing_binding(requires: &[&str], model: &str) -> OperationOverlay {
    deferred(&MissingBinding { requires, model }.render())
}

pub(super) fn denied(reason: DenyReason) -> OperationOverlay {
    OperationOverlay {
        class: Some(OverlayClass::Deny(reason)),
        ..empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_binding_renders_the_reviewed_explanation_verbatim() {
        let overlay =
            deferred_missing_binding(&["analyzerArn", "ruleName"], "Creates an \"archive\" rule.");
        assert!(matches!(overlay.class, Some(OverlayClass::Defer)));
        assert_eq!(
            overlay.defer_reason.as_deref(),
            Some(
                "Model requires analyzerArn, ruleName. No complete safe request/identity binding is approved for this operation; arbitrary identifiers, credentials, payloads, or a single fixed namespace are not supplied. Model: Creates an \"archive\" rule."
            )
        );
    }
}
