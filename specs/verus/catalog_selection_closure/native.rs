#![allow(dead_code)]
use std::io::Write as _;
#[derive(Debug, PartialEq, Eq)]
enum RuntimeCatalogError {
    Selection(String),
    Capability,
    Bounds,
}
#[derive(Clone, Debug, PartialEq, Eq)]
enum PlanPurpose<'a> {
    Resource,
    AccountIdentity { unused: bool },
    RegionDiscovery { unused: bool },
    EndpointDiscovery,
    TagEndpoint(TagEndpoint<'a>),
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct TagEndpoint<'a> {
    parents: Box<[TagParent<'a>]>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct TagParent<'a> {
    operation: &'a str,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Alternative {
    service: &'static str,
    operation: &'static str,
}
#[derive(Clone, Debug, PartialEq, Eq)]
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
#[derive(Clone, Debug, PartialEq, Eq)]
struct Binding {
    source: BindingSource,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Branch {
    bindings: Vec<Binding>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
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
#[derive(Debug, PartialEq, Eq)]
struct RuntimeCatalog<'a> {
    bytes: &'a [u8],
    source_digest: std::sync::OnceLock<[u8; 32]>,
    catalog: &'a str,
    plans: Box<[CallablePlan<'a>]>,
    schemas: Box<[u8]>,
    name_paths: Box<[u8]>,
    relations: Box<[u8]>,
    coverage: Box<[u8]>,
    decisions: Box<[u8]>,
    provenance: String,
    index: Index,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Index(Vec<String>);
impl Index {
    fn with_plans(self, plans: &[CallablePlan<'_>]) -> Result<Self, RuntimeCatalogError> {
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
        bytes: b"source",
        source_digest: std::sync::OnceLock::from([7; 32]),
        catalog: "fixture",
        plans: plans.into_boxed_slice(),
        schemas: Box::new([1]),
        name_paths: Box::new([2]),
        relations: Box::new([3]),
        coverage: Box::new([4]),
        decisions: Box::new([5]),
        provenance: "reviewed".into(),
        index,
    }
}

fn select<'a>(
    source: RuntimeCatalog<'a>,
    selectors: &[String],
) -> Result<RuntimeCatalog<'a>, RuntimeCatalogError> {
    let view = source.selected_services(selectors);
    let owned = source.select_services(selectors);
    assert_eq!(view, owned);
    owned
}

fn guards() {
    let all = select(catalog(), &["fixture".into(), "fixture:Leaf".into()]).unwrap();
    assert_eq!(all.plans.len(), NAMES.len());
    let err = select(
        catalog(),
        &["fixture:Leaf".into(), "fixture:Leaf:extra".into()],
    )
    .unwrap_err();
    assert_eq!(
        err,
        RuntimeCatalogError::Selection("fixture:Leaf:extra".into())
    );
    let mut invalid = catalog();
    invalid.plans[7].bindings.push(op("NotAnOperation"));
    assert!(select(invalid, &[]).is_ok());
    let mut invalid = catalog();
    invalid.plans[7].bindings.push(op("NotAnOperation"));
    assert_eq!(
        select(invalid, &["fixture:Leaf".into()]).unwrap_err(),
        RuntimeCatalogError::Capability
    );
}
fn emit(args: std::fmt::Arguments<'_>) {
    if let Err(error) = writeln!(std::io::stdout().lock(), "{args}") {
        panic!("failed printing to stdout: {error}");
    }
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
        let catalog = select(catalog(), &inputs).unwrap();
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
        emit(format_args!("{mask},{value}"));
    }
}
