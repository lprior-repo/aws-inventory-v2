use std::{collections::BTreeMap, ffi::OsStr, fmt::Write as _, fs, ops::Range, path::Path};

use anyhow::{Context, Result, bail, ensure};
use proc_macro2::{TokenStream, TokenTree};
use regex::Regex;
use syn::{BinOp, Expr, Item, ItemFn, Lit, Pat, Stmt, UnOp, Visibility, spanned::Spanned};

use crate::{
    Tools,
    command::{Run, run},
    digest_file,
};

const FIXTURES: &str = "specs/verus/loaded_tsv_byte_budget";
const MODEL: &str = "specs/tla/ui_loaded_tsv";
const UI: &str = "crates/cmdb-ui/src";
const TLC_SHA: &str = "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b";
const PROFILES: [(&str, usize); 2] = [
    ("ByteGuardTrace.cfg", 6),
    ("ByteGuardExactFillTrace.cfg", 5),
];
const TIMEOUT: u64 = 60;

fn read(path: &Path) -> Result<String> {
    fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))
}

fn write(path: &Path, bytes: impl AsRef<[u8]>) -> Result<()> {
    fs::write(path, bytes).with_context(|| format!("writing {}", path.display()))
}

fn copy(from: &Path, work: &Path, name: &str) -> Result<()> {
    fs::copy(from.join(name), work.join(name))
        .with_context(|| format!("staging {name} from {}", from.display()))?;
    Ok(())
}

fn source_at(source: &str, range: Range<usize>) -> Result<&str> {
    source
        .get(range)
        .context("invalid UTF-8 range for Rust source")
}

fn docs_only(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().all(|attr| attr.path().is_ident("doc"))
}

fn parse_source(source: &str) -> Result<syn::File> {
    // syn can strip a BOM or shebang before computing byte ranges.
    ensure!(
        !source.starts_with('\u{feff}'),
        "unexpected UTF-8 BOM in Rust input"
    );
    let file = syn::parse_file(source)?;
    ensure!(file.shebang.is_none(), "unexpected shebang in Rust input");
    Ok(file)
}

fn wiring(source: &str) -> Result<()> {
    let main = parse_source(source).context("parsing production main.rs")?;
    ensure!(
        !main
            .attrs
            .iter()
            .any(|attr| attr.path().is_ident("cfg") || attr.path().is_ident("cfg_attr")),
        "production main.rs must not be conditionally compiled"
    );
    ["tsv_budget", "workflows"]
        .into_iter()
        .try_for_each(|name| {
            let mut modules = main.items.iter().filter_map(|item| match item {
                Item::Mod(module) if module.ident == name => Some(module),
                _ => None,
            });
            let module = modules
                .next()
                .with_context(|| format!("missing mod {name} in production main.rs"))?;
            ensure!(
                module.content.is_none() && docs_only(&module.attrs) && modules.next().is_none(),
                "expected exactly one ordinary file module mod {name} in production main.rs"
            );
            Ok(())
        })
}

fn plain_path(expr: &syn::ExprPath, names: &[&str]) -> bool {
    expr.qself.is_none()
        && expr.attrs.is_empty()
        && expr
            .path
            .get_ident()
            .is_some_and(|ident| names.iter().any(|name| ident == *name))
}

// This grammar admits only scalar expressions over the guard parameters. It is
// used for the plain exec extraction and for validating (not rendering) assertions.
fn scalar_expr(
    expr: &Expr,
    proof: bool,
    on_binary: &mut impl FnMut(&syn::ExprBinary) -> Result<()>,
) -> Result<()> {
    match expr {
        Expr::Paren(e) if e.attrs.is_empty() => scalar_expr(&e.expr, proof, on_binary),
        Expr::Binary(e)
            if e.attrs.is_empty()
                && matches!(
                    e.op,
                    BinOp::Add(_)
                        | BinOp::Sub(_)
                        | BinOp::Mul(_)
                        | BinOp::And(_)
                        | BinOp::Or(_)
                        | BinOp::Eq(_)
                        | BinOp::Ne(_)
                        | BinOp::Lt(_)
                        | BinOp::Le(_)
                        | BinOp::Gt(_)
                        | BinOp::Ge(_)
                ) =>
        {
            on_binary(e)?;
            scalar_expr(&e.left, proof, on_binary)?;
            scalar_expr(&e.right, proof, on_binary)
        }
        Expr::Unary(e) if e.attrs.is_empty() && matches!(e.op, UnOp::Not(_) | UnOp::Neg(_)) => {
            scalar_expr(&e.expr, proof, on_binary)
        }
        Expr::Cast(e)
            if proof
                && e.attrs.is_empty()
                && matches!(&*e.ty,
                    syn::Type::Path(ty) if ty.qself.is_none() && ty.path.is_ident("int")
                ) =>
        {
            scalar_expr(&e.expr, proof, on_binary)
        }
        Expr::MethodCall(e)
            if !proof
                && e.attrs.is_empty()
                && e.turbofish.is_none()
                && e.method == "saturating_add"
                && e.args.len() == 1
                && matches!(&*e.receiver, Expr::Path(path) if plain_path(path, &["used"]))
                && matches!(e.args.first(), Some(Expr::Path(path)) if plain_path(path, &["next"])) =>
        {
            Ok(())
        }
        Expr::Path(e) if plain_path(e, &["used", "next", "cap"]) => Ok(()),
        Expr::Lit(e)
            if e.attrs.is_empty()
                && match &e.lit {
                    Lit::Bool(_) => true,
                    Lit::Int(int) => int.to_string().bytes().all(|byte| byte.is_ascii_digit()),
                    _ => false,
                } =>
        {
            Ok(())
        }
        _ => bail!("expected a scalar arithmetic/Boolean expression over used, next and cap"),
    }
}

fn core_ranges(source: &str) -> Result<(Range<usize>, Range<usize>)> {
    let file = parse_source(source).context("parsing production tsv_budget.rs")?;
    let [Item::Fn(function)] = file.items.as_slice() else {
        bail!("expected a single plain function in tsv_budget.rs");
    };
    let [Stmt::Expr(expr, None)] = function.block.stmts.as_slice() else {
        bail!("expected a single tail expression in the TSV byte guard");
    };
    ensure!(
        file.attrs.is_empty()
            && docs_only(&function.attrs)
            && function.vis == syn::parse_str::<Visibility>("pub(crate)")?
            && function.sig
                == syn::parse_str::<syn::Signature>(
                    "fn exceeds(used: usize, next: usize, cap: usize) -> bool",
                )?,
        "TSV byte guard no longer has the frozen plain function signature"
    );
    let open = function.block.brace_token.span.open().byte_range();
    let close = function.block.brace_token.span.close().byte_range();
    let mut mutation = None;
    scalar_expr(expr, false, &mut |comparison| {
        if let BinOp::Gt(token) = comparison.op
            && matches!(&*comparison.left, Expr::MethodCall(call) if call.method == "saturating_add")
        {
            ensure!(mutation.is_none(), "ambiguous strict saturating comparison");
            mutation = Some(token.span.byte_range());
        }
        Ok(())
    })
    .context("checking production byte guard's exec expression")?;
    let operator = mutation.context("missing strict saturating comparison")?;
    let body = open.end..close.start;
    ensure!(
        body.start <= operator.start
            && operator.end <= body.end
            && source_at(source, operator.clone())? == ">",
        "TSV mutation span did not select the original strict comparison"
    );
    Ok((body, operator))
}

fn local_binds(local: &syn::Local, name: &str) -> bool {
    local.attrs.is_empty()
        && matches!(&local.pat, Pat::Ident(pat) if pat.ident == name && pat.subpat.is_none() && pat.by_ref.is_none())
        && local
            .init
            .as_ref()
            .is_some_and(|init| init.diverge.is_none())
}

fn exporter_loop(function: &ItemFn) -> Result<&syn::ExprForLoop> {
    let [
        Stmt::Local(buffer),
        Stmt::Local(count),
        Stmt::Expr(Expr::ForLoop(rows), None),
        Stmt::Expr(result, None),
    ] = function.block.stmts.as_slice()
    else {
        bail!("production exporter must initialize, loop over rows, then return");
    };
    ensure!(
        local_binds(buffer, "s")
            && local_binds(count, "count")
            && rows.label.is_none()
            && rows.attrs.is_empty()
            && matches!(&*rows.pat, Pat::Ident(pat)
                if pat.ident == "r" && pat.subpat.is_none() && pat.attrs.is_empty()
                    && pat.by_ref.is_none() && pat.mutability.is_none())
            && matches!(&*rows.expr, Expr::Path(path) if plain_path(path, &["rows"]))
            && *result == syn::parse_str::<Expr>("(s, count)")?,
        "production exporter must directly loop over the supplied rows"
    );
    Ok(rows)
}

fn contains_guard_state(tokens: TokenStream) -> bool {
    tokens.into_iter().any(|token| match token {
        TokenTree::Ident(ident) => {
            let name = ident.to_string();
            let name = match name.strip_prefix("r#") {
                Some(unraw) => unraw,
                None => name.as_str(),
            };
            matches!(
                name,
                "s" | "count" | "max_bytes" | "break" | "continue" | "return"
            )
        }
        TokenTree::Group(group) => contains_guard_state(group.stream()),
        _ => false,
    })
}

fn exporter(source: &str) -> Result<&str> {
    let file = parse_source(source).context("parsing production workflows.rs")?;
    let mut functions = file.items.iter().filter_map(|item| match item {
        Item::Fn(function) if function.sig.ident == "export_loaded_tsv_bounded" => Some(function),
        _ => None,
    });
    let function = functions
        .next()
        .context("missing production TSV exporter")?;
    let Visibility::Public(vis) = &function.vis else {
        bail!("production TSV exporter is not public");
    };
    ensure!(
        docs_only(&function.attrs)
            && functions.next().is_none()
            && !file
                .attrs
                .iter()
                .any(|attr| attr.path().is_ident("cfg") || attr.path().is_ident("cfg_attr")),
        "conditional or ambiguous production TSV exporter"
    );
    lint_row_loop(exporter_loop(function)?, source)?;
    let close = function.block.brace_token.span.close().byte_range();
    source_at(source, vis.span.byte_range().start..close.end)
}

fn lint_row_loop(rows: &syn::ExprForLoop, source: &str) -> Result<()> {
    let [
        Stmt::Local(tags),
        Stmt::Local(cells),
        Stmt::Local(line),
        Stmt::Expr(Expr::If(guard), None),
        append,
        count,
    ] = rows.body.stmts.as_slice()
    else {
        bail!("production exporter must guard each serialized row immediately before append");
    };
    [(tags, "tags"), (cells, "cells"), (line, "line")]
        .into_iter()
        .try_for_each(|(local, name)| {
            let tokens = source_at(source, local.span().byte_range())?
                .parse::<TokenStream>()
                .map_err(|err| anyhow::anyhow!("invalid exporter local syntax: {err}"))?;
            ensure!(
                local_binds(local, name) && !contains_guard_state(tokens),
                "serialization must not use or bypass the guard before append (binding {name})"
            );
            Ok(())
        })?;
    ensure!(
        guard.attrs.is_empty()
            && guard.else_branch.is_none()
            && *guard.cond
                == syn::parse_str::<Expr>(
                    "crate::tsv_budget::exceeds(s.len(), line.len(), max_bytes)",
                )?,
        "production exporter must test the verified byte guard with buffer and row byte lengths"
    );
    ensure!(
        matches!(guard.then_branch.stmts.as_slice(), [Stmt::Expr(Expr::Break(stop), _)]
        if stop.attrs.is_empty() && stop.label.is_none() && stop.expr.is_none()),
        "rejecting a row must unconditionally break before append"
    );
    ensure!(
        matches!(append, Stmt::Expr(expr, Some(_)) if *expr == syn::parse_str::<Expr>("s.push_str(&line)")?)
            && matches!(count, Stmt::Expr(expr, Some(_)) if *expr == syn::parse_str::<Expr>("count += 1")?),
        "production exporter must append and count accepted rows after the guard"
    );
    Ok(())
}

fn assertion_expression(line: &str) -> Result<&str> {
    let body = line
        .strip_prefix("assert(")
        .and_then(|s| s.strip_suffix(");"))
        .context("expected one assert(expression); per line")?;
    ensure!(body.len() <= 256, "proof assertion expression is too long");
    let depth = body.bytes().try_fold(0_u8, |depth, byte| match byte {
        b'(' if depth < 32 => Ok(depth + 1),
        b')' if depth > 0 => Ok(depth - 1),
        b' ' | b'a'..=b'z' | b'0'..=b'9' => Ok(depth),
        byte if b"_+-*<>=!&|".contains(&byte) => Ok(depth),
        _ => bail!("unbalanced parentheses or forbidden proof assertion character"),
    })?;
    ensure!(depth == 0, "unbalanced proof assertion parentheses");
    Ok(body)
}

fn check_assertions(assertions: &str) -> Result<()> {
    ensure!(
        assertions.len() <= 4096,
        "proof assertion input exceeds 4096 bytes"
    );
    assertions
        .lines()
        .enumerate()
        .try_for_each(|(index, line)| {
            let check = || {
                let expr = syn::parse_str(assertion_expression(line)?)?;
                scalar_expr(&expr, true, &mut |_| Ok(()))
            };
            check().with_context(|| format!("proof.assertions line {}", index.saturating_add(1)))
        })
}

fn split_marker<'a>(template: &'a str, marker: &str) -> Result<(&'a str, &'a str)> {
    let (before, after) = template
        .split_once(marker)
        .with_context(|| format!("missing template marker {marker}"))?;
    ensure!(
        !after.contains(marker),
        "duplicate template marker {marker}"
    );
    Ok((before, after))
}

fn proof_sources(fixtures: &Path, work: &Path, source: &str) -> Result<()> {
    let (body, operator) = core_ranges(source)?;
    let assertions = read(&fixtures.join("proof.assertions"))?;
    check_assertions(&assertions)?;
    let proof = read(&fixtures.join("proof.rs.in"))?;
    let (before, rest) = split_marker(&proof, "/* ASSERTIONS */")?;
    let (between, after) = split_marker(rest, "/* CORE */")?;
    ensure!(
        !before.contains("/* CORE */"),
        "template CORE marker out of order or duplicated"
    );
    let refinement = read(&fixtures.join("refinement.txt"))?;

    let exact = source_at(source, body.clone())?;
    let left = source_at(source, body.start..operator.start)?;
    let right = source_at(source, operator.end..body.end)?;
    let inclusive = format!("{left}>={right}");
    let prefix = source_at(source, 0..body.start)?;
    let suffix = source_at(source, body.end..source.len())?;
    write(
        &work.join("verus_exact.rs"),
        format!("{before}{assertions}{between}{exact}{after}"),
    )?;
    write(
        &work.join("verus_inclusive.rs"),
        format!("{before}{assertions}{between}{inclusive}{after}"),
    )?;
    write(
        &work.join("flux_exact.rs"),
        format!("extern crate flux_core;\n{refinement}{source}"),
    )?;
    write(
        &work.join("tsv_budget_inclusive.rs"),
        format!("{prefix}{inclusive}{suffix}"),
    )?;
    write(
        &work.join("flux_inclusive.rs"),
        format!("extern crate flux_core;\n{refinement}{prefix}{inclusive}{suffix}"),
    )
}

/// Stage the complete check inputs for the parent's pre-execution scan. The
/// only source deferred to execution is the typed TLC decision table.
pub fn generate(root: &Path, work: &Path) -> Result<()> {
    let ui = root.join(UI);
    let fixtures = root.join(FIXTURES);
    wiring(&read(&ui.join("main.rs"))?)?;
    let workflows = read(&ui.join("workflows.rs"))?;
    let export = exporter(&workflows)?;
    let source = read(&ui.join("tsv_budget.rs"))?;
    proof_sources(&fixtures, work, &source)?;
    write(&work.join("tsv_budget.rs"), source)?;
    write(&work.join("exporter.rs"), format!("{export}\n"))?;
    copy(&fixtures, work, "native.rs")?;
    let model = root.join(MODEL);
    copy(&model, work, "LoadedClipboard.tla")?;
    PROFILES
        .into_iter()
        .try_for_each(|(cfg, _)| copy(&model, work, cfg))
}

fn expect(run: &Run, tool: &str, code: i32, pattern: &str) -> Result<()> {
    ensure!(
        run.code == code,
        "{tool}: expected exit {code}, got {} (see raw log)",
        run.code
    );
    ensure!(
        Regex::new(pattern)?.is_match(&run.text),
        "{tool}: missing diagnostic matching {pattern:?} (see raw log)"
    );
    Ok(())
}

type Decisions = BTreeMap<(usize, usize, usize), bool>;

fn profile(text: &str, cfg: &str, cap: usize) -> Result<Decisions> {
    let tuple = Regex::new(
        r#"^<<"TSV_BYTE_GUARD",[ \t]*([0-9]+),[ \t]*([0-9]+),[ \t]*([0-9]+),[ \t]*(TRUE|FALSE)>>$"#,
    )?;
    let mut rows = text
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("<<\"TSV_BYTE_GUARD\""));
    let cases = rows.try_fold(Decisions::new(), |mut cases, line| -> Result<_> {
        let caps = tuple
            .captures(line)
            .with_context(|| format!("invalid TLC trace tuple in {cfg}: {line}"))?;
        let (_, [a, b, limit, rejected]) = caps.extract();
        let (a, b, limit) = (
            a.parse::<usize>()?,
            b.parse::<usize>()?,
            limit.parse::<usize>()?,
        );
        ensure!(
            limit == cap && a <= cap,
            "unexpected TLC trace bounds in {cfg}: {line}"
        );
        let key = (a, b, limit);
        let value = rejected == "TRUE";
        ensure!(
            *cases.entry(key).or_insert(value) == value,
            "conflicting TLC tuple {key:?} in {cfg}"
        );
        Ok(cases)
    })?;
    ensure!(
        cases.len() == 4
            && cases.values().any(|value| *value)
            && cases.values().any(|value| !value),
        "invalid TLC coverage in {cfg}: {cases:?}"
    );
    Ok(cases)
}

fn decisions(work: &Path, tools: &Tools, log: &mut String) -> Result<Decisions> {
    ensure!(
        digest_file(&tools.jar)? == TLC_SHA,
        "unexpected TLC jar digest"
    );
    let jar = tools.jar.to_str().context("TLC jar path is not UTF-8")?;
    let cases =
        PROFILES
            .into_iter()
            .try_fold(Decisions::new(), |mut cases, (cfg, cap)| -> Result<_> {
                let metadir = format!("{cfg}.states");
                let tlc = run(
                    log,
                    work,
                    &tools.java,
                    &[
                        "-Xmx192m",
                        "-cp",
                        jar,
                        "tlc2.TLC",
                        "-workers",
                        "1",
                        "-metadir",
                        &metadir,
                        "-config",
                        cfg,
                        "LoadedClipboard",
                    ],
                    &[],
                    TIMEOUT,
                )?;
                expect(&tlc, cfg, 0, r"No error has been found")?;
                expect(&tlc, cfg, 0, r"(?m)(?:^|[ \t])864 distinct states found\b")?;
                let current = profile(&tlc.text, cfg, cap)?;
                ensure!(
                    !current.keys().any(|key| cases.contains_key(key)),
                    "overlapping TLC decisions in {cfg}"
                );
                writeln!(
                    log,
                    "{cfg}: 864 distinct states, {} projected decisions",
                    current.len()
                )?;
                cases.extend(current);
                Ok(cases)
            })?;
    ensure!(
        cases.iter().any(|(&(used, next, cap), &reject)| cap == 5
            && used.checked_add(next) == Some(cap)
            && !reject),
        "TLC did not reach an accepted exact fill"
    );
    Ok(cases)
}

/// Consume only the staged check inputs; do not re-read the source checkout.
pub fn bridge(_root: &Path, work: &Path, tools: &Tools, log: &mut String) -> Result<()> {
    let cases = decisions(work, tools, log)?;
    // Re-emit parsed values, never splice TLC text into the compiler input.
    let mut source = String::from("&[\n");
    cases
        .into_iter()
        .try_for_each(|((used, next, cap), reject)| {
            writeln!(source, "    ({used}, {next}, {cap}, {reject}),")
        })?;
    source.push_str("]\n");
    write(&work.join("cases.rs"), source)?;
    let build = run(
        log,
        work,
        &tools.rustc,
        &["--edition", "2024", "--test", "native.rs", "-o", "native"],
        &[],
        TIMEOUT,
    )?;
    ensure!(
        build.code == 0,
        "TSV native build exited {} (see raw log)",
        build.code
    );
    let native = run(log, work, "./native", &[], &[], TIMEOUT)?;
    expect(
        &native,
        "TSV native",
        0,
        r"(?m)^test result: ok\. 4 passed; 0 failed; 0 ignored\b",
    )
}

pub fn flux(work: &Path, tools: &Tools, log: &mut String) -> Result<()> {
    ensure!(
        cfg!(target_pointer_width = "64"),
        "Flux TSV contract is pinned to 64-bit usize"
    );
    let flux = tools.flux()?;
    let support = flux
        .support
        .to_str()
        .context("non-UTF8 Flux support path")?;
    let core_arg = format!("flux_core={support}/{}", crate::tools::FLUX_CORE_META);
    let attrs = format!("flux_attrs={support}/{}", crate::tools::FLUX_ATTRS);
    let search = format!("dependency={support}");
    let rust_sysroot = flux
        .rust_sysroot
        .to_str()
        .context("non-UTF8 Flux Rust sysroot")?;
    let loader = flux.rust_sysroot.join("lib");
    let env = [("LD_LIBRARY_PATH", loader.as_os_str())];
    let args = |file| {
        [
            "--edition",
            "2024",
            "--crate-type=lib",
            "--emit=metadata",
            "--sysroot",
            rust_sysroot,
            "-L",
            search.as_str(),
            "--extern",
            attrs.as_str(),
            "-Fverify=on",
            "-Fcheck-overflow=strict",
            "-Fpointer-width=64",
            "-Fsolver=z3",
            "-Adead_code",
            "--extern",
            core_arg.as_str(),
            file,
        ]
    };
    let exact = run(
        log,
        work,
        &flux.driver,
        &args("flux_exact.rs"),
        &env,
        TIMEOUT,
    )?;
    expect(
        &exact,
        "Flux exact",
        0,
        r"(?m)(?:^|[ \t])1 functions processed: 1 checked; 0 trusted; 0 ignored\b",
    )?;
    let inclusive = run(
        log,
        work,
        &flux.driver,
        &args("flux_inclusive.rs"),
        &env,
        TIMEOUT,
    )?;
    expect(
        &inclusive,
        "Flux inclusive",
        1,
        r"(?m)^error(?:\[[^\]\n]+\])?: (?:refinement type error|return type error)\b",
    )
}

pub fn verus(work: &Path, tools: &Tools, log: &mut String) -> Result<()> {
    let env = [
        ("RUSTUP_HOME", tools.verus_rustup.as_os_str()),
        ("RUSTUP_TOOLCHAIN", OsStr::new("1.100.1")),
    ];
    let exact = run(
        log,
        work,
        &tools.verus,
        &["--no-cheating", "verus_exact.rs"],
        &env,
        TIMEOUT,
    )?;
    expect(
        &exact,
        "Verus exact",
        0,
        r"(?m)^verification results::[ \t]+2 verified, 0 errors\b",
    )?;
    let inclusive = run(
        log,
        work,
        &tools.verus,
        &["--no-cheating", "verus_inclusive.rs"],
        &env,
        TIMEOUT,
    )?;
    expect(
        &inclusive,
        "Verus inclusive",
        1,
        r"(?m)^error: postcondition not satisfied\b",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assertions_reject_calls_assignment_comments_and_unbalanced_groups() {
        assert!(
            check_assertions(
                "assert(0 <= used as int);\nassert(!(next > cap) || ((cap - used) >= 0));\n"
            )
            .is_ok()
        );
        [
            "assert(next());",
            "assert(next = cap);",
            "assert(next /* c */ > cap);",
            "assert((used > cap);",
            "assert(used > cap));",
            "assert((used, next));",
            "assert(used); assert(next);",
            "assert(!unknown);",
            "assert(used as usize == 0);",
            "assert(next < 0x10);",
        ]
        .into_iter()
        .for_each(|input| {
            assert!(check_assertions(input).is_err(), "accepted {input:?}");
        });
    }

    #[test]
    fn core_mutation_span_only_selects_the_operator_even_with_utf8_and_comment_decoys() -> Result<()>
    {
        let text = "/// 雪 next >\npub(crate) fn exceeds(used: usize, next: usize, cap: usize) -> bool {\n    used.saturating_add(next) /* > */ > cap\n}\n";
        let (body, operator) = core_ranges(text)?;
        assert_eq!(
            source_at(text, body.start..operator.start)?,
            "\n    used.saturating_add(next) /* > */ "
        );
        assert_eq!(source_at(text, operator.end..body.end)?, " cap\n");
        Ok(())
    }

    #[test]
    fn exporter_rejects_conditional_break_and_append_in_serialization() -> Result<()> {
        let template = |line: &str, stop: &str| {
            format!(
            "// 雪\npub fn export_loaded_tsv_bounded(rows: &[Row], max_bytes: usize) -> (String, usize) {{
                let mut s = String::new();
                let mut count = 0;
                for r in rows {{
                    let tags = ();
                    let cells = ();
                    let line = {line};
                    if crate::tsv_budget::exceeds(s.len(), line.len(), max_bytes) {{ {stop} }}
                    s.push_str(&line);
                    count += 1;
                }}
                (s, count)
            }}"
        )
        };
        let valid = template("String::new()", "break;");
        assert_eq!(exporter(&valid)?, valid.trim_start_matches("// 雪\n"));
        assert!(exporter(&template("String::new()", "if count > 0 { break; }")).is_err());
        assert!(
            exporter(&template(
                "{ r#s.push_str(\"oops\"); String::new() }",
                "break;"
            ))
            .is_err()
        );
        Ok(())
    }

    #[test]
    fn tlc_profile_rejects_conflicts_even_when_distinct_count_would_match() -> Result<()> {
        let text = concat!(
            "<<\"TSV_BYTE_GUARD\", 1, 2, 5, FALSE>>\n",
            "<<\"TSV_BYTE_GUARD\", 1, 6, 5, TRUE>>\n",
            "<<\"TSV_BYTE_GUARD\", 3, 2, 5, FALSE>>\n",
            "<<\"TSV_BYTE_GUARD\", 3, 6, 5, TRUE>>\n",
        );
        assert_eq!(profile(text, "test", 5)?.get(&(3, 2, 5)), Some(&false));
        let conflict = format!("{text}<<\"TSV_BYTE_GUARD\", 3, 2, 5, TRUE>>\n");
        assert!(profile(&conflict, "test", 5).is_err());
        Ok(())
    }
}
