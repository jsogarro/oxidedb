//! Depth indexing `l[i;j]` and `@` as dyadic index on data (`v@i`, `@[v;i]`).
//! Every pinned result was run in q 4.1 (issue #114 and its verification comment), except
//! where a test names a deliberate deviation.
use oxidedb::{Interpreter, QError};

fn session(lines: &[&str]) -> Result<String, QError> {
    let mut i = Interpreter::new();
    let mut last = None;
    for l in lines {
        last = i.eval_line(l)?;
    }
    Ok(last.expect("a value").to_string())
}

fn show(lines: &[&str]) -> String {
    session(lines).unwrap_or_else(|e| panic!("{lines:?}: {e}"))
}

fn err(lines: &[&str]) -> QError {
    session(lines).expect_err(&format!("{lines:?}"))
}

/// Runs on a 64 MB thread so a recursion regression fails the test, not the harness.
fn big(lines: Vec<&'static str>) -> Result<String, QError> {
    std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(move || session(&lines).map(|s| s.chars().take(40).collect()))
        .unwrap()
        .join()
        .expect("thread panicked")
}

#[test]
fn at_is_dyadic_index_on_data() {
    assert_eq!(show(&["1 2 3@0"]), "1");
    assert_eq!(show(&["@[1 2 3;0]"]), "1");
    assert_eq!(show(&["1 2 3@0 2"]), "1 3");
    assert_eq!(show(&["@[1 2 3;0 2]"]), "1 3");
    assert_eq!(show(&["(1 2;3 4)@1 0"]), "3 4\n1 2");
    assert_eq!(show(&["@[(1 2;3 4);1]"]), "3 4");
    assert_eq!(show(&["(1;2 3)@1"]), "2 3");
    assert_eq!(show(&["\"abc\"@1"]), "\"b\"");
    assert_eq!(show(&["1 2 3@1b"]), "2");
}

#[test]
fn bracket_at_and_dollar_after_noun_or_keyword_start_a_noun() {
    assert_eq!(show(&["count @[1 2 3;0 2]"]), "2");
    assert_eq!(show(&["neg @[1 2 3;0]"]), "-1");
    assert_eq!(show(&["10 20 30 @[2 1 0;0]"]), "30");
    assert_eq!(err(&["count $[1;2;3]"]), QError::Nyi("$".into()));
    // infix and unary forms stay intact
    assert_eq!(show(&["1 2 3@0 2"]), "1 3");
    assert_eq!(show(&["`long$1b"]), "1");
    assert_eq!(show(&["-@[1 2 3;0]"]), "-1");
}

#[test]
fn at_takes_its_whole_right_side_and_nulls_out_of_range() {
    assert_eq!(show(&["1 2 3@0+1"]), "2");
    assert_eq!(show(&["1 2 3@1 2 3"]), "2 3 0N");
    assert_eq!(show(&["1 2 3@-1"]), "0N");
}

#[test]
fn at_on_an_atom_or_with_a_bad_index_is_type() {
    assert_eq!(err(&["1@0"]), QError::Type);
    assert_eq!(err(&["1 2 3@1.0"]), QError::Type);
    assert_eq!(err(&["1 2 3@`a"]), QError::Type);
}

#[test]
fn depth_indexing_on_general_lists() {
    assert_eq!(show(&["(1 2;3 4)[1;0]"]), "3");
    assert_eq!(show(&["(1 2;3 4)[0 1;0]"]), "1 3");
    assert_eq!(show(&["(1 2;3 4)[0 1;1b]"]), "2 4");
    assert_eq!(show(&["(1 2;3 4)[0 1;0 1]"]), "1 2\n3 4");
    assert_eq!(show(&["(1 2;3 4 5)[1;1 2]"]), "4 5");
    assert_eq!(show(&["(1 2;3 4)[0 1 0;0]"]), "1 3 1");
    assert_eq!(show(&["(1;2 3;4 5 6)[1 2;2]"]), "0N 6");
    assert_eq!(show(&["(1 2;3 4)[1b;0]"]), "3");
}

#[test]
fn depth_indexing_out_of_range_is_a_typed_null() {
    assert_eq!(show(&["(1 2;3 4)[5;0]"]), "0N");
    assert_eq!(show(&["(1 2;3 4)[5;5]"]), "0N");
    assert_eq!(show(&["(1 2;3 4)[-1;0]"]), "0N");
    assert_eq!(show(&["(1 2;3 4)[0;-1]"]), "0N");
    assert_eq!(show(&["(1 2;3 4)[0 1;5]"]), "0N 0N");
    assert_eq!(show(&["(1 2;3 4)[0;1 2 3]"]), "2 0N 0N");
}

#[test]
fn too_many_indexes_at_depth_is_type() {
    assert_eq!(err(&["1 2 3[0;0]"]), QError::Type);
    assert_eq!(err(&["(1 2;3 4)[0;0;0]"]), QError::Type);
    assert_eq!(err(&["(1 2;3 4)[0 1;0;0]"]), QError::Type);
    assert_eq!(err(&["(1;2 3)[0;0]"]), QError::Type);
    assert_eq!(err(&["(1 2;3 4)[0;1.0]"]), QError::Type);
    assert_eq!(err(&["\"abc\"[0;0]"]), QError::Type);
}

/// Deviation: q reads a symbol index into a general list as out of range (`0N`); O gives
/// `'type`, as for a one-index read.
#[test]
fn deviation_symbol_index_is_type() {
    assert_eq!(err(&["(1 2;3 4)[`a;0]"]), QError::Type);
}

#[test]
fn elided_index_and_function_forms_stay_nyi() {
    // projection is a later phase
    assert_eq!(
        err(&["(1 2;3 4 5)[1;]"]),
        QError::Nyi("elided argument".into())
    );
    // bare @ and @ with a function need function values
    assert_eq!(err(&["@"]), QError::Nyi("@".into()));
    assert_eq!(
        err(&["@[count;1 2 3]"]),
        QError::Nyi("count as a value".into())
    );
    // amend and trap are out of scope
    assert_eq!(err(&["@[1 2 3;0;5]"]), QError::Nyi("@".into()));
    assert_eq!(err(&["@[1 2 3]"]), QError::Nyi("@".into()));
}

// Q for Mortals 3e examples (code.kx.com/q4m3), run in q 4.1.

#[test]
fn q4m_ch3_3_8_1_iterated_item_indexing() {
    let l = "L:(1; (100; 200; (1000; 2000; 3000; 4000)))";
    assert_eq!(show(&[l, "L[1][2][0]"]), "1000");
}

#[test]
fn q4m_ch3_3_8_2_indexing_at_depth() {
    let l = "L:(1; (100; 200; (1000; 2000; 3000; 4000)))";
    assert_eq!(show(&[l, "L[1;2;0]"]), "1000");
    let m = "m:((11; 12; 13; 14); (21; 22; 23; 24); (31; 32; 33; 34))";
    assert_eq!(show(&[m, "m[0;0]"]), "11");
    assert_eq!(show(&[m, "m[0;1]"]), "12");
    assert_eq!(show(&[m, "m[1;2]"]), "23");
}

#[test]
fn q4m_ch3_3_9_5_juxtaposition() {
    let l = "L:100 200 300 400";
    assert_eq!(show(&[l, "L 0"]), "100");
    assert_eq!(show(&[l, "L 2 1"]), "300 200");
    assert_eq!(show(&[l, "I:2 1", "L I"]), "300 200");
}

#[test]
fn q4m_ch3_3_9_1_retrieving_multiple_items() {
    assert_eq!(
        show(&["L:100 200 300 400", "L[3 2 0 1]"]),
        "400 300 100 200"
    );
}

#[test]
fn q4m_ch3_3_4_3_indexing_domain() {
    assert_eq!(show(&["L1:1 2 3 4", "L1[4]"]), "0N");
    assert_eq!(show(&["L2:1.1 2.2 3.3", "L2[-1]"]), "0n");
    // the book's list holds a real (`3.1415e`); O has no real type, so a float stands in
    assert_eq!(
        err(&["L:(-10.0; 3.1415; 1b; `abc; \"z\")", "L[1.0]"]),
        QError::Type
    );
}

/// Ch 3 §3.10.1 Eliding indices: q returns the row and the column; O has no projection yet.
#[test]
fn q4m_ch3_3_10_1_eliding_indices_is_still_nyi() {
    let m = "m:(1 2 3 4; 100 200 300 400; 1000 2000 3000 4000)";
    assert_eq!(err(&[m, "m[1;]"]), QError::Nyi("elided argument".into()));
    assert_eq!(err(&[m, "m[;3]"]), QError::Nyi("elided argument".into()));
}

// Caps (#99): depth indexing builds lists, so it obeys the same limits as one-index reads.

#[test]
fn depth_index_past_the_size_cap_is_a_limit_before_allocating() {
    // 10^12 results would need terabytes if the product were not checked first
    let r = big(vec!["l:(1 2;3 4)", "l[1000000#0;1000000#0]"]);
    assert!(matches!(r, Err(QError::Limit(_))), "{r:?}");
}

#[test]
fn depth_index_result_holding_shared_big_lists_is_a_limit() {
    let r = big(vec![
        "m:(150000#1),150000#`a",
        "c:(m;m)",
        "d:(c;1)",
        "d[0 0 0;0 0]",
    ]);
    assert!(matches!(r, Err(QError::Limit(_))), "{r:?}");
}

#[test]
fn non_empty_general_list_index_before_last_position_is_type() {
    for src in [
        "(1 2;3 4)[(0 1;1 0);0]",
        "(1 2;3 4)[enlist 0 1;0]",
        "(1 2;3 4)[(0 1;1 0);0 1]",
        "(1 2;3 4)[(0 1;enlist 0);0]",
        "(1 2;3 4)[(0;1b);0]",
        "((1 2;3 4);(5 6;7 8))[(0 1;1 0);0]",
        "((1 2;3 4);(5 6;7 8))[(0 1;1 0);0;0]",
        "((1 2;3 4);(5 6;7 8))[0;(0 1;1 0);0]",
    ] {
        assert_eq!(err(&[src]), QError::Type, "{src}");
    }
    // General list at the last position, empty list at any position, collapsed vectors,
    // and single-index reads remain valid.
    assert_eq!(show(&["(1 2;3 4)[0;(0 1;1 0)]~(1 2;2 1)"]), "1b");
    assert_eq!(
        show(&["(1 2;3 4)[0 1;(0 1;1 0)]~((1 2;2 1);(3 4;4 3))"]),
        "1b"
    );
    assert_eq!(
        show(&["((1 2;3 4);(5 6;7 8))[0;0;(0 1;1 0)]~(1 2;2 1)"]),
        "1b"
    );
    assert_eq!(
        show(&["((1 2;3 4);(5 6;7 8))[0;(0 1;1 0)]"]),
        "1 2 3 4\n3 4 1 2"
    );
    assert_eq!(show(&["(1 2;3 4)[();0]~()"]), "1b");
    assert_eq!(show(&["(1 2;3 4)[0;()]~()"]), "1b");
    assert_eq!(show(&["(1 2;3 4)[(0;1);0]"]), "1 3");
    assert_eq!(show(&["(1 2;3 4)[(0 1;1 0)]"]), "1 2 3 4\n3 4 1 2");
}

#[test]
fn depth_index_with_leading_atom_uses_the_vector_cap_like_single_index() {
    let r = big(vec!["count (til 10;1)[0;2000000#0]"]);
    assert_eq!(r, Ok("2000000".into()));
    let r2 = big(vec!["count (til 10;1)[0][2000000#0]"]);
    assert_eq!(r2, Ok("2000000".into()));
    let r3 = big(vec!["count ((til 10;1);2)[0;0;2000000#0]"]);
    assert_eq!(r3, Ok("2000000".into()));
    let r4 = big(vec!["count ((1;`a);2)[0;2000000#0]"]);
    assert_eq!(r4, Ok("2000000".into()));
}

#[test]
fn depth_index_within_the_cap_still_works_on_wide_lists() {
    let r = big(vec![
        "m:(150000#1),150000#`a",
        "l:(m;m;m)",
        "count l[0 1 2;0]",
    ]);
    assert_eq!(r, Ok("3".into()));
}

#[test]
fn depth_index_with_empty_index_within_cap_and_leading_empty() {
    let r = big(vec![
        "m:((1 2;3 4);(5 6;7 8))",
        "count m[900#0;900#0;0#0]",
    ]);
    assert_eq!(r, Ok("900".into()));
    let r2 = big(vec![
        "m:((1 2;3 4);(5 6;7 8))",
        "m[0#0;900000#0;900000#0]~()",
    ]);
    assert_eq!(r2, Ok("1b".into()));
    let r3 = big(vec![
        "m:((1 2;3 4);(5 6;7 8))",
        "m[();900000#0;900000#0]~()",
    ]);
    assert_eq!(r3, Ok("1b".into()));
}
