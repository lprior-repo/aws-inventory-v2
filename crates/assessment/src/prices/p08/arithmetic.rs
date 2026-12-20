#[cfg(inventory_verus)]
use super::ConversionError;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn gcd_spec(left: int, right: int) -> int
        recommends left >= 0 && right >= 0,
        decreases right
    {
        if right > 0 {
            proof {
                vstd::arithmetic::div_mod::lemma_mod_bound(left, right);
                assert(0 <= left % right < right);
            }
            gcd_spec(right, left % right)
        } else {
            left
        }
    }

    pub proof fn gcd_step(left: int, right: int)
        requires left >= 0 && right > 0,
        ensures gcd_spec(left, right) == gcd_spec(right, left % right),
    {
        vstd::arithmetic::div_mod::lemma_mod_bound(left, right);
        reveal_with_fuel(gcd_spec, 1);
    }

    pub open spec fn gcd_bezout_coefficients(left: int, right: int) -> (int, int)
        recommends left >= 0 && right >= 0,
        decreases right
    {
        if right > 0 {
            let (a, b) = gcd_bezout_coefficients(right, left % right);
            (b, a - (left / right) * b)
        } else {
            (1, 0)
        }
    }

    pub proof fn gcd_bezout(left: int, right: int)
        requires left >= 0, right >= 0,
        ensures gcd_spec(left, right)
            == gcd_bezout_coefficients(left, right).0 * left
                + gcd_bezout_coefficients(left, right).1 * right,
        decreases right,
    {
        if right > 0 {
            vstd::arithmetic::div_mod::lemma_mod_bound(left, right);
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(left, right);
            let remainder = left % right;
            gcd_bezout(right, remainder);
            gcd_step(left, right);
            let (a, b) = gcd_bezout_coefficients(right, remainder);
            reveal_with_fuel(gcd_bezout_coefficients, 1);
            assert(gcd_bezout_coefficients(left, right) == (b, a - (left / right) * b));
            assert(gcd_spec(left, right) == a * right + b * remainder);
            assert(a * right + b * remainder
                == b * left + (a - (left / right) * b) * right) by (nonlinear_arith)
                requires left == right * (left / right) + remainder;
        } else {
            reveal_with_fuel(gcd_spec, 1);
            reveal_with_fuel(gcd_bezout_coefficients, 1);
            assert(gcd_spec(left, right) == left);
            assert(gcd_bezout_coefficients(left, right) == (1int, 0int));
        }
    }

    pub proof fn gcd_positive(left: int, right: int)
        requires left >= 0 && right > 0,
        ensures gcd_spec(left, right) > 0,
        decreases right,
    {
        if left % right == 0 {
            reveal_with_fuel(gcd_spec, 2);
            assert(gcd_spec(left, right) == right);
            assert(right > 0);
        } else {
            vstd::arithmetic::div_mod::lemma_mod_bound(left, right);
            let remainder = left % right;
            assert(remainder > 0);
            gcd_positive(right, remainder);
            assert(gcd_spec(right, remainder) > 0);
            gcd_step(left, right);
            assert(gcd_spec(left, right) == gcd_spec(right, remainder));
            assert(gcd_spec(left, right) > 0);
        }
    }

    pub proof fn gcd_maximal(left: int, right: int, other: int)
        requires left >= 0, right > 0, other > 0,
            left % other == 0, right % other == 0,
        ensures gcd_spec(left, right) >= other,
    {
        gcd_positive(left, right);
        gcd_bezout(left, right);
        let (left_coefficient, right_coefficient) = gcd_bezout_coefficients(left, right);
        let left_quotient = left / other;
        let right_quotient = right / other;
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(left, other);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(right, other);
        vstd::arithmetic::div_mod::lemma_div_pos_is_pos(left, other);
        vstd::arithmetic::div_mod::lemma_div_pos_is_pos(right, other);
        assert(left_quotient == left / other);
        assert(right_quotient == right / other);
        assert(left == other * (left / other)) by (nonlinear_arith)
            requires left == other * (left / other) + left % other,
                left % other == 0;
        assert(right == other * (right / other)) by (nonlinear_arith)
            requires right == other * (right / other) + right % other,
                right % other == 0;
        assert(left == other * left_quotient);
        assert(right == other * right_quotient);
        assert(gcd_spec(left, right)
            == other * (left_coefficient * left_quotient + right_coefficient * right_quotient))
            by (nonlinear_arith)
            requires gcd_spec(left, right)
                    == left_coefficient * left + right_coefficient * right,
                left == other * left_quotient,
                right == other * right_quotient;
        vstd::arithmetic::div_mod::lemma_mod_multiples_vanish(
            left_coefficient * left_quotient + right_coefficient * right_quotient, 0, other,
        );
        assert(gcd_spec(left, right) % other == 0);
        let quotient = gcd_spec(left, right) / other;
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(gcd_spec(left, right), other);
        assert(gcd_spec(left, right) == other * quotient) by (nonlinear_arith)
            requires gcd_spec(left, right) == other * quotient + gcd_spec(left, right) % other,
                gcd_spec(left, right) % other == 0;
        assert(quotient > 0) by (nonlinear_arith)
            requires gcd_spec(left, right) > 0, other > 0,
                gcd_spec(left, right) == other * quotient;
        assert(gcd_spec(left, right) >= other) by (nonlinear_arith)
            requires gcd_spec(left, right) == other * quotient,
                quotient > 0, other > 0;
    }

    pub proof fn gcd_is_divisor(value: int, divisor: int)
        requires value >= 0, divisor > 0, value % divisor == 0,
        ensures gcd_spec(value, divisor) == divisor,
    {
        vstd::arithmetic::div_mod::lemma_mod_bound(value, divisor);
        reveal_with_fuel(gcd_spec, 2);
        assert(value % divisor == 0);
        assert(gcd_spec(value, divisor) == gcd_spec(divisor, 0));
        reveal_with_fuel(gcd_spec, 1);
        assert(gcd_spec(divisor, 0) == divisor);
    }

    pub proof fn gcd_one_divides_product(left: int, right: int, product_factor: int)
        requires
            left >= 0, right > 0, product_factor >= 0,
            gcd_spec(left, right) == 1,
            (left * product_factor) % right == 0,
        ensures product_factor % right == 0,
    {
        let (x, y) = gcd_bezout_coefficients(left, right);
        gcd_bezout(left, right);
        assert(gcd_spec(left, right) == x * left + y * right);
        assert(1 == x * left + y * right) by (nonlinear_arith)
            requires gcd_spec(left, right) == 1,
                gcd_spec(left, right) == x * left + y * right;
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(
            left * product_factor, right,
        );
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(product_factor, right);
        assert(left * product_factor
            == right * ((left * product_factor) / right)) by (nonlinear_arith)
            requires left * product_factor
                    == right * ((left * product_factor) / right)
                        + (left * product_factor) % right,
                (left * product_factor) % right == 0;
        assert(product_factor
            == right * (x * ((left * product_factor) / right) + y * product_factor))
            by (nonlinear_arith)
            requires 1 == x * left + y * right,
                left * product_factor
                    == right * ((left * product_factor) / right);
        vstd::arithmetic::div_mod::lemma_mod_multiples_vanish(
            x * ((left * product_factor) / right) + y * product_factor,
            0,
            right,
        );
        assert(product_factor % right == 0);
    }

    pub proof fn gcd_product_coprime(left: int, right: int, factor: int)
        requires left > 0, right > 0, factor > 0,
            gcd_spec(left, right) == 1,
            gcd_spec(factor, right) == 1,
        ensures gcd_spec(left * factor, right) == 1,
    {
        let common = gcd_spec(left * factor, right);
        gcd_positive(left * factor, right);
        gcd_divides_inputs(left * factor, right);
        gcd_coprime_subdivisor(left, right, common);
        gcd_coprime_subdivisor(factor, right, common);
        assert(gcd_spec(left, common) == 1);
        assert((left * factor) % common == 0);
        gcd_one_divides_product(left, common, factor);
        assert(factor % common == 0);
        gcd_is_divisor(factor, common);
        assert(gcd_spec(factor, common) == common);
        assert(gcd_spec(factor, common) == 1);
        assert(common == 1);
    }

    pub proof fn cancel_common_divisibility(common: int, value: int, divisor: int)
        requires common > 0, value >= 0, divisor > 0,
            (common * value) % (common * divisor) == 0,
        ensures value % divisor == 0,
    {
        assert(common * divisor > 0) by (nonlinear_arith)
            requires common > 0, divisor > 0;
        assert(common * divisor != 0) by (nonlinear_arith)
            requires common > 0, divisor > 0;
        let quotient = (common * value) / (common * divisor);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(
            common * value, common * divisor,
        );
        assert(common * value
            == common * divisor * quotient + (common * value) % (common * divisor));
        assert(common * value == common * divisor * quotient)
            by (nonlinear_arith)
            requires common * value
                    == common * divisor * quotient
                        + (common * value) % (common * divisor),
                (common * value) % (common * divisor) == 0;
        assert(value == divisor * quotient)
            by (nonlinear_arith)
            requires common > 0,
                common * value == common * divisor * quotient;
        vstd::arithmetic::div_mod::lemma_mod_multiples_vanish(quotient, 0, divisor);
        assert(value % divisor == 0);
    }

    pub proof fn gcd_coprime_subdivisor(left: int, whole: int, part: int)
        requires
            left > 0, whole > 0, part > 0,
            whole % part == 0,
            gcd_spec(left, whole) == 1,
        ensures gcd_spec(left, part) == 1,
    {
        let common = gcd_spec(left, part);
        gcd_positive(left, part);
        gcd_divides_inputs(left, part);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(whole, part);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(part, common);
        let whole_quotient = whole / part;
        let part_quotient = part / common;
        vstd::arithmetic::div_mod::lemma_div_pos_is_pos(whole, part);
        vstd::arithmetic::div_mod::lemma_div_pos_is_pos(part, common);
        assert(whole_quotient == whole / part);
        assert(part_quotient == part / common);
        assert(whole_quotient >= 0);
        assert(part_quotient >= 0);
        assert(whole == part * whole_quotient) by (nonlinear_arith)
            requires whole == part * (whole / part) + whole % part,
                whole % part == 0, whole_quotient == whole / part;
        assert(part == common * part_quotient) by (nonlinear_arith)
            requires part == common * (part / common) + part % common,
                part % common == 0, part_quotient == part / common;
        assert(whole == common * (part_quotient * whole_quotient)) by (nonlinear_arith)
            requires whole == part * whole_quotient,
                part == common * part_quotient;
        vstd::arithmetic::div_mod::lemma_mod_multiples_vanish(
            part_quotient * whole_quotient, 0, common,
        );
        vstd::arithmetic::div_mod::lemma_mod_self_0(common);
        assert(whole == common * (part_quotient * whole_quotient));
        assert(whole % common == 0);
        gcd_maximal(left, whole, common);
        assert(1 >= common) by (nonlinear_arith)
            requires gcd_spec(left, whole) == 1,
                gcd_spec(left, whole) >= common;
        assert(common == 1) by (nonlinear_arith)
            requires common > 0, common <= 1;
    }

    pub proof fn gcd_reduced_is_one(left: int, right: int)
        requires left > 0, right > 0,
        ensures gcd_spec(left / gcd_spec(left, right), right / gcd_spec(left, right)) == 1,
    {
        let common = gcd_spec(left, right);
        gcd_positive(left, right);
        gcd_divides_inputs(left, right);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(left, common);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(right, common);
        assert(left % common == 0);
        assert(right % common == 0);
        assert(left == common * (left / common)) by (nonlinear_arith)
            requires left == common * (left / common) + left % common,
                left % common == 0;
        assert(right == common * (right / common)) by (nonlinear_arith)
            requires right == common * (right / common) + right % common,
                right % common == 0;
        let reduced_left = left / common;
        let reduced_right = right / common;
        assert(reduced_left > 0) by (nonlinear_arith)
            requires left > 0, common > 0, left == common * reduced_left;
        assert(reduced_right > 0) by (nonlinear_arith)
            requires right > 0, common > 0, right == common * reduced_right;
        let residual = gcd_spec(reduced_left, reduced_right);
        gcd_positive(reduced_left, reduced_right);
        gcd_divides_inputs(reduced_left, reduced_right);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(reduced_left, residual);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(reduced_right, residual);
        assert(reduced_left % residual == 0);
        assert(reduced_right % residual == 0);
        let left_quotient = reduced_left / residual;
        let right_quotient = reduced_right / residual;
        assert(reduced_left == residual * left_quotient + 0) by (nonlinear_arith)
            requires reduced_left == residual * (reduced_left / residual)
                    + reduced_left % residual,
                reduced_left % residual == 0,
                left_quotient == reduced_left / residual;
        assert(reduced_right == residual * right_quotient + 0) by (nonlinear_arith)
            requires reduced_right == residual * (reduced_right / residual)
                    + reduced_right % residual,
                reduced_right % residual == 0,
                right_quotient == reduced_right / residual;
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(
            reduced_left, residual, left_quotient, 0,
        );
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(
            reduced_right, residual, right_quotient, 0,
        );
        assert(reduced_left == residual * left_quotient);
        assert(reduced_right == residual * right_quotient);
        assert(common * residual > 0) by (nonlinear_arith)
            requires common > 0, residual > 0;
        assert(common == gcd_spec(left, right));
        assert(left == (common * residual) * left_quotient) by (nonlinear_arith)
            requires left == common * reduced_left,
                reduced_left == residual * left_quotient;
        assert(right == (common * residual) * right_quotient) by (nonlinear_arith)
            requires right == common * reduced_right,
                reduced_right == residual * right_quotient;
        vstd::arithmetic::div_mod::lemma_mod_multiples_vanish(left_quotient, 0, common * residual);
        vstd::arithmetic::div_mod::lemma_mod_multiples_vanish(right_quotient, 0, common * residual);
        assert(left % (common * residual) == 0);
        assert(right % (common * residual) == 0);
        gcd_maximal(left, right, common * residual);
        assert(common == gcd_spec(left, right));
        assert(common >= common * residual) by (nonlinear_arith)
            requires common == gcd_spec(left, right),
                gcd_spec(left, right) >= common * residual;
        assert(residual <= 1) by (nonlinear_arith)
            requires common > 0, common >= common * residual;
        assert(residual == 1) by (nonlinear_arith)
            requires residual > 0, residual <= 1;
    }

    pub proof fn gcd_divides_inputs(left: int, right: int)
        requires left >= 0 && right > 0,
        ensures
            left % gcd_spec(left, right) == 0,
            right % gcd_spec(left, right) == 0,
        decreases right,
    {
        vstd::arithmetic::div_mod::lemma_mod_bound(left, right);
        gcd_positive(left, right);
        let divisor = gcd_spec(left, right);
        let remainder = left % right;
        if remainder == 0 {
            reveal_with_fuel(gcd_spec, 2);
            assert(gcd_spec(left, right) == right);
            assert(divisor == right);
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(left, right);
            vstd::arithmetic::div_mod::lemma_mod_self_0(right);
            assert(left == right * (left / right)) by (nonlinear_arith)
                requires left == right * (left / right) + left % right,
                    left % right == 0;
            vstd::arithmetic::div_mod::lemma_mod_multiples_vanish(left / right, 0, right);
            assert(left % divisor == 0);
            assert(right % divisor == 0);
        } else {
            gcd_divides_inputs(right, remainder);
            gcd_step(left, right);
            assert(divisor == gcd_spec(right, remainder));
            assert(right % divisor == 0);
            assert(remainder % divisor == 0);
            let quotient = left / right;
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(left, right);
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(right, divisor);
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(remainder, divisor);
            assert(left == quotient * right + remainder) by (nonlinear_arith)
                requires quotient == left / right, remainder == left % right,
                    left == right * (left / right) + left % right;
            let right_quotient = right / divisor;
            let remainder_quotient = remainder / divisor;
            assert(left == divisor * (quotient * right_quotient + remainder_quotient))
                by (nonlinear_arith)
                requires right % divisor == 0, remainder % divisor == 0,
                    right == divisor * (right / divisor),
                    remainder == divisor * (remainder / divisor),
                    right_quotient == right / divisor,
                    remainder_quotient == remainder / divisor,
                    left == quotient * right + remainder;
            vstd::arithmetic::div_mod::lemma_mod_multiples_vanish(
                quotient * right_quotient + remainder_quotient, 0, divisor,
            );
            assert(left % divisor == 0);
        }
    }

    pub proof fn denominator_one_from_coprime_product(product: int, divisor: int)
        requires product >= 0, divisor > 0,
            gcd_spec(product, divisor) == 1,
            product % divisor == 0,
        ensures divisor == 1,
    {
        vstd::arithmetic::div_mod::lemma_mod_self_0(divisor);
        gcd_maximal(product, divisor, divisor);
        assert(1 >= divisor) by (nonlinear_arith)
            requires gcd_spec(product, divisor) == 1,
                gcd_spec(product, divisor) >= divisor;
        assert(divisor == 1) by (nonlinear_arith)
            requires divisor > 0, divisor <= 1;
    }

    pub proof fn exact_quotient_from_reduced_product(
        reduced_product: int, initial_divisor: int, original_product: int, remaining_divisor: int,
    )
        requires
            reduced_product >= 0, initial_divisor > 0,
            original_product >= 0, remaining_divisor > 0,
            reduced_product * initial_divisor == original_product * remaining_divisor,
            gcd_spec(reduced_product, remaining_divisor) == 1,
        ensures
            original_product % initial_divisor == 0 <==> remaining_divisor == 1,
            remaining_divisor == 1
                ==> original_product / initial_divisor == reduced_product,
    {
        if remaining_divisor == 1 {
            assert(original_product == reduced_product * initial_divisor)
                by (nonlinear_arith)
                requires reduced_product * initial_divisor
                        == original_product * remaining_divisor,
                    remaining_divisor == 1;
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(
                original_product, initial_divisor, reduced_product, 0,
            );
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(
                original_product, initial_divisor,
            );
            assert(original_product % initial_divisor == 0);
            assert(original_product / initial_divisor == reduced_product)
                by (nonlinear_arith)
                requires original_product
                        == initial_divisor * (original_product / initial_divisor)
                            + original_product % initial_divisor,
                    original_product % initial_divisor == 0,
                    original_product == initial_divisor * reduced_product,
                    initial_divisor > 0;
        } else if original_product % initial_divisor == 0 {
            let quotient = original_product / initial_divisor;
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(original_product, initial_divisor);
            assert(original_product == initial_divisor * quotient)
                by (nonlinear_arith)
                requires original_product
                        == initial_divisor * (original_product / initial_divisor)
                            + original_product % initial_divisor,
                    original_product % initial_divisor == 0,
                    quotient == original_product / initial_divisor;
            assert(reduced_product == quotient * remaining_divisor)
                by (nonlinear_arith)
                requires reduced_product * initial_divisor
                        == original_product * remaining_divisor,
                    original_product == initial_divisor * quotient,
                    initial_divisor > 0;
            vstd::arithmetic::div_mod::lemma_mod_multiples_vanish(quotient, 0, remaining_divisor);
            assert(reduced_product % remaining_divisor == 0);
            denominator_one_from_coprime_product(reduced_product, remaining_divisor);
            assert(remaining_divisor == 1);
        }
    }

    pub proof fn divides_transitively(whole: int, middle: int, part: int)
        requires whole > 0, middle > 0, part > 0,
            whole % middle == 0, middle % part == 0,
        ensures whole % part == 0,
    {
        let whole_quotient = whole / middle;
        let middle_quotient = middle / part;
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(whole, middle);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(middle, part);
        assert(whole == middle * whole_quotient) by (nonlinear_arith)
            requires whole == middle * (whole / middle) + whole % middle,
                whole % middle == 0, whole_quotient == whole / middle;
        assert(middle == part * middle_quotient) by (nonlinear_arith)
            requires middle == part * (middle / part) + middle % part,
                middle % part == 0, middle_quotient == middle / part;
        assert(whole == part * (middle_quotient * whole_quotient)) by (nonlinear_arith)
            requires whole == middle * whole_quotient,
                middle == part * middle_quotient;
        vstd::arithmetic::div_mod::lemma_mod_multiples_vanish(
            middle_quotient * whole_quotient, 0, part,
        );
        assert(whole % part == 0);
    }

    pub proof fn gcd_three_product_coprime(left: int, middle: int, right: int, divisor: int)
        requires left > 0, middle > 0, right > 0, divisor > 0,
            gcd_spec(left, divisor) == 1,
            gcd_spec(middle, divisor) == 1,
            gcd_spec(right, divisor) == 1,
        ensures gcd_spec(left * middle * right, divisor) == 1,
    {
        gcd_product_coprime(left, divisor, middle);
        assert(left * middle > 0) by (nonlinear_arith)
            requires left > 0, middle > 0;
        gcd_product_coprime(left * middle, divisor, right);
    }

    pub proof fn reduced_capacity_product(
        capacity: int, duration: int, numerator: int,
        initial_divisor: int, first_divisor: int, second_divisor: int, divisor: int,
        capacity_factor: int, duration_factor: int, numerator_factor: int,
    )
        requires
            capacity > 0, duration > 0, numerator > 0,
            initial_divisor > 0, first_divisor > 0, second_divisor > 0, divisor > 0,
            initial_divisor % first_divisor == 0,
            first_divisor % second_divisor == 0,
            second_divisor % divisor == 0,
            capacity_factor > 0, duration_factor > 0, numerator_factor > 0,
            capacity_factor * initial_divisor == capacity * first_divisor,
            duration_factor * first_divisor == duration * second_divisor,
            numerator_factor * second_divisor == numerator * divisor,
            gcd_spec(capacity_factor, first_divisor) == 1,
            gcd_spec(duration_factor, second_divisor) == 1,
            gcd_spec(numerator_factor, divisor) == 1,
        ensures
            capacity_factor * duration_factor * numerator_factor * initial_divisor
                == capacity * duration * numerator * divisor,
            gcd_spec(capacity_factor * duration_factor * numerator_factor, divisor) == 1,
    {
        let scaled_capacity = capacity_factor * initial_divisor * duration_factor * numerator_factor;
        let after_capacity = capacity * first_divisor * duration_factor * numerator_factor;
        let after_duration = capacity * duration * second_divisor * numerator_factor;
        let target_product = capacity * duration * numerator * divisor;
        assert(capacity_factor * initial_divisor == capacity * first_divisor);
        assert(duration_factor * first_divisor == duration * second_divisor);
        assert(numerator_factor * second_divisor == numerator * divisor);
        assert(scaled_capacity == after_capacity) by (nonlinear_arith)
            requires capacity_factor * initial_divisor == capacity * first_divisor,
                scaled_capacity == capacity_factor * initial_divisor * duration_factor * numerator_factor,
                after_capacity == capacity * first_divisor * duration_factor * numerator_factor;
        assert(after_capacity == after_duration) by (nonlinear_arith)
            requires duration_factor * first_divisor == duration * second_divisor,
                after_capacity == capacity * first_divisor * duration_factor * numerator_factor,
                after_duration == capacity * duration * second_divisor * numerator_factor;
        assert(after_duration == target_product) by (nonlinear_arith)
            requires numerator_factor * second_divisor == numerator * divisor,
                after_duration == capacity * duration * second_divisor * numerator_factor,
                target_product == capacity * duration * numerator * divisor;
        assert(scaled_capacity == target_product) by (nonlinear_arith)
            requires scaled_capacity == after_capacity,
                after_capacity == after_duration,
                after_duration == target_product;
        assert(capacity_factor * duration_factor * numerator_factor * initial_divisor
            == scaled_capacity) by (nonlinear_arith)
            requires scaled_capacity
                == capacity_factor * initial_divisor * duration_factor * numerator_factor;
        divides_transitively(initial_divisor, first_divisor, second_divisor);
        divides_transitively(first_divisor, second_divisor, divisor);
        divides_transitively(initial_divisor, first_divisor, divisor);
        gcd_coprime_subdivisor(capacity_factor, first_divisor, divisor);
        gcd_coprime_subdivisor(duration_factor, second_divisor, divisor);
        gcd_three_product_coprime(
            capacity_factor, duration_factor, numerator_factor, divisor,
        );
    }

    pub proof fn inexact_capacity_quantity(
        capacity: int, duration: int, numerator: int, denominator: int,
        initial_divisor: int, remaining_divisor: int, reduced_product: int,
    )
        requires
            capacity > 0, duration > 0, numerator > 0, denominator > 0,
            initial_divisor == 3600 * denominator,
            remaining_divisor > 1,
            reduced_product >= 0,
            reduced_product * initial_divisor
                == capacity * duration * numerator * remaining_divisor,
            gcd_spec(reduced_product, remaining_divisor) == 1,
        ensures capacity_quantity_model(capacity, duration, numerator, denominator)
            == Err::<i128, ConversionError>(ConversionError::Inexact),
    {
        exact_quotient_from_reduced_product(
            reduced_product, initial_divisor, capacity * duration * numerator, remaining_divisor,
        );
        assert(capacity * duration * numerator % initial_divisor != 0) by (nonlinear_arith)
            requires capacity * duration * numerator % initial_divisor == 0
                    <==> remaining_divisor == 1,
                remaining_divisor > 1;
        reveal_with_fuel(capacity_quantity_model, 1);
    }

    pub proof fn exact_capacity_quantity(
        capacity: int, duration: int, numerator: int, denominator: int,
        initial_divisor: int, reduced_product: int, quantity: int,
    )
        requires
            capacity > 0, duration > 0, numerator > 0, denominator > 0,
            initial_divisor == 3600 * denominator,
            reduced_product * initial_divisor == capacity * duration * numerator,
            quantity == reduced_product,
            0 <= quantity <= i128::MAX as int,
        ensures capacity_quantity_model(capacity, duration, numerator, denominator)
            == Ok::<i128, ConversionError>(quantity as i128),
    {
        vstd::arithmetic::div_mod::lemma_mod_self_0(1);
        gcd_is_divisor(reduced_product, 1);
        exact_quotient_from_reduced_product(
            reduced_product, initial_divisor, capacity * duration * numerator, 1,
        );
        reveal_with_fuel(capacity_quantity_model, 1);
    }

    pub proof fn overflow_capacity_quantity(
        capacity: int, duration: int, numerator: int, denominator: int,
        initial_divisor: int, reduced_product: int,
    )
        requires
            capacity > 0, duration > 0, numerator > 0, denominator > 0,
            initial_divisor == 3600 * denominator,
            reduced_product * initial_divisor == capacity * duration * numerator,
            reduced_product > i128::MAX as int,
        ensures capacity_quantity_model(capacity, duration, numerator, denominator)
            == Err::<i128, ConversionError>(ConversionError::Overflow),
    {
        vstd::arithmetic::div_mod::lemma_mod_self_0(1);
        gcd_is_divisor(reduced_product, 1);
        exact_quotient_from_reduced_product(
            reduced_product, initial_divisor, capacity * duration * numerator, 1,
        );
        reveal_with_fuel(capacity_quantity_model, 1);
    }

    pub open spec fn capacity_quantity_model(
        capacity: int, duration: int, numerator: int, denominator: int,
    ) -> Result<i128, ConversionError> {
        if capacity < 0 {
            Err(ConversionError::NegativeCapacity)
        } else if duration <= 0 {
            Err(ConversionError::InvalidDuration)
        } else if numerator <= 0 || denominator <= 0 {
            Err(ConversionError::InvalidFactor)
        } else if capacity == 0 {
            Ok(0)
        } else {
            let divisor = 3600int * denominator;
            let product = capacity * duration * numerator;
            if product % divisor != 0 {
                Err(ConversionError::Inexact)
            } else if product / divisor > i128::MAX as int {
                Err(ConversionError::Overflow)
            } else {
                Ok((product / divisor) as i128)
            }
        }
    }
}
