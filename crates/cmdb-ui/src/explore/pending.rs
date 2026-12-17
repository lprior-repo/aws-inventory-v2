//! Routing of the graph loads the explorer asked for. Every request carries a ticket
//! that the worker echoes in its one answer, so an answer is matched by its request and
//! never by the node it concerns: a plain graph load of the same node cannot take it.
//! A seed or Start over starts a new generation and drops every earlier request, so a
//! late answer cannot merge into the wrong graph. The outbox sends one load at a time
//! and releases the next only on the answer of the load in flight.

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
    pub ticket: u64,
    pub root: String,
    pub purpose: Purpose,
    pub generation: u64,
    pub row: Row,
}

/// Explorer loads sent one at a time. A load offered while another is in flight waits
/// in order, so no request supersedes another in the worker. Only the answer to the
/// load in flight releases the next one; an answer for any other ticket changes nothing.
#[derive(Debug)]
pub struct Outbox<T> {
    in_flight: Option<u64>,
    waiting: VecDeque<(u64, T)>,
}

impl<T> Default for Outbox<T> {
    fn default() -> Self {
        Self {
            in_flight: None,
            waiting: VecDeque::new(),
        }
    }
}

impl<T> Outbox<T> {
    /// The item to send now, or `None` when it waits behind the load in flight.
    pub fn offer(&mut self, ticket: u64, item: T) -> Option<T> {
        if self.in_flight.is_some() {
            self.waiting.push_back((ticket, item));
            None
        } else {
            self.in_flight = Some(ticket);
            Some(item)
        }
    }

    /// The answer for `ticket` arrived, whether loaded, failed or superseded. When it is
    /// the load in flight, returns the next waiting item, which becomes the one in flight;
    /// with nothing waiting the outbox goes idle. Any other ticket changes nothing.
    pub fn settled(&mut self, ticket: u64) -> Option<T> {
        if self.in_flight != Some(ticket) {
            return None;
        }
        match self.waiting.pop_front() {
            Some((next_ticket, next)) => {
                self.in_flight = Some(next_ticket);
                Some(next)
            }
            None => {
                self.in_flight = None;
                None
            }
        }
    }

    /// Whether nothing is in flight and nothing waits.
    pub fn is_idle(&self) -> bool {
        self.in_flight.is_none() && self.waiting.is_empty()
    }

    /// Forgets the load in flight and everything waiting.
    pub fn clear(&mut self) {
        self.in_flight = None;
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

    /// Records a request for `row`'s neighbourhood under `ticket`. A newer request for the
    /// same root and purpose replaces the older one, whose answer then finds nothing.
    pub fn request(&mut self, purpose: Purpose, row: Row, ticket: u64) {
        let root = row.key.clone();
        self.waiting
            .retain(|pending| !(pending.root == root && pending.purpose == purpose));
        self.waiting.push(Pending {
            ticket,
            root,
            purpose,
            generation: self.generation,
            row,
        });
    }

    /// Whether a request for `root` with `purpose` is still waiting for its answer.
    pub fn contains(&self, root: &str, purpose: &Purpose) -> bool {
        self.waiting
            .iter()
            .any(|pending| pending.root == root && &pending.purpose == purpose)
    }

    /// Takes the request `ticket` answers. Returns it only when it belongs to the current
    /// generation; a second answer for the same ticket finds nothing.
    pub fn take(&mut self, ticket: u64) -> Option<Pending> {
        let index = self
            .waiting
            .iter()
            .position(|pending| pending.ticket == ticket)?;
        let pending = self.waiting.remove(index);
        (pending.generation == self.generation).then_some(pending)
    }

    /// Drops the request `ticket` without an answer, e.g. when it failed to send.
    pub fn cancel(&mut self, ticket: u64) {
        self.waiting.retain(|pending| pending.ticket != ticket);
    }

    /// The row of the seed still waiting in the current generation, if any.
    pub fn waiting_seed(&self) -> Option<Row> {
        self.waiting
            .iter()
            .find(|pending| {
                pending.purpose == Purpose::Seed && pending.generation == self.generation
            })
            .map(|pending| pending.row.clone())
    }

    /// Whether an explicit expand of `root` may be sent: not while one is queued or in flight.
    pub fn expand_is_new(&self, root: &str) -> bool {
        !self.contains(root, &Purpose::Expand)
    }

    /// The row a failed or cut-short load leaves for Retry. Only a seed is retried; a
    /// failed expansion leaves the explorer as it was.
    pub fn retry_target(purpose: &Purpose, row: &Row) -> Option<Row> {
        (purpose == &Purpose::Seed).then(|| row.clone())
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
    fn given_selection_moved_meanwhile_when_answer_arrives_then_it_is_still_taken()
    -> Result<(), String> {
        let mut pendings = Pendings::default();
        pendings.restart();
        pendings.request(Purpose::Expand, row("a"), 1);
        if pendings.take(1).is_none() {
            return Err("the answer for ticket 1 should be taken".to_owned());
        }
        Ok(())
    }

    #[test]
    fn given_start_over_when_an_old_answer_arrives_then_it_is_discarded() -> Result<(), String> {
        let mut pendings = Pendings::default();
        pendings.restart();
        pendings.request(Purpose::Expand, row("a"), 1);
        pendings.restart();
        if pendings.take(1).is_some() {
            return Err("an answer from the old generation must not merge".to_owned());
        }
        Ok(())
    }

    #[test]
    fn given_a_reseed_when_an_expand_of_the_old_seed_arrives_then_it_is_discarded()
    -> Result<(), String> {
        let mut pendings = Pendings::default();
        pendings.restart();
        pendings.request(Purpose::Expand, row("old-node"), 1);
        pendings.restart();
        pendings.request(Purpose::Seed, row("new-root"), 2);
        if pendings.take(1).is_some() {
            return Err("the old expand must be discarded".to_owned());
        }
        match pendings.take(2).map(|pending| pending.purpose) {
            Some(Purpose::Seed) => Ok(()),
            other => Err(format!("the seed should be taken, got {other:?}")),
        }
    }

    #[test]
    fn given_a_duplicate_answer_when_taken_twice_then_only_the_first_merges() -> Result<(), String>
    {
        let mut pendings = Pendings::default();
        pendings.restart();
        pendings.request(Purpose::Expand, row("a"), 1);
        if pendings.take(1).is_none() || pendings.take(1).is_some() {
            return Err("a second answer for one ticket must find nothing".to_owned());
        }
        Ok(())
    }

    #[test]
    fn given_an_answer_for_another_ticket_when_taken_then_nothing_is_taken() -> Result<(), String> {
        let mut pendings = Pendings::default();
        pendings.restart();
        pendings.request(Purpose::Expand, row("a"), 1);
        if pendings.take(9).is_some() {
            return Err("an unknown ticket must take nothing".to_owned());
        }
        if pendings.take(1).is_none() {
            return Err("the real ticket should still be taken".to_owned());
        }
        Ok(())
    }

    #[test]
    fn given_repeated_requests_for_one_node_when_taken_then_the_newest_request_wins()
    -> Result<(), String> {
        let mut pendings = Pendings::default();
        pendings.restart();
        pendings.request(Purpose::Expand, row("a"), 1);
        pendings.request(Purpose::Expand, row("a"), 2);
        if pendings.take(1).is_some() {
            return Err("the replaced request must not answer".to_owned());
        }
        if pendings.take(2).is_none() {
            return Err("the newest request should answer".to_owned());
        }
        Ok(())
    }

    #[test]
    fn given_a_failed_send_when_cancelled_then_no_answer_is_taken() -> Result<(), String> {
        let mut pendings = Pendings::default();
        pendings.restart();
        pendings.request(Purpose::Expand, row("a"), 1);
        pendings.cancel(1);
        if pendings.take(1).is_some() {
            return Err("a cancelled request must not answer".to_owned());
        }
        Ok(())
    }

    #[test]
    fn given_a_page_waiting_when_requested_again_then_it_is_seen_as_pending() -> Result<(), String>
    {
        let mut pendings = Pendings::default();
        pendings.restart();
        let page = Purpose::Page("stack:a".to_owned());
        pendings.request(page.clone(), row("a"), 1);
        if !pendings.contains("a", &page) {
            return Err("a requested page should count as pending".to_owned());
        }
        pendings.take(1);
        if pendings.contains("a", &page) {
            return Err("an answered page should no longer be pending".to_owned());
        }
        Ok(())
    }

    #[test]
    fn given_two_offers_when_first_in_flight_then_second_waits_until_it_settles()
    -> Result<(), String> {
        let mut outbox = Outbox::default();
        if outbox.offer(1, "first") != Some("first") {
            return Err("the first offer should send".to_owned());
        }
        if outbox.offer(2, "second").is_some() {
            return Err("the second offer should wait".to_owned());
        }
        if outbox.settled(1) != Some("second") {
            return Err("settling the first should release the second".to_owned());
        }
        if outbox.settled(2).is_some() {
            return Err("nothing should follow the second".to_owned());
        }
        Ok(())
    }

    #[test]
    fn given_an_error_answer_when_settled_then_the_waiting_load_is_released() -> Result<(), String>
    {
        let mut outbox = Outbox::default();
        outbox.offer(1, "failed load");
        outbox.offer(2, "next");
        // An error answer carries the same ticket as a loaded one, so it releases the next.
        if outbox.settled(1) != Some("next") {
            return Err("an error answer must release the waiting load".to_owned());
        }
        Ok(())
    }

    #[test]
    fn given_a_superseded_answer_when_settled_then_the_waiting_load_is_released()
    -> Result<(), String> {
        let mut outbox = Outbox::default();
        outbox.offer(1, "superseded load");
        outbox.offer(2, "next");
        if outbox.settled(1) != Some("next") {
            return Err("a superseded answer must release the waiting load".to_owned());
        }
        Ok(())
    }

    #[test]
    fn given_an_unknown_ticket_when_settled_then_nothing_is_released() -> Result<(), String> {
        let mut outbox = Outbox::default();
        outbox.offer(1, "in flight");
        outbox.offer(2, "waiting");
        if outbox.settled(99).is_some() {
            return Err("an unknown ticket must release nothing".to_owned());
        }
        if outbox.settled(1) != Some("waiting") {
            return Err("the load in flight should still release the next".to_owned());
        }
        Ok(())
    }

    #[test]
    fn given_restart_when_cleared_then_waiting_items_are_dropped_and_the_next_offer_sends()
    -> Result<(), String> {
        let mut outbox = Outbox::default();
        outbox.offer(1, "in flight");
        outbox.offer(2, "stale");
        outbox.clear();
        if outbox.settled(1).is_some() {
            return Err("a late answer after clear must release nothing".to_owned());
        }
        if outbox.offer(3, "fresh") != Some("fresh") {
            return Err("the next offer after clear should send".to_owned());
        }
        Ok(())
    }
}

#[cfg(test)]
mod explorer_retry_tests {
    use super::*;

    fn row(key: &str) -> Row {
        Row {
            key: key.to_owned(),
            id: key.to_owned(),
            ..Row::default()
        }
    }

    #[test]
    fn given_expand_queued_for_root_when_another_expand_asked_then_it_is_not_new() {
        let mut pendings = Pendings::default();
        pendings.request(Purpose::Expand, row("hub"), 1);
        assert!(!pendings.expand_is_new("hub"));
        assert!(pendings.expand_is_new("other"));
    }

    #[test]
    fn given_seed_waiting_when_restart_then_it_is_the_retry_target() {
        let mut pendings = Pendings::default();
        pendings.request(Purpose::Seed, row("hub"), 1);
        assert_eq!(
            pendings.waiting_seed().map(|r| r.key),
            Some("hub".to_owned())
        );
        pendings.restart();
        assert_eq!(pendings.waiting_seed(), None);
    }

    #[test]
    fn given_failed_seed_when_retry_target_then_it_is_the_seed_row() {
        assert_eq!(
            Pendings::retry_target(&Purpose::Seed, &row("hub")).map(|r| r.key),
            Some("hub".to_owned())
        );
    }

    #[test]
    fn given_failed_expand_or_page_when_retry_target_then_nothing_is_retried() {
        assert!(Pendings::retry_target(&Purpose::Expand, &row("hub")).is_none());
        assert!(Pendings::retry_target(&Purpose::Page("s".into()), &row("hub")).is_none());
    }
}
