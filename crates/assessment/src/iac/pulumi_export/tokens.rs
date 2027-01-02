use super::{
    PulumiError, PulumiResource, PulumiUrn, valid_component_type, valid_custom_type,
    valid_resource_name,
};

const STACK_ROOT_TYPE: &str = "pulumi:pulumi:Stack";
const PROVIDER_TYPE_PREFIX: &str = "pulumi:providers:";

impl PulumiUrn {
    pub fn from_exported_key<'a>(
        key: &str,
        resource: &'a PulumiResource,
    ) -> Result<&'a Self, PulumiError> {
        let urn = resource.urn();
        if key == urn.key() {
            Ok(urn)
        } else {
            Err(PulumiError::InvalidUrn)
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum TypeBoundary<'a> {
    Inferred,
    Component(Option<&'a str>),
}

impl<'a> TypeBoundary<'a> {
    pub(super) fn component(declared: Option<&'a str>) -> Self {
        Self::Component(declared.filter(|leaf| valid_component_type(leaf)))
    }
}

pub(super) fn split_type_and_name<'a>(
    raw: &'a str,
    mode: &TypeBoundary<'_>,
    parent_type: Option<&str>,
) -> Option<(&'a str, &'a str)> {
    match parent_type {
        None => scan_boundary(raw, mode, true),
        Some(STACK_ROOT_TYPE) => scan_boundary(raw, mode, false),
        Some(parent) => parent_boundary(raw, mode, parent),
    }
}

pub(super) fn split_provider_type_and_name<'a>(
    raw: &'a str,
    resolved_qualified_type: Option<&str>,
) -> Option<(&'a str, &'a str)> {
    let (qualified, name) = match resolved_qualified_type {
        None => split_type_and_name(raw, &TypeBoundary::Inferred, None)?,
        Some(qualified) => {
            let name = raw.strip_prefix(qualified)?.strip_prefix("::")?;
            (raw.get(..qualified.len())?, name)
        }
    };
    let leaf = qualified_parts(qualified).1;
    if !leaf.starts_with(PROVIDER_TYPE_PREFIX)
        || !valid_custom_type(leaf)
        || (resolved_qualified_type.is_some() && !valid_resource_name(name))
    {
        return None;
    }
    Some((qualified, name))
}

fn scan_boundary<'a>(
    raw: &'a str,
    mode: &TypeBoundary<'_>,
    allow_ancestors: bool,
) -> Option<(&'a str, &'a str)> {
    if missing_declared_name(raw, mode) {
        return None;
    }
    let mut fallback: Option<(&str, &str, bool)> = None;
    for (qualified, name) in boundaries(raw) {
        let (ancestors, leaf) = qualified_parts(qualified);
        let crosses_name_dollar = fallback
            .zip(ancestors)
            .is_some_and(|((earlier, _, _), prefix)| prefix.len() >= earlier.len());
        if (!allow_ancestors && ancestors.is_some()) || crosses_name_dollar {
            break;
        }
        if !valid_resource_name(name) {
            continue;
        }
        let declared = matches!(mode, TypeBoundary::Component(Some(expected)) if leaf == *expected);
        let custom = valid_custom_type(leaf);
        if !(declared || custom || simple_component(leaf))
            || !ancestors_admitted(ancestors, declared, custom)
        {
            continue;
        }
        if declared || (custom && !matches!(mode, TypeBoundary::Component(Some(_)))) {
            return Some((qualified, name));
        }
        if fallback.is_none_or(|(_, _, prior_custom)| custom && !prior_custom) {
            fallback = Some((qualified, name, custom));
        }
    }
    fallback.map(|(qualified, name, _)| (qualified, name))
}

pub(super) fn untyped_boundary_admitted(raw: &str) -> bool {
    if split_type_and_name(raw, &TypeBoundary::Inferred, None).is_some() {
        return true;
    }
    for (qualified, name) in boundaries(raw) {
        let (ancestors, leaf) = qualified_parts(qualified);
        let custom_leaf = valid_custom_type(leaf);
        if custom_leaf && ancestors_admitted(ancestors, false, true) {
            return false;
        }
        if valid_resource_name(name)
            && (custom_leaf || qualified.contains("::"))
            && qualified.split('$').all(untyped_component)
        {
            return true;
        }
    }
    false
}

fn untyped_component(part: &str) -> bool {
    simple_component(part)
        || valid_custom_type(part)
        || (valid_component_type(part)
            && part.contains("::")
            && !part.starts_with(':')
            && !part.ends_with(':')
            && !boundaries(part).any(|(prefix, _)| valid_custom_type(prefix)))
}

fn qualified_parts(qualified: &str) -> (Option<&str>, &str) {
    qualified
        .rsplit_once('$')
        .map_or((None, qualified), |(ancestors, leaf)| {
            (Some(ancestors), leaf)
        })
}

fn missing_declared_name(raw: &str, mode: &TypeBoundary<'_>) -> bool {
    matches!(mode, TypeBoundary::Component(Some(expected))
        if raw == *expected || raw.strip_suffix("::") == Some(*expected))
}

fn boundaries(raw: &str) -> impl Iterator<Item = (&str, &str)> {
    raw.as_bytes()
        .windows(2)
        .enumerate()
        .filter_map(|(index, pair)| {
            if pair != b"::" {
                return None;
            }
            let name_start = index.checked_add(2)?;
            Some((raw.get(..index)?, raw.get(name_start..)?))
        })
}

fn parent_boundary<'a>(
    raw: &'a str,
    mode: &TypeBoundary<'_>,
    parent_type: &str,
) -> Option<(&'a str, &'a str)> {
    let tail = raw.strip_prefix(parent_type)?.strip_prefix('$')?;
    let (_, name) = scan_boundary(tail, mode, false)?;
    let name_separator = raw.len().checked_sub(name.len())?.checked_sub(2)?;
    Some((raw.get(..name_separator)?, name))
}

fn ancestors_admitted(
    ancestors: Option<&str>,
    explicit_component: bool,
    custom_leaf: bool,
) -> bool {
    ancestors.is_none_or(|item_ancestors| {
        item_ancestors.split('$').all(|part| {
            if explicit_component {
                valid_component_type(part)
            } else if custom_leaf && part.contains(':') {
                valid_custom_type(part)
            } else {
                simple_component(part) || valid_custom_type(part)
            }
        })
    })
}

fn simple_component(leaf: &str) -> bool {
    valid_component_type(leaf)
        && leaf.split_once(':').is_none_or(|(left, right)| {
            !left.is_empty() && !right.is_empty() && !right.contains(':')
        })
}

#[cfg(test)]
mod tests {
    use super::super::{
        PulumiError, PulumiProviderReference, PulumiResource, PulumiUrn, parse_pulumi_export,
    };
    use super::{
        TypeBoundary, split_provider_type_and_name, split_type_and_name as split_with_parent,
    };
    use crate::iac::declared_config::{
        DeclaredConfigPreviewError, DeclaredConfigPreviewInput, preview_declared_configurations,
    };
    use serde_json::json;

    fn split_type_and_name<'a>(
        raw: &'a str,
        mode: &TypeBoundary<'_>,
    ) -> Option<(&'a str, &'a str)> {
        split_with_parent(raw, mode, None)
    }

    #[test]
    fn declared_component_leaf_uses_the_full_type_before_the_name() {
        for (raw, leaf, qualified_type, name) in [
            ("app::Group::child", "app::Group", "app::Group", "child"),
            (
                "app:Parent$Group:Child::logs$blue::daily",
                "Group:Child",
                "app:Parent$Group:Child",
                "logs$blue::daily",
            ),
            (
                "Group::logs$blue::daily",
                "Group",
                "Group",
                "logs$blue::daily",
            ),
            (
                "Group::logs$aws:sns/topic:Topic::b",
                "Group",
                "Group",
                "logs$aws:sns/topic:Topic::b",
            ),
            ("Group::logs$Group", "Group", "Group", "logs$Group"),
            (
                "Group:::Child::example",
                "Group:::Child",
                "Group:::Child",
                "example",
            ),
            ("Group:::example", "Group:", "Group:", "example"),
            (
                "Group::logs$$blue::daily",
                "Group",
                "Group",
                "logs$$blue::daily",
            ),
        ] {
            assert_eq!(
                split_type_and_name(raw, &TypeBoundary::component(Some(leaf))),
                Some((qualified_type, name)),
            );
        }
        for mode in [
            TypeBoundary::Inferred,
            TypeBoundary::component(Some("Group")),
            TypeBoundary::component(Some("blue")),
        ] {
            assert_eq!(
                split_type_and_name("app::Parent$Group::logs$blue::daily", &mode),
                Some(("app", "Parent$Group::logs$blue::daily")),
            );
        }
    }

    #[test]
    fn declared_component_name_keeps_dollar_and_double_colon_tokens() {
        const URN: &str = "urn:pulumi:dev::proj::app::Parent$aws:m:T::b";
        let mode = TypeBoundary::component(Some("app"));
        assert_eq!(
            split_type_and_name("app::Parent$aws:m:T::b", &mode),
            Some(("app", "Parent$aws:m:T::b")),
        );
        let export = parse_pulumi_export(
            br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::app::Parent$aws:m:T::b","type":"app","custom":false}]}}"#,
        );
        assert_eq!(
            export.as_ref().map(|item_export| {
                item_export
                    .by_urn(URN)
                    .map(|resource| (resource.urn().key(), resource.resource_type()))
            }),
            Ok(Some((URN, "app"))),
        );
    }

    #[test]
    fn declared_component_with_a_bare_digit_leading_type_keeps_name_boundary() {
        const URN: &str = "urn:pulumi:dev::proj::1local_component::b";
        let mode = TypeBoundary::component(Some("1local_component"));
        assert!(matches!(mode, TypeBoundary::Component(Some(_))));
        assert_eq!(
            split_type_and_name("1local_component::b", &mode),
            Some(("1local_component", "b")),
        );
        assert_eq!(PulumiUrn::parse(URN).as_ref().map(PulumiUrn::key), Ok(URN));
        let export = parse_pulumi_export(
            br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::1local_component::b","type":"1local_component","custom":false}]}}"#,
        );
        assert_eq!(
            export
                .as_ref()
                .map(|item_export| { item_export.by_urn(URN).map(PulumiResource::resource_type) }),
            Ok(Some("1local_component")),
        );
    }

    #[test]
    fn missing_declared_component_names_are_invalid_even_without_a_final_delimiter() {
        for (urn, component_type) in [
            ("urn:pulumi:dev::proj::app::Group", "app::Group"),
            ("urn:pulumi:dev::proj::app::Group::", "app::Group"),
        ] {
            let export = parse_pulumi_export(
                format!(
                    r#"{{"version":3,"deployment":{{"resources":[{{"urn":"{urn}","type":"{component_type}","custom":false}}]}}}}"#
                )
                .as_bytes(),
            );
            assert_eq!(export, Err(super::super::PulumiError::InvalidUrn));
        }
    }

    #[test]
    fn dotted_custom_types_remain_valid_and_bare_digit_components_are_not_custom_types() {
        let accepted = parse_pulumi_export(
            br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::aws.s3:bucket:Bucket.v2::b","type":"aws.s3:bucket:Bucket.v2","custom":true}]}}"#,
        );
        assert_eq!(
            accepted.as_ref().map(|export| {
                export
                    .by_urn("urn:pulumi:dev::proj::aws.s3:bucket:Bucket.v2::b")
                    .map(PulumiResource::resource_type)
            }),
            Ok(Some("aws.s3:bucket:Bucket.v2")),
        );
        let rejected = parse_pulumi_export(
            br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::1local_component::b","type":"1local_component","custom":true}]}}"#,
        );
        assert_eq!(rejected, Err(super::super::PulumiError::InvalidType));
    }

    #[test]
    fn inferred_split_keeps_dollar_separators_inside_logical_names() {
        assert_eq!(
            split_type_and_name("Group::logs$$blue::daily", &TypeBoundary::Inferred),
            Some(("Group", "logs$$blue::daily")),
        );
        assert_eq!(
            split_type_and_name("Group::x$::child", &TypeBoundary::Inferred),
            Some(("Group", "x$::child")),
        );
        assert_eq!(
            split_type_and_name("Group::x$aws:m:T::", &TypeBoundary::Inferred),
            Some(("Group", "x$aws:m:T::")),
        );

        let urns = [
            "urn:pulumi:dev::proj::Group::x$::child",
            "urn:pulumi:dev::proj::Group::x$aws:m:T::",
        ];
        for raw in urns {
            assert_eq!(PulumiUrn::parse(raw).as_ref().map(PulumiUrn::key), Ok(raw));
        }
        let export = parse_pulumi_export(
            br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::Group::x$::child","type":"Group","custom":false},{"urn":"urn:pulumi:dev::proj::Group::x$aws:m:T::","type":"Group","custom":false}]}}"#,
        );
        assert_eq!(
            export.as_ref().map(|item_export| {
                urns.map(|urn| item_export.by_urn(urn).map(PulumiResource::resource_type))
            }),
            Ok([Some("Group"), Some("Group")]),
        );
    }

    #[test]
    fn declared_type_mismatch_is_not_reported_as_a_malformed_urn() {
        let nested = "urn:pulumi:dev::proj::app::Parent$Group::logs$blue::daily";
        for (urn, leaf) in [
            ("urn:pulumi:dev::proj::Group::logs$blue::daily", "Other"),
            (nested, "Parent"),
            (nested, "logs"),
        ] {
            let bytes = json!({"version": 3, "deployment": {"resources": [
                {"urn": urn, "type": leaf, "custom": false},
            ]}})
            .to_string();
            assert_eq!(
                parse_pulumi_export(bytes.as_bytes()),
                Err(PulumiError::InvalidType),
            );
        }
    }

    #[test]
    fn malformed_urn_boundaries_are_not_reclassified_as_type_errors() {
        assert_eq!(
            parse_pulumi_export(
                br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::app::Group::","type":"app::Group","custom":false}]}}"#,
            ),
            Err(super::super::PulumiError::InvalidUrn),
        );
        assert_eq!(
            parse_pulumi_export(
                br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::aws:s3::bucket","type":"aws:s3","custom":true}]}}"#,
            ),
            Err(super::super::PulumiError::InvalidUrn),
        );
    }

    #[test]
    fn nested_component_split_uses_parent_evidence_when_both_names_are_valid() {
        let raw = "Group::Parent$Group::child";
        let mode = TypeBoundary::component(Some("Group"));
        assert_eq!(
            split_type_and_name(raw, &mode),
            Some(("Group", "Parent$Group::child")),
        );
        assert_eq!(
            split_with_parent(raw, &mode, Some("Group::Parent")),
            Some(("Group::Parent$Group", "child")),
        );
        assert_eq!(split_with_parent(raw, &mode, Some("Other")), None);
        assert_eq!(
            split_with_parent(raw, &mode, Some(super::STACK_ROOT_TYPE)),
            Some(("Group", "Parent$Group::child")),
        );
    }

    #[test]
    fn ambiguous_component_boundary_requires_resolved_parent_evidence() {
        const CHILD: &str = "urn:pulumi:dev::proj::Group::x$Other::b";
        const PARENT: &str = "urn:pulumi:dev::proj::Group::x::p";
        let standalone = |leaf| json!({"urn": CHILD, "type": leaf, "custom": false});
        let spoofed =
            json!({"version": 3, "deployment": {"resources": [standalone("Other")]}}).to_string();
        let inner_spoofed = spoofed.as_bytes();
        assert_eq!(
            parse_pulumi_export(inner_spoofed),
            Err(PulumiError::InvalidType)
        );
        assert!(matches!(
            preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(inner_spoofed)),
            Err(DeclaredConfigPreviewError::Pulumi(PulumiError::InvalidType))
        ));

        let parent = json!({"urn": PARENT, "type": "Group::x", "custom": false});
        let child = json!({"urn": CHILD, "type": "Other", "custom": false, "parent": PARENT});
        for (rows, leaf) in [
            (json!([standalone("Group")]), "Group"),
            (json!([child, parent]), "Other"),
        ] {
            let bytes = json!({"version": 3, "deployment": {"resources": rows}}).to_string();
            let inner_bytes = bytes.as_bytes();
            let export = parse_pulumi_export(inner_bytes);
            assert_eq!(
                export.as_ref().map(|item_export| item_export
                    .by_urn(CHILD)
                    .map(|row| (row.urn().key(), row.resource_type()))),
                Ok(Some((CHILD, leaf))),
            );
            let previews =
                preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(inner_bytes));
            assert_eq!(
                previews.as_ref().map(|item_rows| item_rows
                    .iter()
                    .find(|row| row.declaration_id() == CHILD)
                    .map(|row| row.configuration().resource_type())),
                Ok(Some(leaf)),
            );
        }
    }

    #[test]
    fn resolved_parent_requires_the_exact_qualification() {
        let mode = TypeBoundary::Inferred;
        let root = Some(super::STACK_ROOT_TYPE);
        let qualified = "Group$aws:sns/topic:Topic::child";
        let unqualified = "aws:sns/topic:Topic::child$blue::daily";
        assert_eq!(split_with_parent(qualified, &mode, root), None);
        assert_eq!(split_with_parent(unqualified, &mode, Some("Group")), None);
        assert_eq!(
            split_with_parent(qualified, &mode, Some("Group")),
            Some(("Group$aws:sns/topic:Topic", "child")),
        );
        assert_eq!(
            split_with_parent(unqualified, &mode, root),
            Some(("aws:sns/topic:Topic", "child$blue::daily")),
        );
        assert_eq!(
            split_with_parent(
                "app::Component::child",
                &TypeBoundary::component(Some("app::Component")),
                root,
            ),
            Some(("app::Component", "child")),
        );
    }

    #[test]
    fn custom_child_of_a_single_colon_component_preserves_the_exported_key() {
        const CHILD: &str = "urn:pulumi:dev::proj::Group:Parent$aws:sns/topic:Topic::child";
        const PARENT: &str = "urn:pulumi:dev::proj::Group:Parent::parent";
        const TYPE: &str = "aws:sns/topic:Topic";
        let bytes = json!({"version": 3, "deployment": {"resources": [
            {"urn": CHILD, "type": TYPE, "custom": true, "parent": PARENT},
            {"urn": PARENT, "type": "Group:Parent", "custom": false},
        ]}})
        .to_string();
        assert_eq!(
            PulumiUrn::parse(CHILD).as_ref().map(PulumiUrn::key),
            Ok(CHILD)
        );
        assert_eq!(
            parse_pulumi_export(bytes.as_bytes())
                .as_ref()
                .map(|export| {
                    export
                        .by_urn(CHILD)
                        .map(|row| (row.urn().key(), row.resource_type()))
                }),
            Ok(Some((CHILD, TYPE))),
        );
        assert_eq!(
            split_type_and_name(
                "Group:Parent$aws:sns/topic:Topic::child",
                &TypeBoundary::Inferred
            ),
            None,
        );
    }

    #[test]
    fn single_colon_component_ancestry_keeps_name_and_type_boundaries() {
        const PREFIX: &str = "urn:pulumi:dev::proj::Group:Parent$aws:sns/topic:Topic::";
        let at_limit = format!("{PREFIX}{}::x", "n".repeat(253));
        assert_eq!(
            PulumiUrn::parse(&at_limit).as_ref().map(PulumiUrn::key),
            Ok(at_limit.as_str()),
        );
        for raw in [
            PREFIX,
            "urn:pulumi:dev::proj::Group:$aws:sns/topic:Topic::child",
            "urn:pulumi:dev::proj::Group:Parent$$aws:sns/topic:Topic::child",
            &format!("{PREFIX}{}::x", "n".repeat(254)),
        ] {
            assert_eq!(PulumiUrn::parse(raw), Err(PulumiError::InvalidUrn));
        }
        let name = "logs$pulumi:providers:aws::west";
        let tail = "Group:Parent::logs$pulumi:providers:aws::west";
        assert_eq!(
            split_type_and_name(tail, &TypeBoundary::Inferred),
            Some(("Group:Parent", name)),
        );
        assert_eq!(
            PulumiProviderReference::parse(
                "urn:pulumi:dev::proj::Group:Parent::logs$pulumi:providers:aws::west::id",
            ),
            Err(PulumiError::InvalidProvider),
        );
    }

    #[test]
    fn custom_type_after_a_plausible_name_requires_parent_evidence() {
        let child = "Group::logs$aws:sns/topic:Topic::b";
        let group = ("Group", "logs$aws:sns/topic:Topic::b");
        assert_eq!(
            split_type_and_name(child, &TypeBoundary::Inferred),
            Some(group),
        );
        assert_eq!(
            split_with_parent(child, &TypeBoundary::Inferred, Some("Group")),
            None,
        );
        assert_eq!(
            split_with_parent(
                "Group::logs$aws::Topic::b",
                &TypeBoundary::Inferred,
                Some("Group::logs"),
            ),
            Some(("Group::logs$aws::Topic", "b")),
        );
        let urn = "urn:pulumi:dev::proj::Group::logs$aws:sns/topic:Topic::b";
        for ambiguous in [
            urn,
            "urn:pulumi:dev::proj::app::Parent$Group::logs$aws:sns/topic:Topic::b",
        ] {
            let bytes = json!({"version": 3, "deployment": {"resources": [
                {"urn": ambiguous, "type": "aws:sns/topic:Topic", "custom": true},
            ]}})
            .to_string();
            assert_eq!(
                parse_pulumi_export(bytes.as_bytes()),
                Err(PulumiError::InvalidType),
            );
        }
        let parent = "urn:pulumi:dev::proj::Group::logs::p";
        for (parent_type, expected) in [
            ("Group::logs", Ok(Some("aws:sns/topic:Topic"))),
            ("Group", Err(PulumiError::InvalidUrn)),
        ] {
            let parent_row = json!({"urn": parent, "type": parent_type, "custom": false});
            let child_row = json!({"urn": urn, "type": "aws:sns/topic:Topic", "parent": parent});
            let mut rows = [child_row, parent_row];
            for _ in 0..2 {
                let bytes = json!({"version": 3, "deployment": {"resources": rows}}).to_string();
                assert_eq!(
                    parse_pulumi_export(bytes.as_bytes())
                        .as_ref()
                        .map(|export| export.by_urn(urn).map(PulumiResource::resource_type))
                        .map_err(|error| *error),
                    expected,
                );
                rows.swap(0, 1);
            }
        }
        let missing_parent = json!({"version": 3, "deployment": {"resources": [
            {"urn": urn, "type": "aws:sns/topic:Topic", "parent": parent},
        ]}})
        .to_string();
        assert_eq!(
            parse_pulumi_export(missing_parent.as_bytes()),
            Err(PulumiError::InvalidType)
        );
    }

    #[test]
    fn parent_qualified_type_includes_its_own_validated_ancestors() {
        let grandparent = "urn:pulumi:dev::proj::Group::logs::g";
        let parent = "urn:pulumi:dev::proj::Group::logs$Group::p";
        let child = "urn:pulumi:dev::proj::Group::logs$Group$aws::Topic::b";
        let bytes = json!({"version": 3, "deployment": {"resources": [
            {"urn": child, "type": "aws::Topic", "parent": parent},
            {"urn": parent, "type": "Group", "custom": false, "parent": grandparent},
            {"urn": grandparent, "type": "Group::logs", "custom": false},
        ]}})
        .to_string();
        let export = parse_pulumi_export(bytes.as_bytes());
        assert_eq!(
            export.as_ref().map(|item_export| item_export
                .declarations()
                .map(|row| (row.urn().key(), row.resource_type()))
                .collect::<Vec<_>>()),
            Ok(vec![
                (child, "aws::Topic"),
                (parent, "Group"),
                (grandparent, "Group::logs")
            ]),
        );
    }

    #[test]
    fn urn308_and_adjacent_name_limit_agree_with_export() {
        let component = "Group:::abcdefghijklmnopqrst";
        let urn308 = format!("urn:pulumi:dev::proj::{component}::{}", "n".repeat(256));
        assert_eq!(urn308.len(), 308);
        let overlong = format!("{urn308}n");
        for (urn, accepted) in [(urn308.as_str(), true), (overlong.as_str(), false)] {
            let bytes = json!({"version": 3, "deployment": {"resources": [
                {"urn": urn, "type": component, "custom": false},
            ]}})
            .to_string();
            let constructed = PulumiUrn::parse(urn);
            let export = parse_pulumi_export(bytes.as_bytes());
            if accepted {
                assert_eq!(constructed.as_ref().map(PulumiUrn::key), Ok(urn));
                assert_eq!(
                    export.as_ref().map(|item_export| item_export
                        .by_urn(urn)
                        .map(|resource| (resource.urn().key(), resource.resource_type()))),
                    Ok(Some((urn, component))),
                );
            } else {
                assert_eq!(constructed, Err(PulumiError::InvalidUrn));
                assert_eq!(export, Err(PulumiError::InvalidUrn));
            }
        }
        let overlong_custom_name =
            format!("urn:pulumi:dev::proj::aws:m:Topic::{}::x", "n".repeat(256));
        assert_eq!(
            PulumiUrn::parse(&overlong_custom_name),
            Err(PulumiError::InvalidUrn)
        );
    }

    #[test]
    fn duplicate_key_wins_before_decoding_its_malformed_value() {
        assert_eq!(
            parse_pulumi_export(
                br#"{"version":3,"deployment":{"resources":[],"ignored":0,"ignored":[}"#
            ),
            Err(PulumiError::DuplicateField),
        );
        assert_eq!(
            parse_pulumi_export(
                br#"{"version":3,"deployment":{"resources":[],"ignored":0,"other":[}"#
            ),
            Err(PulumiError::MalformedExport),
        );
    }

    #[test]
    fn nested_component_split_backtracks_past_an_invalid_candidate_name() {
        let accepted_name = "n".repeat(256);
        let accepted = format!("Group::Parent$Group::{accepted_name}");
        let accepted_urn = format!("urn:pulumi:dev::proj::{accepted}");
        assert_eq!(
            split_type_and_name(&accepted, &TypeBoundary::component(Some("Group"))),
            Some(("Group::Parent$Group", accepted_name.as_str())),
        );
        assert_eq!(
            PulumiUrn::parse(&accepted_urn).as_ref().map(PulumiUrn::key),
            Ok(accepted_urn.as_str()),
        );
        let export = parse_pulumi_export(
            format!(
                r#"{{"version":3,"deployment":{{"resources":[{{"urn":"{accepted_urn}","type":"Group","custom":false}}]}}}}"#
            )
            .as_bytes(),
        );
        assert_eq!(
            export.as_ref().map(|item_export| {
                item_export
                    .by_urn(&accepted_urn)
                    .map(PulumiResource::resource_type)
            }),
            Ok(Some("Group")),
        );

        let rejected_name = "n".repeat(257);
        let rejected = format!("Group::Parent$Group::{rejected_name}");
        let rejected_urn = format!("urn:pulumi:dev::proj::{rejected}");
        assert_eq!(
            split_type_and_name(&rejected, &TypeBoundary::component(Some("Group"))),
            None,
        );
        assert_eq!(
            PulumiUrn::parse(&rejected_urn),
            Err(super::super::PulumiError::InvalidUrn),
        );
        assert_eq!(
            parse_pulumi_export(
                format!(
                    r#"{{"version":3,"deployment":{{"resources":[{{"urn":"{rejected_urn}","type":"Group","custom":false}}]}}}}"#
                )
                .as_bytes(),
            ),
            Err(super::super::PulumiError::InvalidUrn),
        );
    }

    #[test]
    fn export_retains_keys_and_types_when_components_contain_separators() {
        const PARENT: &str = "urn:pulumi:dev::proj::app::Parent::p";
        let cases = [
            (
                "urn:pulumi:dev::proj::app::Group::logs$blue::daily",
                "app::Group",
                None,
            ),
            (
                "urn:pulumi:dev::proj::app::Parent$Group::logs$blue::daily",
                "Group",
                Some(PARENT),
            ),
            (
                "urn:pulumi:dev::proj::Group::logs$$blue::daily",
                "Group",
                None,
            ),
            (PARENT, "app::Parent", None),
        ];
        let rows = cases.map(|(urn, leaf, parent)| {
            json!({"urn": urn, "type": leaf, "custom": false, "parent": parent})
        });
        let bytes = json!({"version": 3, "deployment": {"resources": rows}}).to_string();
        let export = parse_pulumi_export(bytes.as_bytes());
        for (urn, leaf, _) in cases {
            assert_eq!(PulumiUrn::parse(urn).as_ref().map(PulumiUrn::key), Ok(urn));
            assert_eq!(
                export.as_ref().map(|item_export| {
                    item_export
                        .by_urn(urn)
                        .map(|row| (row.urn().key(), row.resource_type()))
                }),
                Ok(Some((urn, leaf))),
            );
        }
    }

    #[test]
    fn exported_key_round_trip_requires_matching_row_evidence() {
        const COMPONENT: &str = "urn:pulumi:dev::proj::Group:sub:part:Alias::component";
        const CHILD: &str = "urn:pulumi:dev::proj::Group:sub:part:Alias$aws::Topic::child";
        let bytes = json!({"version": 3, "deployment": {"resources": [
            {"urn": COMPONENT, "type": "Group:sub:part:Alias", "custom": false},
            {"urn": CHILD, "type": "aws::Topic", "parent": COMPONENT},
        ]}})
        .to_string();
        let export = parse_pulumi_export(bytes.as_bytes());
        for (key, leaf, other_key) in [
            (
                COMPONENT,
                "Group:sub:part:Alias",
                "urn:pulumi:dev::proj::Group:sub:part:Alias::componenT",
            ),
            (
                CHILD,
                "aws::Topic",
                "urn:pulumi:dev::proj::Group:sub:part:Alias$aws::Topic::chilD",
            ),
        ] {
            let row = export
                .as_ref()
                .map_err(|error| *error)
                .and_then(|item_export| {
                    item_export.by_urn(key).ok_or(PulumiError::InvalidResource)
                });
            assert_eq!(row.map(PulumiResource::resource_type), Ok(leaf));
            assert_eq!(PulumiUrn::parse(key), Err(PulumiError::InvalidUrn));
            assert_eq!(
                row.and_then(|item_row| PulumiUrn::from_exported_key(key, item_row))
                    .map(PulumiUrn::key),
                Ok(key),
            );
            assert_eq!(
                row.map(|item_row| PulumiUrn::from_exported_key(other_key, item_row)),
                Ok(Err(PulumiError::InvalidUrn)),
            );
        }
        let malformed = json!({"version": 3, "deployment": {"resources": [
            {"urn": COMPONENT, "type": "Group:sub:part:Alias", "custom": true},
        ]}})
        .to_string();
        assert_eq!(
            parse_pulumi_export(malformed.as_bytes()),
            Err(PulumiError::InvalidUrn),
        );
    }

    #[test]
    fn qualified_provider_boundary_requires_resolved_type_when_ambiguous() {
        const QUALIFIED: &str = "app::Component$pulumi:providers:aws";
        const RAW: &str = "app::Component$pulumi:providers:aws:::west";
        assert_eq!(split_provider_type_and_name(RAW, None), None);
        assert_eq!(
            split_provider_type_and_name(RAW, Some(QUALIFIED)),
            Some((QUALIFIED, ":west")),
        );
        assert_eq!(
            split_with_parent(RAW, &TypeBoundary::Inferred, Some("app::Component")),
            Some((QUALIFIED, ":west")),
        );
        for wrong_type in [
            "app",
            "pulumi:providers:aws",
            "app::Other$pulumi:providers:aws",
        ] {
            assert_eq!(split_provider_type_and_name(RAW, Some(wrong_type)), None);
        }
        assert_eq!(
            split_provider_type_and_name("app::Component$pulumi:providers:aws::", Some(QUALIFIED)),
            None,
        );
        let spoofed = "aws:s3/bucket:Bucket::x$pulumi:providers:aws::west";
        assert_eq!(split_provider_type_and_name(spoofed, None), None);
        assert_eq!(
            split_provider_type_and_name(spoofed, Some("aws:s3/bucket:Bucket")),
            None,
        );
        let unambiguous = "pulumi:providers:aws:::west$pulumi:providers:gcp::east";
        assert_eq!(
            split_provider_type_and_name(unambiguous, None),
            Some(("pulumi:providers:aws", ":west$pulumi:providers:gcp::east")),
        );
        assert_eq!(
            split_provider_type_and_name(unambiguous, Some("pulumi:providers:gcp")),
            None,
        );
    }

    #[test]
    fn provider_urn_and_reference_share_the_name_grammar() {
        assert_eq!(
            PulumiProviderReference::parse(
                "urn:pulumi:dev::proj::app::Component$pulumi:providers:aws:::west::provider-id",
            ),
            Err(super::super::PulumiError::InvalidProvider),
        );
        for (urn, reference) in [
            (
                "urn:pulumi:dev::proj::pulumi:providers:aws:::west",
                "urn:pulumi:dev::proj::pulumi:providers:aws:::west::id",
            ),
            (
                "urn:pulumi:dev::proj::app:infra:Component$pulumi:providers:aws:::west",
                "urn:pulumi:dev::proj::app:infra:Component$pulumi:providers:aws:::west::provider-id",
            ),
        ] {
            assert_eq!(PulumiUrn::parse(urn).as_ref().map(PulumiUrn::key), Ok(urn));
            assert_eq!(
                PulumiProviderReference::parse(reference)
                    .as_ref()
                    .map(PulumiProviderReference::as_str),
                Ok(reference),
            );
        }
    }
}
