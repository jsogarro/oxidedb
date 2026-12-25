//! Infix keywords `in except inter union within div mod`, and `within`, `div`, `mod` themselves.
//! Every expected result is a row of the verification comment on issue #118 or was run in
//! q 4.1 (one fresh process per expression); where O differs from q on purpose the test says so.

use oxidedb::Interpreter;

fn run(src: &str) -> String {
    match Interpreter::new().eval_line(src) {
        Ok(Some(v)) => v.to_string(),
        Ok(None) => String::new(),
        Err(e) => e.to_string(),
    }
}

fn check(rows: &[(&str, &str)]) {
    for (src, want) in rows {
        assert_eq!(run(src), *want, "{src}");
    }
}

/// Shape-exact comparison through `~`, for results (empty vectors) whose display is not what
/// the test is about.
fn matches(rows: &[&str]) {
    for src in rows {
        assert_eq!(run(src), "1b", "{src}");
    }
}

#[test]
fn set_keywords_are_infix() {
    check(&[
        ("2 in 1 2 3", "1b"),
        ("1 4 in 1 2 3", "10b"),
        ("1 2 3 2 except 2", "1 3"),
        ("1 2 3 inter 2 3 4", "2 3"),
        ("1 2 union 2 3", "1 2 3"),
        ("1 2 3 in 2", "010b"),
        // the bracket form still works
        ("in[2;1 2 3]", "1b"),
        ("union[1 2;2 3]", "1 2 3"),
    ]);
}

#[test]
fn infix_keywords_run_right_to_left_without_precedence() {
    check(&[
        ("1 2 3 in 2 3 except 3", "010b"),
        ("1 2 3 inter 2 3 4 union 9", "2 3"),
        // `2 in (1 2 3 in 1 2 3)`: a long needle against a boolean vector
        ("2 in 1 2 3 in 1 2 3", "'type"),
        ("1+7 div 2", "4"),
        ("7 div 2+1", "2"),
        ("10 div 3 mod 2", "10"),
        ("count 1 2 3 in 1 2", "3"),
        ("neg 7 div 2", "-3"),
        ("(til 6) within 2 4", "001110b"),
        ("7 div til 4", "0N 7 3 2"),
    ]);
    matches(&["(1 2 3 except 2 3 union 1)~0#0"]);
}

#[test]
fn infix_keywords_are_reserved_names() {
    for name in ["in", "except", "inter", "union", "within", "div", "mod"] {
        assert_eq!(
            run(&format!("{name}:1")),
            format!("'parse: cannot assign to builtin {name}"),
            "{name}"
        );
    }
}

#[test]
fn a_bare_keyword_is_nyi_until_function_values_exist() {
    // q displays `div`; O has no function values yet
    check(&[
        ("div", "'nyi: div as a value"),
        ("within", "'nyi: within as a value"),
    ]);
}

#[test]
fn within_is_inclusive_at_both_ends() {
    check(&[
        ("5 within 1 10", "1b"),
        ("1 5 11 within 1 10", "110b"),
        ("1 10 within 1 10", "11b"),
        ("0 11 within 1 10", "00b"),
        ("5 within 10 1", "0b"),
        ("1 2 3 within 2 2", "010b"),
        ("(1;5;11) within 1 10", "110b"),
        ("(1 5;11 6) within 1 10", "11b\n01b"),
        ("1b within 0 1", "1b"),
    ]);
}

#[test]
fn within_mixes_numbers_and_orders_symbols_and_characters() {
    check(&[
        ("1.5 within 1 10", "1b"),
        ("5 within 1.5 10", "1b"),
        ("5f within 1 10", "1b"),
        ("5 within 1 10f", "1b"),
        ("`b within `a`c", "1b"),
        (r#""b" within "ac""#, "1b"),
        (r#""z" within "ac""#, "0b"),
        (r#""abz" within "ac""#, "110b"),
        ("`a within `a`a", "1b"),
        // the typed null sorts lowest
        ("0N within 1 10", "0b"),
        ("5 within 0N 10", "1b"),
        ("5 within (1;10)", "1b"),
        ("5 within (1;10 20)", "11b"),
        ("5 within (1 2;3 4)", "00b"),
    ]);
    matches(&["((0#0) within 1 10)~0#1b"]);
}

#[test]
fn within_needs_two_bounds_and_matching_types() {
    check(&[
        ("1 2 within 1 10 20", "'length"),
        ("5 within 1 2 3", "'length"),
        ("1 within 1 10 20 30", "'length"),
        ("5 within ()", "'length"),
        ("5 within 0#0", "'length"),
        ("5 within 1", "'type"),
        ("5 within 1 `a", "'type"),
        ("`a within 1 10", "'type"),
        // deviation named in the issue: O checks the bound count ('length) before the types
        ("`a within 1 2 3", "'length"),
    ]);
}

#[test]
fn within_deviates_from_q_for_a_character_against_numbers() {
    // q 4.1 compares the character's code: `"a" within 1 10` and `1 within "ac"` are `0b`
    check(&[
        (r#""a" within 1 10"#, "'type"),
        (r#"1 within "ac""#, "'type"),
    ]);
}

// Q for Mortals 3e, Ch 4 §4.8.1 "Integer division div and modulus mod".
#[test]
fn div_matches_the_book() {
    check(&[
        ("7 div 2", "3"),
        ("7 div 2.5", "2"),
        ("-7 div 2", "-4"),
        ("-7 div 2.5", "-3"),
        ("3 4 5 div 2", "1 2 2"),
        ("7 div 2 3 4", "3 2 1"),
        ("3 4 5 div 2 3 4", "1 1 1"),
    ]);
}

#[test]
fn mod_matches_the_book() {
    check(&[
        ("7 mod 2", "1"),
        ("7 mod 2.5", "2f"),
        ("-7 mod 2", "1"),
        ("-7 mod 2.5", "0.5"),
        ("3 4 5 mod 2", "1 0 1"),
        ("7 mod 2 3 4", "1 1 3"),
        ("3 4 5 mod 2 3 4", "1 1 1"),
    ]);
}

#[test]
fn a_negative_divisor_follows_q_4_1_not_the_book() {
    // Ch 4 §4.8.1 prints `0N` for `7 div -2` (older q); q 4.1 gives -4, and O follows q 4.1.
    check(&[
        ("7 div -2", "-4"),
        ("7 mod -2", "-1"),
        ("-7 div -2", "3"),
        ("-7 mod -2", "-1"),
    ]);
}

#[test]
fn div_and_mod_floor_and_take_the_sign_of_the_divisor() {
    check(&[
        ("-7 div 2", "-4"),
        ("7 mod 3", "1"),
        ("-7 mod 3", "2"),
        ("div[7;2]", "3"),
        ("mod[7;3]", "1"),
        ("div[7 8;2]", "3 4"),
        ("(1 2;3 4) div 2", "0 1\n1 2"),
        ("(1 2;3 4) mod 2", "1 0\n1 0"),
        ("(7;8f) div 2", "3\n4f"),
        ("7 div 2 div 2", "7"),
        // -0W, the smallest long that is not the null
        ("(-9223372036854775807) div 2", "-4611686018427387904"),
        ("(-9223372036854775807) mod 3", "2"),
    ]);
}

#[test]
fn div_is_a_float_only_for_a_float_dividend_and_mod_for_either() {
    check(&[
        ("7.5 div 2", "3f"),
        ("7f div 2", "3f"),
        ("7 div 2f", "3"),
        ("-7.5 div 2", "-4f"),
        ("0.3 div 0.1", "2f"),
        ("7.5 mod 2", "1.5"),
        ("7f mod 2", "1f"),
        ("7 mod 2f", "1f"),
        ("-7.5 mod 2", "0.5"),
    ]);
}

#[test]
fn a_zero_divisor_or_a_null_gives_the_null_of_the_result_type() {
    check(&[
        ("7 div 0", "0N"),
        ("7 mod 0", "0N"),
        ("7 div 0 1 2", "0N 7 3"),
        ("7 div 0n 2", "0N 3"),
        ("7 div 0n", "0N"),
        ("7 div 0f", "0N"),
        ("0N div 2", "0N"),
        ("0N mod 2", "0N"),
        ("7 mod 0n", "0n"),
        ("7 mod 0f", "0n"),
        ("7f div 0", "0n"),
        ("7f div 0f", "0n"),
        ("7.5 div 0n", "0n"),
        ("0n div 2", "0n"),
        ("7.5 mod 0", "0n"),
    ]);
}

/// A divisor of infinity leaves only the infinity itself when the dividend has the opposite
/// sign, and otherwise a null. Verified in q 4.1.
#[test]
fn mod_by_an_infinity_gives_the_divisor_or_a_null() {
    check(&[
        ("5 mod 0w", "0n"),
        ("7.5 mod 0w", "0n"),
        ("-5 mod 0w", "0w"),
        ("5 mod -0w", "-0w"),
        ("-5 mod -0w", "0n"),
        ("0 mod 0w", "0n"),
        ("0 mod -0w", "0n"),
        ("-7.5 mod -0w", "0n"),
        ("5 6 -1 mod 0w", "0n 0n 0w"),
    ]);
}

#[test]
fn a_quotient_beyond_the_long_range_is_overflow() {
    // q 4.1 returns `0n` for a float dividend whose quotient is out of long range;
    // O reports 'overflow, like the arithmetic verbs.
    check(&[
        ("1e30 div 7", "'overflow"),
        ("1e30 mod 7", "'overflow"),
        ("1e300 mod 3", "'overflow"),
        ("0w mod 2", "'overflow"),
    ]);
}

#[test]
fn div_and_mod_with_float_divisor_follow_q_4_1() {
    // Long/bool dividend with float divisor rounds the divisor as `long$` before long floor div,
    // and `x mod y` is `x - y * (x div y)` in IEEE float arithmetic when either side is a float.
    check(&[
        ("1 div 1e-30", "0N"),
        ("1 mod 1e-30", "0n"),
        ("1 div 0.5", "1"),
        ("1 div 0.1", "0N"),
        ("0 div 0.4", "0N"),
        ("5 div 0.6", "5"),
        ("3 div -2.5", "-1"),
        ("7 div -0w", "-1"),
        ("-7 div 0w", "-1"),
        ("7 div 0w", "0"),
        ("1 div 1.5", "0"),
        ("1 div 2.5", "0"),
        ("3 div 2.5", "1"),
        ("1f div 0.1", "10f"),
        ("2f div 0w", "0f"),
        ("2 mod 0.5", "1f"),
        ("1 mod 0.5", "0.5"),
        ("1 mod 0.25", "0n"),
        ("1 mod 0.1", "0n"),
        ("3 mod 0.1", "0n"),
        ("1 mod 0.2", "0n"),
        ("10 mod 2.5", "2.5"),
        ("7 mod 3.5", "3.5"),
        ("3 mod 0.75", "0.75"),
        ("1 2 3 mod 0.5", "0.5 1 1.5"),
        ("101b mod 0.5", "0.5 0 0.5"),
        ("1f mod 0.1", "0f"),
        ("3f mod 0.1", "0f"),
        ("1e15 mod 0.1", "0f"),
        ("-2f mod 0w", "0n"),
        ("2f mod 0w", "0n"),
        ("2 mod 0w", "0n"),
        ("-2 mod 0w", "0w"),
        ("7 mod -2.5", "-0.5"),
        ("4 mod 2f", "0f"),
        ("1 mod 1f", "0f"),
        ("0.3 mod 0.1", "0.1"),
        ("0.7 mod 0.1", "0.1"),
        ("0.6 mod 0.2", "0.2"),
        ("5.5 mod 2", "1.5"),
        ("-1f mod 0.3", "0.2"),
        ("1f mod 0.3", "0.1"),
        ("2f mod 0.5", "0f"),
        ("3.5 mod 0", "0n"),
        ("0n mod 2", "0n"),
        ("2 mod 0n", "0n"),
        // q 4.1 gives `1i`; O has no int type
        ("1b div 0.5", "1"),
    ]);
}

#[test]
fn div_and_mod_check_length_before_type() {
    check(&[
        ("1 2 div 1 2 3", "'length"),
        ("1 2 mod 1 2 3", "'length"),
        ("`a div 2", "'type"),
    ]);
}

#[test]
fn div_and_mod_treat_a_boolean_as_a_long() {
    // q 4.1 answers an int (`1b div 2` is `0i`); O has no int, so the result is a long.
    check(&[("1b div 2", "0"), ("7 div 1b", "7"), ("1b mod 2", "1")]);
}

#[test]
fn div_and_mod_reject_a_character_where_q_uses_its_code() {
    // q 4.1: `"a" div 2` is `48i`; O keeps characters out of arithmetic, as `+` does.
    check(&[(r#""a" div 2"#, "'type"), (r#""a" mod 2"#, "'type")]);
}

#[test]
fn an_infix_use_reads_back_through_an_assignment() {
    check(&[
        ("z:7 div 2;z", "3"),
        ("z:1 2 3 in 1 2", ""),
        ("z:1 2 3 in 1 2;z", "110b"),
    ]);
}

#[test]
fn keyword_followed_by_bracket_is_a_bracket_call_not_infix() {
    check(&[
        ("count in[1 2;2 3]", "2"),
        ("count in [1 2;2 3]", "2"),
        ("sum div[4 6;2]", "5"),
        ("neg mod[7;3]", "-1"),
        ("count union[1 2;2 3]", "3"),
        ("count within[2;1 5]", "1"),
        ("1 2 in[1 2;2 3]", "1 2"),
        ("2 mod[7;3]", "'type"),
        // unchanged forms
        ("1 in 1 2", "1b"),
        ("in[1 2;2 3]", "01b"),
        ("1 2 3 in 2 3 except 3", "010b"),
    ]);
}
