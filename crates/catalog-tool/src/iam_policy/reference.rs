use super::{
    BTreeMap, BTreeSet, Error, MAPPINGS_PATH, Mappings, Path, REFERENCE_PATH, ReportMode,
    RuntimeCatalog, operations,
};
use serde::Deserialize;
use std::process::Command;

const SOURCE: &str = "https://servicereference.us-east-1.amazonaws.com/";

#[derive(Deserialize)]
struct Entry {
    service: String,
    url: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Service {
    name: String,
    actions: Vec<Action>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Action {
    name: String,
    annotations: Annotations,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Annotations {
    properties: Properties,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Properties {
    is_write: bool,
}

pub(super) fn parse(text: &str) -> Result<BTreeMap<String, &str>, Error> {
    text.lines()
        .filter(|line| !line.starts_with('#'))
        .try_fold(BTreeMap::new(), |mut map, line| {
            let mut fields = line.split('\t');
            let (Some(prefix), Some(name), Some(access), None) =
                (fields.next(), fields.next(), fields.next(), fields.next())
            else {
                return Err(Error::BadReferenceRow {
                    row: line.to_owned(),
                });
            };
            if !matches!(access, "read" | "write")
                || prefix.is_empty()
                || name.is_empty()
                || !prefix
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
                || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            {
                return Err(Error::BadReferenceRow {
                    row: line.to_owned(),
                });
            }
            if map.insert(format!("{prefix}:{name}"), access).is_some() {
                return Err(Error::DuplicateReferenceRow {
                    row: line.to_owned(),
                });
            }
            Ok(map)
        })
}

pub fn refresh(root: &Path, date: &str) -> Result<(), Error> {
    validate_date(date)?;
    let bytes = std::fs::read(root.join("catalog/aws-api.catalog"))?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let mappings: Mappings = toml::from_str(&crate::report::read_text(&root.join(MAPPINGS_PATH))?)?;
    let prefixes = derive_prefixes(&catalog, &mappings)?;
    let rows = fetch_rows(&prefixes)?;
    let text = render_artifact(&rows, date);
    parse(&text)?;
    Ok(crate::report::publish(
        &root.join(REFERENCE_PATH),
        &text,
        ReportMode::Write,
    )?)
}

fn derive_prefixes(
    catalog: &RuntimeCatalog<'_>,
    mappings: &Mappings,
) -> Result<BTreeSet<String>, Error> {
    let mut prefixes: BTreeSet<String> = operations(catalog)?
        .iter()
        .map(|op| op.prefix.to_owned())
        .collect();
    catalog
        .plans()
        .iter()
        .try_for_each(|plan| -> Result<(), Error> {
            if let Some(prefix) = plan.service().arn_namespace()? {
                prefixes.insert(prefix.to_owned());
            }
            Ok(())
        })?;
    mappings
        .operation
        .values()
        .filter_map(|action| action.split_once(':'))
        .for_each(|(prefix, _)| {
            prefixes.insert(prefix.to_owned());
        });
    Ok(prefixes)
}

fn render_artifact(rows: &BTreeSet<String>, date: &str) -> String {
    format!(
        "# Source: {SOURCE}\n# Retrieved: {date}\n# service\taction\taccess\n{}",
        rows.iter().cloned().collect::<String>()
    )
}

fn fetch_rows(prefixes: &BTreeSet<String>) -> Result<BTreeSet<String>, Error> {
    let entries: Vec<Entry> = serde_json::from_slice(&fetch(SOURCE)?)?;
    let rows = entries
        .into_iter()
        .filter(|entry| prefixes.contains(&entry.service))
        .try_fold(BTreeSet::new(), |mut rows, entry| -> Result<_, Error> {
            let url = entry_url(&entry)?;
            let service = service_document(&entry, &fetch(url)?)?;
            rows.extend(service.actions.into_iter().map(|action| {
                format!(
                    "{}\t{}\t{}\n",
                    service.name,
                    action.name,
                    if action.annotations.properties.is_write {
                        "write"
                    } else {
                        "read"
                    }
                )
            }));
            Ok(rows)
        })?;
    Ok(rows)
}

fn fetch(url: &str) -> Result<Vec<u8>, Error> {
    let output = Command::new("curl")
        .args([
            "--fail",
            "--silent",
            "--show-error",
            "--max-time",
            "60",
            "--max-filesize",
            "8388608",
            url,
        ])
        .output()?;
    if !output.status.success() {
        return Err(Error::ReferenceFetch {
            url: url.to_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        });
    }
    Ok(output.stdout)
}
pub(super) fn validate_date(date: &str) -> Result<(), Error> {
    let invalid = || Error::InvalidReferenceDate {
        date: date.to_owned(),
    };
    let mut fields = date.split('-');
    let (Some(year), Some(month), Some(day), None) =
        (fields.next(), fields.next(), fields.next(), fields.next())
    else {
        return Err(invalid());
    };
    if year.len() != 4
        || month.len() != 2
        || day.len() != 2
        || ![year, month, day]
            .iter()
            .all(|field| field.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(invalid());
    }
    let parsed_year: u16 = year.parse().map_err(|_| invalid())?;
    let parsed_month: u16 = month.parse().map_err(|_| invalid())?;
    let parsed_day: u16 = day.parse().map_err(|_| invalid())?;
    let leap = parsed_year.is_multiple_of(4)
        && (!parsed_year.is_multiple_of(100) || parsed_year.is_multiple_of(400));
    let days = match parsed_month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => 28_u16.saturating_add(u16::from(leap)),
        _ => return Err(invalid()),
    };
    if parsed_year == 0 || parsed_day == 0 || parsed_day > days {
        return Err(invalid());
    }
    Ok(())
}

fn entry_url(entry: &Entry) -> Result<&str, Error> {
    if !entry.url.starts_with(SOURCE) {
        return Err(Error::ForeignReferenceUrl {
            url: entry.url.clone(),
        });
    }
    Ok(&entry.url)
}

fn service_document(entry: &Entry, bytes: &[u8]) -> Result<Service, Error> {
    let service: Service = serde_json::from_slice(bytes)?;
    if service.name != entry.service {
        return Err(Error::ReferenceServiceMismatch {
            expected: entry.service.clone(),
            actual: service.name,
        });
    }
    Ok(service)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn given_calendar_dates_when_validated_then_invalid_dates_fail() {
        ["2026-11-24", "2024-02-29", "2000-02-29"]
            .iter()
            .for_each(|date| assert!(validate_date(date).is_ok()));
        [
            "9999-99-99",
            "2026-02-29",
            "1900-02-29",
            "2026-04-31",
            "2026-00-01",
            "2026-01-00",
            "0000-01-01",
            "2026-1-01",
            "----------",
            "2026a11a24",
        ]
        .iter()
        .for_each(|date| assert!(validate_date(date).is_err()));
    }

    #[test]
    fn given_reference_entries_when_validated_then_foreign_urls_and_service_mismatches_fail()
    -> Result<(), Error> {
        let entry = Entry {
            service: "s3".into(),
            url: format!("{SOURCE}v1/s3/s3.json"),
        };
        assert_eq!(entry_url(&entry)?, entry.url);
        let bytes = br#"{"Name":"s3","Actions":[{"Name":"ListBuckets","Annotations":{"Properties":{"IsWrite":false}}}]}"#;
        assert_eq!(service_document(&entry, bytes)?.actions.len(), 1);
        let foreign = Entry {
            service: "s3".into(),
            url: "https://example.test/s3.json".into(),
        };
        assert!(entry_url(&foreign).is_err());
        let wrong = Entry {
            service: "ec2".into(),
            url: entry.url,
        };
        assert!(service_document(&wrong, bytes).is_err());
        Ok(())
    }

    type FixtureResult = Result<(), Box<dyn std::error::Error>>;

    const PREFIX_REGISTRY: &str = "Id\nItems\n";

    const PREFIX_KINDS: crate::kind_map::MappingSource<'static> = crate::kind_map::MappingSource {
        version: 1,
        reviewed: "2026-12-24",
        reviewer: "Prefix derivation fixture",
        default_unmapped_reason: None,
        cfn: &[],
        relations: &[],
        parent_relations: &[],
        compound_relations: &[],
        additional_emissions: &[],
        relation_targets: &[],
        bootstraps: &[],
        api_only: &[crate::kind_map::ApiOnlyMapping {
            kind: "AWS::ApiOnly::Thing",
            reason: "Prefix derivation fixture",
        }],
        operations: &[crate::kind_map::OperationMapping {
            service: "example",
            operation: "ListThings",
            kind: "AWS::ApiOnly::Thing",
        }],
    };

    fn prefix_model() -> serde_json::Value {
        serde_json::json!({"smithy":"2.0","shapes":{
            "n#Service":{"type":"service","version":"2020-01-01",
                "operations":[{"target":"n#ListThings"}],
                "traits":{
                    "aws.api#service":{"sdkId":"Example","endpointPrefix":"example","arnNamespace":"example"},
                    "aws.auth#sigv4":{"name":"example"},
                    "aws.protocols#restXml":{}}},
            "n#ListThings":{"type":"operation","input":{"target":"n#Input"},
                "output":{"target":"n#Output"},
                "traits":{"smithy.api#readonly":{},
                    "smithy.api#http":{"method":"GET","uri":"/things"}}},
            "n#Input":{"type":"structure","members":{
                "Id":{"target":"smithy.api#String"}}},
            "n#Output":{"type":"structure","members":{
                "Items":{"target":"n#Items"}}},
            "n#Items":{"type":"list","member":{"target":"n#Thing"}},
            "n#Thing":{"type":"structure","members":{
                "Id":{"target":"smithy.api#String"}}}
        }})
    }

    fn prefix_endpoint() -> Result<crate::endpoints::VerifiedEndpoint, Box<dyn std::error::Error>> {
        let properties = serde_json::json!({"authSchemes":[{"name":"sigv4","signingName":"example","signingRegion":"us-east-1"}]});
        let document = serde_json::json!({"version":"1.0","parameters":{"Region":{"type":"string"}},"rules":[{"type":"endpoint","conditions":[],"endpoint":{"url":"https://example.test","properties":properties}}]});
        let rules = crate::endpoints::RuleSet::parse(
            std::path::Path::new("prefix-derivation-endpoint.json"),
            &document,
        )?;
        let cases: Vec<crate::endpoints::Case> = serde_json::from_value(
            serde_json::json!([{"params":{"Region":"us-east-1"},"expect":{"endpoint":{"url":"https://example.test","properties":properties}}}]),
        )?;
        rules
            .run_cases(&cases)?
            .verified_endpoint(Some("example"))
            .map_err(|_| "fixture endpoint evidence failed".into())
    }

    #[test]
    fn given_reference_rows_when_rendered_then_artifact_is_deterministic_and_round_trips()
    -> Result<(), Error> {
        let rows = BTreeSet::from([
            "ec2\tDescribeInstances\tread\n".to_owned(),
            "s3\tListBuckets\tread\n".to_owned(),
        ]);
        let first = render_artifact(&rows, "2026-11-24");
        assert_eq!(first, render_artifact(&rows, "2026-11-24"));
        assert!(first.starts_with(&format!(
            "# Source: {SOURCE}\n# Retrieved: 2026-11-24\n# service\taction\taccess\n"
        )));
        let parsed = parse(&first)?;
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed.get("ec2:DescribeInstances"), Some(&"read"));
        assert_eq!(parsed.get("s3:ListBuckets"), Some(&"read"));
        Ok(())
    }

    #[test]
    fn given_catalog_and_mappings_when_prefixes_derived_then_signing_arn_and_mapping_merge()
    -> FixtureResult {
        let directory = tempfile::tempdir()?;
        let source = directory.path().join("source");
        let model_dir = source.join("models/example/service/2020-01-01");
        std::fs::create_dir_all(&model_dir)?;
        std::fs::write(
            model_dir.join("model.json"),
            serde_json::to_vec(&prefix_model())?,
        )?;
        let plan = crate::overlay::OperationOverlay {
            class: Some(crate::overlay::OverlayClass::Enumerate),
            scope: Some(crate::overlay::Scope::Region),
            items: Some(crate::overlay::ItemSelector::parse("Items")?),
            identity: Some(crate::overlay::Identity::Key(vec![
                crate::overlay::MemberPath::new("Id")?,
            ])),
            paginator: Some(crate::overlay::Paginator::None),
            ..crate::overlay::OperationOverlay::default()
        };
        let policies = [crate::overlay::ServiceOverlay::new(
            "example",
            vec![("ListThings", plan)],
        )?];
        let checked = crate::overlay::check_policies(
            &source,
            &policies,
            &crate::classes::DenyList::builtin(),
        )?;
        let fields = crate::smithy::Registry::parse(PREFIX_REGISTRY)?;
        let base = crate::smithy::build_catalog(&source, &fields, "prefix-fixture")?;
        let kinds = PREFIX_KINDS.compile(&crate::names::Exceptions::none())?;
        let endpoints =
            std::collections::BTreeMap::from([("example".to_owned(), prefix_endpoint()?)]);
        let bytes = crate::runtime_catalog::augment(&base, &checked, &kinds, &endpoints)?;
        let catalog = inventory_core::catalog::runtime::RuntimeCatalog::from_bytes(&bytes)?;
        let mappings: Mappings =
            toml::from_str("[operation]\n\"ec2/RunInstances\" = \"ec2:RunInstances\"\n")?;
        let prefixes = derive_prefixes(&catalog, &mappings)?;
        assert_eq!(
            prefixes,
            BTreeSet::from(["example".to_owned(), "ec2".to_owned()])
        );
        Ok(())
    }
}
