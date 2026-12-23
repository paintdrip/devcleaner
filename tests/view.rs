use devcleaner::view::Filter;
#[test]
fn filters_intersect_and_denial_wins() {
    let filter = Filter {
        category: Some(0),
        minimum: 1024,
        risk: Some(1),
    };
    assert!(filter.accept(0, 1024, 1, false));
    assert!(!filter.accept(1, 1024, 1, false));
    assert!(!filter.accept(0, 1023, 1, false));
    assert!(!filter.accept(0, 1024, 2, false));
    assert!(!filter.accept(0, 1024, 1, true));
}
