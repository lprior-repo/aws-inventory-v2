use super::{Failure, ModelValues, PoliciesWithValues, output::Report, render, service};
use crate::{
    classes::DenyList,
    endpoints::{self, DerivedEndpoint, ServiceClass},
    overlay::{Scope, ServiceOverlay, check::orchestration},
    plans::{Model, Vocabulary},
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

pub struct Generator {
    values: BTreeMap<String, Value>,
    vocabulary: Vocabulary,
    selected: BTreeSet<String>,
    scopes: BTreeMap<String, Scope>,
    reviewed: BTreeMap<String, ServiceOverlay>,
}

#[derive(Default)]
pub struct Generated {
    pub(super) files: BTreeMap<String, String>,
    pub(super) report: String,
    policies: Vec<ServiceOverlay>,
}

impl Generated {
    pub fn files(&self) -> &BTreeMap<String, String> {
        &self.files
    }

    pub fn report(&self) -> &str {
        &self.report
    }

    pub fn policies(&self) -> &[ServiceOverlay] {
        &self.policies
    }
}

impl Generator {
    /// `select` runs after every model is parsed and before endpoint rules are verified,
    /// so endpoints are verified only for the services that will be generated.
    pub fn read(
        source: &Path,
        select: impl FnOnce(&BTreeMap<String, Value>) -> Result<BTreeSet<String>, Failure>,
    ) -> Result<Self, Failure> {
        let values = orchestration::read_model_values(source)?;
        Self::from_values(source, values, select)
    }

    pub(super) fn from_values(
        source: &Path,
        values: ModelValues,
        select: impl FnOnce(&ModelValues) -> Result<BTreeSet<String>, Failure>,
    ) -> Result<Self, Failure> {
        let mut vocabulary = Vocabulary::default();
        for (service, value) in &values {
            vocabulary.record(&Model::parse(value, service)?)?;
        }
        let selected = select(&values)?;
        let scopes = endpoints::verified_endpoints_for(source, &selected)?
            .into_iter()
            .filter_map(|(service, endpoint)| {
                scope(endpoint.endpoint()).map(|scope| (service, scope))
            })
            .collect();
        let mut reviewed = crate::overlay::embedded()?
            .into_iter()
            .map(|policy| (policy.service().to_owned(), policy))
            .collect::<BTreeMap<_, _>>();
        for (service, names, format) in crate::overlay::builtin::model_deferrals() {
            if let (Some(value), Some(policy)) = (values.get(service), reviewed.get_mut(service)) {
                crate::overlay::model_defer::add_diagnostics(policy, value, names, format)?;
            }
        }
        Ok(Self {
            values,
            vocabulary,
            selected,
            scopes,
            reviewed,
        })
    }

    pub fn values(&self) -> &BTreeMap<String, Value> {
        &self.values
    }

    pub fn generate(&self, deny: &DenyList<'_>) -> Result<Generated, Failure> {
        let deny = deny.with_builtin();
        let mut generated = Generated::default();
        let mut report = Report::default();
        let mut bytes = 0_usize;
        for name in &self.selected {
            let entry = self.service(name, &deny)?;
            report.service(name, &entry)?;
            add(&mut generated, name, entry.policy, &mut bytes)?;
        }
        generated.report = report.finish()?;
        Ok(generated)
    }

    pub fn compile(&self, deny: &DenyList<'_>) -> Result<Vec<ServiceOverlay>, Failure> {
        let deny = deny.with_builtin();
        self.selected
            .iter()
            .map(|name| Ok(self.service(name, &deny)?.policy))
            .collect()
    }

    pub(super) fn merge_compiled(self, deny: &DenyList<'_>) -> Result<PoliciesWithValues, Failure> {
        let generated = self.compile(deny)?;
        let policies =
            crate::overlay::merge::merge(self.reviewed.into_values().collect(), generated)?;
        Ok((self.values, policies))
    }

    fn service(
        &self,
        name: &str,
        deny: &DenyList<'_>,
    ) -> Result<service::GeneratedService, Failure> {
        let value = self
            .values
            .get(name)
            .ok_or_else(|| format!("unknown service {name}"))?;
        let model = Model::parse(value, name)?;
        Ok(service::generate(
            name,
            &model,
            self.scopes.get(name).copied(),
            &self.vocabulary,
            deny,
            self.reviewed.get(name),
        )?)
    }

    pub fn check(
        &self,
        policies: &[ServiceOverlay],
        deny: &DenyList<'_>,
    ) -> Result<crate::overlay::CheckedOverlays, Failure> {
        Ok(orchestration::check_model_policies(
            &self.values,
            policies,
            deny,
        )?)
    }
}

fn add(
    generated: &mut Generated,
    name: &str,
    policy: ServiceOverlay,
    bytes: &mut usize,
) -> Result<(), Failure> {
    let text = render::render(&policy)?;
    *bytes = bytes
        .checked_add(text.len())
        .ok_or("generated byte count overflow")?;
    if *bytes > 67_108_864 {
        return Err("generated files exceed 64 MiB".into());
    }
    generated.files.insert(name.to_owned(), text);
    generated.policies.try_reserve(1)?;
    generated.policies.push(policy);
    Ok(())
}

fn scope(endpoint: &DerivedEndpoint) -> Option<Scope> {
    match endpoint {
        DerivedEndpoint::Resolved {
            class: ServiceClass::Global,
            ..
        } => Some(Scope::Account),
        DerivedEndpoint::Resolved {
            class: ServiceClass::Regional,
            ..
        } => Some(Scope::Region),
        _ => None,
    }
}
