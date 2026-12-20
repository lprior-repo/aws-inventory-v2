use super::{compare_keys, BedrockSpendSource, BedrockSpendTotal, Contribution};
use super::super::core::{
    SpendFoldLine, SpendFoldTotal, fold_spend_prefix, fold_spend_sum, fold_total_reconciles,
    fold_usage_prefix, fold_usage_sum,
};
use core::cmp::Ordering;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    // Established from the actual ordering relation used by the sort, not assumed.
    // Comparator = (key, row_number, spend_units, usage_units); keys are total orders on
    // their fields, so unequal keys impose a strict order between the two contributions.
    pub(super) closed spec fn contributions_sorted_by_keys(
        contributions: Seq<Contribution>,
    ) -> bool {
        forall |left: int, right: int| 0 <= left < right < contributions.len()
            ==> #[trigger] compare_keys(&contributions[left].key, &contributions[right].key)
                != Ordering::Greater
    }

    // Equal keys occupy one maximal run.  This is the triple form of sortedness
    // needed by the grouping scan; it does not assume anything about a run's boundaries.
    pub(super) closed spec fn contribution_keys_are_contiguous(
        contributions: Seq<Contribution>,
    ) -> bool {
        forall |left: int, middle: int, right: int|
            0 <= left < middle < right < contributions.len()
                && (#[trigger] contributions[left].key) == (#[trigger] contributions[right].key)
            ==> (#[trigger] contributions[middle].key) == contributions[left].key
    }

    pub(super) proof fn sorted_contributions_are_contiguous(contributions: Seq<Contribution>)
        requires contributions_sorted_by_keys(contributions),
        ensures contribution_keys_are_contiguous(contributions),
    {
        assert forall |left: int, middle: int, right: int|
            0 <= left < middle < right < contributions.len()
                && contributions[left].key == contributions[right].key
            implies #[trigger] contributions[middle].key == contributions[left].key by {
            assert(compare_keys(&contributions[left].key, &contributions[middle].key)
                != Ordering::Greater);
            assert(compare_keys(&contributions[middle].key, &contributions[right].key)
                != Ordering::Greater);
            if contributions[middle].key != contributions[left].key {
                // Unequal keys have a strict field-wise order.  Since the endpoints
                // are equal, these two strict comparisons contradict sortedness.
                assert(compare_keys(&contributions[left].key, &contributions[middle].key)
                    == Ordering::Less);
                assert(compare_keys(&contributions[middle].key, &contributions[right].key)
                    == Ordering::Greater);
            }
        };
    }

    // Sorted contiguity: every run of equal keys in a sorted sequence is contiguous,
    // so any two positions with equal keys lie inside one scan window.
    pub(super) closed spec fn equal_keys_are_contiguous(
        contributions: Seq<Contribution>,
        start: int,
        end: int,
    ) -> bool {
        forall |outside: int| 0 <= outside < contributions.len() && !(start <= outside < end)
            ==> #[trigger] contributions[outside].key != contributions[start].key
    }

    pub(super) proof fn sorted_runs_are_contiguous(
        contributions: Seq<Contribution>,
        start: int,
        end: int,
    )
        requires
            0 <= start < end <= contributions.len(),
            contribution_keys_are_contiguous(contributions),
            forall |run_index: int| start <= run_index < end
                ==> #[trigger] contributions[run_index].key == contributions[start].key,
            start == 0 || contributions[start - 1].key != contributions[start].key,
            end == contributions.len() || contributions[end].key != contributions[start].key,
        ensures
            equal_keys_are_contiguous(contributions, start, end),
    {
        assert forall |outside: int| 0 <= outside < contributions.len() && !(start <= outside < end)
            implies contributions[outside].key != contributions[start].key by {
            if outside < start {
                if contributions[outside].key == contributions[start].key {
                    assert(contributions[start - 1].key == contributions[start].key);
                }
            } else {
                assert(end <= outside);
                if contributions[outside].key == contributions[start].key {
                    assert(contributions[end].key == contributions[start].key);
                }
            }
        }
    }

    closed spec fn sources_usage_units(
        sources: Seq<BedrockSpendSource>,
    ) -> int
        decreases sources.len(),
    {
        if sources.len() == 0 {
            0
        } else {
            sources_usage_units(sources.drop_last())
                + sources[sources.len() - 1].usage_amount().units()
        }
    }

    closed spec fn sources_spend_units(
        sources: Seq<BedrockSpendSource>,
    ) -> int
        decreases sources.len(),
    {
        if sources.len() == 0 {
            0
        } else {
            sources_spend_units(sources.drop_last())
                + sources[sources.len() - 1].amount().units()
        }
    }

    pub(super) closed spec fn sources_credit_usage_zero(sources: Seq<BedrockSpendSource>) -> bool {
        forall |index: int|
            0 <= index < sources.len()
                ==> !#[trigger] (sources[index].line_item_type() == "Credit")
                    || sources[index].usage_amount().units() == 0
    }

    pub(super) closed spec fn sources_match_fold_lines(
        sources: Seq<BedrockSpendSource>,
        lines: Seq<SpendFoldLine>,
    ) -> bool {
        sources.len() == lines.len()
            && forall |index: int| 0 <= index < sources.len() ==>
                #[trigger] sources[index].usage_amount().units() as int == lines[index].usage_units as int
                && sources[index].amount().units() as int == lines[index].spend_units as int
    }

    pub(super) closed spec fn total_reconciles_sources(total: &BedrockSpendTotal) -> bool {
        &&& total.usage_amount().units() == sources_usage_units(total.sources@)
        &&& total.spend().units() == sources_spend_units(total.sources@)
        &&& sources_credit_usage_zero(total.sources@)
    }

    proof fn sources_match_fold_prefix(
        sources: Seq<BedrockSpendSource>,
        lines: Seq<SpendFoldLine>,
    )
        requires
            sources.len() == lines.len(),
            forall |index: int| 0 <= index < sources.len() ==>
                #[trigger] sources[index].usage_amount().units() as int == lines[index].usage_units as int
                && sources[index].amount().units() as int == lines[index].spend_units as int,
        ensures
            sources_usage_units(sources) == fold_usage_prefix(lines),
            sources_spend_units(sources) == fold_spend_prefix(lines),
        decreases sources.len(),
    {
        reveal(sources_usage_units);
        reveal(sources_spend_units);
        reveal(fold_usage_prefix);
        reveal(fold_spend_prefix);
        if sources.len() > 0 {
            let source_prefix = sources.drop_last();
            let line_prefix = lines.drop_last();
            assert(source_prefix.len() == line_prefix.len());
            assert forall |index: int| 0 <= index < source_prefix.len()
                implies #[trigger] source_prefix[index].usage_amount().units() as int == line_prefix[index].usage_units as int
                    && source_prefix[index].amount().units() as int == line_prefix[index].spend_units as int by {
                assert(source_prefix[index] == sources[index]);
                assert(line_prefix[index] == lines[index]);
            };
            sources_match_fold_prefix(source_prefix, line_prefix);
            assert(sources[sources.len() - 1].usage_amount().units() as int
                == lines[lines.len() - 1].usage_units as int);
            assert(sources[sources.len() - 1].amount().units() as int
                == lines[lines.len() - 1].spend_units as int);
        }
    }

    pub(super) proof fn total_reconciles_checked_fold(
        total: &BedrockSpendTotal,
        folded: SpendFoldTotal,
        lines: Seq<SpendFoldLine>,
    )
        requires
            fold_total_reconciles(lines, folded),
            total.usage_amount().units() as int == folded.usage_units as int,
            total.spend().units() as int == folded.spend_units as int,
            sources_match_fold_lines(total.sources@, lines),
            sources_credit_usage_zero(total.sources@),
        ensures
            total_reconciles_sources(total),
    {
        reveal(sources_match_fold_lines);
        sources_match_fold_prefix(total.sources@, lines);
        reveal(total_reconciles_sources);
        reveal(fold_total_reconciles);
        reveal(fold_usage_sum);
        reveal(fold_spend_sum);
        assert(lines.subrange(0, lines.len() as int) =~= lines);
        assert(total.usage_amount().units() as int == sources_usage_units(total.sources@));
        assert(total.spend().units() as int == sources_spend_units(total.sources@));
    }
}
