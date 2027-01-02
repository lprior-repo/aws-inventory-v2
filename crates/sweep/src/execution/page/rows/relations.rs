mod json_doc;
mod target;

use crate::{SweepError, record, resource_projection};
use inventory_core::{
    catalog::runtime::{CallablePlan, ReferenceOwnerRule, RelationSource, RelationshipPlan},
    inventory::{
        EdgeSource, Observation, ReferenceComponent, ReferenceTarget, RegionId, ResourceId,
        ResourceKey, UnresolvedReference,
    },
    record::{FieldId, MapRef, Record, ValueRef},
};
use std::borrow::Cow;

pub(super) struct Context<'a, T: AsRef<ResourceKey> = Observation> {
    pub row: &'a Record,
    pub request: &'a Record,
    pub observation: &'a T,
    pub home: &'a RegionId,
    pub parent: Option<&'a ResourceKey>,
}

pub(super) struct RelationOutput<'a> {
    output: &'a mut Vec<UnresolvedReference>,
    limit: usize,
}

impl<T: AsRef<ResourceKey>> Context<'_, T> {
    pub(super) fn append_plan_recording<'a>(
        &self,
        catalog: &'a inventory_core::catalog::runtime::RuntimeCatalog<'_>,
        plan: &CallablePlan<'_>,
        output: &mut Vec<UnresolvedReference>,
        limit: usize,
    ) -> Result<Vec<&'a RelationshipPlan>, SweepError> {
        let mut supported = Vec::new();
        self.walk_plan(
            catalog,
            plan,
            &mut RelationOutput { output, limit },
            |relation| {
                supported.try_reserve(1)?;
                supported.push(relation);
                Ok(())
            },
        )?;
        Ok(supported)
    }

    pub(super) fn append_supported_plan(
        &self,
        plan: &CallablePlan<'_>,
        relations: &[&RelationshipPlan],
        output: &mut Vec<UnresolvedReference>,
        limit: usize,
    ) -> Result<(), SweepError> {
        for relation in relations {
            if !self.is_identity_member(plan, relation)? {
                self.append(relation, output, limit)?;
            }
        }
        Ok(())
    }

    pub(super) fn append_plan(
        &self,
        catalog: &inventory_core::catalog::runtime::RuntimeCatalog<'_>,
        plan: &CallablePlan<'_>,
        output: &mut Vec<UnresolvedReference>,
        limit: usize,
    ) -> Result<(), SweepError> {
        self.walk_plan(catalog, plan, &mut RelationOutput { output, limit }, |_| {
            Ok(())
        })
    }

    fn walk_plan<'a, F>(
        &self,
        catalog: &'a inventory_core::catalog::runtime::RuntimeCatalog<'_>,
        plan: &CallablePlan<'_>,
        output: &mut RelationOutput<'_>,
        mut capture: F,
    ) -> Result<(), SweepError>
    where
        F: FnMut(&'a RelationshipPlan) -> Result<(), SweepError>,
    {
        for relation in catalog.relationships_from(&self.observation.as_ref().kind) {
            if !plan.supports_relationship(relation)? {
                continue;
            }
            capture(relation)?;
            if !self.is_identity_member(plan, relation)? {
                self.append(relation, output.output, output.limit)?;
            }
        }
        Ok(())
    }

    fn is_identity_member(
        &self,
        plan: &CallablePlan<'_>,
        relation: &RelationshipPlan,
    ) -> Result<bool, SweepError> {
        if relation.edge_source != EdgeSource::Model
            || relation.source != RelationSource::SelectedOutput
            || !relation.components.is_empty()
            || relation.target_path != relation.source_path
        {
            return Ok(false);
        }
        let [target] = relation.target_kinds.as_ref() else {
            return Ok(false);
        };
        if target != &relation.source_kind
            && !matches!(
                (relation.source_kind.as_str(), target.as_str()),
                ("AWS::Lambda::Function", "AWS::Lambda::Version")
                    | ("AWS::Lambda::Version", "AWS::Lambda::Function")
            )
        {
            return Ok(false);
        }
        let Some(emission) = plan
            .resource_emissions()
            .iter()
            .find(|emission| emission.emits_kind(&relation.source_kind))
        else {
            return Ok(false);
        };
        record::is_identity_member(
            self.row,
            self.request,
            emission.identity(),
            &relation.source_path,
        )
    }

    pub(super) fn append(
        &self,
        relation: &RelationshipPlan,
        output: &mut Vec<UnresolvedReference>,
        limit: usize,
    ) -> Result<(), SweepError> {
        if !self.guard(relation)? {
            return Ok(());
        }
        if relation.json_doc.is_some() {
            return self.append_json_doc(relation, output, limit);
        }
        if relation.source == RelationSource::Parent {
            return self.append_parent(relation, output, limit);
        }
        if let Some(value) = self.value(relation.source, &relation.source_path)? {
            return self.append_value(relation, &value, output, limit);
        }
        if relation.source_path.is_empty() {
            return Ok(());
        }
        if relation.source_path.len() > 8 {
            return Err(SweepError::Operation(
                "relationship source path exceeds its bound",
            ));
        }
        let root = self.root(relation.source)?;
        let resolved_root = match root.get_name("$value")? {
            Some(ValueRef::Map(selected)) => selected,
            Some(_) => return Ok(()),
            None => root,
        };
        let mut append = |value| self.append_value(relation, &value, output, limit);
        visit_nested_path(resolved_root, &relation.source_path, &mut append)
    }

    fn append_value(
        &self,
        relation: &RelationshipPlan,
        value: &ValueRef<'_>,
        output: &mut Vec<UnresolvedReference>,
        limit: usize,
    ) -> Result<(), SweepError> {
        let ValueRef::List(values) = *value else {
            if let Some(text) = text(value, relation.source)? {
                self.push(relation, &text, output, limit)?;
            }
            return Ok(());
        };
        if !relation.components.is_empty() {
            return Err(SweepError::Operation(
                "compound relationship requires scalar source terms",
            ));
        }
        for current_value in values.try_iter()? {
            if let Some(text) = text(&current_value?, relation.source)? {
                self.push(relation, &text, output, limit)?;
            }
        }
        Ok(())
    }

    fn guard(&self, relation: &RelationshipPlan) -> Result<bool, SweepError> {
        let Some(guard) = &relation.guard else {
            return Ok(true);
        };
        match self.value(guard.source, &guard.path)? {
            None | Some(ValueRef::Null) => Ok(false),
            Some(ValueRef::Text(text)) => Ok(text == guard.equals),
            Some(_) => Err(SweepError::Operation(
                "relationship guard is not modeled text",
            )),
        }
    }

    fn append_parent(
        &self,
        relation: &RelationshipPlan,
        output: &mut Vec<UnresolvedReference>,
        limit: usize,
    ) -> Result<(), SweepError> {
        let Some(parent) = self.parent else {
            return Ok(());
        };
        if !relation.target_kinds.contains(&parent.kind) {
            return Ok(());
        }
        self.push(relation, parent.id.as_str(), output, limit)
    }

    fn root(&self, source: RelationSource) -> Result<MapRef<'_>, SweepError> {
        match source {
            RelationSource::SelectedOutput => Ok(self.row.root()),
            RelationSource::Request => Ok(self.request.root()),
            RelationSource::Parent => Err(SweepError::Operation(
                "parent relationship cannot select modeled fields",
            )),
        }
    }

    fn value(
        &self,
        source: RelationSource,
        path: &[FieldId],
    ) -> Result<Option<ValueRef<'_>>, SweepError> {
        let inner_source = match source {
            RelationSource::SelectedOutput => self.row,
            RelationSource::Request => self.request,
            RelationSource::Parent => {
                return Err(SweepError::Operation(
                    "parent relationship cannot select modeled fields",
                ));
            }
        };
        record::path_value(inner_source.root(), path)
    }

    fn push(
        &self,
        relation: &RelationshipPlan,
        value: &str,
        output: &mut Vec<UnresolvedReference>,
        limit: usize,
    ) -> Result<(), SweepError> {
        let Some(target) = self.target(relation, value)? else {
            return Ok(());
        };
        let reference = UnresolvedReference {
            from: self.observation.as_ref().clone(),
            relation: relation.relation.clone(),
            source: relation.edge_source,
            target,
        };
        push_reference(relation, reference, output, limit)
    }

    fn validate_request_arn(
        &self,
        source: RelationSource,
        relation: &RelationshipPlan,
        text: &str,
    ) -> Result<(), SweepError> {
        if source == RelationSource::Request
            && matches!(relation.owner, ReferenceOwnerRule::ExecutionAccount)
            && text.starts_with("arn:")
        {
            record::trusted_arn::validate_arn(
                text,
                Some(&record::IdentityContext {
                    account: &self.observation.as_ref().account,
                    region: self.home,
                }),
            )?;
        }
        Ok(())
    }
}

const MAX_NESTED_RELATION_ITEMS: usize = 100_000;

fn visit_nested_path<'a>(
    root: MapRef<'a>,
    path: &[FieldId],
    visit: &mut impl FnMut(ValueRef<'a>) -> Result<(), SweepError>,
) -> Result<(), SweepError> {
    let mut pending = Vec::new();
    let mut current = Some((ValueRef::Map(root), 0));
    let mut traversed = 0_usize;
    while let Some((value, index)) = current.take().or_else(|| pending.pop()) {
        if index == path.len() {
            visit(value)?;
            continue;
        }
        match value {
            ValueRef::Map(map) => {
                let field = path.get(index).copied().ok_or(SweepError::Operation(
                    "relationship source path cursor is invalid",
                ))?;
                let next_index = index.checked_add(1).ok_or(SweepError::Operation(
                    "relationship source path cursor is invalid",
                ))?;
                current = map.get_field(field)?.map(|child| (child, next_index));
            }
            ValueRef::List(values) => {
                append_nested_members(values, index, &mut pending, &mut traversed)?;
            }
            ValueRef::Null => {}
            ValueRef::Bool(_)
            | ValueRef::Int(_)
            | ValueRef::Float(_)
            | ValueRef::Text(_)
            | ValueRef::Bytes(_)
            | ValueRef::Time(_) => {
                return Err(SweepError::Operation(
                    "relationship source path intermediate is not modeled structure",
                ));
            }
        }
    }
    Ok(())
}

fn append_nested_members<'a>(
    values: inventory_core::record::ListRef<'a>,
    index: usize,
    pending: &mut Vec<(ValueRef<'a>, usize)>,
    traversed: &mut usize,
) -> Result<(), SweepError> {
    let count = values.count()?;
    *traversed = traversed
        .checked_add(count)
        .filter(|item_count| *item_count <= MAX_NESTED_RELATION_ITEMS)
        .ok_or(SweepError::Operation(
            "relationship source list exceeds its bound",
        ))?;
    pending.try_reserve(count)?;
    let start = pending.len();
    for member in values.try_iter()? {
        match member? {
            ValueRef::Null => {}
            structure @ ValueRef::Map(_) => pending.push((structure, index)),
            ValueRef::Bool(_)
            | ValueRef::Int(_)
            | ValueRef::Float(_)
            | ValueRef::Text(_)
            | ValueRef::Bytes(_)
            | ValueRef::Time(_)
            | ValueRef::List(_) => {
                return Err(SweepError::Operation(
                    "relationship source list element is not modeled structure",
                ));
            }
        }
    }
    pending
        .get_mut(start..)
        .ok_or(SweepError::Operation("nested traversal state is invalid"))?
        .reverse();
    Ok(())
}
fn push_reference(
    relation: &RelationshipPlan,
    reference: UnresolvedReference,
    output: &mut Vec<UnresolvedReference>,
    limit: usize,
) -> Result<(), SweepError> {
    if !inventory_engine::inventory::admits_reference(relation, &reference) {
        return Ok(());
    }
    if output.len() >= limit {
        return Err(SweepError::Operation(
            "page exceeds the atomic reference bound",
        ));
    }
    output.try_reserve(1)?;
    output.push(reference);
    Ok(())
}

fn text<'a>(
    value: &ValueRef<'a>,
    source: RelationSource,
) -> Result<Option<Cow<'a, str>>, SweepError> {
    match *value {
        ValueRef::Null | ValueRef::Text("") => Ok(None),
        ValueRef::Text(text_value) => Ok(Some(Cow::Borrowed(text_value))),
        ValueRef::Int(int_value) if source == RelationSource::SelectedOutput => {
            Ok(Some(Cow::Owned(int_value.to_string())))
        }
        ValueRef::Bool(_)
        | ValueRef::Int(_)
        | ValueRef::Float(_)
        | ValueRef::Bytes(_)
        | ValueRef::Time(_)
        | ValueRef::List(_)
        | ValueRef::Map(_) => Err(SweepError::Operation(
            "relationship source is not modeled reference text",
        )),
    }
}
