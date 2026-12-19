//! Pure FIFO state classification for captured SNS topic Attributes evidence.
//!
//! This is the production pure core behind the topic projection branch and is
//! proven by `specs/verus/assessment_ailib14.rs`. No I/O, no catalog access.

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct TopicFifoState {
        pub label: Option<&'static str>,
        pub observed: bool,
    }
    pub open spec fn ascii_lowercase(byte: u8) -> u8 {
        if byte as int >= 65 && byte as int <= 90 {
            ((byte as int) + 32) as u8
        } else {
            byte
        }
    }

    pub open spec fn bytes_equal_ignore_ascii_case(value: Seq<u8>, token: Seq<u8>) -> bool {
        value.map(|_index, byte| ascii_lowercase(byte)) == token.map(|_index, byte| ascii_lowercase(byte))
    }

    pub open spec fn topic_label(value: Option<Seq<u8>>) -> Option<&'static str> {
        match value {
            Some(bytes) if bytes_equal_ignore_ascii_case(bytes, seq![116u8, 114u8, 117u8, 101u8]) =>
                Some("fifo"),
            Some(bytes) if bytes_equal_ignore_ascii_case(bytes, seq![102u8, 97u8, 108u8, 115u8, 101u8]) =>
                Some("standard"),
            _ => None,
        }
    }

    pub fn classify_topic_fifo(value: Option<&[u8]>, detail_complete: bool) -> (state: TopicFifoState)
        ensures
            state.label == topic_label(value.view()),
            state.observed == (state.label.is_some() || (value.is_none() && detail_complete))
    {
        let label = topic_label(value.view());
        let observed = label.is_some() || (value.is_none() && detail_complete);
        TopicFifoState { label, observed }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TopicFifoState {
    pub label: Option<&'static str>,
    pub observed: bool,
}

#[cfg(not(inventory_verus))]
pub fn classify_topic_fifo(value: Option<&[u8]>, detail_complete: bool) -> TopicFifoState {
    let label = match value {
        Some(bytes) if bytes_equal_ignore_ascii_case(bytes, b"true") => Some("fifo"),
        Some(bytes) if bytes_equal_ignore_ascii_case(bytes, b"false") => Some("standard"),
        _ => None,
    };
    TopicFifoState {
        label,
        observed: label.is_some() || (value.is_none() && detail_complete),
    }
}

#[cfg(not(inventory_verus))]
fn bytes_equal_ignore_ascii_case(value: &[u8], token: &[u8]) -> bool {
    value.len() == token.len()
        && value
            .iter()
            .zip(token.iter())
            .all(|(byte, expected)| ascii_lowercase(*byte) == ascii_lowercase(*expected))
}

#[cfg(not(inventory_verus))]
fn ascii_lowercase(byte: u8) -> u8 {
    if (65..=90).contains(&byte) {
        byte + 32
    } else {
        byte
    }
}