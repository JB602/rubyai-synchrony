use std::{fs, process::Command};

use serde_json::{Value, json};

#[test]
fn preview_apply_and_repeat_leave_the_vault_untouched() {
    let temp = tempfile::tempdir().unwrap();
    let config_dir = temp.path().join("config");
    let vault = temp.path().join("Vault with a space and \u{03bb}");
    fs::create_dir(&vault).unwrap();
    let note = vault.join("Existing.md");
    fs::write(&note, "# Leave this alone\n").unwrap();
    let call = |preview: bool| {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_ruby-vault"));
        cmd.env("RUBY_CONFIG_HOME", &config_dir)
            .args(["setup", "--vault"])
            .arg(&vault);
        if preview {
            cmd.arg("--check");
        }
        let result = cmd.output().unwrap();
        assert!(result.status.success(), "{:?}", result);
        serde_json::from_slice::<Value>(&result.stdout).unwrap()["data"].clone()
    };

    let preview = call(true);
    assert_eq!(preview["would_change"], true);
    assert_eq!(preview["written"], false);
    assert!(!config_dir.exists());

    fs::create_dir(&config_dir).unwrap();
    let settings = config_dir.join("settings.json");
    fs::write(&settings, r#"{"auto_save":false,"future_setting":"keep"}"#).unwrap();
    let applied = call(false);
    assert_eq!(applied["written"], true);
    let saved: Value = serde_json::from_slice(&fs::read(&settings).unwrap()).unwrap();
    assert_eq!(saved["last_vault"], json!(vault.canonicalize().unwrap()));
    assert_eq!(saved["auto_save"], false);
    assert_eq!(saved["future_setting"], "keep");
    let second = call(false);
    assert_eq!(second["would_change"], false);
    assert_eq!(second["written"], false);
    assert_eq!(fs::read_to_string(&note).unwrap(), "# Leave this alone\n");
    assert_eq!(fs::read_dir(&vault).unwrap().count(), 1);
}

#[test]
fn invalid_settings_and_missing_vaults_are_not_modified() {
    let temp = tempfile::tempdir().unwrap();
    let config = temp.path().join("config");
    let vault = temp.path().join("vault");
    fs::create_dir(&vault).unwrap();
    fs::create_dir(&config).unwrap();
    let settings = config.join("settings.json");
    fs::write(&settings, b"broken JSON").unwrap();
    for path in [&vault, &temp.path().join("missing")] {
        let result = Command::new(env!("CARGO_BIN_EXE_ruby-vault"))
            .env("RUBY_CONFIG_HOME", &config)
            .args(["setup", "--vault"])
            .arg(path)
            .output()
            .unwrap();
        assert!(!result.status.success());
        assert!(result.stdout.is_empty());
        let error: Value = serde_json::from_slice(&result.stderr).unwrap();
        assert!(error["error"].is_string());
        assert_eq!(fs::read(&settings).unwrap(), b"broken JSON");
    }
}
