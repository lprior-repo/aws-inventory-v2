use super::{CallablePlan, RuntimeCatalogError};
use crate::catalog::runtime::{
    BindingPlan, BindingSource, ContextSource, Emission, IdentityBranchPlan, IdentityChoicePlan,
    IdentityFieldPlan, IdentityLeafPlan, IdentityPart, IdentityPlan, IdentityPredicatePlan,
    ItemPlan, KindNamePath, PlanPurpose, SelectionKind,
};
use crate::record::FieldId;

impl CallablePlan<'_> {
    pub(in crate::catalog::runtime) fn is_detail_of(
        &self,
        parent: &Self,
        name: Option<&KindNamePath>,
    ) -> bool {
        let op = self.operation_name();
        if !(op.starts_with("Get") || op.starts_with("Describe"))
            || !resource(self)
            || !resource(parent)
            || self.service_name() != parent.service_name()
            || self.scope() != parent.scope()
            || self.kind() != parent.kind()
            || self.classification().is_some()
            || parent.classification().is_some()
            || !self.branches().is_empty()
            || !parent.branches().is_empty()
            || self.resource_emissions().len() != 1
            || !self.pagination().tokens.is_empty()
            || !self
                .bindings()
                .iter()
                .all(|binding| matches!(binding.source, BindingSource::Operation { .. }))
            || !self.has_exclusive_skip_bindings(parent, None)
            || !self.single_record()
        {
            return false;
        }
        let bound = |path: &[FieldId]| {
            self.bindings().iter().any(|binding| {
                matches!(&binding.source, BindingSource::Operation { path: source, .. }
                    if source.as_ref() == path)
            })
        };
        match (parent.identity(), self.identity()) {
            (IdentityPlan::Key(paths), IdentityPlan::Key(_)) => {
                (self.identity() == parent.identity() || echoes_key(self, parent))
                    && !paths.is_empty()
                    && paths.iter().all(|path| bound(path))
            }
            (IdentityPlan::Arn(path), IdentityPlan::Arn(_)) => {
                bound(path)
                    || (self.identity() == parent.identity()
                        && (name.is_some_and(|item_name| bound(&item_name.path))
                            || self.bound_resource_name(parent)))
            }
            (IdentityPlan::Template(parts), IdentityPlan::Arn(_)) => {
                arn_domain(parent.identity())
                    && parts
                        .iter()
                        .any(|part| matches!(part, IdentityPart::Field(_)))
                    && parts.iter().all(|part| match part {
                        IdentityPart::Field(path) => bound(path),
                        IdentityPart::Literal(_)
                        | IdentityPart::Partition
                        | IdentityPart::Account
                        | IdentityPart::Region => true,
                    })
            }
            (IdentityPlan::Key(_), IdentityPlan::Arn(_))
            | (IdentityPlan::Key(_), IdentityPlan::Template(_))
            | (IdentityPlan::Key(_), IdentityPlan::Choice(_))
            | (IdentityPlan::Key(_), IdentityPlan::CorrelatedKey(_))
            | (IdentityPlan::Key(_), IdentityPlan::MapArn { .. })
            | (IdentityPlan::Arn(_), IdentityPlan::Key(_))
            | (IdentityPlan::Arn(_), IdentityPlan::Template(_))
            | (IdentityPlan::Arn(_), IdentityPlan::Choice(_))
            | (IdentityPlan::Arn(_), IdentityPlan::CorrelatedKey(_))
            | (IdentityPlan::Arn(_), IdentityPlan::MapArn { .. })
            | (IdentityPlan::Template(_), IdentityPlan::Key(_))
            | (IdentityPlan::Template(_), IdentityPlan::Template(_))
            | (IdentityPlan::Template(_), IdentityPlan::Choice(_))
            | (IdentityPlan::Template(_), IdentityPlan::CorrelatedKey(_))
            | (IdentityPlan::Template(_), IdentityPlan::MapArn { .. })
            | (IdentityPlan::Choice(_), IdentityPlan::Key(_))
            | (IdentityPlan::Choice(_), IdentityPlan::Arn(_))
            | (IdentityPlan::Choice(_), IdentityPlan::Template(_))
            | (IdentityPlan::Choice(_), IdentityPlan::Choice(_))
            | (IdentityPlan::Choice(_), IdentityPlan::CorrelatedKey(_))
            | (IdentityPlan::Choice(_), IdentityPlan::MapArn { .. })
            | (IdentityPlan::CorrelatedKey(_), IdentityPlan::Key(_))
            | (IdentityPlan::CorrelatedKey(_), IdentityPlan::Arn(_))
            | (IdentityPlan::CorrelatedKey(_), IdentityPlan::Template(_))
            | (IdentityPlan::CorrelatedKey(_), IdentityPlan::Choice(_))
            | (IdentityPlan::CorrelatedKey(_), IdentityPlan::CorrelatedKey(_))
            | (IdentityPlan::CorrelatedKey(_), IdentityPlan::MapArn { .. })
            | (IdentityPlan::MapArn { .. }, IdentityPlan::Key(_))
            | (IdentityPlan::MapArn { .. }, IdentityPlan::Arn(_))
            | (IdentityPlan::MapArn { .. }, IdentityPlan::Template(_))
            | (IdentityPlan::MapArn { .. }, IdentityPlan::Choice(_))
            | (IdentityPlan::MapArn { .. }, IdentityPlan::CorrelatedKey(_))
            | (IdentityPlan::MapArn { .. }, IdentityPlan::MapArn { .. }) => false,
        }
    }

    fn bound_resource_name(&self, parent: &Self) -> bool {
        let name = match (
            self.service_name(),
            parent.operation_name(),
            self.operation_name(),
        ) {
            ("lambda", "ListFunctions", "GetFunctionConfiguration") => "FunctionName",
            ("iam", "ListRoles", "GetRole") => "RoleName",
            ("iam", "ListUsers", "GetUser") => "UserName",
            ("iam", "ListInstanceProfiles", "GetInstanceProfile") => "InstanceProfileName",
            _ => return false,
        };
        let [binding] = self.bindings() else {
            return false;
        };
        let BindingSource::Operation { path, .. } = &binding.source else {
            return false;
        };
        matches!(path.as_ref(), [field] if binding.path == *path
            && matches!(self.service().field_name(*field), Ok(actual) if actual == name))
    }

    fn single_record(&self) -> bool {
        match self.items() {
            ItemPlan::Root
            | ItemPlan::Select {
                kind: SelectionKind::Structure,
                ..
            } => true,
            ItemPlan::Path(path) => {
                let Ok(output) = self.operation().output() else {
                    return false;
                };
                let service = self.service();
                matches!(
                    super::tags::resolve(&service, output, path)
                        .and_then(|target| super::tags::target_kind(service, target)),
                    Ok("structure")
                )
            }
            ItemPlan::Select { .. } | ItemPlan::Nested { .. } => false,
        }
    }
}

type OperationKey<'a> = (&'a str, &'a str);

pub(super) struct PlanIndex<'a>(Vec<(OperationKey<'a>, usize)>);

impl<'a> PlanIndex<'a> {
    fn new(
        keys: impl ExactSizeIterator<Item = OperationKey<'a>>,
    ) -> Result<Self, RuntimeCatalogError> {
        let mut entries = Vec::new();
        entries
            .try_reserve_exact(keys.len())
            .map_err(|_| RuntimeCatalogError::Bounds)?;
        entries.extend(keys.enumerate().map(|(index, key)| (key, index)));
        entries.sort_unstable();
        entries.dedup_by_key(|(key, _)| *key);
        Ok(Self(entries))
    }

    pub(super) fn get(&self, service: &str, operation: &str) -> Option<usize> {
        let Ok(position) = self
            .0
            .binary_search_by(|(candidate, _)| candidate.cmp(&(service, operation)))
        else {
            return None;
        };
        self.0.get(position).map(|(_, index)| *index)
    }
}

#[test]
fn plan_index_preserves_first_match_and_service_boundary() -> Result<(), RuntimeCatalogError> {
    let keys = [("b", "get"), ("a", "list"), ("a", "get"), ("b", "get")];
    let index = PlanIndex::new(keys.into_iter())?;
    assert_eq!(index.get("a", "get"), Some(2));
    assert_eq!(index.get("b", "get"), Some(0));
    assert_eq!(index.get("b", "list"), None);
    assert_eq!(PlanIndex::new(std::iter::empty())?.get("a", "get"), None);
    Ok(())
}

pub(super) fn validate(plans: &mut [CallablePlan<'_>]) -> Result<(), RuntimeCatalogError> {
    let indices = PlanIndex::new(
        plans
            .iter()
            .map(|plan| (plan.service_name(), plan.operation_name())),
    )?;
    let tag_updates = super::tag_endpoint::validate_parents(plans, &indices)?;
    super::routing::validate_plans(plans, &indices)?;
    super::context::validate(plans, &indices)?;
    super::row_policy::validate_parents(plans, &indices)?;
    let candidates = prior_resource_indices(plans)?;
    plans.iter().enumerate().try_for_each(|(index, plan)| {
        if !resource(plan) {
            return Ok(());
        }
        let kind = plan.kind().as_str();
        prior_same_kind(&candidates, kind, index)?.try_for_each(|prior| {
            let other = plans.get(*prior).ok_or(RuntimeCatalogError::Bounds)?;
            if same_domain(plan, other) {
                Ok(())
            } else {
                Err(RuntimeCatalogError::Capability)
            }
        })
    })?;
    let depths = super::stages::depths(plans)?;
    drop(indices);
    drop(candidates);
    for (child_index, accepted) in tag_updates {
        let child = plans
            .get_mut(child_index)
            .ok_or(RuntimeCatalogError::Bounds)?;
        for (operation, kinds) in accepted {
            child.set_tag_endpoint_parent_kinds(&operation, kinds)?;
        }
    }
    plans.iter_mut().zip(depths).try_for_each(|(plan, depth)| {
        plan.set_facet_precedence(depth);
        Ok(())
    })
}

fn prior_resource_indices<'a>(
    plans: &'a [CallablePlan<'_>],
) -> Result<Vec<(&'a str, usize)>, RuntimeCatalogError> {
    let mut candidates = Vec::new();
    candidates
        .try_reserve(plans.len())
        .map_err(|_| RuntimeCatalogError::Bounds)?;
    candidates.extend(
        plans
            .iter()
            .enumerate()
            .filter(|(_, plan)| resource(plan))
            .map(|(index, plan)| (plan.kind().as_str(), index)),
    );
    candidates.sort_unstable_by_key(|(kind, index)| (*kind, *index));
    Ok(candidates)
}

fn prior_same_kind<'a>(
    candidates: &'a [(&'a str, usize)],
    kind: &str,
    index: usize,
) -> Result<impl Iterator<Item = &'a usize>, RuntimeCatalogError> {
    let first = candidates.partition_point(|(candidate, _)| *candidate < kind);
    Ok(candidates
        .get(first..)
        .ok_or(RuntimeCatalogError::Bounds)?
        .iter()
        .take_while(move |(candidate, _)| *candidate == kind)
        .take_while(move |(_, prior)| *prior < index)
        .map(|(_, prior)| prior))
}

fn resource(plan: &CallablePlan<'_>) -> bool {
    matches!(plan.purpose(), PlanPurpose::Enumeration) && plan.emission() == Emission::EmitMetadata
}

fn same_domain(left: &CallablePlan<'_>, right: &CallablePlan<'_>) -> bool {
    left.identity() == right.identity()
        || arn_domains(left.identity(), right.identity())
        || echoes_key(left, right)
        || echoes_key(right, left)
        || correlated_domain(left, right)
}

fn correlated_domain(left: &CallablePlan<'_>, right: &CallablePlan<'_>) -> bool {
    let (
        super::IdentityPlan::CorrelatedKey(left_fields),
        super::IdentityPlan::CorrelatedKey(right_fields),
    ) = (left.identity(), right.identity())
    else {
        return false;
    };
    correlated_fields(
        (left.service_name(), left.operation_name()),
        left_fields,
        (right.service_name(), right.operation_name()),
        right_fields,
    )
}

fn correlated_fields(
    left_owner: (&str, &str),
    left: &[IdentityFieldPlan],
    right_owner: (&str, &str),
    right: &[IdentityFieldPlan],
) -> bool {
    left.len() == right.len()
        && left.iter().zip(right).all(|(left_field, right_field)| {
            left_field == right_field
                || own_context(&left_owner, left_field)
                    .zip(own_context(&right_owner, right_field))
                    .is_some_and(|(left_member, right_member)| left_member == right_member)
        })
}

fn own_context<'a>(
    owner: &(&str, &str),
    field: &'a IdentityFieldPlan,
) -> Option<(ContextSource, &'a [FieldId])> {
    let IdentityFieldPlan::Context {
        service,
        operation,
        source,
        path,
    } = field
    else {
        return None;
    };
    ((service.as_ref(), operation.as_ref()) == *owner).then_some((*source, path))
}

fn echoes_key(detail: &CallablePlan<'_>, parent: &CallablePlan<'_>) -> bool {
    let (super::IdentityPlan::Key(detail_key), super::IdentityPlan::Key(parent_key)) =
        (detail.identity(), parent.identity())
    else {
        return false;
    };
    echoes(
        detail_key,
        detail.bindings(),
        (parent.service_name(), parent.operation_name()),
        parent_key,
    )
}

fn echoes(
    detail_key: &[Box<[FieldId]>],
    bindings: &[BindingPlan],
    parent: (&str, &str),
    parent_key: &[Box<[FieldId]>],
) -> bool {
    let ([detail_path], [parent_path]) = (detail_key, parent_key) else {
        return false;
    };
    bindings.iter().any(|binding| {
        binding.path == *detail_path
            && matches!(&binding.source, BindingSource::Operation { service, operation, path }
            if (service.as_ref(), operation.as_ref()) == parent && path == parent_path)
    })
}

fn arn_template(parts: &[IdentityPart]) -> bool {
    matches!(parts.first(), Some(IdentityPart::Literal(prefix)) if prefix.starts_with("arn:"))
        && parts
            .iter()
            .map(|part| match part {
                IdentityPart::Literal(value) => value.bytes().filter(|byte| *byte == b':').count(),
                IdentityPart::Field(_)
                | IdentityPart::Partition
                | IdentityPart::Account
                | IdentityPart::Region => 0,
            })
            .sum::<usize>()
            >= 5
}

fn arn_domains(left: &super::IdentityPlan, right: &super::IdentityPlan) -> bool {
    arn_domain(left)
        && arn_domain(right)
        && (sentinels(left).next().is_none()
            || sentinels(right).next().is_none()
            || sentinels(left).eq(sentinels(right)))
}

fn sentinels(identity: &super::IdentityPlan) -> impl Iterator<Item = &IdentityBranchPlan> {
    let branches: &[IdentityBranchPlan] = match identity {
        IdentityPlan::Choice(IdentityChoicePlan::Discriminated(branches)) => branches,
        IdentityPlan::Choice(IdentityChoicePlan::PreferArn { .. })
        | IdentityPlan::Arn(_)
        | IdentityPlan::Key(_)
        | IdentityPlan::Template(_)
        | IdentityPlan::MapArn { .. }
        | IdentityPlan::CorrelatedKey(_) => &[],
    };
    branches.iter().filter(|branch| !leaf_arn(&branch.identity))
}

fn arn_domain(identity: &super::IdentityPlan) -> bool {
    match identity {
        IdentityPlan::Arn(_) | IdentityPlan::MapArn { .. } => true,
        IdentityPlan::Template(parts) => arn_template(parts),
        super::IdentityPlan::Choice(IdentityChoicePlan::PreferArn { fallback, .. }) => {
            leaf_arn(fallback)
        }
        super::IdentityPlan::Choice(IdentityChoicePlan::Discriminated(branches)) => branches
            .iter()
            .all(|branch| leaf_arn(&branch.identity) || arn_sentinel(branch, branches)),
        super::IdentityPlan::CorrelatedKey(fields) => matches!(
            &**fields,
            [IdentityFieldPlan::SelectedArn(_) | IdentityFieldPlan::RequestArn(_)]
        ),
        super::IdentityPlan::Key(_) => false,
    }
}

fn arn_sentinel(branch: &IdentityBranchPlan, branches: &[IdentityBranchPlan]) -> bool {
    let IdentityPredicatePlan::TextEquals { path, .. } = &branch.predicate else {
        return false;
    };
    branches.iter().any(|other| match &other.identity {
        IdentityLeafPlan::Arn(arn) | IdentityLeafPlan::OwnedArn { path: arn, .. } => arn == path,
        IdentityLeafPlan::Template(_) | IdentityLeafPlan::Key(_) | IdentityLeafPlan::Fields(_) => {
            false
        }
    })
}

fn leaf_arn(identity: &IdentityLeafPlan) -> bool {
    match identity {
        IdentityLeafPlan::Arn(_) | IdentityLeafPlan::OwnedArn { .. } => true,
        IdentityLeafPlan::Template(parts) => arn_template(parts),
        IdentityLeafPlan::Key(_) | IdentityLeafPlan::Fields(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;
    const LIST: (&str, &str) = ("transfer", "ListAccesses");
    const DETAIL: (&str, &str) = ("transfer", "DescribeAccess");

    #[test]
    fn same_kind_candidates_preserve_prior_source_order_and_exclude_other_kinds() -> TestResult {
        let candidates = [("alpha", 0), ("alpha", 3), ("beta", 1), ("beta", 4)];
        assert_eq!(
            prior_same_kind(&candidates, "beta", 5)?
                .copied()
                .collect::<Vec<_>>(),
            [1, 4]
        );
        assert_eq!(
            prior_same_kind(&candidates, "beta", 4)?
                .copied()
                .collect::<Vec<_>>(),
            [1]
        );
        assert!(prior_same_kind(&candidates, "gamma", 8)?.next().is_none());
        Ok(())
    }

    fn context(
        owner: (&str, &str),
        source: ContextSource,
        member: u32,
    ) -> Result<IdentityFieldPlan, crate::record::RecordError> {
        Ok(IdentityFieldPlan::Context {
            service: owner.0.into(),
            operation: owner.1.into(),
            source,
            path: Box::new([FieldId::new(member)?]),
        })
    }

    fn selected(member: u32) -> Result<IdentityFieldPlan, crate::record::RecordError> {
        Ok(IdentityFieldPlan::Selected(Box::new([FieldId::new(
            member,
        )?])))
    }

    #[test]
    fn given_each_plan_reads_the_same_member_of_its_own_response_when_compared_then_the_domain_is_shared()
    -> TestResult {
        let list = [context(LIST, ContextSource::Response, 7)?, selected(9)?];
        let detail = [context(DETAIL, ContextSource::Response, 7)?, selected(9)?];
        assert!(correlated_fields(LIST, &list, DETAIL, &detail));
        Ok(())
    }

    #[test]
    fn given_self_context_members_or_sides_differ_when_compared_then_the_domain_is_rejected()
    -> TestResult {
        let list = [context(LIST, ContextSource::Response, 7)?, selected(9)?];
        let other_member = [context(DETAIL, ContextSource::Response, 8)?, selected(9)?];
        let other_side = [context(DETAIL, ContextSource::Request, 7)?, selected(9)?];
        let other_selected = [context(DETAIL, ContextSource::Response, 7)?, selected(10)?];
        assert!(!correlated_fields(LIST, &list, DETAIL, &other_member));
        assert!(!correlated_fields(LIST, &list, DETAIL, &other_side));
        assert!(!correlated_fields(LIST, &list, DETAIL, &other_selected));
        assert!(!correlated_fields(
            LIST,
            &list,
            DETAIL,
            other_selected.get(..1).ok_or("prefix absent")?
        ));
        assert!(!correlated_fields(
            LIST,
            list.get(..1).ok_or("prefix absent")?,
            DETAIL,
            &other_selected
        ));
        Ok(())
    }

    #[test]
    fn given_a_context_naming_a_third_operation_when_compared_then_only_exact_equality_is_accepted()
    -> TestResult {
        let foreign = ("transfer", "ListServers");
        let list = [context(foreign, ContextSource::Response, 7)?, selected(9)?];
        let detail = [context(DETAIL, ContextSource::Response, 7)?, selected(9)?];
        assert!(!correlated_fields(LIST, &list, DETAIL, &detail));
        assert!(correlated_fields(LIST, &list, DETAIL, &list));
        assert!(!correlated_fields(DETAIL, &detail, LIST, &list));
        let other_service = [
            context(("ec2", LIST.1), ContextSource::Response, 7)?,
            selected(9)?,
        ];
        assert!(!correlated_fields(LIST, &other_service, DETAIL, &detail));
        Ok(())
    }

    #[test]
    fn given_request_side_or_nested_self_context_when_compared_then_every_path_segment_must_match()
    -> TestResult {
        let nested = |owner: (&str, &str),
                      last: u32|
         -> Result<IdentityFieldPlan, crate::record::RecordError> {
            Ok(IdentityFieldPlan::Context {
                service: owner.0.into(),
                operation: owner.1.into(),
                source: ContextSource::Request,
                path: Box::new([FieldId::new(7)?, FieldId::new(last)?]),
            })
        };
        assert!(correlated_fields(
            LIST,
            &[nested(LIST, 8)?],
            DETAIL,
            &[nested(DETAIL, 8)?]
        ));
        assert!(!correlated_fields(
            LIST,
            &[nested(LIST, 8)?],
            DETAIL,
            &[nested(DETAIL, 9)?]
        ));
        Ok(())
    }

    fn binding(
        member: u32,
        owner: (&str, &str),
        source: u32,
    ) -> Result<BindingPlan, crate::record::RecordError> {
        Ok(BindingPlan {
            path: path(member)?,
            source: BindingSource::Operation {
                service: owner.0.into(),
                operation: owner.1.into(),
                path: path(source)?,
            },
        })
    }

    #[test]
    fn given_a_detail_request_sends_the_parent_key_through_its_key_member_when_compared_then_the_key_is_echoed()
    -> TestResult {
        assert!(echoes(
            &[path(5)?],
            &[binding(5, LIST, 6)?],
            LIST,
            &[path(6)?]
        ));
        Ok(())
    }

    #[test]
    fn given_a_detail_key_not_bound_to_the_parent_key_when_compared_then_the_echo_is_rejected()
    -> TestResult {
        assert!(!echoes(&[path(5)?], &[], LIST, &[path(6)?]));
        assert!(!echoes(
            &[path(5)?, path(6)?],
            &[binding(5, LIST, 6)?],
            LIST,
            &[path(5)?, path(7)?]
        ));
        assert!(!echoes(
            &[path(5)?],
            &[binding(3, LIST, 6)?],
            LIST,
            &[path(6)?]
        ));
        assert!(!echoes(
            &[path(5)?],
            &[binding(5, LIST, 8)?],
            LIST,
            &[path(6)?]
        ));
        assert!(!echoes(
            &[path(5)?],
            &[binding(5, ("transfer", "ListServers"), 6)?],
            LIST,
            &[path(6)?]
        ));
        assert!(!echoes(
            &[path(5)?],
            &[binding(5, ("ec2", LIST.1), 6)?],
            LIST,
            &[path(6)?]
        ));
        Ok(())
    }

    fn path(member: u32) -> Result<Box<[FieldId]>, crate::record::RecordError> {
        Ok(Box::new([FieldId::new(member)?]))
    }

    fn key_branch(
        predicate: IdentityPredicatePlan,
    ) -> Result<IdentityBranchPlan, crate::record::RecordError> {
        Ok(IdentityBranchPlan {
            predicate,
            identity: IdentityLeafPlan::Key(Box::new([path(3)?, path(4)?])),
        })
    }

    fn arn_branch(member: u32) -> Result<IdentityBranchPlan, crate::record::RecordError> {
        Ok(IdentityBranchPlan {
            predicate: IdentityPredicatePlan::Present(path(member)?),
            identity: IdentityLeafPlan::Arn(path(member)?),
        })
    }

    fn discriminated(branches: Vec<IdentityBranchPlan>) -> super::super::IdentityPlan {
        super::super::IdentityPlan::Choice(IdentityChoicePlan::Discriminated(
            branches.into_boxed_slice(),
        ))
    }

    #[test]
    fn given_key_branches_selected_by_a_literal_in_the_arn_member_when_classified_then_the_choice_is_arn_domain()
    -> TestResult {
        let pending = key_branch(IdentityPredicatePlan::TextEquals {
            path: path(5)?,
            value: "PendingConfirmation".into(),
        })?;
        assert!(arn_domain(&discriminated(vec![pending, arn_branch(5)?])));
        Ok(())
    }

    #[test]
    fn given_a_key_branch_not_pinned_to_the_arn_member_when_classified_then_the_choice_is_rejected()
    -> TestResult {
        let other_member = key_branch(IdentityPredicatePlan::TextEquals {
            path: path(6)?,
            value: "PendingConfirmation".into(),
        })?;
        let present = key_branch(IdentityPredicatePlan::Present(path(5)?))?;
        let request = key_branch(IdentityPredicatePlan::RequestTextEquals {
            path: path(5)?,
            value: "PendingConfirmation".into(),
        })?;
        let no_arn_branch = key_branch(IdentityPredicatePlan::TextEquals {
            path: path(5)?,
            value: "PendingConfirmation".into(),
        })?;
        assert!(!arn_domain(&discriminated(vec![
            other_member,
            arn_branch(5)?
        ])));
        assert!(!arn_domain(&discriminated(vec![present, arn_branch(5)?])));
        assert!(!arn_domain(&discriminated(vec![request, arn_branch(5)?])));
        assert!(!arn_domain(&discriminated(vec![no_arn_branch])));
        Ok(())
    }

    #[test]
    fn given_two_sentinel_choices_when_compared_then_their_key_branches_must_be_identical()
    -> TestResult {
        let pending = |members: &[u32]| -> Result<IdentityBranchPlan, crate::record::RecordError> {
            Ok(IdentityBranchPlan {
                predicate: IdentityPredicatePlan::TextEquals {
                    path: path(5)?,
                    value: "PendingConfirmation".into(),
                },
                identity: IdentityLeafPlan::Key(
                    members
                        .iter()
                        .map(|member| path(*member))
                        .collect::<Result<_, _>>()?,
                ),
            })
        };
        let wide = discriminated(vec![pending(&[3, 4])?, arn_branch(5)?]);
        let narrow = discriminated(vec![pending(&[4])?, arn_branch(5)?]);
        let arn_only = super::super::IdentityPlan::Arn(path(5)?);
        assert!(arn_domains(
            &wide,
            &discriminated(vec![pending(&[3, 4])?, arn_branch(5)?])
        ));
        assert!(arn_domains(&wide, &arn_only));
        assert!(arn_domains(&arn_only, &narrow));
        assert!(!arn_domains(&wide, &narrow));
        assert!(!arn_domains(
            &wide,
            &super::super::IdentityPlan::Key(Box::new([path(5)?]))
        ));
        Ok(())
    }

    #[test]
    fn given_a_correlated_key_when_classified_then_only_one_validated_arn_operand_is_arn_domain()
    -> TestResult {
        let correlated = |fields: Vec<IdentityFieldPlan>| {
            super::super::IdentityPlan::CorrelatedKey(fields.into_boxed_slice())
        };
        assert!(arn_domain(&correlated(vec![
            IdentityFieldPlan::RequestArn(path(5)?)
        ])));
        assert!(arn_domain(&correlated(vec![
            IdentityFieldPlan::SelectedArn(path(5)?)
        ])));
        assert!(!arn_domain(&correlated(vec![IdentityFieldPlan::Request(
            path(5)?
        )])));
        assert!(!arn_domain(&correlated(vec![
            IdentityFieldPlan::RequestArn(path(5)?),
            selected(9)?
        ])));
        Ok(())
    }
}
