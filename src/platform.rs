use std::{
    env,
    ffi::OsString,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use directories::{BaseDirs, UserDirs};
use serde_json::{Value, json};

pub fn default_vault_path() -> PathBuf {
    UserDirs::new()
        .map(|dirs| {
            dirs.document_dir()
                .map(Path::to_owned)
                .unwrap_or_else(|| dirs.home_dir().join("Documents"))
        })
        .unwrap_or_else(|| PathBuf::from("Documents"))
        .join("Ruby Vault")
}

pub fn settings_path() -> PathBuf {
    fn env_dir(name: &str) -> Option<PathBuf> {
        env::var_os(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    }

    env_dir("RUBY_CONFIG_HOME")
        .or_else(|| env_dir("XDG_CONFIG_HOME").map(|dir| dir.join(crate::APP_ID)))
        .or_else(|| BaseDirs::new().map(|dirs| dirs.config_dir().join(crate::APP_ID)))
        .unwrap_or_else(|| PathBuf::from(".config").join(crate::APP_ID))
        .join("settings.json")
}

pub fn setup(mut args: impl Iterator<Item = OsString>) -> io::Result<()> {
    let usage = || {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "Usage: ruby-vault setup --vault PATH [--check]",
        )
    };
    let path = match args.next().as_deref().and_then(|arg| arg.to_str()) {
        Some("--help" | "-h") => {
            println!("Usage: ruby-vault setup --vault PATH [--check]");
            return Ok(());
        }
        Some("--vault") => args.next().map(PathBuf::from).ok_or_else(usage)?,
        _ => return Err(usage()),
    };
    let check = match args.next() {
        None => false,
        Some(flag) if flag == "--check" && args.next().is_none() => true,
        _ => return Err(usage()),
    };

    let plan = configure(&settings_path(), &path, check)?;
    let mut stdout = io::stdout().lock();
    serde_json::to_writer(&mut stdout, &json!({"api_version": 1, "data": plan}))?;
    writeln!(stdout)
}

fn configure(settings: &Path, vault: &Path, check: bool) -> io::Result<Value> {
    let vault = fs::canonicalize(vault)?;
    if !vault.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotADirectory,
            "Vault must be an existing folder",
        ));
    }
    let mut config = match fs::read(settings) {
        Ok(bytes) => serde_json::from_slice::<Value>(&bytes)?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => json!({}),
        Err(error) => return Err(error),
    };
    let object = config.as_object_mut().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "Settings must be a JSON object; no settings were changed",
        )
    })?;
    let vault_path = serde_json::to_value(&vault)?;
    let previous = object.get("last_vault").cloned().unwrap_or(Value::Null);
    let changed = previous != vault_path;
    let result = json!({
        "vault": vault_path,
        "settings": serde_json::to_value(settings)?,
        "previous_vault": previous,
        "would_change": changed,
        "written": changed && !check,
    });
    if changed && !check {
        object.insert("last_vault".into(), vault_path);
        write_settings(settings, &config)?;
    }
    Ok(result)
}

pub fn write_settings(path: &Path, settings: &impl serde::Serialize) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    serde_json::to_writer_pretty(&mut file, settings)?;
    writeln!(&mut file)?;
    file.persist(path)?;
    Ok(())
}
