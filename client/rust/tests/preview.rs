//! Exercise the typed native boundary with public, synthetic names.
use lotsofus_bridge::api::preview_nickname;

/// Keep spelling, combining marks, bidirectional text and emoji intact.
/// Use fixed examples and report any mismatch to the test runner.
#[test]
fn preserves_unicode_across_scripts() {
    for name in [
        "Анна",
        "ليلى",
        "小明",
        "みゆき",
        "नमस्ते",
        "Zoë",
        "e\u{301}",
        "김민지",
        "👩‍💻",
    ] {
        let result = preview_nickname(format!("  {name}\t"));
        assert_eq!(result.name, name);
        assert!(!result.too_long);
    }
}

/// Keep blank and oversized drafts out of the preview and distinguish the errors.
/// Use fixed examples and report any mismatch to the test runner.
#[test]
fn uses_protocol_byte_limits() {
    let blank = preview_nickname(" \n\t".into());
    assert!(blank.name.is_empty());
    assert!(!blank.too_long);
    let valid = format!("{}abc", "😀".repeat(63));
    assert_eq!(preview_nickname(valid.clone()).name, valid);
    let invalid = preview_nickname("😀".repeat(64));
    assert!(invalid.name.is_empty());
    assert!(invalid.too_long);
}
