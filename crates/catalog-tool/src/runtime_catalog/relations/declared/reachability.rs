use super::{BTreeMap, BTreeSet, RuntimeCatalogCompileError, Service, Target, model, resources};

pub(super) struct Reachability {
    direct: BTreeMap<usize, Vec<model::Declaration>>,
    resources: BTreeMap<usize, BTreeSet<String>>,
}

impl Reachability {
    pub fn new(
        service: Service<'_>,
        resources: &resources::Resources<'_, '_>,
    ) -> Result<Self, RuntimeCatalogCompileError> {
        let mut parents = BTreeMap::<usize, Vec<usize>>::new();
        let mut direct = BTreeMap::new();
        let mut reachable = BTreeMap::<_, BTreeSet<_>>::new();
        for (index, shape) in service.shapes()?.enumerate() {
            let resolved_shape = shape?;
            let declarations = model::direct(&resolved_shape, resources)?;
            if !declarations.is_empty() {
                reachable.insert(
                    index,
                    declarations
                        .iter()
                        .map(|row| row.resource.clone())
                        .collect(),
                );
                direct.insert(index, declarations);
            }
            record_parents(&resolved_shape, index, &mut parents)?;
        }
        let mut next = reachable.keys().copied().collect::<Vec<_>>();
        while let Some(index) = next.pop() {
            let next_resources = reachable
                .get(&index)
                .cloned()
                .ok_or(RuntimeCatalogCompileError::Capability)?;
            for parent in parents.get(&index).into_iter().flatten() {
                let entry = reachable.entry(*parent).or_default();
                next.extend(merge_resources(entry, &next_resources).then_some(*parent));
            }
        }
        Ok(Self {
            direct,
            resources: reachable,
        })
    }

    pub fn contains(&self, target: Target) -> bool {
        if let Target::Shape(index) = target {
            self.resources.contains_key(&index)
        } else {
            false
        }
    }

    pub fn direct(&self, target: Target) -> &[model::Declaration] {
        if let Target::Shape(index) = target {
            self.direct.get(&index).map_or(&[], Vec::as_slice)
        } else {
            &[]
        }
    }

    pub fn resources(&self, target: Target) -> impl Iterator<Item = &str> {
        let resources = if let Target::Shape(index) = target {
            self.resources.get(&index)
        } else {
            None
        };
        resources.into_iter().flatten().map(String::as_str)
    }
}

fn record_parents(
    shape: &super::Shape<'_>,
    index: usize,
    parents: &mut BTreeMap<usize, Vec<usize>>,
) -> Result<(), RuntimeCatalogCompileError> {
    for member in shape.members()? {
        if let Target::Shape(child) = member?.target {
            parents.entry(child).or_default().push(index);
        }
    }
    for target in [shape.element()?, shape.map_value()?].into_iter().flatten() {
        if let Target::Shape(child) = target {
            parents.entry(child).or_default().push(index);
        }
    }
    Ok(())
}

fn merge_resources(entry: &mut BTreeSet<String>, resources: &BTreeSet<String>) -> bool {
    let before = entry.len();
    for resource in resources.iter().map(String::as_str) {
        if !entry.contains(resource) {
            entry.insert(String::from(resource));
        }
    }
    entry.len() != before
}
