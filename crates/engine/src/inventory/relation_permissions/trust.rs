use super::PermissionError;
use inventory_core::{
    catalog::runtime::{CallablePlan, ResourceProjectionPlan, RuntimeCatalog},
    inventory::{
        AccountId, Edge, EdgeSource, Kind, Observation, Region, ResourceKey, ScalarType,
        UnresolvedReference,
    },
    record::{FieldId, KeyRef, ValueRef},
};

#[derive(Clone, Debug)]
pub(super) struct TrustRule {
    source: Kind,
    target: Kind,
    path: Box<[FieldId]>,
    summary_path: Box<[FieldId]>,
    prefix: &'static str,
}

pub(super) fn rules(
    catalog: &RuntimeCatalog<'_>,
    plan: &CallablePlan<'_>,
) -> Result<Vec<TrustRule>, PermissionError> {
    let Some(ResourceProjectionPlan::IamTrustSummary { path }) = plan.projection() else {
        return Ok(Vec::new());
    };
    let mut rules = Vec::new();
    for (kind, prefix) in [
        ("AWS::IAM::Role", "role"),
        ("AWS::IAM::User", "user"),
        ("AWS::IAM::SAMLProvider", "saml-provider"),
        ("AWS::IAM::OIDCProvider", "oidc-provider"),
    ] {
        let Some(schema) = catalog
            .schemas()
            .iter()
            .find(|schema| schema.kind().as_str() == kind)
        else {
            continue;
        };
        for column in schema.columns() {
            let [field] = column.path() else {
                continue;
            };
            if column.scalar() == ScalarType::Text && catalog.catalog().field_name(*field)? == "Arn"
            {
                rules.push(TrustRule {
                    source: plan.kind().clone(),
                    target: schema.kind().clone(),
                    path: column.path().into(),
                    prefix,
                    summary_path: path.clone(),
                });
            }
        }
    }
    Ok(rules)
}

impl TrustRule {
    pub(super) fn dependency_path(&self) -> &[FieldId] {
        &self.summary_path
    }
    pub(super) fn target_path(&self) -> &[FieldId] {
        &self.path
    }
    pub(super) fn target_kind(&self) -> &Kind {
        &self.target
    }

    pub(super) fn reference(&self, reference: &UnresolvedReference) -> bool {
        let target = &reference.target;
        reference.source == EdgeSource::ReviewedRule
            && reference.relation.as_str() == "DECLARES_TRUST"
            && reference.from.kind == self.source
            && target.kind() == &self.target
            && target.candidate_kinds().len() == 1
            && target.mode() == inventory_core::catalog::runtime::RelationTargetMode::SelectedFields
            && target.components().is_empty()
            && target.path() == self.path.as_ref()
            && self.owner(
                &reference.from,
                target.account(),
                target.region(),
                target.value().as_str(),
            )
    }

    pub(super) fn edge(&self, edge: &Edge) -> bool {
        edge.source == EdgeSource::ReviewedRule
            && edge.relation.as_str() == "DECLARES_TRUST"
            && edge.from.kind == self.source
            && edge.to.kind == self.target
            && self.owner(
                &edge.from,
                &edge.to.account,
                &edge.to.region,
                edge.to.id.as_str(),
            )
    }

    pub(super) fn declares(
        &self,
        source: &Observation,
        expected: &str,
    ) -> Result<bool, PermissionError> {
        let Some(ValueRef::Map(summary)) =
            super::scalar(source.record().root(), &self.summary_path)?
        else {
            return Ok(false);
        };
        let Some(ValueRef::List(statements)) = summary.get_name("trust_statements")? else {
            return Ok(false);
        };
        if statements.count()? > 128 {
            return Err(PermissionError::Invalid(
                "reviewed trust statement bound exceeded",
            ));
        }
        let mut principals = 0usize;
        for statement in statements.try_iter()? {
            if statement_matches(&statement?, expected, &mut principals)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub(super) fn target_matches(
        &self,
        target: &Observation,
        expected: &str,
    ) -> Result<bool, PermissionError> {
        Ok(
            matches!(super::scalar(target.record().root(), &self.path)?, Some(ValueRef::Text(value)) if value == expected),
        )
    }

    fn owner(&self, source: &ResourceKey, account: &AccountId, region: &Region, arn: &str) -> bool {
        if *region != Region::Global || !arn.is_ascii() || arn.len() > 4096 {
            return false;
        }
        let Some(partition) = source.id.as_str().split(':').nth(1) else {
            return false;
        };
        if !matches!(partition, "aws" | "aws-cn" | "aws-us-gov") {
            return false;
        }
        let mut parts = arn.splitn(6, ':');
        if parts.next() != Some("arn")
            || parts.next() != Some(partition)
            || parts.next() != Some("iam")
            || parts.next() != Some("")
            || parts.next() != Some(account.as_str())
        {
            return false;
        }
        let Some(resource) = parts.next() else {
            return false;
        };
        resource
            .split_once('/')
            .is_some_and(|(prefix, _)| prefix == self.prefix)
            && inventory_core::inventory::iam_principal_resource_kind(resource)
                .is_some_and(|kind| kind.canonical_kind() == self.target.as_str())
    }
}

fn statement_matches(
    statement: &ValueRef<'_>,
    expected: &str,
    principals: &mut usize,
) -> Result<bool, PermissionError> {
    let ValueRef::Map(map_statement) = statement else {
        return Err(PermissionError::Invalid("invalid reviewed trust statement"));
    };
    if !matches!(
        map_statement.get_name("effect")?,
        Some(ValueRef::Text("Allow"))
    ) {
        return Ok(false);
    }
    let Some(ValueRef::Map(values)) = map_statement.get_name("principals")? else {
        return Ok(false);
    };
    for entry in values.try_iter()? {
        let (kind, resolved_values) = entry?;
        if !matches!(kind, KeyRef::Name("AWS" | "Federated")) {
            continue;
        }
        let ValueRef::List(list_values) = resolved_values else {
            return Err(PermissionError::Invalid(
                "invalid reviewed trust principal list",
            ));
        };
        *principals =
            principals
                .checked_add(list_values.count()?)
                .ok_or(PermissionError::Invalid(
                    "reviewed trust principal overflow",
                ))?;
        if *principals > 256 {
            return Err(PermissionError::Invalid(
                "reviewed trust principal bound exceeded",
            ));
        }
        for value in list_values.try_iter()? {
            if matches!(value?, ValueRef::Text(text_value) if text_value == expected) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_core::catalog::runtime::RelationTargetMode;
    use inventory_core::inventory::{ReferenceTarget, ReferenceTargetInput, Relation, ResourceId};

    type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

    #[test]
    fn given_iam_trust_evidence_when_provenance_is_not_reviewed_rule_then_it_is_rejected()
    -> TestResult {
        let account = AccountId::parse("123456789012")?;
        let role = ResourceKey {
            account: account.clone(),
            region: Region::Global,
            kind: Kind::parse("AWS::IAM::Role")?,
            id: ResourceId::parse("arn:aws:iam::123456789012:role/source")?,
        };
        let user = ResourceKey {
            account: account.clone(),
            region: Region::Global,
            kind: Kind::parse("AWS::IAM::User")?,
            id: ResourceId::parse("arn:aws:iam::123456789012:user/target")?,
        };
        let field = FieldId::new(1)?;
        let rule = TrustRule {
            source: role.kind.clone(),
            target: user.kind.clone(),
            path: vec![field].into_boxed_slice(),
            summary_path: vec![FieldId::new(2)?].into_boxed_slice(),
            prefix: "user",
        };
        let reference = |source| -> TestResult<UnresolvedReference> {
            Ok(UnresolvedReference {
                from: role.clone(),
                relation: Relation::parse("DECLARES_TRUST")?,
                source,
                target: ReferenceTarget::typed(ReferenceTargetInput {
                    account: account.clone(),
                    region: Region::Global,
                    kind: user.kind.clone(),
                    path: vec![field],
                    value: user.id.clone(),
                    mode: RelationTargetMode::SelectedFields,
                })?,
            })
        };
        let edge = |source| -> TestResult<Edge> {
            Ok(Edge {
                from: role.clone(),
                to: user.clone(),
                relation: Relation::parse("DECLARES_TRUST")?,
                source,
            })
        };

        assert!(rule.reference(&reference(EdgeSource::ReviewedRule)?));
        assert!(rule.edge(&edge(EdgeSource::ReviewedRule)?));
        for source in [EdgeSource::Model, EdgeSource::InferredExact] {
            assert!(!rule.reference(&reference(source)?));
            assert!(!rule.edge(&edge(source)?));
        }
        Ok(())
    }
}
