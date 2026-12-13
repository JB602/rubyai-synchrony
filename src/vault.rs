use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

use crate::markdown::{self, Document};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Note {
    pub path: String,
    pub title: String,
    pub content: String,
    pub modified: u64,
    pub size: usize,
    pub tags: Vec<String>,
    pub headings: Vec<(u8, String)>,
    pub links: Vec<String>,
    pub embeds: Vec<String>,
    pub properties: Vec<(String, String)>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct SearchHit {
    pub path: String,
    pub line: usize,
    pub snippet: String,
    pub score: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnlinkedMention {
    pub note_path: String,
    pub note_title: String,
    pub line: usize,
    pub snippet: String,
}

#[derive(Clone, Debug)]
pub struct GraphNode {
    pub path: String,
    pub title: String,
    pub degree: usize,
}

#[derive(Clone, Debug, Default)]
pub struct GraphData {
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<(usize, usize)>,
}

#[derive(Clone, Debug)]
pub struct Vault {
    pub root: PathBuf,
    pub notes: BTreeMap<String, Note>,
    pub folders: Vec<String>,
    pub images: Vec<String>,
    pub last_scan: u64,
    name_index: BTreeMap<String, Vec<String>>,
    revision: u64,
}

impl Note {
    pub fn from_source(_root: &Path, rel: String, content: String, modified: u64) -> Self {
        let doc = Document::parse(&content);
        let title = first_heading_or_stem(&content, &rel);
        let mut headings = doc.headings.clone();
        headings.sort_by_key(|(level, _)| *level);
        headings.dedup();
        Self {
            path: rel,
            title,
            size: content.len(),
            modified,
            tags: doc.tags,
            headings,
            links: doc.links,
            embeds: doc.embeds,
            properties: markdown::parse_properties(&content),
            content,
        }
    }
}

impl Vault {
    pub fn open(root: PathBuf) -> std::io::Result<Self> {
        fs::create_dir_all(&root)?;
        Self::open_existing(root)
    }

    pub fn open_existing(root: PathBuf) -> std::io::Result<Self> {
        if !root.is_dir() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotADirectory,
                "Vault folder not found",
            ));
        }
        let mut vault = Self {
            root,
            notes: BTreeMap::new(),
            folders: Vec::new(),
            images: Vec::new(),
            last_scan: 0,
            name_index: BTreeMap::new(),
            revision: 0,
        };
        vault.refresh()?;
        Ok(vault)
    }

    pub fn refresh(&mut self) -> std::io::Result<()> {
        let mut notes = BTreeMap::new();
        let mut folders = BTreeSet::new();
        let mut images = BTreeSet::new();
        let mut changed = false;
        for entry in WalkDir::new(&self.root)
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| !is_hidden_workspace_entry(e.path(), &self.root))
        {
            let Ok(entry) = entry else { continue };
            let path = entry.path();
            if entry.file_type().is_dir() {
                if path != self.root {
                    if let Ok(rel) = path.strip_prefix(&self.root) {
                        folders.insert(normalize_rel(rel));
                    }
                }
                continue;
            }
            if !entry.file_type().is_file() {
                continue;
            }
            let Ok(rel) = path.strip_prefix(&self.root) else {
                continue;
            };
            let rel = normalize_rel(rel);
            if is_image(path) {
                images.insert(rel);
                continue;
            }
            if !is_markdown(path) {
                continue;
            }
            let Ok(content) = fs::read_to_string(path) else {
                continue;
            };
            let modified = fs::metadata(path)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_secs());
            let note = match self.notes.remove(&rel) {
                Some(mut note) if note.content == content => {
                    note.modified = modified;
                    note
                }
                Some(_) | None => {
                    changed = true;
                    Note::from_source(&self.root, rel.clone(), content, modified)
                }
            };
            notes.insert(rel, note);
        }
        changed |= !self.notes.is_empty();
        let folders: Vec<String> = folders.into_iter().collect();
        let images: Vec<String> = images.into_iter().collect();
        changed |= self.folders != folders;
        changed |= self.images != images;
        self.notes = notes;
        self.folders = folders;
        self.images = images;
        self.last_scan = unix_now();
        if changed {
            self.name_index.clear();
            for note in self.notes.values() {
                index_note_name(&mut self.name_index, note);
            }
            self.bump_revision();
        }
        Ok(())
    }

    pub fn note(&self, path: &str) -> Option<&Note> {
        self.notes.get(&normalize_key(path))
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn save_note(&mut self, rel: &str, content: &str) -> std::io::Result<()> {
        let rel = normalize_key(rel);
        let changed = self
            .notes
            .get(&rel)
            .is_none_or(|note| note.content != content);
        let path = self.abs(&rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        atomic_write(&path, content.as_bytes())?;
        let modified = unix_now();
        let note = Note::from_source(&self.root, rel.clone(), content.to_owned(), modified);
        if let Some(previous) = self.notes.remove(&rel) {
            unindex_note_name(&mut self.name_index, &previous);
        }
        index_note_name(&mut self.name_index, &note);
        self.notes.insert(rel, note);
        self.last_scan = modified;
        if changed {
            self.bump_revision();
        }
        Ok(())
    }

    pub fn create_note(&mut self, requested: &str, content: &str) -> std::io::Result<String> {
        let rel = self.unique_note_path(requested);
        self.save_note(&rel, content)?;
        self.refresh()?;
        Ok(rel)
    }

    pub fn create_folder(&mut self, requested: &str) -> std::io::Result<String> {
        let rel = normalize_key(requested);
        let mut path = self.abs(&rel);
        let mut index = 2;
        while path.exists() {
            path = self.abs(&format!("{rel} {index}"));
            index += 1;
        }
        fs::create_dir_all(&path)?;
        let result = path
            .strip_prefix(&self.root)
            .map(normalize_rel)
            .unwrap_or(rel);
        self.refresh()?;
        Ok(result)
    }

    pub fn rename_note(&mut self, old: &str, requested: &str) -> std::io::Result<String> {
        let old = normalize_key(old);
        let old_path = self.abs(&old);
        let mut new_rel = normalize_key(requested);
        if !new_rel.ends_with(".md") {
            new_rel.push_str(".md");
        }
        let new_path = self.abs(&new_rel);
        if new_path.exists() && old_path != new_path {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                "A note already exists at that path",
            ));
        }
        if let Some(parent) = new_path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::rename(&old_path, &new_path)?;
        self.rewrite_wiki_links(&old, &new_rel)?;
        self.refresh()?;
        Ok(new_rel)
    }

    pub fn rename_folder(&mut self, old: &str, requested: &str) -> std::io::Result<String> {
        let old = normalize_key(old);
        let requested = normalize_key(requested);
        let old_path = self.abs(&old);
        let new_path = self.abs(&requested);
        if new_path.exists() && old_path != new_path {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                "A folder already exists at that path",
            ));
        }
        fs::rename(&old_path, &new_path)?;
        self.refresh()?;
        Ok(requested)
    }

    pub fn delete_note(&mut self, rel: &str) -> std::io::Result<()> {
        let rel = normalize_key(rel);
        let source = self.abs(&rel);
        let trash = self.root.join(".ruby").join("trash");
        fs::create_dir_all(&trash)?;
        let stamp = unix_now();
        let file_name = Path::new(&rel)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("note.md");
        let target = trash.join(format!("{stamp}-{file_name}"));
        fs::rename(source, target)?;
        if let Some(note) = self.notes.remove(&rel) {
            unindex_note_name(&mut self.name_index, &note);
            self.bump_revision();
        }
        Ok(())
    }

    pub fn delete_folder(&mut self, rel: &str) -> std::io::Result<()> {
        let rel = normalize_key(rel);
        let source = self.abs(&rel);
        let trash = self.root.join(".ruby").join("trash");
        fs::create_dir_all(&trash)?;
        let stamp = unix_now();
        let name = Path::new(&rel)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("folder");
        fs::rename(source, trash.join(format!("{stamp}-{name}")))?;
        self.refresh()?;
        Ok(())
    }

    pub fn resolve(&self, source: &str, target: &str) -> Option<String> {
        let target = decode_uri(target)
            .split('#')
            .next()
            .unwrap_or(target)
            .trim()
            .to_owned();
        if target.is_empty() {
            return Some(normalize_key(source));
        }
        let normalized = normalize_key(&target);
        if self.notes.contains_key(&normalized) {
            return Some(normalized);
        }
        let with_md = if normalized.ends_with(".md") {
            normalized.clone()
        } else {
            format!("{normalized}.md")
        };
        if self.notes.contains_key(&with_md) {
            return Some(with_md);
        }
        let source_parent = Path::new(source).parent();
        if let Some(parent) = source_parent {
            let local = normalize_rel(&parent.join(&normalized));
            let local_md = if local.ends_with(".md") {
                local.clone()
            } else {
                format!("{local}.md")
            };
            if self.notes.contains_key(&local) {
                return Some(local);
            }
            if self.notes.contains_key(&local_md) {
                return Some(local_md);
            }
        }
        self.name_index
            .get(&target.to_lowercase())
            .and_then(|paths| paths.first().cloned())
    }

    pub fn backlinks(&self, path: &str) -> Vec<&Note> {
        let key = normalize_key(path);
        let Some(target) = self.note(&key) else {
            return Vec::new();
        };
        let target_stem = file_stem(&key);
        let mut links: Vec<&Note> = self
            .notes
            .values()
            .filter(|source| source.path != key)
            .filter(|source| {
                source.links.iter().any(|link| {
                    let base = link.split('#').next().unwrap_or(link);
                    self.resolve(&source.path, base)
                        .is_some_and(|resolved| resolved == key)
                        || base.eq_ignore_ascii_case(&target.title)
                        || base.eq_ignore_ascii_case(target_stem)
                })
            })
            .collect();
        links.sort_by(|a, b| a.title.cmp(&b.title));
        links
    }

    pub fn outgoing(&self, path: &str) -> Vec<&Note> {
        let Some(note) = self.note(path) else {
            return Vec::new();
        };
        let mut seen = BTreeSet::new();
        let mut result = Vec::new();
        for link in &note.links {
            if let Some(resolved) = self.resolve(path, link) {
                if resolved != normalize_key(path) && seen.insert(resolved.clone()) {
                    if let Some(target) = self.notes.get(&resolved) {
                        result.push(target);
                    }
                }
            }
        }
        result.sort_by(|a, b| a.title.cmp(&b.title));
        result
    }

    pub fn unlinked_mentions(&self, path: &str) -> Vec<UnlinkedMention> {
        let Some(note) = self.note(path) else {
            return Vec::new();
        };
        let needle = note.title.to_lowercase();
        if needle.len() < 3 {
            return Vec::new();
        }
        let target_key = normalize_key(path);
        let mut mentions = Vec::new();
        for source in self.notes.values() {
            if source.path == target_key {
                continue;
            }
            let document = Document::parse(&source.content);
            for block in document.blocks {
                let Some(text) = self.searchable_block_text(&block.kind) else {
                    continue;
                };
                let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
                if !contains_word_phrase(&text, &needle) {
                    continue;
                }
                let snippet = if text.len() > 150 {
                    format!("{}…", &text[..safe_char_boundary(&text, 150)])
                } else {
                    text
                };
                mentions.push(UnlinkedMention {
                    note_path: source.path.clone(),
                    note_title: source.title.clone(),
                    line: block.line,
                    snippet,
                });
            }
        }
        mentions.sort_by(|a, b| {
            a.note_title
                .cmp(&b.note_title)
                .then_with(|| a.line.cmp(&b.line))
                .then_with(|| a.note_path.cmp(&b.note_path))
        });
        mentions.truncate(250);
        mentions
    }

    fn searchable_block_text(&self, block: &markdown::BlockKind) -> Option<String> {
        use markdown::{BlockKind, Inline};

        let inlines = |items: &[Inline]| {
            items
                .iter()
                .filter_map(|inline| match inline {
                    Inline::Text(value)
                    | Inline::Strong(value)
                    | Inline::Emphasis(value)
                    | Inline::Strike(value)
                    | Inline::Highlight(value)
                    | Inline::Tag(value) => Some(value.as_str()),
                    Inline::Code(_)
                    | Inline::Image { .. }
                    | Inline::LinkedImage { .. }
                    | Inline::Link { .. }
                    | Inline::WikiLink { .. } => None,
                })
                .collect::<Vec<_>>()
                .join(" ")
        };

        match block {
            BlockKind::Heading(_, items)
            | BlockKind::Paragraph(items)
            | BlockKind::Quote(items)
            | BlockKind::Bullet { body: items, .. }
            | BlockKind::Ordered { body: items, .. } => Some(inlines(items)),
            BlockKind::Callout { title, body } => Some(format!("{} {}", title, inlines(body))),
            BlockKind::Table { headers, rows } => Some(
                headers
                    .iter()
                    .chain(rows.iter().flat_map(|row| row.iter()))
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(" "),
            ),
            BlockKind::Code { .. } | BlockKind::Rule | BlockKind::Image { .. } => None,
        }
    }

    pub fn search(&self, query: &str, include_content: bool) -> Vec<SearchHit> {
        let query = query.trim();
        if query.is_empty() {
            return Vec::new();
        }
        let lower = query.to_lowercase();
        let terms: Vec<&str> = lower.split_whitespace().collect();
        let mut hits = Vec::new();
        for note in self.notes.values() {
            let path_lower = note.path.to_lowercase();
            let title_lower = note.title.to_lowercase();
            let mut title_score = 0;
            if title_lower.contains(&lower) {
                title_score += 100;
            }
            if path_lower.contains(&lower) {
                title_score += 40;
            }
            if title_score > 0 {
                hits.push(SearchHit {
                    path: note.path.clone(),
                    line: 0,
                    snippet: note.title.clone(),
                    score: title_score,
                });
            }
            if !include_content {
                continue;
            }
            for (index, line) in note.content.lines().enumerate() {
                let line_lower = line.to_lowercase();
                let score: i32 = terms
                    .iter()
                    .map(|term| if line_lower.contains(term) { 8 } else { 0 })
                    .sum();
                if score > 0 {
                    let trimmed = line.trim();
                    let snippet = if trimmed.len() > 150 {
                        format!("{}…", &trimmed[..safe_char_boundary(trimmed, 150)])
                    } else {
                        trimmed.to_owned()
                    };
                    hits.push(SearchHit {
                        path: note.path.clone(),
                        line: index + 1,
                        snippet,
                        score,
                    });
                }
            }
        }
        hits.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.path.cmp(&b.path)));
        hits.truncate(250);
        hits
    }

    pub fn tags(&self) -> BTreeMap<String, Vec<String>> {
        let mut tags: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for note in self.notes.values() {
            for tag in &note.tags {
                tags.entry(tag.clone()).or_default().push(note.path.clone());
            }
        }
        tags
    }

    pub fn graph(&self, center: Option<&str>, depth: usize) -> GraphData {
        let mut selected: BTreeSet<String> = BTreeSet::new();
        if let Some(center) = center {
            let center = normalize_key(center);
            if self.notes.contains_key(&center) {
                selected.insert(center.clone());
                let mut frontier = vec![center];
                for _ in 0..depth {
                    let mut next = Vec::new();
                    for path in frontier.drain(..) {
                        for note in self
                            .outgoing(&path)
                            .into_iter()
                            .chain(self.backlinks(&path))
                        {
                            if selected.insert(note.path.clone()) {
                                next.push(note.path.clone());
                            }
                        }
                    }
                    frontier = next;
                    if frontier.is_empty() {
                        break;
                    }
                }
            }
        } else {
            selected.extend(self.notes.keys().cloned());
        }
        let nodes: Vec<GraphNode> = selected
            .iter()
            .filter_map(|path| self.notes.get(path))
            .map(|note| GraphNode {
                path: note.path.clone(),
                title: note.title.clone(),
                degree: note.links.len(),
            })
            .collect();
        let index: BTreeMap<&str, usize> = nodes
            .iter()
            .enumerate()
            .map(|(i, n)| (n.path.as_str(), i))
            .collect();
        let mut edges = Vec::new();
        for (source_i, node) in nodes.iter().enumerate() {
            let Some(note) = self.notes.get(&node.path) else {
                continue;
            };
            for link in &note.links {
                if let Some(target) = self.resolve(&note.path, link) {
                    if let Some(&target_i) = index.get(target.as_str()) {
                        if source_i != target_i {
                            edges.push((source_i, target_i));
                        }
                    }
                }
            }
        }
        edges.sort_unstable();
        edges.dedup();
        GraphData { nodes, edges }
    }

    pub fn daily_path(&self) -> String {
        format!("Daily/{}.md", today())
    }

    pub fn ensure_daily_note(&mut self, template: Option<&str>) -> std::io::Result<String> {
        let path = self.daily_path();
        if !self.notes.contains_key(&path) {
            let date = today();
            let content = template
                .map(|t| t.replace("{{date}}", &date).replace("{{title}}", &date))
                .unwrap_or_else(|| format!("# {date}\n\n"));
            self.create_note(&path, &content)?;
        }
        Ok(path)
    }

    pub fn random_note(&self) -> Option<&Note> {
        if self.notes.is_empty() {
            return None;
        }
        let seed = unix_now() as usize;
        self.notes.values().nth(seed % self.notes.len())
    }

    pub fn abs(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }

    pub fn resolve_image(
        &self,
        source: &str,
        target: &str,
        vault_relative: bool,
    ) -> Option<PathBuf> {
        let (target, rooted) = normalize_image_target(target)?;
        let target_key = normalize_vault_path(&target);
        let mut candidates = Vec::new();
        if vault_relative || rooted {
            candidates.push(target_key.clone()?);
        } else {
            if let Some(parent) = Path::new(source).parent() {
                let local = normalize_vault_path(&format!("{}/{}", normalize_rel(parent), target));
                if let Some(local) = local {
                    candidates.push(local);
                }
            }
            if let Some(target_key) = target_key {
                candidates.push(target_key);
            }
        }

        for candidate in candidates {
            if let Some(image) = self
                .images
                .iter()
                .find(|image| image.as_str() == candidate || image.eq_ignore_ascii_case(&candidate))
            {
                return Some(self.root.join(image));
            }
        }

        if target.contains('/') {
            return None;
        }
        let name = Path::new(&target).file_name()?.to_str()?;
        let matches: Vec<&String> = self
            .images
            .iter()
            .filter(|image| {
                Path::new(image)
                    .file_name()
                    .and_then(|value| value.to_str())
                    .is_some_and(|value| value.eq_ignore_ascii_case(name))
            })
            .collect();
        (matches.len() == 1).then(|| self.root.join(matches[0]))
    }

    fn bump_revision(&mut self) {
        self.revision = self.revision.saturating_add(1);
    }

    pub fn unique_note_path(&self, requested: &str) -> String {
        let mut rel = normalize_key(requested);
        if rel.is_empty() {
            rel = "Untitled.md".to_owned();
        }
        if !rel.ends_with(".md") {
            rel.push_str(".md");
        }
        if !self.abs(&rel).exists() {
            return rel;
        }
        let stem = Path::new(&rel)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Untitled");
        let parent = Path::new(&rel)
            .parent()
            .filter(|p| !p.as_os_str().is_empty());
        for index in 2.. {
            let name = format!("{stem} {index}.md");
            let candidate = parent
                .map(|p| normalize_rel(&p.join(&name)))
                .unwrap_or(name);
            if !self.abs(&candidate).exists() {
                return candidate;
            }
        }
        unreachable!()
    }

    pub fn create_starter_vault(root: &Path) -> std::io::Result<Vault> {
        fs::create_dir_all(root.join("Notes"))?;
        fs::create_dir_all(root.join("Daily"))?;
        fs::create_dir_all(root.join("Templates"))?;
        let welcome = r#"---
title: Welcome to RubyAI Synchrony
created: today
tags:
  - ruby
  - getting-started
---

# Welcome to RubyAI Synchrony

A local workspace for you and your agents.

## Today

- [[Projects/Ruby|Project brief]]
- [[Ideas/Graph view|Connected notes]]
- [[Daily/Today|Daily note]]

> [!tip] Shared workflow
> Agents propose. You review.
"#;
        let ruby = r#"# RubyAI Synchrony

Portable Markdown, connected notes, and a review inbox.

Return to [[Welcome]] to keep exploring. #project #rust
"#;
        let graph = r#"# Graph view

Every note is a node. Every wiki link is an edge. Use the graph panel to explore local neighborhoods around the note you are editing.

Related: [[Ruby]] #idea #graph
"#;
        let template = r#"# {{date}}

## Focus

- [ ]

## Notes

"#;
        for (rel, content) in [
            ("Welcome.md", welcome),
            ("Projects/Ruby.md", ruby),
            ("Ideas/Graph view.md", graph),
            ("Templates/Daily note.md", template),
        ] {
            let path = root.join(rel);
            if !path.exists() {
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent)?;
                }
                atomic_write(&path, content.as_bytes())?;
            }
        }
        Vault::open(root.to_owned())
    }

    fn rewrite_wiki_links(&mut self, old_path: &str, new_path: &str) -> std::io::Result<()> {
        let old_path = old_path.trim_end_matches(".md");
        let new_path = new_path.trim_end_matches(".md");
        let old_title = file_stem(old_path);
        let new_title = file_stem(new_path);
        if old_path == new_path || old_path.is_empty() || new_path.is_empty() {
            return Ok(());
        }
        for note in self.notes.values() {
            let mentions_full_path =
                old_path != old_title && note.content.contains(&format!("[[{old_path}"));
            let mentions_title = note.content.contains(&format!("[[{old_title}"));
            if mentions_full_path || mentions_title {
                let path = self.abs(&note.path);
                let content = note
                    .content
                    .replace(&format!("[[{old_path}"), &format!("[[{new_path}"))
                    .replace(&format!("[[{old_title}"), &format!("[[{new_title}"));
                atomic_write(&path, content.as_bytes())?;
            }
        }
        Ok(())
    }
}

fn first_heading_or_stem(content: &str, path: &str) -> String {
    for line in markdown::strip_frontmatter(content).lines() {
        let trimmed = line.trim();
        if let Some(text) = trimmed.strip_prefix("# ") {
            return text.trim().to_owned();
        }
    }
    file_stem(path).to_owned()
}

pub fn normalize_key(path: &str) -> String {
    let normalized = path.replace('\\', "/");
    let normalized = normalized.trim_start_matches("./").trim_start_matches('/');
    normalized.to_owned()
}

fn normalize_rel(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn index_note_name(index: &mut BTreeMap<String, Vec<String>>, note: &Note) {
    let title = note.title.to_lowercase();
    let stem = file_stem(&note.path).to_lowercase();
    for (name, is_stem) in [(title.as_str(), false), (stem.as_str(), true)] {
        if name.is_empty() || (is_stem && stem == title) {
            continue;
        }
        let paths = index.entry(name.to_owned()).or_default();
        if let Err(position) = paths.binary_search(&note.path) {
            paths.insert(position, note.path.clone());
        }
    }
}

fn unindex_note_name(index: &mut BTreeMap<String, Vec<String>>, note: &Note) {
    let title = note.title.to_lowercase();
    let stem = file_stem(&note.path).to_lowercase();
    for (name, is_stem) in [(title.as_str(), false), (stem.as_str(), true)] {
        if name.is_empty() || (is_stem && stem == title) {
            continue;
        }
        let mut empty = false;
        if let Some(paths) = index.get_mut(name) {
            if let Ok(position) = paths.binary_search(&note.path) {
                paths.remove(position);
            }
            empty = paths.is_empty();
        }
        if empty {
            index.remove(name);
        }
    }
}

fn file_stem(path: &str) -> &str {
    Path::new(path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(path)
}

fn is_markdown(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("md") || ext.eq_ignore_ascii_case("markdown"))
}

fn is_image(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .is_some_and(|ext| matches!(ext.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg"))
}

fn is_hidden_workspace_entry(path: &Path, root: &Path) -> bool {
    path != root
        && path
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|name| name.starts_with('.') || name == "node_modules" || name == "target")
}

fn decode_uri(target: &str) -> String {
    target.replace("%20", " ")
}

fn normalize_image_target(target: &str) -> Option<(String, bool)> {
    let target = decode_uri(target);
    let target = target.split(['#', '?']).next()?.trim();
    if target.is_empty() || target.starts_with("data:") || target.contains("://") {
        return None;
    }
    let rooted = target.starts_with('/');
    Some((target.trim_start_matches('/').replace('\\', "/"), rooted))
}

fn normalize_vault_path(path: &str) -> Option<String> {
    let mut parts = Vec::new();
    let normalized = path.replace('\\', "/");
    for part in normalized.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

fn safe_char_boundary(text: &str, mut index: usize) -> usize {
    index = index.min(text.len());
    while index > 0 && !text.is_char_boundary(index) {
        index -= 1;
    }
    index
}

fn contains_word_phrase(text: &str, needle: &str) -> bool {
    let text = text.to_lowercase();
    let needle = needle.to_lowercase();
    text.match_indices(&needle).any(|(start, _)| {
        let before = text[..start].chars().next_back();
        let end = start + needle.len();
        let after = text[end..].chars().next();
        !before.is_some_and(|character| character.is_alphanumeric() || character == '_')
            && !after.is_some_and(|character| character.is_alphanumeric() || character == '_')
    })
}

fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("note.md");
    let temp = path.with_file_name(format!(".{file_name}.ruby-tmp"));
    fs::write(&temp, bytes)?;
    match fs::rename(&temp, path) {
        Ok(()) => Ok(()),
        Err(error) => {
            let _ = fs::remove_file(&temp);
            Err(error)
        }
    }
}

pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

pub fn today() -> String {
    #[cfg(any(unix, windows))]
    if let Some(date) = local_date() {
        return date;
    }
    let days = unix_now() / 86_400;
    civil_from_days(days as i64)
}

#[cfg(unix)]
fn local_date() -> Option<String> {
    let timestamp = unix_now() as libc::time_t;
    let mut time = std::mem::MaybeUninit::<libc::tm>::uninit();
    let result = unsafe { libc::localtime_r(&timestamp, time.as_mut_ptr()) };
    if result.is_null() {
        return None;
    }
    let time = unsafe { time.assume_init() };
    Some(format!(
        "{:04}-{:02}-{:02}",
        time.tm_year + 1900,
        time.tm_mon + 1,
        time.tm_mday
    ))
}

#[cfg(windows)]
fn local_date() -> Option<String> {
    use windows_sys::Win32::{Foundation::SYSTEMTIME, System::SystemInformation::GetLocalTime};

    let mut time = std::mem::MaybeUninit::<SYSTEMTIME>::uninit();
    // GetLocalTime fills the entire structure.
    let time = unsafe {
        GetLocalTime(time.as_mut_ptr());
        time.assume_init()
    };
    Some(format!(
        "{:04}-{:02}-{:02}",
        time.wYear, time.wMonth, time.wDay
    ))
}

fn civil_from_days(days_since_epoch: i64) -> String {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    fn temp_vault() -> (PathBuf, Vault) {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT_ID: AtomicU64 = AtomicU64::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path = env::temp_dir().join(format!(
            "ruby-vault-test-{}-{}-{id}",
            std::process::id(),
            unix_now()
        ));
        let vault = Vault::create_starter_vault(&path).unwrap();
        (path, vault)
    }

    #[test]
    fn resolves_links_and_backlinks() {
        let (path, vault) = temp_vault();
        assert_eq!(
            vault.resolve("Welcome.md", "Projects/Ruby").as_deref(),
            Some("Projects/Ruby.md")
        );
        let backlinks = vault.backlinks("Projects/Ruby.md");
        assert!(backlinks.iter().any(|n| n.path == "Welcome.md"));
        let _ = fs::remove_dir_all(path);
    }

    #[test]
    fn name_index_preserves_first_match_and_tracks_saved_titles() {
        let (path, mut vault) = temp_vault();
        vault.save_note("A.md", "# Shared title\n").unwrap();
        vault.save_note("Z.md", "# Shared title\n").unwrap();
        assert_eq!(
            vault.resolve("source.md", "shared TITLE").as_deref(),
            Some("A.md")
        );

        vault.save_note("A.md", "# Renamed title\n").unwrap();
        assert_eq!(
            vault.resolve("source.md", "shared title").as_deref(),
            Some("Z.md")
        );
        assert_eq!(
            vault.resolve("source.md", "renamed title").as_deref(),
            Some("A.md")
        );
        vault.save_note("Accent.md", "# Café\n").unwrap();
        assert_eq!(
            vault.resolve("source.md", "CAFÉ").as_deref(),
            Some("Accent.md")
        );
        let unchanged_revision = vault.revision();
        vault.save_note("Accent.md", "# Café\n").unwrap();
        assert_eq!(vault.revision(), unchanged_revision);

        let _ = fs::remove_dir_all(path);
    }

    #[test]
    fn unlinked_mentions_search_prose_and_headings_with_source_lines() {
        let (path, mut vault) = temp_vault();
        vault.save_note("Target.md", "# Codex Engine\n").unwrap();
        vault
            .save_note(
                "Source.md",
                "---\ntitle: Codex Engine\n---\n\ncodex engines are not a match\n\n# Codex Engine\n\n`Codex Engine`\n\n```text\nCodex Engine\n```\n\n[Codex Engine](Target.md)\n\nThe Codex Engine appears in prose.\n",
            )
            .unwrap();

        let mentions = vault.unlinked_mentions("Target.md");
        assert_eq!(mentions.len(), 2);
        assert_eq!(
            mentions
                .iter()
                .map(|mention| mention.line)
                .collect::<Vec<_>>(),
            vec![7, 17]
        );
        assert!(
            mentions
                .iter()
                .all(|mention| mention.note_path == "Source.md")
        );
        assert!(!mentions.iter().any(|mention| mention.line == 2));
        assert!(!mentions.iter().any(|mention| mention.line == 12));
        assert!(!mentions.iter().any(|mention| mention.line == 15));
        let _ = fs::remove_dir_all(path);
    }

    #[test]
    fn unlinked_mentions_require_word_boundaries() {
        assert!(contains_word_phrase(
            "The Codex Engine is here",
            "codex engine"
        ));
        assert!(!contains_word_phrase(
            "The Codex Engines are here",
            "codex engine"
        ));
        assert!(!contains_word_phrase(
            "MyCodex Engine is here",
            "codex engine"
        ));
    }

    #[test]
    fn creates_unique_notes_and_searches() {
        let (path, mut vault) = temp_vault();
        let first = vault
            .create_note("Notes/Idea", "# Idea\nhello ruby")
            .unwrap();
        let second = vault.create_note("Notes/Idea", "# Another").unwrap();
        assert_ne!(first, second);
        assert!(vault.search("hello", true).iter().any(|h| h.path == first));
        let _ = fs::remove_dir_all(path);
    }

    #[test]
    fn refresh_detects_same_length_external_edits_and_deletions() {
        let (path, mut vault) = temp_vault();
        let initial_revision = vault.revision();
        vault.refresh().unwrap();
        assert_eq!(vault.revision(), initial_revision);

        let note = path.join("external.md");
        fs::write(&note, "# Alpha\n[[Welcome]]").unwrap();
        vault.refresh().unwrap();
        let added_revision = vault.revision();
        assert!(added_revision > initial_revision);
        assert_eq!(vault.note("external.md").unwrap().title, "Alpha");
        let content_ptr = vault.note("external.md").unwrap().content.as_ptr();
        vault.refresh().unwrap();
        assert_eq!(vault.revision(), added_revision);
        assert_eq!(
            vault.note("external.md").unwrap().content.as_ptr(),
            content_ptr
        );
        fs::write(&note, "# Bravo\n[[Welcome]]").unwrap();
        vault.refresh().unwrap();
        assert!(vault.revision() > added_revision);
        assert_eq!(vault.note("external.md").unwrap().title, "Bravo");
        let edited_revision = vault.revision();
        fs::remove_file(note).unwrap();
        vault.refresh().unwrap();
        assert!(vault.revision() > edited_revision);
        assert!(vault.note("external.md").is_none());

        let deleted_revision = vault.revision();
        fs::create_dir(path.join("empty-folder")).unwrap();
        vault.refresh().unwrap();
        let folder_revision = vault.revision();
        assert!(folder_revision > deleted_revision);
        vault.refresh().unwrap();
        assert_eq!(vault.revision(), folder_revision);
        let _ = fs::remove_dir_all(path);
    }

    #[test]
    fn indexes_supported_image_assets_without_treating_them_as_notes() {
        let path = env::temp_dir().join(format!(
            "ruby-vault-image-test-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(path.join("assets")).unwrap();
        fs::write(
            path.join("assets/ruby.png"),
            include_bytes!("../assets/ruby.png"),
        )
        .unwrap();
        fs::write(path.join("assets/ignored.txt"), b"not an image").unwrap();
        fs::write(path.join("Note.md"), "# Note\n").unwrap();

        let vault = Vault::open_existing(path.clone()).unwrap();
        assert_eq!(vault.images, vec!["assets/ruby.png"]);
        assert!(vault.notes.contains_key("Note.md"));
        assert!(!vault.notes.contains_key("assets/ruby.png"));
        assert!(vault.folders.contains(&"assets".to_owned()));

        let _ = fs::remove_dir_all(path);
    }

    #[test]
    fn resolves_images_relative_to_notes_and_by_unique_name() {
        let path = env::temp_dir().join(format!(
            "ruby-vault-image-resolution-test-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(path.join("assets")).unwrap();
        fs::create_dir_all(path.join("Projects")).unwrap();
        fs::write(
            path.join("assets/ruby.png"),
            include_bytes!("../assets/ruby.png"),
        )
        .unwrap();
        fs::write(path.join("Projects/Note.md"), "# Note\n").unwrap();

        let vault = Vault::open_existing(path.clone()).unwrap();
        assert_eq!(
            vault.resolve_image("Projects/Note.md", "../assets/ruby.png", false),
            Some(path.join("assets/ruby.png"))
        );
        assert_eq!(
            vault.resolve_image("Projects/Note.md", "assets/ruby.png", true),
            Some(path.join("assets/ruby.png"))
        );
        assert_eq!(
            vault.resolve_image("Projects/Note.md", "ruby.png", true),
            Some(path.join("assets/ruby.png"))
        );
        assert_eq!(
            vault.resolve_image("Projects/Note.md", "/assets/ruby.png", false),
            Some(path.join("assets/ruby.png"))
        );
        assert!(
            vault
                .resolve_image("Projects/Note.md", "../../outside.png", false)
                .is_none()
        );

        let _ = fs::remove_dir_all(path);
    }

    #[test]
    fn rename_rewrites_wiki_links() {
        let (path, mut vault) = temp_vault();
        vault
            .rename_note("Projects/Ruby.md", "Projects/Rust")
            .unwrap();
        let welcome = vault.note("Welcome.md").unwrap();
        assert!(welcome.content.contains("[[Projects/Rust|Project brief]]"));
        let _ = fs::remove_dir_all(path);
    }
}
