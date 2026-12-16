//! Routing of the graph loads the explorer asked for. A load is taken by the node
//! it was requested for and by the explorer generation it was requested in, never
//! by the current selection. A seed or Start over starts a new generation and drops
//! every earlier request, so a late answer cannot merge into the wrong graph.

use crate::data::Row;
use std::collections::VecDeque;

/// What the explorer does with the answer to a request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Purpose {
    /// Opening Relationships: the answer replaces the explorer.
    Seed,
    /// An explicit expand: the answer merges into the explorer.
    Expand,
    /// A page of the named stack: the answer joins its folded members, then unfolds.
    Page(String),
}

/// One load the explorer is waiting for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pending {
    pub root: String,
    pub purpose: Purpose,
    pub generation: u64,
    pub row: Row,
}

/// Explorer loads sent one at a time. A request offered while another is in flight
/// waits in order, so no request supersedes another in the worker; each answer
/// releases the next.
#[derive(Debug)]
pub struct Outbox<T> {
    busy: bool,
    waiting: VecDeque<T>,
}

impl<T> Default for Outbox<T> {
    fn default() -> Self {
        Self {
            busy: false,
            waiting: VecDeque::new(),
        }
    }
}

impl<T> Outbox<T> {
    /// The item to send now, or `None` when it waits behind the load in flight.
    pub fn offer(&mut self, item: T) -> Option<T> {
        if self.busy {
            self.waiting.push_back(item);
            None
        } else {
            self.busy = true;
            Some(item)
        }
    }

    /// The load in flight has answered or failed. Returns the next waiting item to send,
    /// which stays in flight; with nothing waiting the outbox goes idle.
    pub fn settled(&mut self) -> Option<T> {
        match self.waiting.pop_front() {
            Some(next) => Some(next),
            None => {
                self.busy = false;
                None
            }
        }
    }

    /// Forgets the load in flight and everything waiting.
    pub fn clear(&mut self) {
        self.busy = false;
        self.waiting.clear();
    }
}

#[derive(Clone, Debug, Default)]
pub struct Pendings {
    waiting: Vec<Pending>,
    generation: u64,
}

impl Pendings {
    /// Starts a new generation and drops every request waiting in the old one.
    pub fn restart(&mut self) {
        self.generation = self.generation.saturating_add(1);
        self.waiting.clear();
    }

    /// Records a request for `row`'s neighbourhood in the current generation. A newer
    /// request for the same root and purpose replaces the older one.
    pub fn request(&mut self, purpose: Purpose, row: Row) {
        let root = row.key.clone();
        self.waiting
            .retain(|pending| !(pending.root == root && pending.purpose == purpose));
        self.waiting.push(Pending {
            root,
            purpose,
            generation: self.generation,
            row,
        });
    }

    /// Takes the newest request for `root`, whatever is selected now. Returns it only
    /// when it belongs to the current generation; a second answer for the same root
    /// finds nothing.
    pub fn take(&mut self, root: &str) -> Option<Pending> {
        let index = self
            .waiting
            .iter()
            .rposition(|pending| pending.root == root)?;
        let pending = self.waiting.remove(index);
        (pending.generation == self.generation).then_some(pending)
    }

    /// Drops the request for `root` without an answer, e.g. when it failed to send.
    pub fn cancel(&mut self, root: &str) {
        self.waiting.retain(|pending| pending.root != root);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(key: &str) -> Row {
        Row {
            key: key.to_owned(),
            id: key.to_owned(),
            name: key.to_owned(),
            kind: "AWS::Example::Thing".to_owned(),
            ..Row::default()
        }
    }

    #[test]
    fn given_same_node_when_selection_moved_meanwhile_then_the_answer_is_still_taken() {
        let mut pendings = Pendings::default();
        pendings.restart();
        pendings.request(Purpose::Expand, row("a"));

        // The user selects "b" while "a" loads; the answer names "a" and still lands.
        let taken = pendings.take("a");

        assert_eq!(taken.map(|pending| pending.purpose), Some(Purpose::Expand));
    }

    #[test]
    fn given_start_over_when_an_old_answer_arrives_then_it_is_discarded() {
        let mut pendings = Pendings::default();
        pendings.restart();
        pendings.request(Purpose::Expand, row("a"));

        pendings.restart();

        assert_eq!(pendings.take("a"), None);
    }

    #[test]
    fn given_a_reseed_when_an_expand_of_the_old_seed_arrives_then_it_is_discarded() {
        let mut pendings = Pendings::default();
        pendings.restart();
        pendings.request(Purpose::Expand, row("old-node"));
        pendings.restart();
        pendings.request(Purpose::Seed, row("new-root"));

        assert_eq!(pendings.take("old-node"), None);
        assert_eq!(
            pendings.take("new-root").map(|pending| pending.purpose),
            Some(Purpose::Seed)
        );
    }

    #[test]
    fn given_a_duplicate_answer_when_taken_twice_then_only_the_first_merges() {
        let mut pendings = Pendings::default();
        pendings.restart();
        pendings.request(Purpose::Expand, row("a"));

        assert!(pendings.take("a").is_some());
        assert_eq!(pendings.take("a"), None);
    }

    #[test]
    fn given_an_answer_for_another_root_when_taken_then_nothing_is_taken() {
        let mut pendings = Pendings::default();
        pendings.restart();
        pendings.request(Purpose::Expand, row("a"));

        assert_eq!(pendings.take("b"), None);
        assert!(pendings.take("a").is_some());
    }

    #[test]
    fn given_repeated_requests_for_one_node_when_taken_then_the_newest_request_wins() {
        let mut pendings = Pendings::default();
        pendings.restart();
        pendings.request(Purpose::Expand, row("a"));
        pendings.request(Purpose::Expand, row("a"));

        assert_eq!(pendings.waiting.len(), 1);
        assert!(pendings.take("a").is_some());
    }

    #[test]
    fn given_a_failed_send_when_cancelled_then_no_answer_is_taken() {
        let mut pendings = Pendings::default();
        pendings.restart();
        pendings.request(Purpose::Expand, row("a"));

        pendings.cancel("a");

        assert_eq!(pendings.take("a"), None);
    }

    #[test]
    fn given_two_offers_when_first_in_flight_then_second_waits_until_it_settles() {
        let mut outbox = Outbox::default();
        assert_eq!(outbox.offer("first"), Some("first"));
        assert_eq!(outbox.offer("second"), None);
        assert_eq!(outbox.settled(), Some("second"));
        assert_eq!(
            outbox.settled(),
            None,
            "nothing waits: the outbox goes idle"
        );
        assert_eq!(outbox.offer("third"), Some("third"));
    }

    #[test]
    fn given_waiting_items_in_order_when_settled_then_they_leave_in_order() {
        let mut outbox = Outbox::default();
        outbox.offer(1);
        outbox.offer(2);
        outbox.offer(3);
        assert_eq!(outbox.settled(), Some(2));
        assert_eq!(outbox.settled(), Some(3));
        assert_eq!(outbox.settled(), None);
    }

    #[test]
    fn given_restart_when_cleared_then_waiting_items_are_dropped_and_the_next_offer_sends() {
        let mut outbox = Outbox::default();
        outbox.offer("in flight");
        outbox.offer("stale");
        outbox.clear();
        assert_eq!(outbox.settled(), None);
        assert_eq!(outbox.offer("fresh"), Some("fresh"));
    }
}
