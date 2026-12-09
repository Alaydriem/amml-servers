use std::sync::Arc;

use servers_core::{DetailsBook, DetailsFile};

#[test]
fn book_version_rises_on_record_and_on_a_new_problem() {
    let book = DetailsBook::new();
    let start = book.version();

    book.record("http://a/d.json", Arc::new(DetailsFile::default()));
    let after_record = book.version();
    assert!(after_record > start);

    book.fail("http://a/d.json", "x".into());
    let after_fail = book.version();
    assert!(after_fail > after_record);
    assert_eq!(book.problem("http://a/d.json").as_deref(), Some("x"));

    book.fail("http://a/d.json", "x".into());
    assert_eq!(book.version(), after_fail);

    book.fail("http://a/d.json", "y".into());
    assert!(book.version() > after_fail);

    book.record("http://a/d.json", Arc::new(DetailsFile::default()));
    assert_eq!(book.problem("http://a/d.json"), None);
}

#[test]
fn clones_share_one_book() {
    let book = DetailsBook::new();
    let clone = book.clone();
    clone.record("u", Arc::new(DetailsFile::default()));
    assert!(book.get("u").is_some());
    assert!(book.get("other").is_none());
}
