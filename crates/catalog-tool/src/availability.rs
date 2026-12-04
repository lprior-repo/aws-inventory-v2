use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    process::Command,
};

use thiserror::Error;

use crate::{
    model_source,
    report::{self, ReportError, ReportMode},
};

const SSM_ROOT: &str = "/aws/service/global-infrastructure/services";
const REPORT_FILE: &str = "aws-service-regions.report";

fn first_available_candidate(
    candidates: &[String],
    cache: &mut BTreeMap<String, Option<BTreeSet<String>>>,
    mut fetch: impl FnMut(&str) -> Result<Option<BTreeSet<String>>, Error>,
) -> Result<Option<String>, Error> {
    candidates.iter().try_fold(None, |selected, candidate| {
        if selected.is_some() {
            return Ok(selected);
        }
        let regions = match cache.get(candidate) {
            Some(regions) => regions.clone(),
            None => {
                let regions = fetch(candidate)?;
                cache.insert(candidate.clone(), regions.clone());
                regions
            }
        };
        if regions.is_some() {
            Ok(Some(candidate.clone()))
        } else {
            Ok(None)
        }
    })
}

#[derive(Debug, Error)]
pub enum Error {
    #[error("snapshot date must use YYYY-MM-DD format")]
    InvalidDate,
    #[error(transparent)]
    ModelSource(#[from] model_source::Error),
    #[error(transparent)]
    Report(#[from] ReportError),
    #[error("could not execute the AWS CLI: {0}")]
    AwsCli(#[source] std::io::Error),
    #[error("AWS Systems Manager request failed with status {status:?}: {stderr}")]
    AwsRequest { status: Option<i32>, stderr: String },
    #[error("AWS Systems Manager returned non-UTF-8 parameter names")]
    InvalidOutput,
    #[error("AWS Systems Manager returned a parameter outside the requested path: {0}")]
    InvalidParameter(String),
    #[error("Smithy service {service} has conflicting endpoint prefixes {first} and {second}")]
    ConflictingEndpointPrefix {
        service: String,
        first: String,
        second: String,
    },
}

pub fn run(
    root: &Path,
    source: &Path,
    snapshot_date: &str,
    profile: Option<&str>,
    mode: ReportMode,
) -> Result<(), Error> {
    validate_date(snapshot_date)?;
    let models = source.join("models");
    let files = model_source::discover_models(&models)?;
    let service_prefixes = files.into_iter().try_fold(
        BTreeMap::<String, String>::new(),
        |mut prefixes, file| -> Result<_, Error> {
            let service = model_source::service_name(&models, &file)?.to_owned();
            let prefix = endpoint_prefix(&file)?.unwrap_or(service.clone());
            if let Some(first) = prefixes.get(&service) {
                if first != &prefix {
                    return Err(Error::ConflictingEndpointPrefix {
                        service,
                        first: first.clone(),
                        second: prefix,
                    });
                }
            } else {
                prefixes.insert(service, prefix);
            }
            Ok(prefixes)
        },
    )?;
    let mut region_cache = BTreeMap::new();
    let service_ssm_names = service_prefixes.into_iter().try_fold(
        BTreeMap::new(),
        |mut services, (service, prefix)| {
            let candidates = ssm_service_candidates(&service, &prefix);
            let selected = first_available_candidate(&candidates, &mut region_cache, |name| {
                fetch_regions(name, profile)
            })?;
            if let Some(ssm_name) = selected {
                services.insert(service, ssm_name);
            }
            Ok::<_, Error>(services)
        },
    )?;
    let ssm_regions = region_cache
        .into_iter()
        .filter_map(|(name, regions)| regions.map(|regions| (name, regions)))
        .collect();
    let text = render(snapshot_date, &service_ssm_names, &ssm_regions);
    let report_path = root.join("catalog").join(REPORT_FILE);
    report::publish(&report_path, &text, mode)?;
    Ok(())
}

fn validate_date(date: &str) -> Result<(), Error> {
    let bytes = date.as_bytes();
    if bytes.len() != 10
        || bytes.get(4) != Some(&b'-')
        || bytes.get(7) != Some(&b'-')
        || bytes
            .iter()
            .enumerate()
            .any(|(index, byte)| !matches!(index, 4 | 7) && !byte.is_ascii_digit())
    {
        return Err(Error::InvalidDate);
    }
    let Some(year) = date.get(0..4).and_then(|part| part.parse::<u32>().ok()) else {
        return Err(Error::InvalidDate);
    };
    let Some(month) = date.get(5..7).and_then(|part| part.parse::<u32>().ok()) else {
        return Err(Error::InvalidDate);
    };
    let Some(day) = date.get(8..10).and_then(|part| part.parse::<u32>().ok()) else {
        return Err(Error::InvalidDate);
    };
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let days_in_month = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return Err(Error::InvalidDate),
    };
    if year == 0 || day == 0 || day > days_in_month {
        return Err(Error::InvalidDate);
    }
    Ok(())
}

fn ssm_service_name(endpoint_prefix: &str) -> &str {
    match endpoint_prefix {
        // Existing mappings
        "appstream2" => "appstream",
        "elasticfilesystem" => "efs",
        "elasticloadbalancing" => "elb",

        // api. prefix services: strip the prefix
        "api.detective" => "detective",
        "api.iotdeviceadvisor" => "iotdeviceadvisor",
        "api.iotwireless" => "iotwireless",
        "api.mediatailor" => "mediatailor",
        "api.tunneling.iot" => "iotsecuretunneling",

        // Hyphenated endpoints that become unhyphenated SSM names
        "app-integrations" => "appintegrations",
        "application-cost-profiler" => "applicationcostprofiler",
        "cloudwatch-omni" => "cloudwatchomni",
        "codeguru-profiler" => "codeguruprofiler",
        "memory-db" => "memorydb",

        // Completely different endpoint names
        "media-pipelines-chime" => "chime-sdk-media-pipelines",
        "voice-chime" => "chime-sdk-voice",
        "cases" => "connectcases",
        "health-agent" => "connecthealth",
        "profile" => "customer-profiles",
        "eventsv2" => "eventbridgev2",
        "ivsrealtime" => "ivs-realtime",
        "models.lex" => "lex-model-building-service",
        "models-v2-lex" => "lex-models-v2",
        "osm" => "opensearchmemory",
        "controlplane.payment-cryptography" => "payment-cryptography",
        "sms-voice.pinpoint" => "pinpoint-sms-voice",
        "scn" => "supplychain",
        "query.timestream" => "timestream-query",
        "ingest.timestream" => "timestream-write",
        "voiceid" => "voice-id",
        "admin.wickr" => "wickr",
        "aidevops" => "devops-agent",

        // api.iotmanagedintegrations is special: strip api. but keep hyphens
        "api.iotmanagedintegrations" => "iot-managed-integrations",

        // Everything else uses the endpoint prefix as-is
        _ => endpoint_prefix,
    }
}
fn ssm_service_candidates(service: &str, endpoint_prefix: &str) -> Vec<String> {
    let mapped_prefix = ssm_service_name(endpoint_prefix);
    let normalized_prefix = normalize_ssm_name(endpoint_prefix);
    let normalized_service = normalize_ssm_name(service);
    let mut seen = BTreeSet::new();
    [
        mapped_prefix.to_owned(),
        endpoint_prefix.to_owned(),
        normalized_prefix,
        service.to_owned(),
        normalized_service,
    ]
    .into_iter()
    .filter(|candidate| !candidate.is_empty() && seen.insert(candidate.clone()))
    .collect()
}

fn normalize_ssm_name(name: &str) -> String {
    name.chars()
        .filter(|character| !matches!(character, '-' | '.'))
        .collect()
}

fn endpoint_prefix(file: &Path) -> Result<Option<String>, Error> {
    let value = model_source::read_value(file)?;
    Ok(service_endpoint_prefix(&value))
}

fn service_endpoint_prefix(value: &serde_json::Value) -> Option<String> {
    value
        .get("shapes")?
        .as_object()?
        .values()
        .find(|shape| shape.get("type").and_then(serde_json::Value::as_str) == Some("service"))?
        .get("traits")?
        .get("aws.api#service")?
        .get("endpointPrefix")?
        .as_str()
        .map(str::to_owned)
}

fn fetch_regions(service: &str, profile: Option<&str>) -> Result<Option<BTreeSet<String>>, Error> {
    let path = format!("{SSM_ROOT}/{service}/regions");
    let mut command = Command::new("aws");
    command.args([
        "--no-cli-pager",
        "ssm",
        "get-parameters-by-path",
        "--path",
        &path,
        "--region",
        "us-east-1",
        "--query",
        "Parameters[].Name",
        "--output",
        "text",
    ]);
    if let Some(profile) = profile {
        command.args(["--profile", profile]);
    }
    let output = command.output().map_err(Error::AwsCli)?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        if stderr.contains("ParameterNotFound") || stderr.contains("ParameterNotFoundException") {
            return Ok(None);
        }
        return Err(Error::AwsRequest {
            status: output.status.code(),
            stderr,
        });
    }
    let output = String::from_utf8(output.stdout).map_err(|_| Error::InvalidOutput)?;
    if output.trim().is_empty() || output.trim() == "None" {
        return Ok(None);
    }
    let prefix = format!("{path}/");
    let regions =
        output
            .split_ascii_whitespace()
            .try_fold(BTreeSet::new(), |mut regions, parameter| {
                let Some(region) = parameter.strip_prefix(&prefix) else {
                    return Err(Error::InvalidParameter(parameter.to_owned()));
                };
                if region.is_empty() || region.contains('/') {
                    return Err(Error::InvalidParameter(parameter.to_owned()));
                }
                regions.insert(region.to_owned());
                Ok(regions)
            })?;
    if regions.is_empty() {
        Ok(None)
    } else {
        Ok(Some(regions))
    }
}

fn render(
    snapshot_date: &str,
    services: &BTreeMap<String, String>,
    ssm_regions: &BTreeMap<String, BTreeSet<String>>,
) -> String {
    let header = format!(
        "# AWS Systems Manager public global-infrastructure availability\n# Snapshot date: {snapshot_date}\n# Source: {SSM_ROOT}/<service>/regions (us-east-1)\n# Fields: smithy-service-id<TAB>ssm-service-name<TAB>region\n# Unmapped services are omitted and remain eligible for collection.\n"
    );
    services.iter().fold(header, |text, (service, ssm_name)| {
        let Some(regions) = ssm_regions.get(ssm_name) else {
            return text;
        };
        regions.iter().fold(text, |mut text, region| {
            text.push_str(service);
            text.push('\t');
            text.push_str(ssm_name);
            text.push('\t');
            text.push_str(region);
            text.push('\n');
            text
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_requires_yyyy_mm_dd_shape() {
        assert!(validate_date("2026-11-29").is_ok());
        assert!(matches!(
            validate_date("2026-1-29"),
            Err(Error::InvalidDate)
        ));
        assert!(matches!(
            validate_date("2026-02-3x"),
            Err(Error::InvalidDate)
        ));
        assert!(matches!(
            validate_date("2026-02-31"),
            Err(Error::InvalidDate)
        ));
    }

    #[test]
    fn ssm_names_map_known_endpoint_prefix_exceptions() {
        assert_eq!(ssm_service_name("elasticfilesystem"), "efs");
        assert_eq!(ssm_service_name("elasticloadbalancing"), "elb");
        assert_eq!(ssm_service_name("appstream2"), "appstream");
        assert_eq!(ssm_service_name("ec2"), "ec2");

        // api. prefix stripping
        assert_eq!(ssm_service_name("api.detective"), "detective");
        assert_eq!(ssm_service_name("api.iotdeviceadvisor"), "iotdeviceadvisor");
        assert_eq!(ssm_service_name("api.iotwireless"), "iotwireless");
        assert_eq!(ssm_service_name("api.mediatailor"), "mediatailor");
        assert_eq!(ssm_service_name("api.tunneling.iot"), "iotsecuretunneling");

        // Hyphenated endpoints that become unhyphenated SSM names
        assert_eq!(ssm_service_name("app-integrations"), "appintegrations");
        assert_eq!(
            ssm_service_name("application-cost-profiler"),
            "applicationcostprofiler"
        );
        assert_eq!(ssm_service_name("cloudwatch-omni"), "cloudwatchomni");
        assert_eq!(ssm_service_name("codeguru-profiler"), "codeguruprofiler");
        assert_eq!(ssm_service_name("memory-db"), "memorydb");

        // Completely different endpoint names
        assert_eq!(
            ssm_service_name("media-pipelines-chime"),
            "chime-sdk-media-pipelines"
        );
        assert_eq!(ssm_service_name("voice-chime"), "chime-sdk-voice");
        assert_eq!(ssm_service_name("cases"), "connectcases");
        assert_eq!(ssm_service_name("health-agent"), "connecthealth");
        assert_eq!(ssm_service_name("profile"), "customer-profiles");
        assert_eq!(ssm_service_name("eventsv2"), "eventbridgev2");
        assert_eq!(ssm_service_name("ivsrealtime"), "ivs-realtime");
        assert_eq!(ssm_service_name("models.lex"), "lex-model-building-service");
        assert_eq!(ssm_service_name("models-v2-lex"), "lex-models-v2");
        assert_eq!(ssm_service_name("osm"), "opensearchmemory");
        assert_eq!(
            ssm_service_name("controlplane.payment-cryptography"),
            "payment-cryptography"
        );
        assert_eq!(ssm_service_name("sms-voice.pinpoint"), "pinpoint-sms-voice");
        assert_eq!(ssm_service_name("scn"), "supplychain");
        assert_eq!(ssm_service_name("query.timestream"), "timestream-query");
        assert_eq!(ssm_service_name("ingest.timestream"), "timestream-write");
        assert_eq!(ssm_service_name("voiceid"), "voice-id");
        assert_eq!(ssm_service_name("admin.wickr"), "wickr");
        assert_eq!(ssm_service_name("aidevops"), "devops-agent");
        assert_eq!(
            ssm_service_name("api.iotmanagedintegrations"),
            "iot-managed-integrations"
        );
        let cloudwatch = ssm_service_candidates("cloudwatch", "monitoring");
        assert_eq!(cloudwatch.first().map(String::as_str), Some("monitoring"));
        assert!(cloudwatch.contains(&"cloudwatch".to_owned()));
        let tagging = ssm_service_candidates("resource-groups-tagging-api", "tagging");
        assert!(tagging.contains(&"resourcegroupstaggingapi".to_owned()));
    }

    #[test]
    fn availability_stops_at_first_result_and_caches_shared_candidates() -> Result<(), Error> {
        let candidates = vec!["canonical".to_owned(), "alias".to_owned()];
        let mut cache = BTreeMap::new();
        let mut queried = Vec::new();
        let selected = first_available_candidate(&candidates, &mut cache, |name| {
            queried.push(name.to_owned());
            if name == "canonical" {
                Ok(Some(BTreeSet::from(["us-east-1".to_owned()])))
            } else {
                Err(Error::AwsRequest {
                    status: Some(1),
                    stderr: "AccessDenied".to_owned(),
                })
            }
        })?;
        assert_eq!(selected.as_deref(), Some("canonical"));
        assert_eq!(queried, ["canonical"]);

        let shared_candidates = vec!["canonical".to_owned()];
        let repeated = first_available_candidate(&shared_candidates, &mut cache, |_| {
            Err(Error::AwsRequest {
                status: Some(1),
                stderr: "must not query cached candidate".to_owned(),
            })
        })?;
        assert_eq!(repeated.as_deref(), Some("canonical"));
        Ok::<(), Error>(())
    }

    #[test]
    fn endpoint_prefix_comes_from_aws_service_trait() {
        let model = serde_json::json!({
            "shapes": {
                "aws.example#Example": {
                    "type": "service",
                    "traits": {
                        "aws.api#service": {
                            "endpointPrefix": "example-service"
                        }
                    }
                }
            }
        });
        assert_eq!(
            service_endpoint_prefix(&model),
            Some("example-service".to_owned())
        );
    }

    #[test]
    fn report_renders_sorted_service_and_region_rows() {
        let services = BTreeMap::from([("forecast".to_owned(), "forecast".to_owned())]);
        let ssm_regions = BTreeMap::from([(
            "forecast".to_owned(),
            BTreeSet::from(["ap-northeast-1".to_owned(), "us-east-1".to_owned()]),
        )]);
        let report = render("2026-11-29", &services, &ssm_regions);
        assert!(
            report.contains("forecast\tforecast\tap-northeast-1\nforecast\tforecast\tus-east-1\n")
        );
    }
}
