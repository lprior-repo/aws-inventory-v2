#![allow(dead_code)]
#[derive(Debug, PartialEq, Eq)]
enum RuntimeCatalogError {
    Selection(String),
    Capability,
}
enum PlanPurpose<'a> {
    Resource,
    AccountIdentity { unused: bool },
    RegionDiscovery { unused: bool },
    EndpointDiscovery,
    TagEndpoint(TagEndpoint<'a>),
}
struct TagEndpoint<'a> {
    parents: Box<[TagParent<'a>]>,
}
struct TagParent<'a> {
    operation: &'a str,
}
struct Alternative {
    service: &'static str,
    operation: &'static str,
}
enum BindingSource {
    Operation {
        service: &'static str,
        operation: &'static str,
    },
    OperationArn {
        service: &'static str,
        operation: &'static str,
    },
    OperationUrl {
        service: &'static str,
        operation: &'static str,
    },
    Context {
        service: &'static str,
        operation: &'static str,
    },
    ContextFromBranch {
        service: &'static str,
        operation: &'static str,
    },
    Alternatives(Box<[Alternative]>),
    Transformed {
        source: Box<Self>,
    },
    Constant,
}
struct Binding {
    source: BindingSource,
}
struct Branch {
    bindings: Vec<Binding>,
}
struct CallablePlan<'a> {
    service: &'a str,
    operation: &'a str,
    bindings: Vec<Binding>,
    branches: Vec<Branch>,
    purpose: PlanPurpose<'a>,
}
impl<'a> CallablePlan<'a> {
    fn service_name(&self) -> &'a str {
        self.service
    }
    fn operation_name(&self) -> &'a str {
        self.operation
    }
    fn purpose(&self) -> &PlanPurpose<'a> {
        &self.purpose
    }
    fn bindings(&self) -> &[Binding] {
        &self.bindings
    }
    fn branches(&self) -> &[Branch] {
        &self.branches
    }
}
struct RuntimeCatalog<'a> {
    plans: Box<[CallablePlan<'a>]>,
    index: Index,
}
struct Index(Vec<String>);
impl Index {
    fn with_plans(&self, plans: &[CallablePlan<'_>]) -> Result<Self, RuntimeCatalogError> {
        Ok(Self(
            plans
                .iter()
                .map(|p| p.operation_name().to_owned())
                .collect(),
        ))
    }
}
mod service_selection;
mod decode {
    use super::BindingSource;
    include!("producers.rs");
}

fn p(op: &'static str) -> CallablePlan<'static> {
    CallablePlan {
        service: "fixture",
        operation: op,
        bindings: vec![],
        branches: vec![],
        purpose: PlanPurpose::Resource,
    }
}
fn op(target: &'static str) -> Binding {
    Binding {
        source: BindingSource::Operation {
            service: "fixture",
            operation: target,
        },
    }
}
const NAMES: [&str; 8] = [
    "Leaf",
    "Plain",
    "Branch",
    "TagParent",
    "AlternativeA",
    "AlternativeB",
    "Bootstrap",
    "BootstrapParent",
];
fn catalog() -> RuntimeCatalog<'static> {
    let mut plans = NAMES.into_iter().map(p).collect::<Vec<_>>();
    plans[0].bindings.push(op("Plain"));
    plans[1].branches.push(Branch {
        bindings: vec![op("Branch")],
    });
    plans[2].purpose = PlanPurpose::TagEndpoint(TagEndpoint {
        parents: vec![TagParent {
            operation: "TagParent",
        }]
        .into_boxed_slice(),
    });
    plans[3].bindings.push(Binding {
        source: BindingSource::Transformed {
            source: Box::new(BindingSource::Alternatives(
                vec![
                    Alternative {
                        service: "fixture",
                        operation: "AlternativeA",
                    },
                    Alternative {
                        service: "fixture",
                        operation: "AlternativeB",
                    },
                ]
                .into_boxed_slice(),
            )),
        },
    });
    plans[6].purpose = PlanPurpose::EndpointDiscovery;
    plans[6].bindings.push(op("BootstrapParent"));
    let index = Index(NAMES.iter().map(|x| (*x).to_owned()).collect());
    RuntimeCatalog {
        plans: plans.into_boxed_slice(),
        index,
    }
}
fn guards() {
    let all = catalog()
        .select_services(&["fixture".into(), "fixture:Leaf".into()])
        .unwrap();
    assert_eq!(all.plans.len(), NAMES.len());
    let err = catalog()
        .select_services(&["fixture:Leaf".into(), "fixture:Leaf:extra".into()])
        .err()
        .unwrap();
    assert_eq!(
        err,
        RuntimeCatalogError::Selection("fixture:Leaf:extra".into())
    );
    let mut invalid = catalog();
    invalid.plans[7].bindings.push(op("NotAnOperation"));
    assert!(invalid.select_services(&[]).is_ok());
    let mut invalid = catalog();
    invalid.plans[7].bindings.push(op("NotAnOperation"));
    assert_eq!(
        invalid
            .select_services(&["fixture:Leaf".into()])
            .err()
            .unwrap(),
        RuntimeCatalogError::Capability
    );
}
fn main() {
    if std::env::args().any(|arg| arg == "--guards") {
        guards();
        return;
    }
    for mask in 0..16 {
        let inputs = [0, 1, 2, 6]
            .iter()
            .enumerate()
            .filter(|(i, _)| mask & (1 << i) != 0)
            .map(|(_, idx)| format!("fixture:{}", NAMES[*idx]))
            .collect::<Vec<_>>();
        let catalog = catalog().select_services(&inputs).unwrap();
        let ids = catalog
            .plans
            .iter()
            .map(|p| NAMES.iter().position(|n| *n == p.operation).unwrap())
            .collect::<Vec<_>>();
        assert!(ids.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(
            catalog.index.0,
            catalog
                .plans
                .iter()
                .map(|p| p.operation.to_owned())
                .collect::<Vec<_>>()
        );
        let value = ids.into_iter().fold(0u16, |acc, idx| acc | 1 << idx);
        println!("{mask},{value}");
    }
}
