use crate::model::{CodegenError, ServiceModel, io_error, invalid};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::catalog::{Catalog, HttpBinding, Service, Shape, Target};
use inventory_core::record::ValueRef;
use std::collections::{BTreeMap, HashMap};
use std::fmt::{self, Display};
use std::fs;
use std::io::Write as _;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DefaultState {
    Absent,
    Null,
    Value,
}

impl Display for DefaultState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DefaultState::Absent => f.write_str("absent"),
            DefaultState::Null => f.write_str("null"),
            DefaultState::Value => f.write_str("value"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Direction {
    Always,
    Optional,
}

impl Display for Direction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Direction::Always => f.write_str("always"),
            Direction::Optional => f.write_str("optional"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct SyntheticMember<'a> {
    pub name: &'a str,
    pub target: Option<usize>,
    pub required: bool,
    pub default: DefaultState,
    pub client_optional: bool,
    pub actual_optional: Option<bool>,
    pub streaming: bool,
    pub http_payload: bool,
    pub owner_error: bool,
    pub idempotency_token: bool,
}

#[derive(Clone, Debug)]
pub struct SyntheticShape<'a> {
    pub name: &'a str,
    pub kind: &'static str,
    pub members: Vec<SyntheticMember<'a>>,
    pub element: Option<usize>,
    pub map_key: Option<usize>,
    pub map_value: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct SyntheticService<'a> {
    pub name: &'a str,
    pub output_roots: Vec<usize>,
    pub shapes: Vec<SyntheticShape<'a>>,
}

#[derive(Clone, Debug)]
pub struct Exception<'a> {
    pub service: &'a str,
    pub shape: &'a str,
    pub member: &'a str,
    pub direction: Direction,
    pub target_kind: &'static str,
    pub streaming: bool,
    pub http_payload: bool,
    pub owner_error: bool,
    pub default: DefaultState,
    pub idempotency_token: bool,
}

type MatrixKey = (&'static str, bool, DefaultState, bool, bool);

type ComparisonOutcome<'a> = (Vec<Exception<'a>>, usize, HashMap<MatrixKey, usize>);

pub fn emit(
    catalog_path: &Path,
    models_dir: &Path,
    registry_dir: &Path,
    tsv_path: &Path,
) -> Result<(), CodegenError> {
    let services = crate::discovery::discover(catalog_path, models_dir, registry_dir)?;
    let bytes = crate::model::read(catalog_path)?;
    let runtime = RuntimeCatalog::from_bytes(&bytes)?;
    let catalog = runtime.catalog();
    let mut exceptions: Vec<Exception<'_>> = Vec::new();
    let mut matrix: HashMap<MatrixKey, usize> = HashMap::new();
    let mut compared = 0usize;
    for service in &services {
        let (service_exceptions, service_compared, service_matrix) =
            compare_service_catalog(&catalog, service)?;
        exceptions.extend(service_exceptions);
        compared = compared.saturating_add(service_compared);
        for (key, count) in service_matrix {
            let entry = matrix.entry(key).or_default();
            *entry = entry.saturating_add(count);
        }
    }
    write_tsv(tsv_path, &exceptions)?;
    print_stats(compared, &exceptions, &matrix);
    Ok(())
}

fn compare_service_catalog<'a>(
    catalog: &Catalog<'a>,
    service: &ServiceModel,
) -> Result<ComparisonOutcome<'a>, CodegenError> {
    let catalog_service = catalog
        .service(service.catalog_name.as_str())?
        .ok_or_else(|| invalid(&service.catalog_name, "catalog service is missing"))?;
    let synthetic = build_synthetic(catalog_service, service)?;
    Ok(compare_service(&synthetic))
}

fn build_synthetic<'a>(
    catalog_service: Service<'a>,
    service: &ServiceModel,
) -> Result<SyntheticService<'a>, CodegenError> {
    let mut actual: HashMap<(&str, &str), bool> = HashMap::new();
    for shape in &service.shapes {
        for field in &shape.members {
            actual.insert(
                (shape.name.as_str(), field.name.as_str()),
                field.sdk_field_optional,
            );
        }
    }
    let mut shapes: Vec<SyntheticShape<'a>> = Vec::with_capacity(catalog_service.shape_count());
    for index in 0..catalog_service.shape_count() {
        let Some(shape) = catalog_service.shape(index)? else {
            return Err(invalid(
                &service.catalog_name,
                "catalog shape index is out of range",
            ));
        };
        shapes.push(build_shape_synthetic(
            catalog_service,
            shape,
            &actual,
            &service.catalog_name,
        )?);
    }
    let mut outputs: HashMap<&str, Target> = HashMap::new();
    for operation in catalog_service.operations()? {
        let operation = operation?;
        outputs.insert(operation.name()?, operation.output()?);
    }
    let mut output_roots: Vec<usize> = Vec::new();
    for operation_model in &service.operations {
        let Some(target) = outputs.get(operation_model.operation.as_str()) else {
            return Err(invalid(
                &service.catalog_name,
                &format!("catalog operation {} is missing", operation_model.operation),
            ));
        };
        if let Target::Shape(index) = *target {
            output_roots.push(index);
        }
    }
    Ok(SyntheticService {
        name: catalog_service.name()?,
        output_roots,
        shapes,
    })
}

fn build_shape_synthetic<'a>(
    catalog_service: Service<'a>,
    shape: Shape<'a>,
    actual: &HashMap<(&str, &str), bool>,
    service_name: &str,
) -> Result<SyntheticShape<'a>, CodegenError> {
    let name = shape.name()?;
    let kind = shape.kind()?;
    let owner_error = shape.error()?.is_some();
    let mut members: Vec<SyntheticMember<'a>> = Vec::new();
    for member in shape.members()? {
        let member = member?;
        let member_name = member.name()?;
        let target = match member.target {
            Target::Shape(index) => Some(index),
            _ => None,
        };
        let streaming = match member.target {
            Target::Shape(index) => {
                let target_shape = catalog_service
                    .shape(index)?
                    .ok_or_else(|| invalid(service_name, "catalog shape target is out of range"))?;
                target_shape.wire()?.streaming()?
            }
            _ => false,
        };
        let http_payload = matches!(member.wire()?.binding()?, HttpBinding::Payload);
        let idempotency_token = member.wire()?.idempotency_token()?;
        let default = match member.default_value()? {
            None => DefaultState::Absent,
            Some(ValueRef::Null) => DefaultState::Null,
            Some(_) => DefaultState::Value,
        };
        let actual_optional = actual.get(&(name, member_name)).copied();
        members.push(SyntheticMember {
            name: member_name,
            target,
            required: member.required,
            default,
            client_optional: member.client_optional()?,
            actual_optional,
            streaming,
            http_payload,
            owner_error,
            idempotency_token,
        });
    }
    Ok(SyntheticShape {
        name,
        kind,
        members,
        element: target_index(shape.element()?),
        map_key: target_index(shape.map_key()?),
        map_value: target_index(shape.map_value()?),
    })
}

fn target_index(target: Option<Target>) -> Option<usize> {
    match target {
        Some(Target::Shape(index)) => Some(index),
        _ => None,
    }
}

fn compare_service<'a>(
    service: &SyntheticService<'a>,
) -> ComparisonOutcome<'a> {
    let mut exceptions: Vec<Exception<'_>> = Vec::new();
    let mut matrix: HashMap<MatrixKey, usize> = HashMap::new();
    let mut compared = 0usize;
    let mut visited: Vec<bool> = vec![false; service.shapes.len()];
    let mut pending: Vec<usize> = service
        .output_roots
        .iter()
        .filter_map(|root| service.shapes.get(*root).map(|_| *root))
        .collect();
    while let Some(index) = pending.pop() {
        let Some(flag) = visited.get_mut(index) else {
            continue;
        };
        if *flag {
            continue;
        }
        *flag = true;
        let Some(shape) = service.shapes.get(index) else {
            continue;
        };
        if shape.kind == "structure" {
            for member in &shape.members {
                compared = compared.saturating_add(1);
                if let Some(actual_optional) = member.actual_optional {
                    let target_kind = member.target.map_or("prelude", |index| {
                        service
                            .shapes
                            .get(index)
                            .map_or("unknown", |shape| shape.kind)
                    });
                    let entry = matrix
                        .entry((
                            target_kind,
                            member.required,
                            member.default,
                            member.client_optional,
                            actual_optional,
                        ))
                        .or_default();
                    *entry = entry.saturating_add(1);
                }
                if let Some(exception) = classify(service, shape.name, member) {
                    exceptions.push(exception);
                }
            }
        }
        for member in &shape.members {
            if let Some(target) = member.target {
                pending.push(target);
            }
        }
        for target in [shape.element, shape.map_key, shape.map_value]
            .into_iter()
            .flatten()
        {
            pending.push(target);
        }
    }
    (exceptions, compared, matrix)
}

pub fn predicted_non_optional(
    required: bool,
    default: DefaultState,
    client_optional: bool,
    target_kind: &str,
) -> bool {
    (required || default == DefaultState::Value)
        && !client_optional
        && target_kind != "structure"
        && target_kind != "union"
}

fn classify<'a>(
    service: &SyntheticService<'a>,
    shape_name: &'a str,
    member: &SyntheticMember<'a>,
) -> Option<Exception<'a>> {
    let actual_optional = member.actual_optional?;
    let target_kind = member.target.map_or("prelude", |index| {
        service
            .shapes
            .get(index)
            .map_or("unknown", |shape| shape.kind)
    });
    let predicted =
        predicted_non_optional(member.required, member.default, member.client_optional, target_kind);
    if predicted != actual_optional {
        return None;
    }
    let direction = if predicted {
        Direction::Optional
    } else {
        Direction::Always
    };
    Some(Exception {
        service: service.name,
        shape: shape_name,
        member: member.name,
        direction,
        target_kind,
        streaming: member.streaming,
        http_payload: member.http_payload,
        owner_error: member.owner_error,
        default: member.default,
        idempotency_token: member.idempotency_token,
    })
}

fn write_tsv(path: &Path, exceptions: &[Exception<'_>]) -> Result<(), CodegenError> {
    let mut sorted = exceptions.to_vec();
    sorted.sort_unstable_by(|left, right| {
        (left.service, left.shape, left.member).cmp(&(right.service, right.shape, right.member))
    });
    if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        fs::create_dir_all(parent).map_err(|source| io_error(path, source))?;
    }
    let file = fs::File::create(path).map_err(|source| io_error(path, source))?;
    let mut writer = std::io::BufWriter::new(file);
    writeln!(writer, "service\tshape\tmember\tactual").map_err(|source| io_error(path, source))?;
    for exception in &sorted {
        writeln!(
            writer,
            "{}\t{}\t{}\t{}",
            exception.service, exception.shape, exception.member, exception.direction
        )
        .map_err(|source| io_error(path, source))?;
    }
    writer.flush().map_err(|source| io_error(path, source))?;
    Ok(())
}

fn print_stats(
    compared: usize,
    exceptions: &[Exception<'_>],
    matrix: &HashMap<MatrixKey, usize>,
) {
    println!("members compared: {compared}");
    let mut always = 0usize;
    let mut optional = 0usize;
    for exception in exceptions {
        match exception.direction {
            Direction::Always => always = always.saturating_add(1),
            Direction::Optional => optional = optional.saturating_add(1),
        }
    }
    println!("disagreements always: {always}");
    println!("disagreements optional: {optional}");
    let mut by_service: BTreeMap<&str, usize> = BTreeMap::new();
    for exception in exceptions {
        let entry = by_service.entry(exception.service).or_default();
        *entry = entry.saturating_add(1);
    }
    let mut ranked: Vec<(&str, usize)> = by_service.into_iter().collect();
    ranked.sort_unstable_by(|left, right| {
        right.1.cmp(&left.1).then_with(|| left.0.cmp(right.0))
    });
    println!("top services by disagreements:");
    for (service, count) in ranked.iter().take(10) {
        println!("  {service}\t{count}");
    }
    println!("breakdown by direction:");
    for direction in [Direction::Always, Direction::Optional] {
        let selected: Vec<&Exception<'_>> = exceptions
            .iter()
            .filter(|exception| exception.direction == direction)
            .collect();
        println!("  {direction} total {}", selected.len());
        print_group(&selected, "target_kind", |exception| exception.target_kind);
        print_group(&selected, "streaming", |exception| exception.streaming);
        print_group(&selected, "http_payload", |exception| exception.http_payload);
        print_group(&selected, "default", |exception| exception.default);
        print_group(&selected, "owner_error", |exception| exception.owner_error);
        print_group(
            &selected,
            "idempotency_token",
            |exception| exception.idempotency_token,
        );
    }
    println!("matrix target_kind required default client_optional actual_optional count:");
    let mut rows: Vec<(MatrixKey, usize)> =
        matrix.iter().map(|(key, count)| (*key, *count)).collect();
    rows.sort_unstable();
    for ((target_kind, required, default, client_optional, actual_optional), count) in rows {
        println!(
            "  {target_kind}\t{required}\t{default}\t{client_optional}\t{actual_optional}\t{count}"
        );
    }
}

fn print_group<'x, K: Ord + Display>(
    exceptions: &[&Exception<'x>],
    label: &str,
    key: impl Fn(&Exception<'x>) -> K,
) {
    let mut counts: BTreeMap<K, usize> = BTreeMap::new();
    for exception in exceptions {
        let entry = counts.entry(key(exception)).or_default();
        *entry = entry.saturating_add(1);
    }
    println!("    {label}:");
    for (key, count) in counts {
        println!("      {key}\t{count}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn member(
        name: &'static str,
        target: Option<usize>,
        required: bool,
        default: DefaultState,
        client_optional: bool,
        actual_optional: bool,
    ) -> SyntheticMember<'static> {
        SyntheticMember {
            name,
            target,
            required,
            default,
            client_optional,
            actual_optional: Some(actual_optional),
            streaming: false,
            http_payload: false,
            owner_error: false,
            idempotency_token: false,
        }
    }

    fn scalar(
        name: &'static str,
        required: bool,
        default: DefaultState,
        client_optional: bool,
        actual_optional: bool,
    ) -> SyntheticMember<'static> {
        member(name, None, required, default, client_optional, actual_optional)
    }

    fn structure(
        name: &'static str,
        members: Vec<SyntheticMember<'static>>,
    ) -> SyntheticShape<'static> {
        SyntheticShape {
            name,
            kind: "structure",
            members,
            element: None,
            map_key: None,
            map_value: None,
        }
    }

    fn synthetic_service() -> SyntheticService<'static> {
        SyntheticService {
            name: "demo",
            output_roots: vec![0],
            shapes: vec![
                structure(
                    "DemoOutput",
                    vec![
                        member("RequiredScalar", Some(1), true, DefaultState::Absent, false, false),
                        member("RequiredStructure", Some(2), true, DefaultState::Absent, false, true),
                        member("RequiredUnion", Some(3), true, DefaultState::Absent, false, true),
                        member("DefaultedScalar", Some(1), false, DefaultState::Value, false, false),
                        member("ClientOptionalRequired", Some(1), true, DefaultState::Absent, true, true),
                        member("OptionalMember", Some(1), false, DefaultState::Absent, false, true),
                        member("AlwaysException", Some(1), false, DefaultState::Absent, false, false),
                        member("OptionalException", Some(1), true, DefaultState::Absent, false, true),
                        member("DefaultedOptionalException", Some(1), false, DefaultState::Value, false, true),
                        member("StructureAlwaysException", Some(2), true, DefaultState::Absent, false, false),
                    ],
                ),
                SyntheticShape {
                    name: "StringShape",
                    kind: "string",
                    members: Vec::new(),
                    element: None,
                    map_key: None,
                    map_value: None,
                },
                structure(
                    "StructTarget",
                    vec![scalar("NestedAlways", false, DefaultState::Absent, false, false)],
                ),
                SyntheticShape {
                    name: "UnionTarget",
                    kind: "union",
                    members: Vec::new(),
                    element: None,
                    map_key: None,
                    map_value: None,
                },
            ],
        }
    }

    #[test]
    fn prediction_matches_documented_rule() {
        assert!(predicted_non_optional(true, DefaultState::Absent, false, "string"));
        assert!(!predicted_non_optional(true, DefaultState::Absent, true, "string"));
        assert!(predicted_non_optional(false, DefaultState::Value, false, "string"));
        assert!(predicted_non_optional(true, DefaultState::Value, false, "list"));
        assert!(!predicted_non_optional(true, DefaultState::Value, true, "string"));
        assert!(!predicted_non_optional(false, DefaultState::Null, false, "string"));
        assert!(!predicted_non_optional(false, DefaultState::Absent, true, "string"));
        assert!(!predicted_non_optional(false, DefaultState::Absent, false, "string"));
        assert!(!predicted_non_optional(true, DefaultState::Absent, false, "structure"));
        assert!(!predicted_non_optional(true, DefaultState::Value, false, "structure"));
        assert!(!predicted_non_optional(true, DefaultState::Absent, false, "union"));
        assert!(!predicted_non_optional(false, DefaultState::Value, false, "union"));
    }

    #[test]
    fn comparison_flags_only_true_exceptions() {
        let (exceptions, compared, _matrix) = compare_service(&synthetic_service());
        assert_eq!(compared, 11);
        let mut rows: Vec<(&str, &str, &str, Direction)> = exceptions
            .iter()
            .map(|exception| {
                (
                    exception.service,
                    exception.shape,
                    exception.member,
                    exception.direction,
                )
            })
            .collect();
        rows.sort();
        assert_eq!(
            rows,
            vec![
                ("demo", "DemoOutput", "AlwaysException", Direction::Always),
                (
                    "demo",
                    "DemoOutput",
                    "DefaultedOptionalException",
                    Direction::Optional
                ),
                ("demo", "DemoOutput", "OptionalException", Direction::Optional),
                (
                    "demo",
                    "DemoOutput",
                    "StructureAlwaysException",
                    Direction::Always
                ),
                ("demo", "StructTarget", "NestedAlways", Direction::Always),
            ]
        );
    }
}
