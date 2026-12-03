use std::{
    ffi::OsString,
    fs,
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::vault::{Note, Vault};

const MAX_NOTE: usize = 256 * 1024;
const MAX_PROPOSAL: usize = 12 * MAX_NOTE + 4096;
const PAGE: usize = 100;
const HELP: &str = "ruby-vault agent --vault PATH COMMAND

    list [OFFSET]       Note titles and paths
    search QUERY        Ranked excerpts
    show NOTE           Markdown and revision
    context NOTE        Note, incoming links, outgoing links
    propose NOTE REVISION REASON    Read replacement Markdown from stdin

Use revision new to propose a new file in an existing folder.
Proposals wait for review in the desktop app. Results are JSON.";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Proposal {
    pub id: String,
    pub path: String,
    pub reason: String,
    pub before: String,
    pub after: String,
    pub revision: String,
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message.into())
}

fn revision(text: &str) -> String {
    blake3::hash(text.as_bytes()).to_hex().to_string()
}

fn field(note: &Note) -> Value {
    json!({"path":note.path,"title":note.title,"tags":note.tags})
}

fn note_payload(note: &Note) -> io::Result<Value> {
    if note.content.len() > MAX_NOTE {
        return Err(invalid("Note exceeds the 256 KiB agent limit"));
    }
    Ok(json!({
        "path":note.path,"title":note.title,"markdown":note.content,
        "revision":revision(&note.content),"tags":note.tags,"headings":note.headings,
        "properties":note.properties
    }))
}

pub fn cli(mut args: impl Iterator<Item = OsString>) -> io::Result<()> {
    let first = args.next();
    if first.is_none() || first.as_ref().is_some_and(|v| v == "--help" || v == "-h") {
        writeln!(io::stdout().lock(), "{HELP}")?;
        return Ok(());
    }
    if first.as_ref().is_some_and(|v| v == "schema") {
        if args.next().is_some() {
            return Err(invalid("Usage: ruby-vault agent schema"));
        }
        return emit(&json!({
            "transport":"cli","format":"json","vault_scope":"explicit",
            "read_commands":["list","search","show","context"],"write_commands":["propose"],
            "requires_desktop_review":true,"max_note_bytes":MAX_NOTE
        }));
    }
    if !first.is_some_and(|v| v == "--vault") {
        return Err(invalid("Specify --vault PATH before the command"));
    }
    let root = fs::canonicalize(args.next().ok_or_else(|| invalid("Missing vault path"))?)?;
    let rest = args
        .map(|arg| {
            arg.into_string()
                .map_err(|_| invalid("Arguments must be UTF-8"))
        })
        .collect::<io::Result<Vec<_>>>()?;
    let parts = rest.iter().map(String::as_str).collect::<Vec<_>>();
    let result = match parts.as_slice() {
        ["propose", path, base, reason] => {
            let text = read_limited(io::stdin().lock(), MAX_NOTE)?;
            let proposal = propose(&root, path, base, reason, text)?;
            json!({"id":proposal.id,"path":proposal.path,"state":"pending"})
        }
        ["show", path] => {
            let full = target(&root, path)?;
            let text = existing(&full)?.ok_or_else(|| invalid("Note not found"))?;
            note_payload(&Note::from_source(&root, (*path).into(), text, 0))?
        }
        ["list"] | ["list", _] | ["search", _] | ["context", _] => {
            let vault = Vault::open_existing(root)?;
            query(&vault, &parts)?
        }
        _ => return Err(invalid("See ruby-vault agent --help")),
    };
    emit(&result)
}

fn emit(result: &Value) -> io::Result<()> {
    let mut stdout = io::stdout().lock();
    serde_json::to_writer(&mut stdout, &json!({"api_version":1,"data":result}))?;
    writeln!(stdout)
}

pub fn context_json(vault: &Vault, path: &str) -> io::Result<String> {
    let context = query(vault, &["context", path])?;
    Ok(serde_json::to_string_pretty(
        &json!({"api_version":1,"data":context}),
    )?)
}

fn query(vault: &Vault, command: &[&str]) -> io::Result<Value> {
    Ok(match command {
        ["list"] | ["list", _] => {
            let offset = command
                .get(1)
                .unwrap_or(&"0")
                .parse::<usize>()
                .map_err(|_| invalid("Offset must be a nonnegative integer"))?;
            let total = vault.notes.len();
            let end = offset.saturating_add(PAGE).min(total);
            let notes = vault
                .notes
                .values()
                .skip(offset)
                .take(PAGE)
                .map(field)
                .collect::<Vec<_>>();
            json!({"notes":notes,"total":total,"next_offset":(end < total).then_some(end)})
        }
        ["search", query] => json!({"hits":vault.search(query, true)}),
        ["context", path] => {
            let note = vault
                .notes
                .get(*path)
                .ok_or_else(|| invalid("Indexed note not found"))?;
            let note = note_payload(note)?;
            let incoming = vault.backlinks(path);
            let outgoing = vault.outgoing(path);
            json!({"note":note,
                "incoming":incoming.iter().take(20).map(|n| field(n)).collect::<Vec<_>>(),
                "outgoing":outgoing.iter().take(20).map(|n| field(n)).collect::<Vec<_>>(),
                "incoming_total":incoming.len(),"outgoing_total":outgoing.len()
            })
        }
        _ => return Err(invalid("Unknown read command")),
    })
}

fn read_limited(reader: impl Read, cap: usize) -> io::Result<String> {
    let mut bytes = Vec::new();
    reader.take(cap as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > cap {
        return Err(invalid("Input is too large"));
    }
    String::from_utf8(bytes).map_err(|_| invalid("Input must be UTF-8"))
}

fn plain_dir(path: &Path, create: bool) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_dir() => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound && create => {
            match fs::create_dir(path) {
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                    plain_dir(path, false)
                }
                other => other,
            }
        }
        Ok(_) => Err(invalid("Expected a real folder (links are not allowed)")),
        Err(error) => Err(error),
    }
}

fn inbox(root: &Path, create: bool) -> io::Result<PathBuf> {
    let workspace = fs::canonicalize(root)?.join(".ruby");
    plain_dir(&workspace, create)?;
    let pending = workspace.join("inbox");
    plain_dir(&pending, create)?;
    Ok(pending)
}

fn target(root: &Path, path: &str) -> io::Result<PathBuf> {
    let rel = Path::new(path);
    if path.len() > 1024
        || path.contains(['\\', ':'])
        || path.chars().any(char::is_control)
        || path.split('/').any(|part| {
            part.is_empty() || part.starts_with('.') || matches!(part, "node_modules" | "target")
        })
        || !rel
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
        || !rel
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| {
                ext.eq_ignore_ascii_case("md") || ext.eq_ignore_ascii_case("markdown")
            })
    {
        return Err(invalid(
            "Use a vault-relative Markdown path without hidden folders",
        ));
    }
    let mut parent = fs::canonicalize(root)?;
    plain_dir(&parent, false)?;
    let leaf = rel
        .file_name()
        .ok_or_else(|| invalid("Note name required"))?;
    for dir in rel.parent().into_iter().flat_map(Path::components) {
        parent.push(dir);
        plain_dir(&parent, false)?;
    }
    Ok(parent.join(leaf))
}

fn existing(path: &Path) -> io::Result<Option<String>> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() => Ok(Some(read_limited(fs::File::open(path)?, MAX_NOTE)?)),
        Ok(_) => Err(invalid("The note must be a regular file")),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

pub fn propose(
    root: &Path,
    path: &str,
    base: &str,
    reason: &str,
    after: String,
) -> io::Result<Proposal> {
    if reason.trim().is_empty() || reason.len() > 240 || reason.chars().any(char::is_control) {
        return Err(invalid("Provide a one-line reason of 1 to 240 bytes"));
    }
    if after.len() > MAX_NOTE {
        return Err(invalid("Draft exceeds 256 KiB"));
    }
    let target = target(root, path)?;
    let before = match existing(&target)? {
        None if base == "new" => String::new(),
        Some(text) if base == revision(&text) && text != after => text,
        Some(text) if base == revision(&text) => return Err(invalid("No changes")),
        _ => return Err(invalid("Revision changed; fetch the current note")),
    };
    let dir = inbox(root, true)?;
    let mut temp = tempfile::Builder::new()
        .prefix("p-")
        .suffix(".tmp")
        .tempfile_in(&dir)?;
    let id = temp
        .path()
        .file_stem()
        .expect("temporary file name")
        .to_string_lossy()
        .into_owned();
    let proposal = Proposal {
        id,
        path: path.into(),
        before,
        after,
        revision: base.into(),
        reason: reason.trim().into(),
    };
    serde_json::to_writer(temp.as_file_mut(), &proposal)?;
    temp.as_file().sync_all()?;
    temp.persist_noclobber(dir.join(format!("{}.json", proposal.id)))?;
    Ok(proposal)
}

pub fn pending(root: &Path) -> io::Result<Vec<Proposal>> {
    let dir = match inbox(root, false) {
        Ok(dir) => dir,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut paths = fs::read_dir(dir)?
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect::<Vec<_>>();
    // Keep only the latest work in memory. Older items appear as the inbox clears.
    paths.sort_by_cached_key(|path| {
        std::cmp::Reverse(fs::metadata(path).and_then(|m| m.modified()).ok())
    });
    Ok(paths
        .iter()
        .filter_map(|path| {
            let text = read_limited(fs::File::open(path).ok()?, MAX_PROPOSAL).ok()?;
            let proposal: Proposal = serde_json::from_str(&text).ok()?;
            (path
                .file_stem()
                .is_some_and(|stem| stem == proposal.id.as_str())
                && valid_id(&proposal.id)
                && proposal.before.len() <= MAX_NOTE
                && proposal.after.len() <= MAX_NOTE
                && proposal.reason.len() <= 240
                && (proposal.revision == revision(&proposal.before)
                    || (proposal.revision == "new" && proposal.before.is_empty())))
            .then_some(proposal)
        })
        .take(24)
        .collect())
}

fn valid_id(id: &str) -> bool {
    id.starts_with("p-")
        && (4..=32).contains(&id.len())
        && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
}

pub fn discard(root: &Path, id: &str) -> io::Result<()> {
    if !valid_id(id) {
        return Err(invalid("Invalid proposal ID"));
    }
    fs::remove_file(inbox(root, false)?.join(format!("{id}.json")))
}

pub fn apply(root: &Path, proposal: &Proposal) -> io::Result<()> {
    let path = target(root, &proposal.path)?;
    let mut temp = tempfile::NamedTempFile::new_in(path.parent().expect("validated path"))?;
    temp.write_all(proposal.after.as_bytes())?;
    if proposal.revision != "new" {
        let metadata = fs::symlink_metadata(&path)?;
        if !metadata.is_file() {
            return Err(invalid("The note must be a regular file"));
        }
        temp.as_file().set_permissions(metadata.permissions())?;
    }
    temp.as_file().sync_all()?;
    match existing(&path)? {
        None if proposal.revision == "new" => {
            temp.persist_noclobber(&path)?;
        }
        Some(current) if current == proposal.before && revision(&current) == proposal.revision => {
            temp.persist(&path)?;
        }
        _ => return Err(invalid("The note changed; request a fresh proposal")),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proposal_is_review_only_and_stale_edits_fail() {
        let root = tempfile::tempdir().unwrap();
        let note = root.path().join("note.md");
        fs::write(&note, "first").unwrap();
        let item = propose(
            root.path(),
            "note.md",
            &revision("first"),
            "Edit",
            "second".into(),
        )
        .unwrap();
        assert_eq!(fs::read_to_string(&note).unwrap(), "first");
        assert_eq!(pending(root.path()).unwrap()[0].id, item.id);
        fs::write(&note, "human edit").unwrap();
        assert!(apply(root.path(), &item).is_err());
        assert_eq!(fs::read_to_string(&note).unwrap(), "human edit");
        fs::write(&note, "first").unwrap();
        apply(root.path(), &item).unwrap();
        discard(root.path(), &item.id).unwrap();
        assert_eq!(fs::read_to_string(note).unwrap(), "second");
        assert!(pending(root.path()).unwrap().is_empty());
    }

    #[test]
    fn creating_never_overwrites_and_cannot_escape() {
        let root = tempfile::tempdir().unwrap();
        assert!(propose(root.path(), "../other.md", "new", "Draft", "text".into()).is_err());
        assert!(propose(root.path(), ".ruby/other.md", "new", "Draft", "text".into()).is_err());
        let item = propose(root.path(), "new.md", "new", "Draft", "hello".into()).unwrap();
        assert!(!root.path().join("new.md").exists());
        apply(root.path(), &item).unwrap();
        assert!(apply(root.path(), &item).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlink_targets_and_inbox() {
        use std::os::unix::fs::symlink;
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        fs::write(outside.path().join("outside.md"), "outside").unwrap();
        symlink(
            outside.path().join("outside.md"),
            root.path().join("link.md"),
        )
        .unwrap();
        symlink(outside.path(), root.path().join("folder")).unwrap();
        assert!(propose(root.path(), "link.md", "new", "Draft", "text".into()).is_err());
        assert!(propose(root.path(), "folder/new.md", "new", "Draft", "text".into()).is_err());
        symlink(outside.path(), root.path().join(".ruby")).unwrap();
        assert!(propose(root.path(), "new.md", "new", "Draft", "text".into()).is_err());
        assert!(
            Vault::open_existing(root.path().to_owned())
                .unwrap()
                .notes
                .is_empty()
        );
    }
}
