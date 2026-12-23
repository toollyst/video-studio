use crate::projects::two_shots;

#[test]
fn this_system_calculates_like_every_other() {
    let expected = include_str!("../../../../tests/same-everywhere.txt").trim();
    assert_eq!(
        kino_engine::same_everywhere(&two_shots()).unwrap(),
        expected
    );
}
