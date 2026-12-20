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
        "1.0.0"
    );
    assert!(call("core.getCapabilities", json!({}))?["result"]["methods"].is_array());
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
    let profile = call("account.register", json!({"nickname":"Kai"}))?;
    assert_eq!(call("account.getProfile", json!({}))?, profile);
    assert_eq!(
        call("account.restore", json!({"words":"bad"}))?["error"]["code"],
        -32002
    );
    let backup = call("account.getRecoveryPhrase", json!({}))?;
    assert!(backup["result"]["words"].is_string());
    assert!(call("account.confirmRecoveryPhrase", json!({}))?["result"]["accountId"].is_string());
    assert!(call("account.getRecoveryPhrase", json!({}))?["error"]["code"] == -32005);
    assert_eq!(call("account.logout", json!({}))?["result"], true);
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
