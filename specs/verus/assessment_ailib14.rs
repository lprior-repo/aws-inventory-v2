#[path = "../../crates/assessment/src/query/library/topic_state.rs"]
mod topic_state;

use vstd::prelude::*;

verus! {
    fn true_token_exec_yields_fifo() -> (state: topic_state::TopicFifoState)
        ensures
            state.label == Some("fifo"),
            state.observed == true
    {
        topic_state::classify_topic_fifo(Some(&[116u8, 114u8, 117u8, 101u8]), true)
    }

    fn false_token_exec_yields_standard() -> (state: topic_state::TopicFifoState)
        ensures
            state.label == Some("standard"),
            state.observed == true
    {
        topic_state::classify_topic_fifo(Some(&[102u8, 97u8, 108u8, 115u8, 101u8]), true)
    }

    fn upper_case_true_exec_yields_fifo() -> (state: topic_state::TopicFifoState)
        ensures state.label == Some("fifo")
    {
        topic_state::classify_topic_fifo(Some(&[84u8, 82, 85, 69]), true)
    }

    fn mixed_case_false_exec_yields_standard() -> (state: topic_state::TopicFifoState)
        ensures state.label == Some("standard")
    {
        topic_state::classify_topic_fifo(Some(&[70u8, 97, 108, 115, 69]), true)
    }

    fn unknown_token_exec_is_unclassified() -> (state: topic_state::TopicFifoState)
        ensures
            state.label == None::<&'static str>,
            state.observed == false
    {
        topic_state::classify_topic_fifo(Some(&[117u8, 110, 107u8, 110, 111, 119, 110]), true)
    }

    fn prefix_token_exec_is_unclassified() -> (state: topic_state::TopicFifoState)
        ensures state.label == None::<&'static str>
    {
        topic_state::classify_topic_fifo(Some(&[116u8, 114u8, 117u8, 101, 120]), false)
    }

    fn empty_token_exec_is_unclassified() -> (state: topic_state::TopicFifoState)
        ensures
            state.label == None::<&'static str>,
            state.observed == false
    {
        topic_state::classify_topic_fifo(Some(&[]), true)
    }

    fn absent_complete_exec_is_observed_absence() -> (state: topic_state::TopicFifoState)
        ensures
            state.label == None::<&'static str>,
            state.observed == true
    {
        topic_state::classify_topic_fifo(None, true)
    }

    fn absent_incomplete_exec_is_unobserved() -> (state: topic_state::TopicFifoState)
        ensures
            state.label == None::<&'static str>,
            state.observed == false
    {
        topic_state::classify_topic_fifo(None, false)
    }

    fn observed_law_true_token_concrete() -> (state: topic_state::TopicFifoState)
        ensures
            state.label == Some("fifo"),
            state.observed == true,
            topic_state::topic_label(Some(seq![84u8, 82, 85, 69])) == Some("fifo")
    {
        topic_state::classify_topic_fifo(Some(&[84u8, 82, 85, 69]), true)
    }

    fn observed_law_absent_concrete() -> (state: topic_state::TopicFifoState)
        ensures
            state.label == None::<&'static str>,
            state.observed == (None::<&[u8]>.is_none() && true),
            topic_state::topic_label(None) == None::<&'static str>
    {
        topic_state::classify_topic_fifo(None, true)
    }
}