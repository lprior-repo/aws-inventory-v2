use super::derive::{DerivedEndpoint, signing_override};
use super::{CaseRun, Endpoint, Error};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedEndpoint {
    service: DerivedService,
    operations: BTreeMap<String, Option<DerivedService>>,
}

impl VerifiedEndpoint {
    #[must_use]
    pub fn endpoint(&self) -> &DerivedEndpoint {
        &self.service.endpoint
    }
    #[must_use]
    pub fn exceptions(&self) -> &[EndpointException] {
        &self.service.exceptions
    }
    pub fn operation_path_options(&self, operation: &str) -> Option<(bool, bool)> {
        match self.operations.get(operation) {
            Some(endpoint) => endpoint
                .as_ref()
                .map(DerivedService::path_options)
                .or_else(|| Some(self.service.path_options())),
            None => Some(self.service.path_options()),
        }
    }
    pub fn operation_endpoint(&self, operation: &str) -> Option<&DerivedEndpoint> {
        match self.operations.get(operation) {
            Some(endpoint) => endpoint.as_ref().map(DerivedService::endpoint),
            None => Some(self.endpoint()),
        }
    }

    pub(super) fn bind_operation(&mut self, operation: String, endpoint: Option<Self>) {
        self.operations.insert(
            operation,
            endpoint.map(|item_endpoint| item_endpoint.service),
        );
    }

    pub(super) fn without_host_label(mut self, label: &str, prefixed: bool) -> Option<Self> {
        let lead = format!("https://{label}.");
        let strip = |url: &mut String| {
            if prefixed {
                *url = format!("https://{}", url.strip_prefix(&lead)?);
            }
            (!url.contains(label)).then_some(())
        };
        let DerivedEndpoint::Resolved {
            url_template,
            signing_name,
            signing_region,
            ..
        } = &mut self.service.endpoint
        else {
            return None;
        };
        strip(url_template)?;
        if signing_name.contains(label) || signing_region.contains(label) {
            return None;
        }
        for exception in &mut self.service.exceptions {
            strip(&mut exception.url)?;
            if exception.signing_name.contains(label) || exception.signing_region.contains(label) {
                return None;
            }
        }
        Some(self)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VerificationFailure {
    FailedCases(usize),
    NoInScopeCases,
    NoEndpointEvidence,
    UnresolvedCandidate,
}

impl CaseRun<'_> {
    pub fn verified_endpoint(
        &self,
        signing_name: Option<&str>,
    ) -> Result<VerifiedEndpoint, VerificationFailure> {
        if self.failed() > 0 {
            return Err(VerificationFailure::FailedCases(self.failed()));
        }
        if self.in_scope() == 0 {
            return Err(VerificationFailure::NoInScopeCases);
        }
        if self.endpoints.is_empty() {
            return Err(VerificationFailure::NoEndpointEvidence);
        }
        let service =
            derive_run(self, signing_name).map_err(|_| VerificationFailure::UnresolvedCandidate)?;
        if matches!(&service.endpoint, DerivedEndpoint::Resolved { .. }) {
            Ok(VerifiedEndpoint {
                service,
                operations: BTreeMap::new(),
            })
        } else {
            Err(VerificationFailure::UnresolvedCandidate)
        }
    }

    pub(super) fn operation_carrier(&self, signing_name: Option<&str>) -> Option<VerifiedEndpoint> {
        let service = derive_run(self, signing_name).ok()?;
        (!matches!(&service.endpoint, DerivedEndpoint::Resolved { .. })).then(|| VerifiedEndpoint {
            service,
            operations: BTreeMap::new(),
        })
    }
}

pub(super) fn derive_run(
    run: &CaseRun<'_>,
    signing_name: Option<&str>,
) -> Result<DerivedService, Error> {
    let endpoint = run.rules.derive(signing_name)?;
    let Some(name) = signing_name else {
        return Ok(DerivedService {
            endpoint,
            exceptions: Vec::new(),
            disable_double_encoding: false,
            disable_normalize_path: false,
        });
    };
    Ok(verify(endpoint, &run.endpoints, name))
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DerivedService {
    endpoint: DerivedEndpoint,
    exceptions: Vec<EndpointException>,
    disable_double_encoding: bool,
    disable_normalize_path: bool,
}

impl DerivedService {
    #[must_use]
    pub fn endpoint(&self) -> &DerivedEndpoint {
        &self.endpoint
    }
    #[must_use]
    pub fn exceptions(&self) -> &[EndpointException] {
        &self.exceptions
    }
    fn path_options(&self) -> (bool, bool) {
        (self.disable_double_encoding, self.disable_normalize_path)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct EndpointException {
    pub region: String,
    pub url: String,
    pub signing_name: String,
    pub signing_region: String,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct EndpointCase {
    region: Option<String>,
    url: String,
    name: Option<String>,
    signing_region: Option<String>,
    auth_scheme_supported: bool,
    disable_double_encoding: bool,
    disable_normalize_path: bool,
}

fn endpoint_auth_scheme(endpoint: &Endpoint) -> Option<&serde_json::Value> {
    endpoint
        .properties
        .get("authSchemes")
        .and_then(serde_json::Value::as_array)?
        .iter()
        .find(|scheme| scheme.get("name").and_then(serde_json::Value::as_str) == Some("sigv4"))
}

impl EndpointCase {
    pub(super) fn new(endpoint: Endpoint, region: Option<&str>) -> Self {
        let name = signing_override(&endpoint, "signingName").map(str::to_owned);
        let signing_region = signing_override(&endpoint, "signingRegion").map(str::to_owned);
        let schemes = endpoint.properties.get("authSchemes");
        let signer = endpoint_auth_scheme(&endpoint);
        let auth_scheme_supported = schemes.is_none_or(serde_json::Value::is_array)
            && (schemes.is_none() || signer.is_some())
            && [
                signer.and_then(|scheme| scheme.get("disableDoubleEncoding")),
                signer.and_then(|scheme| scheme.get("disableNormalizePath")),
            ]
            .into_iter()
            .all(|value| value.is_none_or(serde_json::Value::is_boolean));
        let disable_double_encoding = signer
            .and_then(|scheme| scheme.get("disableDoubleEncoding"))
            .and_then(serde_json::Value::as_bool)
            .is_some_and(std::convert::identity);
        let disable_normalize_path = signer
            .and_then(|scheme| scheme.get("disableNormalizePath"))
            .and_then(serde_json::Value::as_bool)
            .is_some_and(std::convert::identity);

        Self {
            region: region.map(str::to_owned),
            url: endpoint.url,
            name,
            signing_region,
            auth_scheme_supported,
            disable_double_encoding,
            disable_normalize_path,
        }
    }

    fn region(&self) -> &str {
        let Some(region) = &self.region else {
            return "us-west-2";
        };
        region
    }

    fn name<'a>(&'a self, fallback: &'a str) -> &'a str {
        let Some(name) = &self.name else {
            return fallback;
        };
        name
    }

    fn signing_region(&self) -> &str {
        let Some(region) = &self.signing_region else {
            return self.region();
        };
        region
    }

    fn exception(&self, name: &str) -> EndpointException {
        let region = self.region_label();
        EndpointException {
            region: region.into(),
            url: self.url.clone(),
            signing_name: self.name(name).into(),
            signing_region: self.signing_region().into(),
        }
    }

    fn region_label(&self) -> &str {
        let Some(region) = &self.region else {
            return "-";
        };
        region
    }
}

#[derive(Default)]
struct Verification {
    matches: usize,
    mismatches: usize,
    exceptions: BTreeSet<EndpointException>,
}

#[cfg(test)]
mod operation_option_tests {
    use super::*;

    fn verified_endpoint(options: (bool, bool)) -> VerifiedEndpoint {
        VerifiedEndpoint {
            service: DerivedService {
                endpoint: DerivedEndpoint::Resolved {
                    class: super::super::derive::ServiceClass::Regional,
                    url_template: "https://s3.{region}.amazonaws.com".to_owned(),
                    signing_name: "s3".to_owned(),
                    signing_region: "{region}".to_owned(),
                },
                exceptions: Vec::new(),
                disable_double_encoding: options.0,
                disable_normalize_path: options.1,
            },
            operations: BTreeMap::new(),
        }
    }

    #[test]
    fn operation_options_override_service_and_missing_operation_uses_service() {
        let mut service = verified_endpoint((false, false));
        service.bind_operation(
            "ListAccessPoints".to_owned(),
            Some(verified_endpoint((true, false))),
        );
        service.bind_operation("Unsupported".to_owned(), None);

        assert_eq!(
            service.operation_path_options("ListAccessPoints"),
            Some((true, false))
        );
        assert_eq!(
            service.operation_path_options("ListBuckets"),
            Some((false, false))
        );
        assert_eq!(
            service.operation_path_options("Unsupported"),
            Some((false, false))
        );
    }
}

fn verify(mut endpoint: DerivedEndpoint, cases: &[EndpointCase], name: &str) -> DerivedService {
    let options = match cases.first() {
        Some(case) => (case.disable_double_encoding, case.disable_normalize_path),
        None => (false, false),
    };
    let unsupported_scheme = cases.iter().any(|case| !case.auth_scheme_supported);
    let inconsistent_options = cases
        .iter()
        .any(|case| (case.disable_double_encoding, case.disable_normalize_path) != options);
    if unsupported_scheme || inconsistent_options {
        endpoint = DerivedEndpoint::Unsupported {
            reason: "endpoint auth scheme is not consistently supported".into(),
        };
    }
    let mut evidence = Verification::default();
    if matches!(&endpoint, DerivedEndpoint::Resolved { .. }) {
        for case in cases {
            evidence.observe(&endpoint, case, name);
        }
        if evidence.matches == 0 || evidence.mismatches > evidence.matches {
            endpoint = unconfirmed(endpoint, evidence.matches, evidence.mismatches);
        }
    }
    DerivedService {
        endpoint,
        exceptions: evidence.exceptions.into_iter().collect(),
        disable_double_encoding: options.0,
        disable_normalize_path: options.1,
    }
}

impl Verification {
    fn observe(&mut self, endpoint: &DerivedEndpoint, case: &EndpointCase, name: &str) {
        if reproduces(endpoint, case, name) {
            self.matches = self.matches.saturating_add(1);
        } else {
            self.mismatches = self.mismatches.saturating_add(1);
            self.exceptions.insert(case.exception(name));
        }
    }
}

fn reproduces(endpoint: &DerivedEndpoint, case: &EndpointCase, name: &str) -> bool {
    let DerivedEndpoint::Resolved {
        url_template,
        signing_name,
        signing_region,
        ..
    } = endpoint
    else {
        return false;
    };
    expanded_matches(url_template, case.region(), &case.url)
        && signing_name.as_str() == case.name(name)
        && expanded_matches(signing_region, case.region(), case.signing_region())
}

fn expanded_matches(template: &str, region: &str, actual: &str) -> bool {
    template
        .split("{region}")
        .enumerate()
        .try_fold(actual, |remaining, (index, part)| {
            let inner_remaining = if index == 0 {
                remaining
            } else {
                remaining.strip_prefix(region)?
            };
            inner_remaining.strip_prefix(part)
        })
        .is_some_and(str::is_empty)
}

fn unconfirmed(endpoint: DerivedEndpoint, matches: usize, exceptions: usize) -> DerivedEndpoint {
    match endpoint {
        DerivedEndpoint::Resolved {
            url_template,
            signing_name,
            signing_region,
            ..
        } => DerivedEndpoint::NeedsOverlayRouting {
            url_template,
            signing_name,
            signing_region,
            matches,
            exceptions,
        },
        DerivedEndpoint::NeedsOverlay { .. }
        | DerivedEndpoint::NeedsOverlayRouting { .. }
        | DerivedEndpoint::Unsupported { .. } => endpoint,
    }
}
