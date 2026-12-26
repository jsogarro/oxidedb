//! Temporal display and the numeric accessor. The Time row was checked against q 4.1
//! (`01:02:03.004` displays as `01:02:03.004`).
use chrono::NaiveTime;
use oxidedb::Atom;

#[test]
fn time_displays_milliseconds() {
    let t = NaiveTime::from_hms_milli_opt(1, 2, 3, 4).unwrap();
    assert_eq!(Atom::Time(t).to_string(), "01:02:03.004");
}

#[test]
fn as_float_widens_a_long() {
    assert_eq!(Atom::Integer(3).as_float(), Some(3.0));
}
