//! Exercise the public process binary over pipes, including interrupted requests.
#![cfg(feature = "stdio")]

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

/// Exchange complete requests and reject a partial tail. Return only non-secret test errors.
#[test]
fn process_contract() -> Result<(), Box<dyn std::error::Error>> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_lotsofus-api"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut input = child.stdin.take().ok_or("stdin")?;
    let mut output = BufReader::new(child.stdout.take().ok_or("stdout")?).lines();
    let mut call = |method: &str, params: Value| -> Result<Value, Box<dyn std::error::Error>> {
        writeln!(
            input,
            "{}",
            json!({"jsonrpc":"2.0","id":1,"method":method,"params":params})
        )?;
        let reply: Value = serde_json::from_str(&output.next().ok_or("no response")??)?;
        Ok(reply)
    };
    assert_eq!(
        call("core.getVersion", json!({}))?["result"]["apiVersion"],
        "1.24.0"
    );
    assert!(call("core.getCapabilities", json!({}))?["result"]["methods"].is_array());
    assert_eq!(
        call("network.traverse", json!({"peers":[]}))?["error"]["code"],
        -32001
    );

    assert_eq!(call("invalid", json!({}))?["error"]["code"], -32601);
    assert_eq!(
        call("account.getProfile", json!({}))?["error"]["code"],
        -32001
    );
    assert_eq!(
        call("account.register", json!({"nickname":" "}))?["error"]["code"],
        -32003
    );
    assert_eq!(
        call("account.restore", json!({"words":"bad"}))?["error"]["code"],
        -32004
    );
    assert_eq!(
        call("account.previewNickname", json!({"nickname":" Kai "}))?["result"]["name"],
        "Kai"
    );
    let slot = json!({"slot":format!("pipe-test-{}",std::process::id())});
    assert_eq!(
        call("account.rememberDevice", slot.clone())?["error"]["code"],
        -32001
    );
    assert_eq!(
        call("account.resumeDevice", json!({"slot":"."}))?["error"]["code"],
        -32008
    );
    let absent = call("account.resumeDevice", slot.clone())?;
    if cfg!(windows) {
        assert_eq!(absent["result"], Value::Null);
    } else {
        assert_eq!(absent["error"]["code"], -32011);
    }
    let directory = tempfile::tempdir()?;
    let root = json!({"root":directory.path()});
    assert_eq!(call("archive.status", json!({}))?["error"]["code"], -32001);
    let profile = call("account.register", json!({"nickname":"Kai"}))?;
    assert_eq!(call("account.getProfile", json!({}))?, profile);
    assert_eq!(
        call("account.restore", json!({"words":"bad"}))?["error"]["code"],
        -32002
    );
    assert_eq!(
        call("account.rememberDevice", slot.clone())?["error"]["code"],
        -32009
    );
    assert_eq!(
        call("account.resumeDevice", slot.clone())?["error"]["code"],
        -32002
    );
    assert_eq!(call("archive.open", root.clone())?["error"]["code"], -32009);
    let backup = call("account.getRecoveryPhrase", json!({}))?;
    assert!(backup["result"]["words"].is_string());
    assert!(call("account.confirmRecoveryPhrase", json!({}))?["result"]["accountId"].is_string());
    assert!(call("account.getRecoveryPhrase", json!({}))?["error"]["code"] == -32005);
    assert_eq!(
        call("archive.open", json!({"root":"relative"}))?["error"]["code"],
        -32602
    );
    assert_eq!(call("archive.status", json!({}))?["error"]["code"], -32012);
    assert_eq!(
        call("archive.open", root.clone())?["result"]["chain"],
        "empty"
    );
    assert_eq!(call("archive.open", root)?["error"]["code"], -32013);
    assert_eq!(
        call("network.status", json!({}))?["result"]["running"],
        false
    );
    assert_eq!(
        call("network.start", json!({"listen":"bad"}))?["error"]["code"],
        -32024
    );
    assert_eq!(
        call("network.start", json!({"extra":true}))?["error"]["code"],
        -32602
    );
    assert_eq!(
        call("network.dial", json!({"address":"bad"}))?["error"]["code"],
        -32023
    );
    for method in ["network.statistics", "network.peers", "sync.status"] {
        assert_eq!(
            call(method, json!({"extra":true}))?["error"]["code"],
            -32602
        );
    }
    assert_eq!(call("network.peers", json!({}))?["result"], json!([]));
    assert_eq!(
        call("network.statistics", json!({}))?["result"]["receivedBytes"],
        "0"
    );
    assert_eq!(call("sync.status", json!({}))?["result"]["running"], false);
    let status = call("network.start", json!({}))?;
    assert_eq!(status["result"]["running"], true);
    assert_eq!(call("network.start", json!({}))?["error"]["code"], -32022);
    assert_eq!(
        call("network.dial", json!({"address":"bad"}))?["error"]["code"],
        -32024
    );
    assert_eq!(
        call("network.refresh", json!({"peers":[]}))?["error"]["code"],
        -32602
    );
    assert_eq!(call("network.refresh", json!({}))?["result"], true);
    assert_eq!(call("network.stop", json!({}))?["result"], true);
    assert_eq!(call("network.refresh", json!({}))?["error"]["code"], -32023);
    assert_eq!(
        call("network.connect", json!({"address":"bad"}))?["error"]["code"],
        -32023
    );
    for params in [
        json!({"peers":[]}),
        json!({"discover":false,"peers":[1]}),
        json!({"discover":false,"peers":[],"unexpected":true}),
    ] {
        assert_eq!(call("network.bootstrap", params)?["error"]["code"], -32602);
    }
    assert_eq!(
        call("network.status", json!({}))?["result"]["running"],
        false
    );
    assert_eq!(
        call("network.bootstrap", json!({"discover":false,"peers":[]}))?["result"]["running"],
        true
    );
    assert_eq!(call("network.stop", json!({}))?["result"], true);
    assert_eq!(call("history.get", json!({}))?["result"]["days"], "all");
    assert_eq!(
        call("history.set", json!({"days":"00"}))?["error"]["code"],
        -32602
    );
    assert_eq!(
        call("history.set", json!({"days":"7"}))?["result"]["days"],
        "7"
    );
    assert_eq!(
        call("history.maintain", json!({}))?["result"]["removed"],
        "0"
    );
    assert_eq!(
        call("history.set", json!({"days":"all"}))?["result"]["days"],
        "all"
    );
    let vectors: Value = serde_json::from_str(include_str!("../../interop/vectors.json"))?;
    let hex = vectors["bobToAliceHex"].as_str().ok_or("fixture")?;
    let address = json!({"journalId": &hex[2..66],"number":"1"});
    assert_eq!(
        call("archive.readBlock", address.clone())?["result"],
        Value::Null
    );
    assert_eq!(
        call("archive.importBlock", json!({"block":"00"}))?["error"]["code"],
        -32006
    );
    for expected in ["stored", "duplicate"] {
        assert_eq!(
            call("archive.importBlock", json!({"block":hex}))?["result"],
            expected
        );
    }
    assert_eq!(call("archive.status", json!({}))?["result"]["indexed"], "1");
    assert_eq!(call("archive.readBlock", address)?["result"]["block"], hex);
    let card = call("account.getContactCard", json!({}))?["result"]["card"].clone();
    let invite = call("contacts.createInvitation", json!({"peers":[]}))?["result"]["text"].clone();
    assert_eq!(
        call("contacts.previewInvitation", json!({"text":invite}))?["result"]["card"],
        card
    );
    assert_eq!(
        call(
            "contacts.createInvitation",
            json!({"peers":[],"other":true})
        )?["error"]["code"],
        -32602
    );
    assert_eq!(
        call("contacts.previewInvitation", json!({"text":"bad"}))?["error"]["code"],
        -32024
    );
    assert_eq!(
        call("network.setSavedPeers", json!({"peers":[]}))?["result"],
        json!([])
    );

    assert_eq!(
        call("network.startupPeers", json!({}))?["result"],
        json!([])
    );
    assert_eq!(
        call("network.setStartupPeers", json!({"peers":[]}))?["result"],
        json!([])
    );
    let id =
        call("contacts.verifyCard", json!({"card":card,"save":"true"}))?["result"]["accountId"]
            .clone();
    assert_eq!(call("groups.list", json!({}))?["result"], json!([]));
    let mut members = vec![
        id.as_str().ok_or("profile")?.to_owned(),
        "aa".repeat(32),
        "bb".repeat(32),
    ];
    members.sort();
    assert_eq!(
        call(
            "groups.send",
            json!({"members":members,"name":"abc","text":"test"})
        )?["error"]["code"],
        -32018
    );
    assert_eq!(
        call("groups.messages", json!({"name":"abc","members":members}))?["result"],
        json!([])
    );
    assert_eq!(
        call(
            "groups.messages",
            json!({"name":"abc","members":members,"limit":"01"})
        )?["error"]["code"],
        -32602
    );
    assert_eq!(
        call(
            "groups.send",
            json!({"members":members,"name":"abc","text":"test","extra":false})
        )?["error"]["code"],
        -32602
    );

    assert_eq!(id, profile["result"]["accountId"]);
    assert_eq!(
        call("contacts.verifyCard", json!({"card":"00"}))?["error"]["code"],
        -32018
    );
    assert_eq!(
        call("messages.send", json!({"card":card,"text":" "}))?["error"]["code"],
        -32019
    );
    for params in [
        json!({"accountId":id}),
        json!({"accountId":id,"cursors":[false]}),
        json!({"accountId":id,"cursors":[]}),
    ] {
        assert_eq!(call("messages.markRead", params)?["error"]["code"], -32602);
    }
    let sent = call("messages.send", json!({"card":card,"text":"fixture"}))?;
    assert_eq!(sent["result"]["number"], "1");
    // Drafts must stay out of both the journal and the message search results.
    assert_eq!(
        call("drafts.set", json!({"accountId":id,"text":"pending"}))?["result"],
        true
    );
    let local = call("drafts.get", json!({"accountId":id}))?;
    assert!(local["result"]["text"] == "pending");
    assert_eq!(call("archive.status", json!({}))?["result"]["indexed"], "2");
    let hidden = call("messages.search", json!({"accountId":id,"query":"pending"}))?;
    assert!(hidden["result"] == json!([]));
    let found = call("messages.search", json!({"accountId":id,"query":"FIX"}))?;
    assert_eq!(found["result"][0]["cursor"], sent["result"]["cursor"]);
    assert_eq!(
        call("drafts.set", json!({"accountId":id,"text":""}))?["result"],
        true
    );
    assert!(call("drafts.get", json!({"accountId":id}))?["result"]["text"] == "");
    // A real outgoing cursor cannot acknowledge a message on the recipient's behalf.
    assert_eq!(
        call(
            "messages.markRead",
            json!({"accountId":id,"cursors":[sent["result"]["cursor"]]})
        )?["error"]["code"],
        -32602
    );
    assert_eq!(
        call("conversations.list", json!({}))?["result"][0]["unread"],
        0
    );
    assert!(
        call(
            "messages.read",
            json!({"journalId":sent["result"]["journalId"],"number":"1"})
        )?["result"]["outgoing"]
            == true
    );
    assert_eq!(
        call("messages.list", json!({"accountId":id}))?["result"][0]["number"],
        "1"
    );
    assert_eq!(
        call("conversations.list", json!({}))?["result"][0]["accountId"],
        id
    );
    assert_eq!(
        call("messages.list", json!({"accountId":id,"limit":"01"}))?["error"]["code"],
        -32602
    );
    assert_eq!(call("archive.close", json!({}))?["result"], true);
    assert_eq!(call("account.logout", json!({}))?["result"], true);
    if cfg!(windows) {
        let _ = call("account.restore", backup["result"].clone())?;
        let saved = call("account.getProfile", json!({}))?;
        assert_eq!(
            call("account.rememberDevice", slot.clone())?["result"],
            true
        );
        let _ = call("account.logout", json!({}))?;
        assert_eq!(call("account.resumeDevice", slot.clone())?, saved);
        assert_eq!(call("account.forgetDevice", slot)?["result"], true);
        let _ = call("account.logout", json!({}))?;
    }
    let restored = call("account.restore", backup["result"].clone())?;
    assert!(restored["result"]["accountId"] == profile["result"]["accountId"]);
    assert!(restored["result"]["journalId"] != profile["result"]["journalId"]);
    let vectors: Value = serde_json::from_str(include_str!("../../interop/vectors.json"))?;
    let block = &vectors["bobToAliceHex"];
    assert_eq!(
        call("messages.verifiedNickname", json!({"block":block}))?["result"]["nickname"],
        "Борис"
    );
    assert_eq!(
        call("messages.verifiedNickname", json!({"block":"00"}))?["error"]["code"],
        -32006
    );
    for params in [
        json!({"block":"xx"}),
        json!({"extra":1,"block":"00"}),
        json!({"block":1}),
    ] {
        assert_eq!(
            call("messages.verifiedNickname", params)?["error"]["code"],
            -32602
        );
    }
    assert_eq!(
        call("core.getVersion", json!({"extra":1}))?["error"]["code"],
        -32602
    );
    for (line, code) in [
        ("{".to_owned(), -32700),
        ("x".repeat(140000), -32600),
        ("[]".to_owned(), -32600),
        ("{}".to_owned(), -32600),
        (r#"{"id":1}"#.to_owned(), -32600),
        (r#"{"id":1,"method":"account.logout"}"#.to_owned(), -32600),
    ] {
        writeln!(input, "{line}")?;
        let reply: Value = serde_json::from_str(&output.next().ok_or("missing error")??)?;
        assert_eq!(reply["error"]["code"], code);
    }
    input.write_all(br#"{"id":1,"jsonrpc":"2.0","method":"account.logout"}"#)?;
    drop(input);
    assert!(output.next().is_none());
    assert!(child.wait()?.success());
    Ok(())
}
