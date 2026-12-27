use super::super::lowering;
pub(super) use super::super::lowering::{deferred, denied};
pub(super) use super::super::{name, path, service};
pub(super) use crate::classes::DenyReason;
pub(super) use crate::overlay::{
    Binding, FixedValue, Identity, NameError, OperationOverlay, OverlayClass, Paginator, Scope,
    ServiceOverlay,
};

pub(super) fn read(
    items: &str,
    identity: Identity,
    scope: Scope,
    paginator: Paginator,
) -> Result<OperationOverlay, NameError> {
    lowering::operation(OverlayClass::Enumerate, scope, items, identity, paginator)
}

pub(super) fn token(input: &str, output: &str) -> Result<Paginator, NameError> {
    lowering::token(path, input, output)
}

pub(super) fn list_keyed_items(
    key: &str,
    items: &str,
    cursor: &str,
) -> Result<OperationOverlay, NameError> {
    Ok(OperationOverlay {
        queryable: vec![path(key)?],
        ..read(
            items,
            Identity::Key(vec![path(key)?]),
            Scope::Region,
            token(cursor, cursor)?,
        )?
    })
}

pub(super) fn reviewed_service<const N: usize>(
    name: &str,
    reviewed: [Vec<(&str, OperationOverlay)>; N],
) -> Result<ServiceOverlay, NameError> {
    service(name, reviewed.into_iter().flatten().collect())
}

pub(super) fn model_deferred_service<const N: usize>(
    name: &str,
    reviewed: [Vec<(&str, OperationOverlay)>; N],
    names: &[&str],
) -> Result<ServiceOverlay, NameError> {
    let deferred = names
        .iter()
        .map(|operation| (*operation, crate::overlay::model_defer::deferred()));
    service(
        name,
        reviewed.into_iter().flatten().chain(deferred).collect(),
    )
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
            "Model requires {requires}. {} Model: {model}",
            crate::overlay::model_defer::REASON
        )
    }
}

pub(super) fn deferred_missing_binding(requires: &[&str], model: &str) -> OperationOverlay {
    deferred(&MissingBinding { requires, model }.render())
}

pub(super) fn reviewed_missing_binding(
    name: &'static str,
    requires: &[&str],
    model: &str,
) -> (&'static str, OperationOverlay) {
    (name, deferred_missing_binding(requires, model))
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
