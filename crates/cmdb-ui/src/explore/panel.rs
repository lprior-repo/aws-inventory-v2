use super::model::{ExploreGraph, NeighbourGroup};

pub const NEIGHBOUR_ROWS: usize = 12;
pub const LEGEND_ROWS: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeighbourRow {
    pub relation: String,
    pub outgoing: bool,
    pub kind: String,
    pub total: usize,
    pub shown: usize,
    pub partial: bool,
    pub stack: Option<String>,
}

impl NeighbourRow {
    #[must_use]
    pub fn arrow(&self) -> &'static str {
        if self.outgoing { "→" } else { "←" }
    }

    #[must_use]
    pub fn off_canvas(&self) -> usize {
        self.total.saturating_sub(self.shown)
    }

    #[must_use]
    pub fn label(&self) -> String {
        let plus = if self.partial { "+" } else { "" };
        format!(
            "{} {} · {}{plus} · {} · {} hidden",
            self.arrow(),
            self.relation,
            self.total,
            kind_label(&self.kind),
            self.off_canvas()
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdentityHeader {
    pub name: String,
    pub kind: String,
    pub account: String,
    pub region: String,
    pub id: String,
}

impl IdentityHeader {
    #[must_use]
    pub fn from_row(name: &str, kind: &str, account: &str, region: &str, id: &str) -> Self {
        Self {
            name: name.to_owned(),
            kind: kind.to_owned(),
            account: account.to_owned(),
            region: region.to_owned(),
            id: id.to_owned(),
        }
    }

    #[must_use]
    pub fn title(&self) -> String {
        self.name.clone()
    }

    #[must_use]
    pub fn meta(&self) -> String {
        format!("{} · {} · {}", self.kind, self.account, self.region)
    }

    #[must_use]
    pub fn id_line(&self) -> String {
        format!("ID · {}", self.id)
    }
}

#[must_use]
pub fn identity_first(selected: Option<&IdentityHeader>) -> bool {
    selected.is_some()
}

impl ExploreGraph {
    #[must_use]
    pub fn neighbour_rows(&self, id: &str) -> Vec<NeighbourRow> {
        let mut rows: Vec<NeighbourRow> = self
            .neighbours(id)
            .into_iter()
            .map(|group| self.neighbour_row(id, group))
            .collect();
        rows.sort_by(|a, b| {
            b.off_canvas()
                .cmp(&a.off_canvas())
                .then_with(|| a.relation.cmp(&b.relation))
                .then_with(|| a.kind.cmp(&b.kind))
        });
        rows
    }

    fn neighbour_row(&self, id: &str, group: NeighbourGroup) -> NeighbourRow {
        let stack = self.stacks.iter().find(|(_, stack)| {
            stack.root == id
                && stack.relation == group.relation
                && stack.outgoing == group.outgoing
                && stack.kind == group.kind
        });
        let held = group.members.len();
        let shown = if self.drawn(id) && !self.hidden_relations.contains(&group.relation) {
            group
                .members
                .iter()
                .filter(|member| self.drawn(member.as_str()))
                .count()
        } else {
            0
        };
        let (total, partial) = match stack {
            Some((_, matched_stack)) => (
                matched_stack.total.unwrap_or(held).max(held),
                matched_stack.partial,
            ),
            None => (held, false),
        };
        NeighbourRow {
            relation: group.relation,
            outgoing: group.outgoing,
            kind: group.kind,
            total,
            shown,
            partial,
            stack: stack.map(|(key, _)| key.clone()),
        }
    }

    #[must_use]
    pub fn selection_shown(&self, id: &str) -> bool {
        self.nodes
            .get(id)
            .is_some_and(|node| !self.hidden_kinds.contains(&node.kind))
    }
}

#[must_use]
pub fn kind_label(kind: &str) -> String {
    super::model::short_kind(kind)
}

#[must_use]
pub fn next_match(count: usize, current: Option<usize>) -> Option<usize> {
    if count == 0 {
        return None;
    }
    let next = current.map_or(0, |index| index.saturating_add(1));
    next.checked_rem(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::GroupTotal;
    use crate::explore::Hood;
    use crate::explore::support::{fan, link, neighbourhood, node};

    fn explored(hood: &Hood) -> ExploreGraph {
        let mut graph = ExploreGraph::default();
        graph.seed(hood);
        graph
    }

    #[test]
    fn given_group_folded_under_stack_when_rows_built_then_total_is_the_loader_total()
    -> Result<(), String> {
        let mut hood = fan("root", "n", "Instance", 2);
        hood.totals = vec![GroupTotal {
            relation: "uses".to_owned(),
            outgoing: true,
            kind: "Instance".to_owned(),
            total: 30,
        }];
        let graph = explored(&hood);
        let rows = graph.neighbour_rows("root");
        let row = rows
            .iter()
            .find(|row| row.kind == "Instance")
            .ok_or("no Instance group")?;
        if row.total != 30 {
            return Err(format!("total {} is not the loader total 30", row.total));
        }
        if row.stack.is_none() {
            return Err("a folded group has no stack id".to_owned());
        }
        Ok(())
    }

    #[test]
    fn given_every_member_drawn_when_rows_built_then_total_is_held_and_shown_is_all()
    -> Result<(), String> {
        let hood = fan("root", "n", "Subnet", 3);
        let graph = explored(&hood);
        let row = graph
            .neighbour_rows("root")
            .into_iter()
            .find(|row| row.kind == "Subnet")
            .ok_or("no Subnet group")?;
        if (row.total, row.shown, row.partial) != (3, 3, false) {
            return Err(format!(
                "got total {} shown {} partial {}",
                row.total, row.shown, row.partial
            ));
        }
        if row.arrow() != "→" {
            return Err("an outgoing group should point right".to_owned());
        }
        Ok(())
    }

    #[test]
    fn neighbour_shown_counts_respect_relation_and_endpoint_visibility() -> Result<(), String> {
        let hood = neighbourhood(
            "root",
            vec![node("root", "Root"), node("n0", "Subnet")],
            vec![link("root", "n0", "uses"), link("n0", "root", "owns")],
        );
        let mut graph = explored(&hood);
        for (hide_relation, hide_root, hide_member, uses, owns) in [
            (false, false, false, 1, 1),
            (true, false, false, 0, 1),
            (false, true, false, 0, 0),
            (false, false, true, 0, 0),
            (false, false, false, 1, 1),
        ] {
            graph.set_relation_hidden("uses", hide_relation);
            graph.set_kind_hidden("Root", hide_root);
            graph.set_kind_hidden("Subnet", hide_member);
            let rows = graph.neighbour_rows("root");
            let visible = graph.visible();
            for (relation, expected) in [("uses", uses), ("owns", owns)] {
                let row = rows
                    .iter()
                    .find(|row| row.relation == relation)
                    .ok_or("missing relationship group")?;
                assert_eq!((row.shown, row.total), (expected, 1));
                assert_eq!(
                    visible
                        .edges
                        .iter()
                        .filter(|edge| edge.relation == relation)
                        .count(),
                    expected
                );
            }
        }
        Ok(())
    }

    #[test]
    fn given_groups_with_members_off_canvas_when_rows_built_then_the_largest_gap_leads()
    -> Result<(), String> {
        let mut hood = fan("root", "n", "Subnet", 2);
        hood.nodes.push(node("i0", "Instance"));
        hood.edges.push(link("root", "i0", "uses"));
        hood.totals = vec![GroupTotal {
            relation: "uses".to_owned(),
            outgoing: true,
            kind: "Instance".to_owned(),
            total: 40,
        }];
        let graph = explored(&hood);
        let rows = graph.neighbour_rows("root");
        let first = rows.first().ok_or("no rows")?;
        if first.kind != "Instance" || first.off_canvas() != 39 {
            return Err(format!(
                "first row is {} with {} off canvas",
                first.kind,
                first.off_canvas()
            ));
        }
        Ok(())
    }

    #[test]
    fn given_hidden_kind_when_selection_checked_then_selection_is_not_shown() -> Result<(), String>
    {
        let hood = neighbourhood(
            "root",
            vec![node("root", "Root"), node("n0", "Subnet")],
            vec![link("root", "n0", "uses")],
        );
        let mut graph = explored(&hood);
        if !graph.selection_shown("n0") {
            return Err("a shown node should stay selected".to_owned());
        }
        graph.set_kind_hidden("Subnet", true);
        if graph.selection_shown("n0") {
            return Err("a node of a hidden kind should lose its selection".to_owned());
        }
        if !graph.selection_shown("root") {
            return Err("the root's kind is still shown".to_owned());
        }
        Ok(())
    }

    #[test]
    fn given_legend_toggles_when_read_then_rows_report_the_hidden_state() -> Result<(), String> {
        let hood = neighbourhood(
            "root",
            vec![node("root", "Root"), node("n0", "Subnet")],
            vec![link("root", "n0", "uses")],
        );
        let mut graph = explored(&hood);
        graph.set_kind_hidden("Subnet", true);
        graph.set_relation_hidden("uses", true);
        let legend = graph.legend();
        let kind = legend
            .kinds
            .iter()
            .find(|row| row.name == "Subnet")
            .ok_or("no Subnet row")?;
        let relation = legend
            .relations
            .iter()
            .find(|row| row.name == "uses")
            .ok_or("no uses row")?;
        if !(kind.hidden && relation.hidden) {
            return Err("hidden kind and relation should read as hidden".to_owned());
        }
        graph.set_kind_hidden("Subnet", false);
        graph.set_relation_hidden("uses", false);
        let next_legend = graph.legend();
        if next_legend
            .kinds
            .iter()
            .chain(next_legend.relations.iter())
            .any(|row| row.hidden)
        {
            return Err("shown again should clear the hidden state".to_owned());
        }
        Ok(())
    }

    #[test]
    fn given_partial_group_when_labelled_then_relation_total_and_plus_show() {
        let row = NeighbourRow {
            relation: "uses".to_owned(),
            outgoing: true,
            kind: "AWS::EC2::Instance".to_owned(),
            total: 2556,
            shown: 8,
            partial: true,
            stack: Some("stack:root:uses:out:Instance".to_owned()),
        };
        let label = row.label();
        assert!(label.contains("→ uses"));
        assert!(label.contains("2556+"));
        assert!(label.contains("2548 hidden"));
    }

    #[test]
    fn given_selected_resource_when_identity_header_built_then_identity_comes_first() {
        let header = IdentityHeader::from_row("web", "AWS::EC2::Instance", "123456789012", "us-east-1", "i-1");
        assert_eq!(header.title(), "web");
        assert!(header.meta().contains("AWS::EC2::Instance"));
        assert!(header.meta().contains("123456789012"));
        assert!(header.id_line().contains("i-1"));
        assert!(identity_first(Some(&header)));
        assert!(!identity_first(None));
    }

    #[test]
    fn given_matches_when_stepped_then_wraps_to_the_first() -> Result<(), String> {
        if next_match(0, None).is_some() {
            return Err("no matches should give no index".to_owned());
        }
        if next_match(3, None) != Some(0) {
            return Err("the first Enter should land on the first match".to_owned());
        }
        if next_match(3, Some(1)) != Some(2) {
            return Err("Enter should step to the next match".to_owned());
        }
        if next_match(3, Some(2)) != Some(0) {
            return Err("Enter past the last match should wrap to the first".to_owned());
        }
        Ok(())
    }
}
