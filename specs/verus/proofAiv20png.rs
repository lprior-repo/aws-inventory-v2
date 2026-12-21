use vstd::prelude::*;
#[path = "../../crates/assessment/src/maps/png/decision.rs"]
mod decision;

verus! {

spec fn dims_admitted_spec(width: usize, height: usize) -> bool {
    height > 0 && width > 0 && width <= decision::MAX_PNG_WIDTH && height
        <= decision::MAX_PNG_HEIGHT && width <= decision::MAX_PNG_PIXELS / height
}

spec fn raw_byte_count_spec(width: usize, height: usize) -> int {
    (width as int * 4int + 1int) * height as int
}

spec fn encoded_byte_count_spec(raw_bytes: usize) -> int {
    raw_bytes as int + 5 * (raw_bytes as int / decision::MAX_DEFLATE_BLOCK_BYTES as int + (
    if raw_bytes as int % decision::MAX_DEFLATE_BLOCK_BYTES as int == 0 {
        0int
    } else {
        1int
    })) + 63
}

/// A valid bounded request is admitted by the production dimension gate.
fn valid_bounded_request_is_admitted(width: usize, height: usize) -> (answer: bool)
    requires
        width == 1024,
        height == 1024,
    ensures
        answer == true,
{
    let admitted = decision::dimensions_admitted(width, height);
    proof {
        assert(dims_admitted_spec(width, height));
        assert(admitted);
    }
    admitted
}

/// Raw buffer sizing for the accepted bounded request stays inside the
/// production memory limit, so the allocation the preflight admits is bounded.
fn bounded_request_raw_bytes_stay_within_memory_limit() -> (answer: bool)
    requires
        1024usize * 1024usize == 1_048_576,
    ensures
        answer == true,
{
    let width: usize = 1024;
    let height: usize = 1024;
    proof {
        assert(width <= decision::MAX_PNG_WIDTH);
        assert(height <= decision::MAX_PNG_HEIGHT);
    }
    let raw = decision::raw_byte_count(width, height).unwrap();
    proof {
        assert(raw_byte_count_spec(width, height) == (1024usize as int * 4 + 1) * 1024usize as int);
        assert((1024 * 4 + 1) * 1024 <= decision::MAX_PNG_MEMORY_BYTES as int) by {
            assert(1024 * 4 + 1 == 4097);
            assert(4097 * 1024 == 4_195_328);
            assert(4_195_328 <= 31_457_280);
        }
        assert(raw as int == raw_byte_count_spec(width, height));
    }
    raw <= decision::MAX_PNG_MEMORY_BYTES
}

/// The empty graph's single-cell canvas follows the same checked sizing and
/// memory preflight before either buffer is allocated.
fn empty_graph_dimensions_are_admitted_and_bounded() -> (answer: bool)
    ensures
        answer == true,
{
    let width: usize = 40;
    let height: usize = 28;
    let admitted = decision::dimensions_admitted(width, height);
    let raw = decision::raw_byte_count(width, height).unwrap();
    proof {
        assert(admitted);
        assert(raw as int == raw_byte_count_spec(width, height));
        assert(raw as int == 4_508int);
        assert(raw <= decision::MAX_PNG_MEMORY_BYTES);
    }
    let encoded = decision::encoded_byte_count(raw).unwrap();
    let memory = decision::memory_admitted(raw, encoded);
    proof {
        assert(encoded as int == encoded_byte_count_spec(raw));
        assert(encoded as int == 4_576int);
        assert(memory);
    }
    admitted && memory
}

/// Both single-dimension maxima and the exact pixel-budget boundary remain
/// accepted by the production dimension gate.
fn accepted_dimension_boundaries_are_admitted() -> (answer: bool)
    ensures
        answer == true,
{
    let max_width = decision::dimensions_admitted(decision::MAX_PNG_WIDTH, 1);
    let max_height = decision::dimensions_admitted(1, decision::MAX_PNG_HEIGHT);
    let exact_pixels = decision::dimensions_admitted(4_096, 1_024);
    proof {
        assert(max_width);
        assert(max_height);
        assert(exact_pixels);
    }
    max_width && max_height && exact_pixels
}

/// Encoded sizing for the accepted bounded request stays inside the
/// production output byte limit.
fn bounded_request_encoded_bytes_stay_within_output_limit() -> (answer: bool)
    ensures
        answer == true,
{
    proof {
        assert(1024usize <= decision::MAX_PNG_WIDTH);
        assert(1024usize <= decision::MAX_PNG_HEIGHT);
    }
    let raw = decision::raw_byte_count(1024, 1024).unwrap();
    proof {
        assert(raw <= decision::MAX_PNG_MEMORY_BYTES);
    }
    let encoded = decision::encoded_byte_count(raw).unwrap();
    proof {
        assert(raw as int == 4097int * 1024int);
        assert(encoded as int == encoded_byte_count_spec(raw));
        assert(4097int * 1024int >= 65_535int);
        assert(4097int * 1024int < 65_535int * (4097int * 1024int / 65_535int + 1int)) by {
            assert(4097int * 1024int / 65_535int >= 64int) by {
                assert(64int * 65_535int == 4_194_240int);
                assert(4_194_240int <= 4097int * 1024int);
            }
            assert(4097int * 1024int / 65_535int <= 64int) by {
                assert(65int * 65_535int == 4_259_775int);
                assert(4097int * 1024int < 65int * 65_535int) by {
                    assert(4097int * 1024int == 4_195_328int);
                    assert(4_195_328int < 4_259_775int);
                }
            }
        }
        assert(4097int * 1024int / 65535int == 64int);
        assert(encoded as int == 4097int * 1024int + 5int * 65int + 63int) by {
            assert(5int * (4097int * 1024int / 65535int + 1int) == 5int * 65int);
        }
        assert(4097int * 1024int + 5int * 65int + 63int == 4_195_716int);
        assert(4_195_716int <= 20_971_520int);
        assert(encoded <= decision::MAX_PNG_BYTES);
    }
    decision::memory_admitted(raw, encoded)
}

/// An oversized request (width beyond the production width limit) is excluded:
/// the dimension gate rejects it, so no buffer sizing and no allocation happen.
fn oversized_width_is_excluded_before_allocation() -> (answer: bool)
    ensures
        answer == true,
{
    let width: usize = decision::MAX_PNG_WIDTH + 1;
    let height: usize = 28;
    let admitted = decision::dimensions_admitted(width, height);
    proof {
        assert(width == 10241);
        assert(!dims_admitted_spec(width, height)) by {
            assert(10241 > decision::MAX_PNG_WIDTH as int);
        }
        assert(!admitted);
    }
    !admitted
}

/// A request exceeding the pixel budget (tall-but-narrow case) is also
/// excluded by the production dimension gate before any allocation.
fn oversized_pixel_budget_is_excluded_before_allocation() -> (answer: bool)
    ensures
        answer == true,
{
    let width: usize = 4_096;
    let height: usize = 1_025;
    let admitted = decision::dimensions_admitted(width, height);
    proof {
        assert(4_096 * 1_025 == 4_198_400);
        assert(4_198_400 > decision::MAX_PNG_PIXELS as int);
        assert(!dims_admitted_spec(width, height));
        assert(!admitted);
    }
    !admitted
}

/// A zero dimension is excluded before any allocation.
fn zero_dimension_is_excluded_before_allocation() -> (answer: bool)
    ensures
        answer == true,
{
    let admitted = decision::dimensions_admitted(0, 1);
    proof {
        assert(!dims_admitted_spec(0, 1));
        assert(!admitted);
    }
    !admitted
}

/// The raw-byte sizing function is total and exact for every admitted
/// bounded dimension pair (no overflow before allocation on admitted input).
fn raw_byte_count_is_exact_for_admitted_dimensions(width: usize, height: usize) -> (answer: bool)
    requires
        dims_admitted_spec(width, height),
    ensures
        answer == true,
{
    let raw = decision::raw_byte_count(width, height);
    proof {
        assert(raw.is_some());
        assert(raw.unwrap() as int == raw_byte_count_spec(width, height));
    }
    raw.is_some()
}

/// Every dimension-admitted request has an exact raw size within the render
/// memory limit; the subsequent encoded-size and combined-memory gates still
/// run before allocation.
fn raw_byte_count_stays_within_memory_for_admitted_dimensions(
    width: usize,
    height: usize,
) -> (answer: bool)
    requires
        dims_admitted_spec(width, height),
    ensures
        answer == true,
{
    let raw = decision::raw_byte_count(width, height).unwrap();
    proof {
        let quotient = decision::MAX_PNG_PIXELS as int / height as int;
        let remainder = decision::MAX_PNG_PIXELS as int % height as int;
        assert(raw as int == raw_byte_count_spec(width, height));
        assert(height > 0);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(
            decision::MAX_PNG_PIXELS as int,
            height as int,
        );
        vstd::arithmetic::div_mod::lemma_mod_bound(decision::MAX_PNG_PIXELS as int, height as int);
        assert(width <= decision::MAX_PNG_PIXELS / height);
        assert(width as int <= quotient);
        assert(quotient * height as int <= decision::MAX_PNG_PIXELS as int) by (nonlinear_arith)
            requires
                height as int > 0int,
                0int <= remainder < height as int,
                decision::MAX_PNG_PIXELS as int == height as int * quotient + remainder,
        ;
        assert(width as int >= 0int && height as int >= 0int && width as int <= quotient
            ==> width as int * height as int <= quotient * height as int) by (nonlinear_arith);
        assert(width as int * height as int <= quotient * height as int);
        assert(width as int * height as int <= decision::MAX_PNG_PIXELS as int);
        assert(height <= decision::MAX_PNG_HEIGHT);
        assert(raw as int == (width as int * 4int + 1int) * height as int ==> raw as int == 4int * (
        width as int * height as int) + height as int) by (nonlinear_arith);
        assert(raw as int == 4int * (width as int * height as int) + height as int);
        assert(raw as int <= 4int * decision::MAX_PNG_PIXELS as int
            + decision::MAX_PNG_HEIGHT as int);
        assert(4int * decision::MAX_PNG_PIXELS as int + decision::MAX_PNG_HEIGHT as int
            <= decision::MAX_PNG_MEMORY_BYTES as int);
        assert(raw <= decision::MAX_PNG_MEMORY_BYTES);
    }
    raw <= decision::MAX_PNG_MEMORY_BYTES
}

/// The encoded-byte sizing function is total and exact for every raw size
/// within the production memory limit (no overflow before allocation).
fn encoded_byte_count_is_exact_for_bounded_raw(raw_bytes: usize) -> (answer: bool)
    requires
        raw_bytes <= decision::MAX_PNG_MEMORY_BYTES,
    ensures
        answer == true,
{
    let encoded = decision::encoded_byte_count(raw_bytes);
    proof {
        assert(encoded.is_some());
        assert(encoded.unwrap() as int == encoded_byte_count_spec(raw_bytes));
    }
    encoded.is_some()
}

fn main() {
}

} // verus!
