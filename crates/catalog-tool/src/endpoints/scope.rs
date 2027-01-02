use super::model::{Condition, Document, Rule, RuleKind};
use super::{Fault, MAX_DEPTH};
use std::collections::BTreeSet;

pub(super) fn validate(document: &Document) -> Result<(), Fault> {
    let parameters = document.parameters.keys().map(String::as_str).collect();
    rules(&document.rules, &parameters, 0)
}

struct Frame<'a> {
    items: &'a [Rule],
    next: usize,
    scope: BTreeSet<&'a str>,
    depth: usize,
}

fn rules<'a>(items: &'a [Rule], inherited: &BTreeSet<&'a str>, depth: usize) -> Result<(), Fault> {
    if depth > MAX_DEPTH {
        return Err(Fault::Bound("depth"));
    }
    let mut pending = vec![Frame {
        items,
        next: 0,
        scope: inherited.clone(),
        depth,
    }];
    while let Some(frame) = pending.pop() {
        advance_rule(frame, &mut pending)?;
    }
    Ok(())
}

fn advance_rule<'a>(mut frame: Frame<'a>, pending: &mut Vec<Frame<'a>>) -> Result<(), Fault> {
    let Some(rule) = frame.items.get(frame.next) else {
        return Ok(());
    };
    frame.next = frame.next.saturating_add(1);
    let mut scope = frame.scope.clone();
    assignments(&rule.conditions, &mut scope)?;
    let depth = frame.depth;
    pending.push(frame);
    if let RuleKind::Tree { rules: children } = &rule.kind {
        let child_depth = depth.saturating_add(1);
        if child_depth > MAX_DEPTH {
            return Err(Fault::Bound("depth"));
        }
        pending.push(Frame {
            items: children,
            next: 0,
            scope,
            depth: child_depth,
        });
    }
    Ok(())
}

fn assignments<'a>(
    conditions: &'a [Condition],
    scope: &mut BTreeSet<&'a str>,
) -> Result<(), Fault> {
    conditions
        .iter()
        .filter_map(|condition| condition.assign.as_deref())
        .try_for_each(|name| {
            if !scope.insert(name) {
                return Err(Fault::Malformed(format!("duplicate assignment: {name}")));
            }
            Ok(())
        })
}
