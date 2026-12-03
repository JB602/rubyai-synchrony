use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
};

use serde_json::Value;

fn cli(vault: &Path, args: &[&str], input: Option<&str>) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_ruby-vault"));
    cmd.args(["agent", "--vault"]).arg(vault).args(args);
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    if input.is_some() {
        cmd.stdin(Stdio::piped());
    }
    let mut child = cmd.spawn().unwrap();
    if let Some(input) = input {
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
    }
    child.wait_with_output().unwrap()
}

fn data(output: Output) -> Value {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let output: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output["api_version"], 1);
    output["data"].clone()
}

#[test]
fn list_search_context_and_drafts_do_not_edit_notes() {
    let tmp = tempfile::tempdir().unwrap();
    let vault = tmp.path();
    fs::write(
        vault.join("Plan.md"),
        "# Current plan\n\nReady for review.\n",
    )
    .unwrap();
    fs::write(vault.join("Index.md"), "# Index\n\nSee [[Plan]].\n").unwrap();

    assert_eq!(data(cli(vault, &["list"], None))["total"], 2);
    assert_eq!(
        data(cli(vault, &["search", "ready"], None))["hits"][0]["path"],
        "Plan.md"
    );
    let context = data(cli(vault, &["context", "Plan.md"], None));
    assert_eq!(context["incoming"][0]["path"], "Index.md");
    let current = data(cli(vault, &["show", "Plan.md"], None));
    let revision = current["revision"].as_str().unwrap();
    assert_eq!(current["markdown"], context["note"]["markdown"]);
    let draft = data(cli(
        vault,
        &["propose", "Plan.md", revision, "Add a date"],
        Some("# Revised\n"),
    ));
    assert_eq!(draft["state"], "pending");
    assert_eq!(
        fs::read_to_string(vault.join("Plan.md")).unwrap(),
        current["markdown"]
    );
    assert_eq!(fs::read_dir(vault.join(".ruby/inbox")).unwrap().count(), 1);

    let missing = vault.join("missing");
    let failure = cli(&missing, &["list"], None);
    assert!(!failure.status.success());
    assert!(!missing.exists());
    assert!(serde_json::from_slice::<Value>(&failure.stderr).unwrap()["error"].is_string());
}
