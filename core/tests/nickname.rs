//! Verify the shared preview and registration rule exposed to client adapters.
use lotsofus_core::{Error, nickname};

/// Reject blank text and count encoded bytes after Unicode whitespace trimming.
/// The test takes no inputs and reports failures through assertions.
#[test]
fn public_nickname_rule_matches_registration() {
    assert_eq!(nickname("\u{2003} Анна\n"), Ok("Анна"));
    assert_eq!(nickname("\t \n"), Err(Error::InvalidNickname));
    let full = format!("{}x", "Я".repeat(127));
    assert_eq!(nickname(&format!(" {full} ")), Ok(full.as_str()));
    assert_eq!(nickname(&"Я".repeat(128)), Err(Error::InvalidNickname));
}
