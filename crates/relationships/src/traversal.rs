use alloc::{
    collections::{BTreeMap, BTreeSet},
    vec,
    vec::Vec,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goal {
    Directed(usize),
    Incoming,
    Both,
}

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub hops: usize,
    pub branch: usize,
    pub reached: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub from: usize,
    pub to: usize,
    pub edge: usize,
    pub depth: usize,
}

#[derive(Default, Debug, PartialEq, Eq)]
pub struct Trace {
    pub steps: Vec<Step>,
    pub limited: bool,
}

impl Trace {
    fn record(&mut self, goal: Goal, step: &Step, seen: &BTreeMap<usize, Step>) -> bool {
        match goal {
            Goal::Directed(target) if target == step.to => {
                let mut cursor = target;
                while let Some(&link) = seen.get(&cursor) {
                    self.steps.push(link);
                    cursor = link.from;
                }
                self.steps.reverse();
                true
            }
            Goal::Directed(_) => false,
            Goal::Incoming | Goal::Both => {
                self.steps.push(*step);
                false
            }
        }
    }
}

struct Walk {
    root: usize,
    limits: Limits,
    seen: BTreeMap<usize, Step>,
    trace: Trace,
}

impl Walk {
    fn visit(
        &mut self,
        goal: Goal,
        neighbor: usize,
        step: &Step,
        next: &mut Vec<usize>,
    ) -> Option<()> {
        if self.root == neighbor || self.seen.contains_key(&neighbor) {
            return Some(());
        }
        if self.seen.len() >= self.limits.reached {
            self.trace.limited = true;
            return None;
        }
        self.seen.insert(neighbor, *step);
        next.push(neighbor);
        (!self.trace.record(goal, step, &self.seen)).then_some(())
    }
}

pub struct Search<'a> {
    goal: Goal,
    adjacency: BTreeMap<usize, Vec<(&'a str, Step)>>,
}

impl<'a> Search<'a> {
    #[must_use]
    pub const fn new(goal: Goal) -> Self {
        Self {
            goal,
            adjacency: BTreeMap::new(),
        }
    }

    pub fn insert(&mut self, from: usize, to: usize, edge: usize, relation: &'a str) {
        if from == to {
            return;
        }
        let step = Step {
            from,
            to,
            edge,
            depth: 0,
        };
        match self.goal {
            Goal::Directed(_) => {
                self.adjacency
                    .entry(from)
                    .or_default()
                    .push((relation, step));
            }
            Goal::Incoming => {
                self.adjacency.entry(to).or_default().push((relation, step));
            }
            Goal::Both => {
                self.adjacency
                    .entry(from)
                    .or_default()
                    .push((relation, step));
                self.adjacency.entry(to).or_default().push((relation, step));
            }
        }
    }

    const fn neighbor(&self, node: usize, step: &Step) -> usize {
        match self.goal {
            Goal::Directed(_) => step.to,
            Goal::Incoming => step.from,
            Goal::Both => {
                if step.from == node {
                    step.to
                } else {
                    step.from
                }
            }
        }
    }

    fn candidates(&self, node: usize, branch: usize) -> (Vec<Step>, bool) {
        let Some(links) = self.adjacency.get(&node) else {
            return (Vec::new(), false);
        };
        let mut groups = BTreeSet::new();
        let mut neighbors = BTreeSet::new();
        let mut first = Vec::new();
        let mut rest = Vec::new();
        for &(relation, step) in links {
            let next = self.neighbor(node, &step);
            if !neighbors.insert(next) {
                continue;
            }
            if self.goal == Goal::Directed(next) && branch > 0 {
                return (vec![step], false);
            }
            if first.len() < branch && groups.insert(relation) {
                first.push(step);
            } else if rest.len() < branch {
                rest.push(step);
            }
        }
        let limited = neighbors.len() > branch;
        first.extend(rest);
        first.truncate(branch);
        (first, limited)
    }

    #[must_use]
    pub fn trace(&self, root: usize, limits: Limits) -> Trace {
        if self.goal == Goal::Directed(root) {
            return Trace::default();
        }
        let mut walk = Walk {
            root,
            limits,
            seen: BTreeMap::new(),
            trace: Trace::default(),
        };
        let mut frontier = vec![root];
        for depth in 1..=limits.hops {
            if frontier.is_empty() {
                break;
            }
            let Some(next) = self.expand(frontier, depth, &mut walk) else {
                return walk.trace;
            };
            frontier = next;
        }
        if matches!(self.goal, Goal::Directed(_)) {
            walk.trace.limited |= self.has_unseen(&frontier, root, &walk.seen);
        }
        walk.trace
    }

    fn expand(&self, frontier: Vec<usize>, depth: usize, walk: &mut Walk) -> Option<Vec<usize>> {
        let mut next = Vec::new();
        for node in frontier {
            let (candidates, limited) = self.candidates(node, walk.limits.branch);
            walk.trace.limited |= limited;
            for mut step in candidates {
                step.depth = depth;
                walk.visit(self.goal, self.neighbor(node, &step), &step, &mut next)?;
            }
        }
        Some(next)
    }

    fn has_unseen(&self, frontier: &[usize], root: usize, seen: &BTreeMap<usize, Step>) -> bool {
        frontier.iter().any(|node| {
            self.adjacency.get(node).is_some_and(|edges| {
                edges
                    .iter()
                    .any(|(_, link)| link.to != root && !seen.contains_key(&link.to))
            })
        })
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod invariant_tests;
