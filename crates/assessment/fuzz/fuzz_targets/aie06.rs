#![no_main]
#![forbid(unsafe_code)]

use inventory_assessment::evidence::e06::{
    MAX_RULES, RegistryError, RuleCheck, RuleDefinition, RuleRegistry,
};
use inventory_assessment::evidence::fact::{MAX_RULE_ID_BYTES, MAX_RULE_VERSION_BYTES};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| fuzz_registry(data));

fn fuzz_registry(data: &[u8]) {
    let (ids, versions) = rule_inputs(data);
    let definitions = valid_definitions(&ids, &versions);
    assert_registry_contract(&definitions);
}

fn rule_inputs(data: &[u8]) -> (Vec<String>, Vec<String>) {
    let count = data.first().copied().map_or(0, usize::from) % (MAX_RULES + 2);
    let usable = data.get(1..).map_or(&[][..], |bytes| {
        if bytes.len() > 4096 { &bytes[..4096] } else { bytes }
    });
    let chunk_len = usable.len() / count.max(1);
    let mut ids = Vec::new();
    let mut versions = Vec::new();
    for index in 0..count {
        let candidate = index
            .checked_mul(chunk_len)
            .and_then(|start| start.checked_add(chunk_len).map(|end| (start, end)))
            .and_then(|(start, end)| usable.get(start..end))
            .map_or(&[][..], |bytes| bytes);
        ids.push(rule_id(candidate, index));
        versions.push(rule_version(candidate));
    }
    if usable.first().is_some_and(|byte| byte & 1 == 1) && ids.len() > 1 {
        if let Some(first) = ids.first_mut() {
            *first = String::from("duplicate-id");
        }
        if let Some(second) = ids.get_mut(1) {
            *second = String::from("duplicate-id");
        }
        if let Some(first) = versions.first_mut() {
            *first = String::from("1");
        }
        if let Some(second) = versions.get_mut(1) {
            *second = String::from("1");
        }
    }
    (ids, versions)
}

fn rule_id(candidate: &[u8], index: usize) -> String {
    let marker = match candidate.first().copied() {
        Some(byte) => byte % 11,
        None => 3,
    };
    let mut id = String::from("rule-");
    if marker == 0 {
        id.clear();
    } else if marker == 1 {
        id.push(' ');
    } else if marker == 2 {
        id.push('\n');
    } else {
        id.extend(candidate.iter().map(|byte| char::from(b'0' + byte % 10)));
        id.push('-');
        if marker == 3 {
            id.push_str(&"x".repeat(257));
        } else {
            id.push_str(&index.to_string());
        }
    }
    id
}

fn rule_version(candidate: &[u8]) -> String {
    match candidate.get(1).copied().map_or(1, |byte| byte % 4) {
        0 => String::from("1"),
        1 => String::from("1 "),
        2 => String::from("1\n"),
        _ => "v".repeat(65),
    }
}

fn valid_definitions<'a>(ids: &'a [String], versions: &'a [String]) -> Vec<RuleDefinition<'a>> {
    let checks = [
        RuleCheck::SelectedEligible,
        RuleCheck::SelectedDefault,
        RuleCheck::AnySelected,
        RuleCheck::EligibilityIs(
            inventory_assessment::evidence::e04::ResourceEligibility::Eligible,
        ),
    ];
    let mut definitions = Vec::new();
    for (index, (id, version)) in ids.iter().zip(versions).enumerate() {
        let Some(check) = checks.get(index % checks.len()).copied() else {
            continue;
        };
        let result = RuleDefinition::new(id, version, check);
        validate_input(id, version, result, &mut definitions);
    }
    definitions
}

fn validate_input<'a>(
    id: &'a str,
    version: &'a str,
    result: Result<RuleDefinition<'a>, RegistryError>,
    definitions: &mut Vec<RuleDefinition<'a>>,
) {
    if id.is_empty()
        || id.trim() != id
        || id.len() > MAX_RULE_ID_BYTES
        || id.bytes().any(|byte| byte.is_ascii_control())
    {
        assert_eq!(result, Err(RegistryError::InvalidRuleId));
    } else if version.is_empty()
        || version.trim() != version
        || version.bytes().any(|byte| byte.is_ascii_control())
        || version.len() > MAX_RULE_VERSION_BYTES
    {
        assert_eq!(result, Err(RegistryError::InvalidRuleVersion));
    } else if let Ok(definition) = result {
        definitions.push(definition);
    } else {
        assert_eq!(result, Err(RegistryError::Allocation));
    }
}

fn assert_registry_contract(definitions: &[RuleDefinition<'_>]) {
    let has_duplicate = definitions.iter().enumerate().any(|(index, left)| {
        let start = match index.checked_add(1) {
            Some(start) => start,
            None => definitions.len(),
        };
        definitions
            .get(start..)
            .is_some_and(|later| later.iter().any(|right| left.id() == right.id()))
    });
    match RuleRegistry::new(definitions) {
        Ok(registry) => {
            assert!(!has_duplicate);
            assert!(registry.len() <= MAX_RULES);
            let mut ordered = registry.definitions();
            let mut previous = ordered.next();
            for current in ordered {
                if let Some(left) = previous {
                    assert!(left.id() < current.id());
                }
                previous = Some(current);
            }
        }
        Err(RegistryError::DuplicateRuleId) => {
            assert!(has_duplicate && definitions.len() <= MAX_RULES);
        }
        Err(RegistryError::TooManyRules { maximum }) => {
            assert_eq!(maximum, MAX_RULES);
            assert!(definitions.len() > MAX_RULES);
        }
        Err(error) => assert_eq!(error, RegistryError::Allocation),
    }
}
