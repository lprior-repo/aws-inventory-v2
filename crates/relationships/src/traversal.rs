use alloc::{
    collections::{BTreeMap, BTreeSet},
    vec,
    vec::Vec,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goal {
    Directed(usize),
    Incoming,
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

pub struct Search<'a> {
    goal: Goal,
    adjacency: BTreeMap<usize, Vec<(&'a str, Step)>>,
}

impl<'a> Search<'a> {
    #[must_use]
    pub fn new(goal: Goal) -> Self {
        Self {
            goal,
            adjacency: BTreeMap::new(),
        }
    }

    pub fn insert(&mut self, from: usize, to: usize, edge: usize, relation: &'a str) {
        if from == to {
            return;
        }
        let origin = match self.goal {
            Goal::Directed(_) => from,
            Goal::Incoming => to,
        };
        self.adjacency.entry(origin).or_default().push((
            relation,
            Step {
                from,
                to,
                edge,
                depth: 0,
            },
        ));
    }

    fn neighbor(&self, step: Step) -> usize {
        match self.goal {
            Goal::Directed(_) => step.to,
            Goal::Incoming => step.from,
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
            let next = self.neighbor(step);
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
        let mut trace = Trace::default();
        let mut seen = BTreeMap::new();
        let mut frontier = vec![root];
        for depth in 1..=limits.hops {
            if frontier.is_empty() {
                break;
            }
            let mut next = Vec::new();
            for node in frontier {
                let (candidates, limited) = self.candidates(node, limits.branch);
                trace.limited |= limited;
                for mut step in candidates {
                    let neighbor = self.neighbor(step);
                    if root == neighbor || seen.contains_key(&neighbor) {
                        continue;
                    }
                    if seen.len() >= limits.reached {
                        trace.limited = true;
                        return trace;
                    }
                    step.depth = depth;
                    seen.insert(neighbor, step);
                    next.push(neighbor);
                    match self.goal {
                        Goal::Directed(target) if target == neighbor => {
                            let mut cursor = target;
                            while let Some(&link) = seen.get(&cursor) {
                                trace.steps.push(link);
                                cursor = link.from;
                            }
                            trace.steps.reverse();
                            return trace;
                        }
                        Goal::Directed(_) => {}
                        Goal::Incoming => trace.steps.push(step),
                    }
                }
            }
            frontier = next;
        }
        if matches!(self.goal, Goal::Directed(_)) {
            trace.limited |= frontier.iter().any(|node| {
                self.adjacency.get(node).is_some_and(|edges| {
                    edges
                        .iter()
                        .any(|(_, link)| link.to != root && !seen.contains_key(&link.to))
                })
            });
        }
        trace
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod invariant_tests;
