use eframe::egui::{
    self, Align, Align2, Color32, FontId, Margin, Rect, ScrollArea, Shape, Stroke, TextEdit, Ui,
    pos2,
    text::{CCursor, CCursorRange, LayoutJob, TextFormat},
    vec2,
};

use crate::{markdown, theme::Palette};

pub fn show(
    ui: &mut Ui,
    p: &Palette,
    path: &str,
    buffer: &mut String,
    readable: bool,
    numbered: bool,
    font_size: f32,
    jump: Option<usize>,
) -> Option<usize> {
    let font_size = font_size.clamp(10.0, 32.0);
    let mut landed = None;
    ScrollArea::vertical()
        .id_salt(("editor", path))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let width = ui.available_width();
            let margin = if readable {
                ((width - 806.0) * 0.5).max(15.0)
            } else {
                15.0
            };
            ui.add_space(22.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(margin);
                let gutter = if numbered {
                    let digits = (buffer.bytes().filter(|&b| b == b'\n').count() + 1).ilog10() + 1;
                    15.0 + 7.0 * digits.max(3) as f32
                } else {
                    0.0
                };
                let column = (width - 2.0 * margin).max(1.0);
                let (gutter_rect, _) =
                    ui.allocate_exact_size(vec2(gutter, 0.0), egui::Sense::hover());
                let padding = if numbered { 12.0 } else { 0.0 };
                ui.add_space(padding);
                let mut layout = |ui: &Ui, text: &dyn egui::TextBuffer, wrap| {
                    ui.fonts_mut(|f| f.layout_job(highlight(text.as_str(), wrap, p, font_size)))
                };
                let painter = ui.painter().clone();
                let active_ink = painter.add(Shape::Noop);
                let editor_id = ui.make_persistent_id(("source", path));
                let editor = TextEdit::multiline(buffer)
                    .id(editor_id)
                    .font(FontId::monospace(font_size))
                    .desired_width((column - gutter - padding).max(1.0))
                    .desired_rows(18)
                    .frame(egui::Frame::NONE)
                    .hint_text("Write a note...")
                    .margin(Margin::symmetric(if numbered { 10 } else { 0 }, 0))
                    .layouter(&mut layout)
                    .show(ui);

                let mut cursor = editor
                    .cursor_range
                    .filter(|_| editor.response.has_focus())
                    .map(|c| c.primary);
                if let Some(line) = jump {
                    let target = CCursor::new(line_start(buffer, line));
                    let mut state = editor.state;
                    state.cursor.set_char_range(Some(CCursorRange::one(target)));
                    state.store(ui.ctx(), editor_id);
                    editor.response.request_focus();
                    cursor = Some(target);
                    ui.scroll_to_rect(
                        editor
                            .galley
                            .pos_from_cursor(target)
                            .translate(editor.galley_pos.to_vec2()),
                        Some(Align::Center),
                    );
                    landed = Some(line);
                }
                let rows = &editor.galley.rows;
                let y = editor.galley_pos.y;
                let current_row = cursor.map(|c| editor.galley.layout_from_cursor(c).row);
                if let Some(row) = current_row.and_then(|i| rows.get(i)) {
                    painter.set(
                        active_ink,
                        Shape::rect_filled(
                            Rect::from_min_max(
                                pos2(gutter_rect.left(), y + row.pos.y),
                                pos2(gutter_rect.left() + column, y + row.pos.y + row.size.y),
                            ),
                            3.0,
                            p.panel,
                        ),
                    );
                }
                if numbered {
                    let x = gutter_rect.right();
                    let clip = painter.clip_rect();
                    let bottom = (y + editor.galley.size().y.max(editor.response.rect.height()))
                        .min(clip.bottom());
                    if bottom > y.max(clip.top()) {
                        painter.vline(x, y.max(clip.top())..=bottom, Stroke::new(1.0, p.border));
                    }
                    let active_line = current_row
                        .map(|i| 1 + rows[..i].iter().filter(|r| r.ends_with_newline).count());
                    let first = rows.partition_point(|r| y + r.pos.y + r.size.y < clip.top());
                    let mut line = 1 + rows[..first].iter().filter(|r| r.ends_with_newline).count();
                    for (i, row) in rows.iter().enumerate().skip(first) {
                        let top = y + row.pos.y;
                        if top > clip.bottom() {
                            break;
                        }
                        if i == 0 || rows[i - 1].ends_with_newline {
                            painter.text(
                                pos2(x - 9.0, top + row.size.y * 0.5),
                                Align2::RIGHT_CENTER,
                                line.to_string(),
                                FontId::monospace((font_size * 0.78).max(8.0)),
                                if active_line == Some(line) {
                                    p.accent
                                } else {
                                    p.faint
                                },
                            );
                        }
                        line += usize::from(row.ends_with_newline);
                    }
                }
            });
            ui.add_space(80.0);
        });
    landed
}

fn line_start(text: &str, line: usize) -> usize {
    let mut remaining = line.saturating_sub(1);
    for (i, c) in text.chars().enumerate() {
        if remaining == 0 {
            return i;
        }
        remaining -= usize::from(c == '\n');
    }
    text.chars().count()
}

fn highlight(text: &str, wrap: f32, p: &Palette, font_size: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap;
    let line_height = (font_size * 1.55).max(16.0);
    job.first_row_min_height = line_height;
    let frontmatter = text.len() - markdown::strip_frontmatter(text).len();
    let mut fence = None;
    let mut offset = 0;
    for raw in text.split_inclusive('\n') {
        let line = raw.trim_start();
        let marker = ["```", "~~~"]
            .into_iter()
            .find(|mark| line.starts_with(mark));
        if let Some(active) = fence {
            let closing = marker == Some(active);
            if closing {
                fence = None;
            }
            append(
                &mut job,
                raw,
                if closing { p.accent } else { p.success },
                font_size,
            );
        } else if offset < frontmatter {
            if line.trim_end() == "---" {
                append(&mut job, raw, p.accent, font_size);
            } else if let Some(colon) = raw.find(':') {
                append(&mut job, &raw[..=colon], p.success, font_size);
                append(&mut job, &raw[colon + 1..], p.muted, font_size);
            } else {
                append(&mut job, raw, p.muted, font_size);
            }
        } else if let Some(mark) = marker {
            fence = Some(mark);
            append(&mut job, raw, p.accent, font_size);
        } else if markdown::parse_heading(line).is_some() || markdown::is_rule(line.trim_end()) {
            append(&mut job, raw, p.accent, font_size);
        } else {
            let marker = if line.starts_with("> ") {
                Some(("> ", p.success))
            } else {
                ["- ", "* ", "+ "]
                    .into_iter()
                    .find(|mark| line.starts_with(mark))
                    .map(|m| (m, p.accent))
            };
            if let Some((mark, color)) = marker {
                let end = raw.len() - line.len() + mark.len();
                append(&mut job, &raw[..end], color, font_size);
                inline(&mut job, &raw[end..], p, font_size);
            } else {
                inline(&mut job, raw, p, font_size);
            }
        }
        offset += raw.len();
    }
    job
}

fn append(job: &mut LayoutJob, part: &str, color: Color32, font_size: f32) {
    if !part.is_empty() {
        job.append(
            part,
            0.0,
            TextFormat {
                font_id: FontId::monospace(font_size),
                line_height: Some((font_size * 1.55).max(16.0)),
                color,
                ..Default::default()
            },
        );
    }
}

fn inline(job: &mut LayoutJob, text: &str, p: &Palette, font_size: f32) {
    let mut rest = text;
    while let Some(i) = rest.find(['[', '`', '#']) {
        append(job, &rest[..i], p.text, font_size);
        rest = &rest[i..];
        let span = if let Some(link) = rest.strip_prefix("[[") {
            link.find("]]").map(|i| (i + 4, p.success))
        } else if let Some(link) = rest.strip_prefix('[') {
            link.find("](").and_then(|mid| {
                link[mid + 2..]
                    .find(')')
                    .map(|end| (mid + 4 + end, p.success))
            })
        } else if let Some(code) = rest.strip_prefix('`') {
            code.find('`').map(|i| (i + 2, p.warning))
        } else {
            let end = rest[1..]
                .find(|c: char| !(c.is_alphanumeric() || "_/-".contains(c)))
                .map_or(rest.len(), |i| i + 1);
            (end > 1).then_some((end, p.success))
        };
        let (end, color) = span.unwrap_or((1, p.text));
        append(job, &rest[..end], color, font_size);
        rest = &rest[end..];
    }
    append(job, rest, p.text, font_size);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlighting_keeps_each_byte_and_respects_code_fences() {
        let p = Palette::dark();
        let text = "---\ntitle: Crème\n---\n# Heading\n[外](note) [[Été]] `λ` #tag\n~~~rust\n[[not a link]]\n~~~\n";
        let job = highlight(text, 160.0, &p, 14.0);
        assert_eq!(job.text, text);
        for (word, expected) in [
            ("[外](note)", p.success),
            ("[[Été]]", p.success),
            ("`λ`", p.warning),
            ("[[not a link]]\n", p.success),
        ] {
            assert!(job.sections.iter().any(|s| &job.text
                [s.byte_range.start.0..s.byte_range.end.0]
                == word
                && s.format.color == expected));
        }
        assert_eq!(job.wrap.max_width, 160.0);
    }

    #[test]
    fn search_positions_use_character_offsets() {
        assert_eq!(line_start("αβ\n🍁\n", 2), 3);
        assert_eq!(line_start("αβ\n🍁\n", 3), 5);
        assert_eq!(line_start("αβ\n🍁\n", 9), 5);
    }
}
