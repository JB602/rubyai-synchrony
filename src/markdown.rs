use std::path::Path;

use eframe::egui::{self, RichText, Stroke};

use crate::theme::Palette;

#[derive(Clone, Debug, PartialEq)]
pub enum Inline {
    Text(String),
    Strong(String),
    Emphasis(String),
    Strike(String),
    Highlight(String),
    Code(String),
    Link { label: String, target: String },
    WikiLink { label: String, target: String },
    Tag(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub kind: BlockKind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum BlockKind {
    Heading(u8, Vec<Inline>),
    Paragraph(Vec<Inline>),
    Quote(Vec<Inline>),
    Callout {
        title: String,
        body: Vec<Inline>,
    },
    Bullet {
        depth: usize,
        body: Vec<Inline>,
        checked: Option<bool>,
    },
    Ordered {
        depth: usize,
        number: usize,
        body: Vec<Inline>,
    },
    Code {
        language: String,
        source: String,
    },
    Table {
        headers: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    Rule,
    Image {
        target: String,
        alt: String,
        vault_relative: bool,
    },
}

#[derive(Clone, Debug, Default)]
pub struct Document {
    pub blocks: Vec<Block>,
    pub headings: Vec<(u8, String)>,
    pub tags: Vec<String>,
    pub links: Vec<String>,
    pub embeds: Vec<String>,
}

#[derive(Clone, Debug)]
pub enum MarkdownAction {
    OpenNote(String),
    OpenUrl(String),
}

impl Document {
    pub fn parse(source: &str) -> Self {
        let source = strip_frontmatter(source);
        let mut doc = Self::default();
        let lines: Vec<&str> = source.lines().collect();
        let mut i = 0;

        while i < lines.len() {
            let raw = lines[i];
            let line = raw.trim();

            if line.is_empty() {
                i += 1;
                continue;
            }

            if line.starts_with("```") || line.starts_with("~~~") {
                let fence = &line[..3];
                let language = line[3..].trim().to_owned();
                let mut code = Vec::new();
                i += 1;
                while i < lines.len() && !lines[i].trim_start().starts_with(fence) {
                    code.push(lines[i]);
                    i += 1;
                }
                doc.blocks.push(Block {
                    kind: BlockKind::Code {
                        language,
                        source: code.join("\n"),
                    },
                });
                i += usize::from(i < lines.len());
                continue;
            }

            if let Some((level, text)) = parse_heading(line) {
                let inlines = parse_inlines(text);
                doc.headings.push((level, plain_text(&inlines)));
                doc.blocks.push(Block {
                    kind: BlockKind::Heading(level, inlines),
                });
                i += 1;
                continue;
            }

            if is_rule(line) {
                doc.blocks.push(Block {
                    kind: BlockKind::Rule,
                });
                i += 1;
                continue;
            }

            if let Some((alt, target, vault_relative)) = parse_image(line) {
                doc.embeds.push(target.clone());
                doc.blocks.push(Block {
                    kind: BlockKind::Image {
                        target,
                        alt,
                        vault_relative,
                    },
                });
                i += 1;
                continue;
            }

            if line.starts_with('>') {
                let text = line.trim_start_matches('>').trim();
                if let Some(callout) = text.strip_prefix("[!") {
                    if let Some(end) = callout.find(']') {
                        let title = callout[..end].to_owned();
                        let initial = callout[end + 1..].trim();
                        let mut body = if initial.is_empty() {
                            Vec::new()
                        } else {
                            vec![initial.to_owned()]
                        };
                        i += 1;
                        while i < lines.len() && lines[i].trim_start().starts_with('>') {
                            body.push(lines[i].trim_start_matches('>').trim().to_owned());
                            i += 1;
                        }
                        let joined = body.join(" ");
                        let inlines = parse_inlines(&joined);
                        collect_inline_metadata(&inlines, &mut doc);
                        doc.blocks.push(Block {
                            kind: BlockKind::Callout {
                                title,
                                body: inlines,
                            },
                        });
                        continue;
                    }
                }
                let inlines = parse_inlines(text);
                collect_inline_metadata(&inlines, &mut doc);
                doc.blocks.push(Block {
                    kind: BlockKind::Quote(inlines),
                });
                i += 1;
                continue;
            }

            if line.contains('|') && i + 1 < lines.len() && is_table_separator(lines[i + 1].trim())
            {
                let headers = split_table_row(line);
                let mut rows = Vec::new();
                i += 2;
                while i < lines.len() && lines[i].contains('|') && !lines[i].trim().is_empty() {
                    rows.push(split_table_row(lines[i]));
                    i += 1;
                }
                doc.blocks.push(Block {
                    kind: BlockKind::Table { headers, rows },
                });
                continue;
            }

            if let Some((depth, body, checked)) = parse_list_item(line) {
                let inlines = parse_inlines(body);
                collect_inline_metadata(&inlines, &mut doc);
                doc.blocks.push(Block {
                    kind: BlockKind::Bullet {
                        depth,
                        body: inlines,
                        checked,
                    },
                });
                i += 1;
                continue;
            }

            if let Some((depth, number, body)) = parse_ordered_item(line) {
                let inlines = parse_inlines(body);
                collect_inline_metadata(&inlines, &mut doc);
                doc.blocks.push(Block {
                    kind: BlockKind::Ordered {
                        depth,
                        number,
                        body: inlines,
                    },
                });
                i += 1;
                continue;
            }

            let inlines = parse_inlines(line);
            collect_inline_metadata(&inlines, &mut doc);
            doc.blocks.push(Block {
                kind: BlockKind::Paragraph(inlines),
            });
            i += 1;
        }

        doc.tags.sort();
        doc.tags.dedup();
        doc.links.sort();
        doc.links.dedup();
        doc
    }
}

fn collect_inline_metadata(inlines: &[Inline], doc: &mut Document) {
    for inline in inlines {
        match inline {
            Inline::WikiLink { target, .. } => doc.links.push(target.clone()),
            Inline::Link { target, .. } if !target.starts_with("http") => {
                doc.links.push(target.clone())
            }
            Inline::Tag(tag) => doc.tags.push(tag.clone()),
            _ => {}
        }
    }
}

pub fn strip_frontmatter(source: &str) -> &str {
    if let Some(rest) = source
        .strip_prefix("---\n")
        .or_else(|| source.strip_prefix("---\r\n"))
    {
        if let Some(end) = rest.find("\n---") {
            let after = end + 4;
            return rest
                .get(after..)
                .unwrap_or("")
                .trim_start_matches(['\r', '\n']);
        }
    }
    source
}

pub fn slides(source: &str) -> Vec<String> {
    let mut slides = Vec::new();
    let mut current = Vec::new();
    for line in strip_frontmatter(source).lines() {
        if line.trim() == "---" {
            let slide = current.join("\n").trim().to_owned();
            if !slide.is_empty() {
                slides.push(slide);
            }
            current.clear();
        } else {
            current.push(line);
        }
    }
    let slide = current.join("\n").trim().to_owned();
    if !slide.is_empty() {
        slides.push(slide);
    }
    if slides.is_empty() {
        slides.push("# Empty slide".to_owned());
    }
    slides
}

pub fn parse_properties(source: &str) -> Vec<(String, String)> {
    let mut result = Vec::new();
    let Some(rest) = source
        .strip_prefix("---\n")
        .or_else(|| source.strip_prefix("---\r\n"))
    else {
        return result;
    };
    let Some(end) = rest.find("\n---") else {
        return result;
    };
    for line in rest[..end].lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('-') {
            continue;
        }
        if let Some((key, value)) = line.split_once(':') {
            let value = value.trim().trim_matches(['"', '\'']);
            result.push((key.trim().to_owned(), value.to_owned()));
        }
    }
    result
}

pub fn parse_inlines(source: &str) -> Vec<Inline> {
    let mut out = Vec::new();
    let mut text = String::new();
    let mut i = 0;
    let chars: Vec<char> = source.chars().collect();

    let flush = |out: &mut Vec<Inline>, text: &mut String| {
        if !text.is_empty() {
            out.push(Inline::Text(std::mem::take(text)));
        }
    };

    while i < chars.len() {
        let rest: String = chars[i..].iter().collect();
        if rest.starts_with("[[") {
            if let Some(end) = rest.find("]]") {
                let inner = &rest[2..end];
                let (target, label) = inner.split_once('|').unwrap_or((inner, inner));
                flush(&mut out, &mut text);
                out.push(Inline::WikiLink {
                    label: label.trim().to_owned(),
                    target: target.split('#').next().unwrap_or(target).trim().to_owned(),
                });
                i += rest[..end + 2].chars().count();
                continue;
            }
        }
        if rest.starts_with("![") {
            if let Some(close) = rest.find("](") {
                if let Some(end) = rest[close + 2..].find(')') {
                    let alt = &rest[2..close];
                    let target = &rest[close + 2..close + 2 + end];
                    flush(&mut out, &mut text);
                    out.push(Inline::Link {
                        label: format!("Image: {alt}"),
                        target: target.to_owned(),
                    });
                    i += rest[..close + 2 + end + 1].chars().count();
                    continue;
                }
            }
        }
        if rest.starts_with('[') {
            if let Some(close) = rest.find("](") {
                if let Some(end) = rest[close + 2..].find(')') {
                    let label = &rest[1..close];
                    let target = &rest[close + 2..close + 2 + end];
                    flush(&mut out, &mut text);
                    out.push(Inline::Link {
                        label: label.to_owned(),
                        target: target.to_owned(),
                    });
                    i += rest[..close + 2 + end + 1].chars().count();
                    continue;
                }
            }
        }
        if rest.starts_with('`') {
            if let Some(end) = rest[1..].find('`') {
                flush(&mut out, &mut text);
                out.push(Inline::Code(rest[1..end + 1].to_owned()));
                i += end + 2;
                continue;
            }
        }
        if rest.starts_with("**") || rest.starts_with("__") {
            let delim = &rest[..2];
            if let Some(end) = rest[2..].find(delim) {
                flush(&mut out, &mut text);
                out.push(Inline::Strong(rest[2..end + 2].to_owned()));
                i += end + 4;
                continue;
            }
        }
        if rest.starts_with("~~") {
            if let Some(end) = rest[2..].find("~~") {
                flush(&mut out, &mut text);
                out.push(Inline::Strike(rest[2..end + 2].to_owned()));
                i += end + 4;
                continue;
            }
        }
        if rest.starts_with("==") {
            if let Some(end) = rest[2..].find("==") {
                flush(&mut out, &mut text);
                out.push(Inline::Highlight(rest[2..end + 2].to_owned()));
                i += end + 4;
                continue;
            }
        }
        if rest.starts_with('*') || rest.starts_with('_') {
            let delim = chars[i];
            if let Some(end) = rest[1..].find(delim) {
                flush(&mut out, &mut text);
                out.push(Inline::Emphasis(rest[1..end + 1].to_owned()));
                i += end + 2;
                continue;
            }
        }
        if chars[i] == '#' {
            if i == 0 || chars[i - 1].is_whitespace() {
                let tag: String = chars[i + 1..]
                    .iter()
                    .take_while(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '/'))
                    .collect();
                if tag.len() > 1 {
                    flush(&mut out, &mut text);
                    let tag_len = tag.chars().count();
                    out.push(Inline::Tag(tag));
                    i += tag_len + 1;
                    continue;
                }
            }
        }
        text.push(chars[i]);
        i += 1;
    }
    flush(&mut out, &mut text);
    out
}

pub(crate) fn parse_heading(line: &str) -> Option<(u8, &str)> {
    let count = line.chars().take_while(|c| *c == '#').count();
    if (1..=6).contains(&count) && line.chars().nth(count) == Some(' ') {
        Some((count as u8, line[count..].trim()))
    } else {
        None
    }
}

pub(crate) fn is_rule(line: &str) -> bool {
    line.len() >= 3
        && (line.chars().all(|c| c == '-')
            || line.chars().all(|c| c == '*')
            || line.chars().all(|c| c == '_'))
}

fn parse_image(line: &str) -> Option<(String, String, bool)> {
    let line = line.trim();
    if !line.starts_with("![") {
        return None;
    }
    if let Some(inner) = line.strip_prefix("![[") {
        let target = inner.strip_suffix("]]")?;
        let target = target.split('|').next().unwrap_or(target).trim();
        let alt = Path::new(target)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(target);
        return Some((alt.to_owned(), target.to_owned(), true));
    }
    let close = line.find("](")?;
    let end = line[close + 2..].find(')')?;
    Some((
        line[2..close].to_owned(),
        line[close + 2..close + 2 + end].to_owned(),
        false,
    ))
}

fn is_table_separator(line: &str) -> bool {
    line.contains('-')
        && line.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '))
        && line.matches('|').count() >= 2
}

fn split_table_row(line: &str) -> Vec<String> {
    line.trim()
        .trim_matches('|')
        .split('|')
        .map(|s| s.trim().to_owned())
        .collect()
}

fn leading_spaces(line: &str) -> usize {
    line.chars().take_while(|c| *c == ' ' || *c == '\t').count()
}

fn parse_list_item(line: &str) -> Option<(usize, &str, Option<bool>)> {
    let spaces = leading_spaces(line);
    let trimmed = line.trim_start();
    let depth = spaces / 2;
    let rest = trimmed
        .strip_prefix("- ")
        .or_else(|| trimmed.strip_prefix("* "))
        .or_else(|| trimmed.strip_prefix("+ "))?;
    if let Some(task) = rest.strip_prefix("[ ] ") {
        Some((depth, task, Some(false)))
    } else if let Some(task) = rest
        .strip_prefix("[x] ")
        .or_else(|| rest.strip_prefix("[X] "))
    {
        Some((depth, task, Some(true)))
    } else {
        Some((depth, rest, None))
    }
}

fn parse_ordered_item(line: &str) -> Option<(usize, usize, &str)> {
    let spaces = leading_spaces(line);
    let trimmed = line.trim_start();
    let dot = trimmed.find(". ")?;
    let number = trimmed[..dot].parse().ok()?;
    Some((spaces / 2, number, &trimmed[dot + 2..]))
}

pub fn plain_text(inlines: &[Inline]) -> String {
    let mut text = String::new();
    for inline in inlines {
        match inline {
            Inline::Text(v)
            | Inline::Strong(v)
            | Inline::Emphasis(v)
            | Inline::Strike(v)
            | Inline::Highlight(v)
            | Inline::Code(v)
            | Inline::Tag(v) => text.push_str(v),
            Inline::Link { label, .. } | Inline::WikiLink { label, .. } => text.push_str(label),
        }
    }
    text
}

pub fn render(
    ui: &mut egui::Ui,
    source: &str,
    p: &Palette,
    vault: Option<&crate::vault::Vault>,
    source_path: &str,
    reader_font_size: f32,
) -> Vec<MarkdownAction> {
    let reader_scale = reader_font_size.clamp(10.0, 32.0) / 16.0;
    let scaled = |base: f32| base * reader_scale;
    let doc = Document::parse(source);
    let mut actions = Vec::new();
    ui.add_space(6.0);

    for block in &doc.blocks {
        match &block.kind {
            BlockKind::Heading(level, inlines) => {
                let size = scaled(match level {
                    1 => 34.0,
                    2 => 26.0,
                    3 => 20.0,
                    4 => 18.0,
                    _ => 16.0,
                });
                ui.add_space(if *level == 1 { 2.0 } else { 12.0 });
                let start = ui.cursor().left();
                render_inlines(ui, inlines, p, size, true, &mut actions);
                if *level <= 2 {
                    let y = ui.cursor().top() - 4.0;
                    let width = ui.available_width();
                    ui.painter()
                        .hline(start..=(start + width), y, Stroke::new(1.0, p.border));
                    let ink = width.min(if *level == 1 { 36.0 } else { 17.0 });
                    ui.painter()
                        .hline(start..=(start + ink), y, Stroke::new(2.0, p.accent));
                }
                ui.add_space(8.0);
            }
            BlockKind::Paragraph(inlines) => {
                render_inlines(ui, inlines, p, scaled(16.0), false, &mut actions);
                ui.add_space(8.0);
            }
            BlockKind::Quote(inlines) => {
                let quote = egui::Frame::new()
                    .fill(p.panel_alt)
                    .inner_margin(egui::Margin::symmetric(14, 9))
                    .show(ui, |ui| {
                        ui.visuals_mut().override_text_color = Some(p.muted);
                        render_inlines(ui, inlines, p, scaled(15.0), false, &mut actions);
                    });
                let rect = quote.response.rect;
                ui.painter().vline(
                    rect.left() + 1.0,
                    rect.y_range(),
                    Stroke::new(2.0, p.accent),
                );
                ui.add_space(5.0);
            }
            BlockKind::Callout { title, body } => {
                egui::Frame::new()
                    .fill(p.accent_soft)
                    .stroke(Stroke::new(1.0, p.accent))
                    .inner_margin(12.0)
                    .corner_radius(egui::CornerRadius::same(2))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(format!("> {title}"))
                                .monospace()
                                .size(scaled(15.0))
                                .color(p.accent)
                                .strong(),
                        );
                        render_inlines(ui, body, p, scaled(15.0), false, &mut actions);
                    });
                ui.add_space(5.0);
            }
            BlockKind::Bullet {
                depth,
                body,
                checked,
            } => {
                ui.horizontal(|ui| {
                    ui.add_space(*depth as f32 * 20.0);
                    if let Some(checked) = checked {
                        let (slot, _) =
                            ui.allocate_exact_size(egui::vec2(14.0, 18.0), egui::Sense::hover());
                        let tick =
                            egui::Rect::from_center_size(slot.center(), egui::Vec2::splat(12.0));
                        let ink = if *checked { p.success } else { p.muted };
                        ui.painter().rect_stroke(
                            tick,
                            2.0,
                            Stroke::new(1.0, ink),
                            egui::StrokeKind::Inside,
                        );
                        if *checked {
                            ui.painter().add(egui::Shape::line(
                                vec![
                                    tick.center() + egui::vec2(-3.0, 0.0),
                                    tick.center() + egui::vec2(-1.0, 2.0),
                                    tick.center() + egui::vec2(3.0, -2.0),
                                ],
                                Stroke::new(1.3, ink),
                            ));
                        }
                    } else {
                        let (mark, _) =
                            ui.allocate_exact_size(egui::vec2(9.0, 18.0), egui::Sense::hover());
                        ui.painter().rect_filled(
                            egui::Rect::from_center_size(mark.center(), egui::Vec2::splat(4.0)),
                            0.0,
                            p.accent,
                        );
                    }
                    ui.add_space(5.0);
                    render_inlines(ui, body, p, scaled(15.5), false, &mut actions);
                });
            }
            BlockKind::Ordered {
                depth,
                number,
                body,
            } => {
                ui.horizontal(|ui| {
                    ui.add_space(*depth as f32 * 20.0);
                    ui.label(
                        RichText::new(format!("{number}."))
                            .color(p.accent)
                            .monospace()
                            .size(scaled(15.5)),
                    );
                    render_inlines(ui, body, p, scaled(15.5), false, &mut actions);
                });
            }
            BlockKind::Code { language, source } => {
                egui::Frame::new()
                    .fill(p.panel_alt)
                    .stroke(Stroke::new(1.0, p.border))
                    .inner_margin(egui::Margin::symmetric(12, 9))
                    .corner_radius(egui::CornerRadius::same(2))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "/ {}",
                                    if language.is_empty() {
                                        "code"
                                    } else {
                                        language
                                    }
                                ))
                                .monospace()
                                .size(scaled(12.0))
                                .color(p.faint),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.small_button("copy").clicked() {
                                        ui.ctx().copy_text(source.clone());
                                    }
                                },
                            );
                        });
                        ui.add(
                            egui::Label::new(
                                RichText::new(source)
                                    .monospace()
                                    .size(scaled(14.0))
                                    .color(p.text),
                            )
                            .selectable(true),
                        );
                    });
                ui.add_space(7.0);
            }
            BlockKind::Table { headers, rows } => {
                egui::Grid::new(format!("table-{}", ui.next_auto_id().value()))
                    .striped(true)
                    .min_col_width(90.0)
                    .show(ui, |ui| {
                        for header in headers {
                            ui.label(
                                RichText::new(header)
                                    .strong()
                                    .size(scaled(15.0))
                                    .color(p.text),
                            );
                        }
                        ui.end_row();
                        for row in rows {
                            for cell in row {
                                ui.label(RichText::new(cell).size(scaled(15.0)).color(p.muted));
                            }
                            ui.end_row();
                        }
                    });
                ui.add_space(7.0);
            }
            BlockKind::Rule => {
                ui.add_space(5.0);
                ui.separator();
                ui.add_space(5.0);
            }
            BlockKind::Image {
                target,
                alt,
                vault_relative,
            } => {
                if !render_image(
                    ui,
                    vault,
                    source_path,
                    target,
                    alt,
                    *vault_relative,
                    scaled(11.0),
                    p,
                ) {
                    egui::Frame::new()
                        .fill(p.panel_alt)
                        .inner_margin(16.0)
                        .corner_radius(egui::CornerRadius::same(7))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(format!("Image: {alt}"))
                                    .size(scaled(11.0))
                                    .color(p.muted),
                            );
                            ui.label(RichText::new(target).size(scaled(11.0)).color(p.faint));
                        });
                }
                ui.add_space(7.0);
            }
        }
    }
    ui.add_space(70.0);
    actions
}

fn render_image(
    ui: &mut egui::Ui,
    vault: Option<&crate::vault::Vault>,
    source_path: &str,
    target: &str,
    alt: &str,
    vault_relative: bool,
    alt_size: f32,
    p: &Palette,
) -> bool {
    let Some(vault) = vault else { return false };
    let Some(path) = vault.resolve_image(source_path, target, vault_relative) else {
        return false;
    };
    let Ok(metadata) = std::fs::metadata(&path) else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    let cache_id = egui::Id::unique(("ruby-markdown-image", &path, metadata.modified().ok()));
    let texture = if let Some(texture) = ui
        .ctx()
        .data(|data| data.get_temp::<egui::TextureHandle>(cache_id))
    {
        texture
    } else {
        let Ok(bytes) = std::fs::read(&path) else {
            return false;
        };
        let Ok(image) = image::load_from_memory(&bytes) else {
            return false;
        };
        let rgba = image.to_rgba8();
        let (width, height) = rgba.dimensions();
        let color_image = egui::ColorImage::from_rgba_unmultiplied(
            [width as usize, height as usize],
            rgba.as_raw(),
        );
        let texture = ui.ctx().load_texture(
            path.to_string_lossy(),
            color_image,
            egui::TextureOptions::LINEAR,
        );
        ui.ctx()
            .data_mut(|data| data.insert_temp(cache_id, texture.clone()));
        texture
    };
    let size = texture.resolution_vec2();
    let max_width = ui.available_width().min(900.0);
    let scale = (max_width / size.x).min(1.0);
    ui.add(
        egui::Image::new((texture.id(), size * scale))
            .corner_radius(egui::CornerRadius::same(7))
            .alt_text(alt),
    );
    if !alt.is_empty() && alt != target {
        ui.label(RichText::new(alt).size(alt_size).color(p.faint));
    }
    true
}

fn render_inlines(
    ui: &mut egui::Ui,
    inlines: &[Inline],
    p: &Palette,
    size: f32,
    heading: bool,
    actions: &mut Vec<MarkdownAction>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for inline in inlines {
            match inline {
                Inline::Text(text) => {
                    let mut rt = RichText::new(text).size(size).color(p.text);
                    if heading {
                        rt = rt.family(crate::theme::reader_heading());
                    }
                    ui.label(rt);
                }
                Inline::Strong(text) => {
                    ui.label(RichText::new(text).size(size).strong().color(p.text));
                }
                Inline::Emphasis(text) => {
                    ui.label(RichText::new(text).size(size).italics().color(p.text));
                }
                Inline::Strike(text) => {
                    ui.label(
                        RichText::new(text)
                            .size(size)
                            .strikethrough()
                            .color(p.muted),
                    );
                }
                Inline::Highlight(text) => {
                    ui.label(
                        RichText::new(text)
                            .size(size)
                            .background_color(p.accent_soft)
                            .color(p.text),
                    );
                }
                Inline::Code(text) => {
                    ui.label(
                        RichText::new(format!(" {text} "))
                            .monospace()
                            .size(size - 1.0)
                            .background_color(p.panel_alt)
                            .color(p.accent),
                    );
                }
                Inline::Link { label, target } => {
                    let response = ui
                        .add(
                            egui::Label::new(
                                RichText::new(label).size(size).color(p.accent).underline(),
                            )
                            .sense(egui::Sense::click()),
                        )
                        .on_hover_text(target);
                    if response.clicked() {
                        if target.starts_with("http://") || target.starts_with("https://") {
                            actions.push(MarkdownAction::OpenUrl(target.clone()));
                        } else {
                            actions.push(MarkdownAction::OpenNote(target.clone()));
                        }
                    }
                }
                Inline::WikiLink { label, target } => {
                    let response = ui
                        .add(
                            egui::Label::new(
                                RichText::new(label).size(size).color(p.accent).underline(),
                            )
                            .sense(egui::Sense::click()),
                        )
                        .on_hover_text(format!("Open {target}"));
                    if response.clicked() {
                        actions.push(MarkdownAction::OpenNote(target.clone()));
                    }
                }
                Inline::Tag(tag) => {
                    ui.label(
                        RichText::new(format!("{tag} "))
                            .size(size - 2.0)
                            .color(p.accent)
                            .background_color(p.accent_soft),
                    );
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_links_tags_and_longest_inline_markers() {
        let doc =
            Document::parse("# Hello\n\nA **bold** [[Target|name]] and #ruby/tips with `code`.");
        assert_eq!(doc.headings[0], (1, "Hello".to_owned()));
        assert_eq!(doc.links, vec!["Target"]);
        assert_eq!(doc.tags, vec!["ruby/tips"]);
        assert!(doc.blocks.iter().any(|b| matches!(&b.kind, BlockKind::Paragraph(i) if i.iter().any(|x| matches!(x, Inline::Strong(v) if v == "bold")))));
    }

    #[test]
    fn strips_yaml_properties() {
        let source = "---\ntitle: Idea\ntags: [one, two]\n---\n# Body";
        assert_eq!(
            parse_properties(source),
            vec![
                ("title".into(), "Idea".into()),
                ("tags".into(), "[one, two]".into()),
            ]
        );
        assert!(!Document::parse(source).blocks.is_empty());
    }

    #[test]
    fn parses_tasks_and_code() {
        let doc = Document::parse("- [x] done\n- [ ] todo\n\n```rust\nlet x = 1;\n```");
        assert!(matches!(
            doc.blocks[0].kind,
            BlockKind::Bullet {
                checked: Some(true),
                ..
            }
        ));
        assert!(
            matches!(&doc.blocks[2].kind, BlockKind::Code { language, .. } if language == "rust")
        );
    }

    #[test]
    fn creates_slides_from_horizontal_rules() {
        let deck = slides("# One\n\n---\n\n## Two\n\n---\n\n## Three");
        assert_eq!(deck.len(), 3);
        assert!(deck[1].contains("## Two"));
    }
}
