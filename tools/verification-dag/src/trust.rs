use anyhow::{Result, anyhow, ensure};
use proc_macro2::{TokenStream, TokenTree};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(deny_unknown_fields)]
pub struct Marker {
    pub file: String,
    pub line: usize,
    pub column: usize,
    pub kind: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TrustedMarker {
    pub marker: Marker,
    pub classification: Trusted,
    pub owner: String,
    pub reason: String,
    pub revisit: String,
    pub compensating_evidence: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub enum Trusted {
    #[serde(rename = "TRUSTED")]
    Trusted,
}

pub fn scan(file: &str, path: &Path) -> Result<BTreeSet<Marker>> {
    let source = std::fs::read_to_string(path)?;
    let tokens: TokenStream = source
        .parse()
        .map_err(|err| anyhow!("lexing {file}: {err}"))?;
    let mut markers = BTreeSet::new();
    visit(file, tokens, &mut markers);
    Ok(markers)
}

fn visit(file: &str, tokens: TokenStream, hits: &mut BTreeSet<Marker>) {
    let tokens: Vec<_> = tokens.into_iter().collect();
    for (index, token) in tokens.iter().enumerate() {
        match token {
            TokenTree::Group(group) => visit(file, group.stream(), hits),
            TokenTree::Ident(ident) => {
                let text = ident.to_string();
                let name = text.strip_prefix("r#").map_or(text.as_str(), |name| name);
                let next = tokens.get(index.saturating_add(1));
                if let Some(kind) = classify(name, next) {
                    let loc = ident.span().start();
                    hits.insert(Marker {
                        file: file.to_owned(),
                        line: loc.line,
                        column: loc.column.saturating_add(1),
                        kind: kind.to_owned(),
                    });
                }
            }
            _ => {}
        }
    }
}

fn classify<'a>(name: &'a str, next: Option<&TokenTree>) -> Option<&'a str> {
    match name {
        "include" if matches!(next, Some(TokenTree::Punct(p)) if p.as_char() == '!') => Some(name),
        "assume"
        | "admit"
        | "unsafe"
        | "extern"
        | "should_fail"
        | "verify"
        | "opts"
        | "exec_allows_no_decreases_clause"
        | "external_code"
        | "allow" => Some(name),
        "cfg" if matches!(next, Some(TokenTree::Group(arg)) if includes_verus_only(arg.stream())) => {
            Some("cfg_verus_only")
        }
        "cfg_attr"
        | "external_body"
        | "external"
        | "assume_specification"
        | "assume_termination"
        | "external_type_specification"
        | "external_trait_specification"
        | "external_trait_extension"
        | "external_fn_specification"
        | "exec_spec_unverified"
        | "axiom"
        | "when_used_as_spec"
        | "dual_spec"
        | "spec_exec"
        | "exec_spec"
        | "trusted"
        | "trusted_impl"
        | "extern_spec"
        | "ignore"
        | "opaque"
        | "no_panic"
        | "no_panic_if" => Some(name),
        _ => None,
    }
}

fn includes_verus_only(tokens: TokenStream) -> bool {
    tokens.into_iter().any(|token| match token {
        TokenTree::Ident(name) => matches!(
            name.to_string().trim_start_matches("r#"),
            "verus_only" | "verus_keep_ghost"
        ),
        TokenTree::Group(group) => includes_verus_only(group.stream()),
        _ => false,
    })
}

pub fn reconcile<'a>(
    hits: &BTreeSet<Marker>,
    ledger: impl IntoIterator<Item = &'a TrustedMarker>,
) -> Result<()> {
    let mut reviewed = BTreeMap::new();
    for entry in ledger {
        ensure!(
            [
                &entry.owner,
                &entry.reason,
                &entry.revisit,
                &entry.compensating_evidence
            ]
            .iter()
            .all(|x| !x.trim().is_empty()),
            "incomplete trust row: {:?}",
            entry.marker
        );
        ensure!(
            reviewed.insert(&entry.marker, entry).is_none(),
            "duplicate trust row: {:?}",
            entry.marker
        );
    }
    let expected = reviewed.into_keys().cloned().collect::<BTreeSet<_>>();
    ensure!(
        *hits == expected,
        "trust ledger mismatch; unledgered={:?}; stale={:?}",
        hits.difference(&expected).collect::<Vec<_>>(),
        expected.difference(hits).collect::<Vec<_>>()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn trust_decisions_include_aliases_macros_and_opt_outs() -> Result<()> {
        let mut hits = BTreeSet::new();
        let source = r#"use v::assume as a; admit!(); unsafe extern "C" {} include!("file"); #[flux::opts(verify = "off")] fn f() {}"#;
        visit(
            "test.rs",
            source.parse().map_err(|e| anyhow!("{e}"))?,
            &mut hits,
        );
        assert_eq!(
            hits.iter().map(|m| m.kind.as_str()).collect::<Vec<_>>(),
            [
                "assume", "admit", "unsafe", "extern", "include", "opts", "verify"
            ]
        );
        Ok(())
    }
    #[test]
    fn finds_nested_multiline_trust_and_ignores_comments_literals() -> Result<()> {
        let text = r#"// assume(foo)
#![cfg_attr(feature = "a", cfg_attr(b, verifier :: external_body))]
verus! { proof fn example() { assume
(true); let _value = "admit()"; } }
"#;
        let mut hits = BTreeSet::new();
        visit(
            "test.rs",
            text.parse().map_err(|err| anyhow!("{err}"))?,
            &mut hits,
        );
        assert_eq!(
            hits.iter().map(|m| m.kind.as_str()).collect::<Vec<_>>(),
            ["cfg_attr", "cfg_attr", "external_body", "assume"]
        );
        assert!(reconcile(&hits, &[]).is_err());
        Ok(())
    }
}
