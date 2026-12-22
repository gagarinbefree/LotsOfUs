//! Exercise fixed rosters with disposable cards and an isolated LOT directory.
use lotsofus_api::v1::{Group, MessageError as E, Session, hex};

/// Assert validation before writes, paging, direct isolation and recovery from
/// the same encrypted archive. Return a public error without participant data.
#[test]
fn roster_and_recovery() -> Result<(), E> {
    let dir = tempfile::tempdir().map_err(|_| E::Unavailable)?;
    let mut a = Session::register("A").map_err(|_| E::Unavailable)?;
    let b = Session::register("B").map_err(|_| E::Unavailable)?;
    let c = Session::register("C").map_err(|_| E::Unavailable)?;
    let words = a.reveal().map_err(|_| E::Unavailable)?.to_owned();
    a.confirm().map_err(|_| E::Unavailable)?;
    let mut members = vec![
        hex(a.account_id()),
        hex(b.account_id()),
        hex(c.account_id()),
    ];
    members.sort();
    let group = Group {
        name: "sample".into(),
        members,
    };
    assert_eq!(a.groups(), Err(E::Closed));
    a.open_archive(dir.path()).map_err(|_| E::Unavailable)?;
    for name in ["", "x\ny", " leading", "trailing ", &"雨".repeat(22)] {
        let bad = Group {
            name: name.into(),
            ..group.clone()
        };
        assert_eq!(a.send_group(&bad, "x", None), Err(E::Params));
    }
    let mut bad = group.clone();
    bad.members.reverse();
    assert_eq!(a.send_group(&bad, "x", None), Err(E::Params));
    bad.members = vec![hex(a.account_id()), "F".repeat(64), "f".repeat(64)];
    bad.members.sort();
    assert_eq!(a.send_group(&bad, "x", None), Err(E::Params));
    a.add_contact(&b.contact_card())?;
    assert_eq!(a.send_group(&group, "x", None), Err(E::Card));
    a.add_contact(&c.contact_card())?;
    for text in [" ", &"z".repeat(1024)] {
        assert_eq!(a.send_group(&group, text, None), Err(E::Text));
    }
    assert!(a.groups()?.is_empty());
    assert_eq!(a.send_group(&group, "first", None)?, 2);
    assert_eq!(a.send_group(&group, "second", None)?, 2);
    assert_eq!(a.groups()?, vec![group.clone()]);
    assert!(a.list_messages(&hex(b.account_id()), None, 20)?.is_empty());
    assert!(a.conversations()?.iter().all(|p| p.timestamp.is_none()));
    assert!(matches!(a.group_messages(&group, None, 51), Err(E::Params)));
    let rows = a.group_messages(&group, None, 1)?;
    assert_eq!(rows.len(), 1);
    let older = a.group_messages(&group, Some(&rows[0].cursor), 20)?;
    assert_eq!(older.len(), 1);
    assert!(older[0].text == "first");
    a.close_archive().map_err(|_| E::Unavailable)?;
    let mut restored = Session::restore(words).map_err(|_| E::Unavailable)?;
    restored
        .open_archive(dir.path())
        .map_err(|_| E::Unavailable)?;
    assert_eq!(restored.group_messages(&group, None, 20)?.len(), 2);
    Ok(())
}
