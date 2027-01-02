mod target;
use super::{
    AccountId, CallablePlan, Kind, MapRef, Record, Region, ResourceProjectionPlan, SweepError,
    ValueRef, record,
};
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::{EdgeSource, ReferenceTarget, Relation, ResourceId, UnresolvedReference},
};
use target::target;

pub(crate) fn trust_references(
    catalog: &RuntimeCatalog<'_>,
    plan: &CallablePlan<'_>,
    observation: &inventory_core::inventory::ResourceKey,
    row: &Record,
) -> Result<Vec<UnresolvedReference>, SweepError> {
    let Some(ResourceProjectionPlan::IamTrustSummary { path }) = plan.projection() else {
        return Ok(Vec::new());
    };
    let relation = Relation::parse("DECLARES_TRUST")?;
    let Some(ValueRef::Map(summary)) = record::path_value(row.root(), path)? else {
        return Ok(Vec::new());
    };
    Trust {
        catalog,
        observation,
        relation,
    }
    .collect(summary)
}

struct Trust<'a, 'catalog> {
    catalog: &'a RuntimeCatalog<'catalog>,
    observation: &'a inventory_core::inventory::ResourceKey,
    relation: Relation,
}

impl Trust<'_, '_> {
    fn collect(&self, summary: MapRef<'_>) -> Result<Vec<UnresolvedReference>, SweepError> {
        let Some(ValueRef::List(statements)) = summary.get_name("trust_statements")? else {
            return Err(SweepError::Operation(
                "trust projection lacks bounded statements",
            ));
        };
        if statements.count()? > 128 {
            return Err(SweepError::Operation("trust statement bound exceeded"));
        }
        let mut output = Vec::new();
        for statement in statements.try_iter()? {
            self.statement(&mut output, &statement?)?;
        }
        Ok(output)
    }

    fn statement(
        &self,
        output: &mut Vec<UnresolvedReference>,
        statement: &ValueRef<'_>,
    ) -> Result<(), SweepError> {
        let ValueRef::Map(map_statement) = *statement else {
            return Err(SweepError::Operation("invalid trust summary statement"));
        };
        if !matches!(
            map_statement.get_name("effect")?,
            Some(ValueRef::Text("Allow"))
        ) {
            return Ok(());
        }
        let Some(ValueRef::Map(principals)) = map_statement.get_name("principals")? else {
            return Ok(());
        };
        for principal in principals.try_iter()? {
            let (principal_type, values) = principal?;
            if !matches!(
                principal_type,
                inventory_core::record::KeyRef::Name("AWS" | "Federated")
            ) {
                continue;
            }
            self.principals(output, &values)?;
        }
        Ok(())
    }

    fn principals(
        &self,
        output: &mut Vec<UnresolvedReference>,
        values: &ValueRef<'_>,
    ) -> Result<(), SweepError> {
        let ValueRef::List(list_values) = *values else {
            return Err(SweepError::Operation("invalid trust principal list"));
        };
        for value in list_values.try_iter()? {
            let ValueRef::Text(text_value) = value? else {
                return Err(SweepError::Operation("invalid trust principal"));
            };
            self.append(output, text_value)?;
        }
        Ok(())
    }

    fn append(&self, output: &mut Vec<UnresolvedReference>, value: &str) -> Result<(), SweepError> {
        if let Some(target) = target(self.catalog, self.observation, value)? {
            if output.len() >= 256 {
                return Err(SweepError::Operation("trust principal bound exceeded"));
            }
            output.try_reserve(1)?;
            output.push(UnresolvedReference {
                from: self.observation.clone(),
                relation: self.relation.clone(),
                source: EdgeSource::ReviewedRule,
                target,
            });
        }
        Ok(())
    }
}
