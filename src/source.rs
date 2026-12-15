use std::ops::Range;

use eframe::egui::{
    self, Align, Align2, Color32, FontId, Margin, Rect, ScrollArea, Shape, Stroke, TextEdit, Ui,
    pos2,
    text::{CCursor, CCursorRange, LayoutJob, TextFormat},
    vec2,
};

use crate::{markdown, theme::Palette};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SourceAction {
    Jumped(usize),
    Search(String),
    Link {
        kind: LinkKind,
        selection: Range<usize>,
        label: String,
        target: String,
        edit: bool,
    },
}

#[derive(Clone, Debug, Default)]
pub struct SourceOutput {
    pub action: Option<SourceAction>,
    pub caret: Option<usize>,
    pub focused: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkKind {
    Internal,
    External,
}

pub fn show(
    ui: &mut Ui,
    p: &Palette,
    path: &str,
    buffer: &mut String,
    max_content_width: Option<f32>,
    centered: bool,
    numbered: bool,
    font_size: f32,
    jump: Option<usize>,
    link_edit: Option<(Range<usize>, String)>,
    restore_cursor: Option<usize>,
) -> SourceOutput {
    let font_size = font_size.clamp(10.0, 32.0);
    let mut action = None;
    let mut caret = None;
    let mut editor_focused = false;
    ScrollArea::vertical()
        .id_salt(("editor", path))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let width = ui.available_width();
            let outer_margin = 15.0;
            let content_width = max_content_width
                .map_or((width - outer_margin * 2.0).max(1.0), |max| {
                    max.min((width - outer_margin * 2.0).max(1.0))
                });
            let margin = if centered {
                ((width - content_width) * 0.5).max(outer_margin)
            } else {
                outer_margin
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
                let column = content_width;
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
                if let Some(index) = restore_cursor {
                    let mut state = egui::text_edit::TextEditState::load(ui.ctx(), editor_id)
                        .unwrap_or_default();
                    state
                        .cursor
                        .set_char_range(Some(CCursorRange::one(CCursor::new(
                            index.min(buffer.chars().count()),
                        ))));
                    state.store(ui.ctx(), editor_id);
                }
                if let Some((range, replacement)) = link_edit {
                    let end = range.start + replacement.chars().count();
                    let state = egui::text_edit::TextEditState::load(ui.ctx(), editor_id)
                        .unwrap_or_default();
                    replace_selection_with_range(
                        ui,
                        editor_id,
                        &state,
                        buffer,
                        CCursorRange::two(CCursor::new(range.start), CCursor::new(range.end)),
                        replacement,
                        end,
                        0,
                    );
                    ui.memory_mut(|memory| memory.request_focus(editor_id));
                }
                let plain_paste_id = editor_id.with("pending-plain-paste");
                let plain_paste_pending = ui
                    .ctx()
                    .data(|data| data.get_temp::<bool>(plain_paste_id))
                    .unwrap_or(false);
                let plain_paste = plain_paste_pending
                    .then(|| ui.input_mut(take_paste_event))
                    .flatten();
                if let Some(text) = plain_paste {
                    ui.ctx()
                        .data_mut(|data| data.remove_temp::<bool>(plain_paste_id));
                    let state = egui::text_edit::TextEditState::load(ui.ctx(), editor_id)
                        .unwrap_or_default();
                    let selection = state
                        .cursor
                        .char_range()
                        .unwrap_or_else(|| CCursorRange::one(CCursor::default()));
                    replace_selection(ui, editor_id, &state, buffer, selection, &text);
                    ui.memory_mut(|memory| memory.request_focus(editor_id));
                }
                let selection_before_pointer =
                    egui::text_edit::TextEditState::load(ui.ctx(), editor_id)
                        .and_then(|state| state.cursor.char_range());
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
                editor_focused = editor.response.has_focus();

                let selection_id = editor_id.with("context-menu-selection");
                let secondary_pressed = ui.input(|input| input.pointer.secondary_pressed())
                    && editor.response.hovered();
                let current_selection = editor
                    .cursor_range
                    .or_else(|| editor.state.cursor.char_range());
                let selection_at_context_open =
                    if secondary_pressed || editor.response.secondary_clicked() {
                        selection_before_pointer.or(current_selection)
                    } else {
                        current_selection
                    };
                if (secondary_pressed || editor.response.secondary_clicked())
                    && let Some(selection) = selection_at_context_open
                {
                    let mut state = editor.state.clone();
                    state.cursor.set_char_range(Some(selection));
                    state.store(ui.ctx(), editor_id);
                }
                if secondary_pressed || editor.response.secondary_clicked() {
                    ui.ctx().data_mut(|data| {
                        data.insert_temp(selection_id, selection_at_context_open);
                    });
                }
                let menu_selection = ui
                    .ctx()
                    .data(|data| data.get_temp::<Option<CCursorRange>>(selection_id))
                    .flatten()
                    .or(current_selection);
                let has_selection = menu_selection.is_some_and(|range| !range.is_empty());
                let link_selection =
                    menu_selection.unwrap_or_else(|| CCursorRange::one(CCursor::default()));
                let link_info = find_link_at(buffer, link_selection);
                let menu_font_size = p.ui_size(12.0);
                let search_label = menu_selection
                    .filter(|selection| !selection.is_empty())
                    .map(|selection| {
                        format!(
                            "Search for {:?}",
                            menu_preview(selection.slice_str(buffer), 10)
                        )
                    })
                    .unwrap_or_else(|| "Search".to_owned());
                editor.response.context_menu(|ui| {
                    if ui
                        .button(egui::RichText::new("Add link").size(menu_font_size))
                        .clicked()
                    {
                        let mut selection = char_range(link_selection);
                        let label = link_selection.slice_str(buffer).to_owned();
                        if selection.is_empty() {
                            insert_link_placeholder(
                                ui,
                                editor_id,
                                &editor.state,
                                buffer,
                                link_selection,
                                LinkKind::Internal,
                            );
                            selection.end += INTERNAL_LINK_TEMPLATE.chars().count();
                        }
                        action = Some(SourceAction::Link {
                            kind: LinkKind::Internal,
                            selection,
                            label,
                            target: String::new(),
                            edit: false,
                        });
                        ui.close();
                    }
                    if ui
                        .button(egui::RichText::new("Add external link").size(menu_font_size))
                        .clicked()
                    {
                        if link_selection.is_empty() {
                            insert_link_placeholder(
                                ui,
                                editor_id,
                                &editor.state,
                                buffer,
                                link_selection,
                                LinkKind::External,
                            );
                            editor.response.request_focus();
                        } else {
                            action = Some(SourceAction::Link {
                                kind: LinkKind::External,
                                selection: char_range(link_selection),
                                label: link_selection.slice_str(buffer).to_owned(),
                                target: String::new(),
                                edit: false,
                            });
                        }
                        ui.close();
                    }
                    if ui
                        .add_enabled(
                            link_info.is_some(),
                            egui::Button::new(
                                egui::RichText::new("Edit link").size(menu_font_size),
                            ),
                        )
                        .clicked()
                    {
                        if let Some(link) = link_info {
                            action = Some(SourceAction::Link {
                                kind: link.kind,
                                selection: link.range,
                                label: link.label,
                                target: link.target,
                                edit: true,
                            });
                        }
                        ui.close();
                    }
                    ui.separator();
                    if ui
                        .add_enabled(
                            has_selection,
                            egui::Button::new(
                                egui::RichText::new(search_label).size(menu_font_size),
                            ),
                        )
                        .clicked()
                    {
                        action = menu_selection
                            .filter(|selection| !selection.is_empty())
                            .map(|selection| {
                                SourceAction::Search(selection.slice_str(buffer).to_owned())
                            });
                        ui.close();
                    }
                    ui.separator();
                    ui.menu_button(egui::RichText::new("Format").size(menu_font_size), |ui| {
                        if ui
                            .add_enabled(
                                has_selection,
                                egui::Button::new(egui::RichText::new("Bold").size(menu_font_size)),
                            )
                            .clicked()
                        {
                            if let Some(selection) = menu_selection {
                                apply_inline_format(
                                    ui,
                                    editor_id,
                                    &editor.state,
                                    buffer,
                                    selection,
                                    "**",
                                );
                            }
                            ui.close();
                        }
                        if ui
                            .add_enabled(
                                has_selection,
                                egui::Button::new(
                                    egui::RichText::new("Italic").size(menu_font_size),
                                ),
                            )
                            .clicked()
                        {
                            if let Some(selection) = menu_selection {
                                apply_inline_format(
                                    ui,
                                    editor_id,
                                    &editor.state,
                                    buffer,
                                    selection,
                                    "*",
                                );
                            }
                            ui.close();
                        }
                        if ui
                            .add_enabled(
                                has_selection,
                                egui::Button::new(
                                    egui::RichText::new("Strikethrough").size(menu_font_size),
                                ),
                            )
                            .clicked()
                        {
                            if let Some(selection) = menu_selection {
                                apply_inline_format(
                                    ui,
                                    editor_id,
                                    &editor.state,
                                    buffer,
                                    selection,
                                    "~~",
                                );
                            }
                            ui.close();
                        }
                        ui.menu_button(
                            egui::RichText::new("Highlight").size(menu_font_size),
                            |ui| {
                                if ui
                                    .add_enabled(
                                        has_selection,
                                        egui::Button::new(
                                            egui::RichText::new("Default").size(menu_font_size),
                                        ),
                                    )
                                    .clicked()
                                {
                                    if let Some(selection) = menu_selection {
                                        apply_inline_format(
                                            ui,
                                            editor_id,
                                            &editor.state,
                                            buffer,
                                            selection,
                                            "==",
                                        );
                                    }
                                    ui.close();
                                }
                                for label in ["Red", "Orange", "Yellow", "Green", "Blue", "Purple"]
                                {
                                    ui.add_enabled(
                                        false,
                                        egui::Button::new(
                                            egui::RichText::new(label).size(menu_font_size),
                                        ),
                                    );
                                }
                            },
                        );
                        if ui
                            .add_enabled(
                                has_selection,
                                egui::Button::new(egui::RichText::new("Code").size(menu_font_size)),
                            )
                            .clicked()
                        {
                            if let Some(selection) = menu_selection {
                                apply_inline_format(
                                    ui,
                                    editor_id,
                                    &editor.state,
                                    buffer,
                                    selection,
                                    "`",
                                );
                            }
                            ui.close();
                        }
                        ui.add_enabled(
                            false,
                            egui::Button::new(egui::RichText::new("Math").size(menu_font_size)),
                        );
                        ui.add_enabled(
                            false,
                            egui::Button::new(egui::RichText::new("Comment").size(menu_font_size)),
                        );
                        if ui
                            .add_enabled(
                                has_selection,
                                egui::Button::new(
                                    egui::RichText::new("Clear formatting").size(menu_font_size),
                                ),
                            )
                            .clicked()
                        {
                            if let Some(selection) = menu_selection {
                                clear_inline_formatting(
                                    ui,
                                    editor_id,
                                    &editor.state,
                                    buffer,
                                    selection,
                                );
                            }
                            ui.close();
                        }
                    });
                    ui.menu_button(
                        egui::RichText::new("Paragraph").size(menu_font_size),
                        |ui| {
                            for (label, kind) in [
                                ("Bullet list", ParagraphKind::Bullet),
                                ("Numbered list", ParagraphKind::Numbered),
                                ("Task list", ParagraphKind::Task),
                            ] {
                                if ui
                                    .button(egui::RichText::new(label).size(menu_font_size))
                                    .clicked()
                                {
                                    if let Some(selection) = menu_selection {
                                        apply_paragraph_format(
                                            ui,
                                            editor_id,
                                            &editor.state,
                                            buffer,
                                            selection,
                                            kind,
                                        );
                                    }
                                    ui.close();
                                }
                            }
                            ui.separator();
                            for level in 1..=6 {
                                if ui
                                    .button(
                                        egui::RichText::new(format!("Heading {level}"))
                                            .size(menu_font_size),
                                    )
                                    .clicked()
                                {
                                    if let Some(selection) = menu_selection {
                                        apply_paragraph_format(
                                            ui,
                                            editor_id,
                                            &editor.state,
                                            buffer,
                                            selection,
                                            ParagraphKind::Heading(level),
                                        );
                                    }
                                    ui.close();
                                }
                            }
                            if ui
                                .button(egui::RichText::new("Body").size(menu_font_size))
                                .clicked()
                            {
                                if let Some(selection) = menu_selection {
                                    apply_paragraph_format(
                                        ui,
                                        editor_id,
                                        &editor.state,
                                        buffer,
                                        selection,
                                        ParagraphKind::Body,
                                    );
                                }
                                ui.close();
                            }
                            if ui
                                .button(egui::RichText::new("Quote").size(menu_font_size))
                                .clicked()
                            {
                                if let Some(selection) = menu_selection {
                                    apply_paragraph_format(
                                        ui,
                                        editor_id,
                                        &editor.state,
                                        buffer,
                                        selection,
                                        ParagraphKind::Quote,
                                    );
                                }
                                ui.close();
                            }
                        },
                    );
                    ui.menu_button(egui::RichText::new("Insert").size(menu_font_size), |ui| {
                        for (label, text) in [
                            ("Table", "| Header | Header |\n| --- | --- |\n|  |  |\n"),
                            ("Callout", "> [!note] Title\n>\n"),
                            ("Horizontal rule", "\n---\n"),
                            ("Code block", "```\n\n```\n"),
                        ] {
                            if ui
                                .button(egui::RichText::new(label).size(menu_font_size))
                                .clicked()
                            {
                                replace_selection(
                                    ui,
                                    editor_id,
                                    &editor.state,
                                    buffer,
                                    menu_selection.unwrap_or_default(),
                                    text,
                                );
                                ui.close();
                            }
                        }
                        ui.add_enabled(
                            false,
                            egui::Button::new(egui::RichText::new("Footnote").size(menu_font_size)),
                        );
                        ui.add_enabled(
                            false,
                            egui::Button::new(
                                egui::RichText::new("Math block").size(menu_font_size),
                            ),
                        );
                        ui.add_enabled(
                            false,
                            egui::Button::new(egui::RichText::new("New base").size(menu_font_size)),
                        );
                    });
                    ui.separator();
                    if ui
                        .add_enabled(
                            has_selection,
                            egui::Button::new(egui::RichText::new("Cut").size(menu_font_size)),
                        )
                        .clicked()
                    {
                        if let Some(selection) = menu_selection {
                            let mut state = editor.state.clone();
                            state.cursor.set_char_range(Some(selection));
                            state.store(ui.ctx(), editor_id);
                        }
                        editor.response.request_focus();
                        ui.ctx()
                            .send_viewport_cmd(egui::ViewportCommand::RequestCut);
                        ui.close();
                    }
                    if ui
                        .add_enabled(
                            has_selection,
                            egui::Button::new(egui::RichText::new("Copy").size(menu_font_size)),
                        )
                        .clicked()
                    {
                        if let Some(selection) = menu_selection {
                            let mut state = editor.state.clone();
                            state.cursor.set_char_range(Some(selection));
                            state.store(ui.ctx(), editor_id);
                            ui.ctx().copy_text(selection.slice_str(buffer).to_owned());
                        }
                        editor.response.request_focus();
                        ui.close();
                    }
                    ui.separator();
                    if ui
                        .button(egui::RichText::new("Paste").size(menu_font_size))
                        .clicked()
                    {
                        if let Some(selection) = menu_selection {
                            let mut state = editor.state.clone();
                            state.cursor.set_char_range(Some(selection));
                            state.store(ui.ctx(), editor_id);
                        }
                        editor.response.request_focus();
                        ui.ctx()
                            .send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                        ui.close();
                    }
                    if ui
                        .button(egui::RichText::new("Paste as plain text").size(menu_font_size))
                        .clicked()
                    {
                        if let Some(selection) = menu_selection {
                            let mut state = editor.state.clone();
                            state.cursor.set_char_range(Some(selection));
                            state.store(ui.ctx(), editor_id);
                        }
                        editor.response.request_focus();
                        ui.ctx()
                            .data_mut(|data| data.insert_temp(plain_paste_id, true));
                        ui.ctx()
                            .send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                        ui.close();
                    }
                    ui.separator();
                    if ui
                        .button(egui::RichText::new("Select all").size(menu_font_size))
                        .clicked()
                    {
                        let mut state = editor.state.clone();
                        state
                            .cursor
                            .set_char_range(Some(CCursorRange::select_all_str(buffer)));
                        state.store(ui.ctx(), editor_id);
                        editor.response.request_focus();
                        ui.close();
                    }
                });
                if editor.response.context_menu_opened() {
                    if let Some(selection) = menu_selection {
                        let mut state = editor.state.clone();
                        state.cursor.set_char_range(Some(selection));
                        state.store(ui.ctx(), editor_id);
                    }
                }

                let mut cursor = editor
                    .cursor_range
                    .or_else(|| editor.state.cursor.char_range())
                    .map(|c| c.primary);
                if jump.is_none()
                    && let Some(index) = restore_cursor
                {
                    let target = CCursor::new(index.min(buffer.chars().count()));
                    cursor = Some(target);
                    ui.scroll_to_rect(
                        editor
                            .galley
                            .pos_from_cursor(target)
                            .translate(editor.galley_pos.to_vec2()),
                        Some(Align::Center),
                    );
                }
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
                    action = Some(SourceAction::Jumped(line));
                }
                caret = cursor.map(|cursor| cursor.index.0);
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
    SourceOutput {
        action,
        caret,
        focused: editor_focused,
    }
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

#[derive(Clone, Copy)]
enum ParagraphKind {
    Bullet,
    Numbered,
    Task,
    Heading(u8),
    Body,
    Quote,
}

#[derive(Clone, Debug)]
struct LinkInfo {
    kind: LinkKind,
    range: Range<usize>,
    label: String,
    target: String,
}

fn find_link_at(text: &str, selection: CCursorRange) -> Option<LinkInfo> {
    let (selection_start, selection_end) = char_bounds(selection);
    let contains = |range: &Range<usize>| {
        if selection_start == selection_end {
            (range.start..=range.end).contains(&selection_start)
        } else {
            selection_start < range.end && selection_end > range.start
        }
    };

    for (byte_start, _) in text.match_indices("[[") {
        let Some(byte_end) = text[byte_start + 2..]
            .find("]]")
            .map(|end| byte_start + 2 + end)
        else {
            continue;
        };
        let inner = &text[byte_start + 2..byte_end];
        let (target, label) = inner.split_once('|').unwrap_or((inner, inner));
        let range = byte_start..byte_end + 2;
        let char_range = byte_range_to_char_range(text, range);
        if contains(&char_range) {
            return Some(LinkInfo {
                kind: LinkKind::Internal,
                range: char_range,
                label: label.trim().to_owned(),
                target: target.trim().to_owned(),
            });
        }
    }

    for (byte_start, _) in text.match_indices('[') {
        if byte_start > 0 && text.as_bytes()[byte_start - 1] == b'!' {
            continue;
        }
        let Some(close) = text[byte_start + 1..].find("](") else {
            continue;
        };
        let byte_close = byte_start + 1 + close;
        let Some(end) = text[byte_close + 2..].find(')') else {
            continue;
        };
        let byte_end = byte_close + 2 + end + 1;
        let range = byte_start..byte_end;
        let char_range = byte_range_to_char_range(text, range);
        if contains(&char_range) {
            return Some(LinkInfo {
                kind: LinkKind::External,
                range: char_range,
                label: text[byte_start + 1..byte_close].to_owned(),
                target: text[byte_close + 2..byte_end - 1].to_owned(),
            });
        }
    }
    None
}

const INTERNAL_LINK_TEMPLATE: &str = "[[Target note|Display text]]";

fn insert_link_placeholder(
    ui: &mut Ui,
    editor_id: egui::Id,
    state: &egui::text_edit::TextEditState,
    buffer: &mut String,
    selection: CCursorRange,
    kind: LinkKind,
) {
    let (replacement, result_start, result_len) = match kind {
        LinkKind::Internal => (INTERNAL_LINK_TEMPLATE, 2, "Target note".chars().count()),
        LinkKind::External => ("[]()", 1, 0),
    };
    let (start, _) = char_bounds(selection);
    replace_selection_with_range(
        ui,
        editor_id,
        state,
        buffer,
        selection,
        replacement.to_owned(),
        start + result_start,
        result_len,
    );
}

fn apply_inline_format(
    ui: &mut Ui,
    editor_id: egui::Id,
    state: &egui::text_edit::TextEditState,
    buffer: &mut String,
    selection: CCursorRange,
    marker: &str,
) {
    let selected = selection.slice_str(buffer).to_owned();
    let (start, _) = char_bounds(selection);
    if let Some(inner) = selected
        .strip_prefix(marker)
        .and_then(|text| text.strip_suffix(marker))
        .filter(|text| !text.is_empty())
    {
        replace_selection_with_range(
            ui,
            editor_id,
            state,
            buffer,
            selection,
            inner.to_owned(),
            start,
            inner.chars().count(),
        );
    } else {
        let replacement = format!("{marker}{selected}{marker}");
        replace_selection_with_range(
            ui,
            editor_id,
            state,
            buffer,
            selection,
            replacement,
            start + marker.chars().count(),
            selected.chars().count(),
        );
    }
}

fn clear_inline_formatting(
    ui: &mut Ui,
    editor_id: egui::Id,
    state: &egui::text_edit::TextEditState,
    buffer: &mut String,
    selection: CCursorRange,
) {
    let (start, _) = char_bounds(selection);
    let mut cleared = selection.slice_str(buffer).to_owned();
    loop {
        let before = cleared.clone();
        for marker in ["**", "__", "~~", "==", "\x60"] {
            if let Some(inner) = cleared
                .strip_prefix(marker)
                .and_then(|text| text.strip_suffix(marker))
                .filter(|text| !text.is_empty())
            {
                cleared = inner.to_owned();
                break;
            }
        }
        if cleared == before {
            break;
        }
    }
    replace_selection_with_range(
        ui,
        editor_id,
        state,
        buffer,
        selection,
        cleared.clone(),
        start,
        cleared.chars().count(),
    );
}

fn apply_paragraph_format(
    ui: &mut Ui,
    editor_id: egui::Id,
    state: &egui::text_edit::TextEditState,
    buffer: &mut String,
    selection: CCursorRange,
    kind: ParagraphKind,
) {
    let (start_byte, end_byte, start_char) = paragraph_span(buffer, selection);
    let selected = buffer[start_byte..end_byte].to_owned();
    let transformed = selected
        .split_inclusive('\n')
        .enumerate()
        .map(|(index, line)| {
            let (line, ending) = line
                .strip_suffix('\n')
                .map_or((line, ""), |line| (line, "\n"));
            (format_paragraph_line(line, kind, index), ending)
        })
        .map(|(line, ending)| format!("{line}{ending}"))
        .collect::<String>();
    let transformed_len = transformed.chars().count();
    replace_selection_with_range(
        ui,
        editor_id,
        state,
        buffer,
        selection,
        transformed,
        start_char,
        transformed_len,
    );
}

fn replace_selection(
    ui: &mut Ui,
    editor_id: egui::Id,
    state: &egui::text_edit::TextEditState,
    buffer: &mut String,
    selection: CCursorRange,
    replacement: &str,
) {
    let (start, _) = char_bounds(selection);
    replace_selection_with_range(
        ui,
        editor_id,
        state,
        buffer,
        selection,
        replacement.to_owned(),
        start,
        replacement.chars().count(),
    );
}

fn take_paste_event(input: &mut egui::InputState) -> Option<String> {
    let mut pasted = None;
    input.events.retain(|event| {
        if pasted.is_none()
            && let egui::Event::Paste(text) = event
        {
            pasted = Some(text.clone());
            false
        } else {
            true
        }
    });
    pasted
}

fn replace_selection_with_range(
    ui: &mut Ui,
    editor_id: egui::Id,
    state: &egui::text_edit::TextEditState,
    buffer: &mut String,
    selection: CCursorRange,
    replacement: String,
    result_start: usize,
    result_len: usize,
) {
    let (start, end) = char_bounds(selection);
    let start_byte = byte_offset(buffer, start);
    let end_byte = byte_offset(buffer, end);
    let mut state = state.clone();
    let mut undoer = state.undoer();
    undoer.add_undo(&(selection, buffer.clone()));
    buffer.replace_range(start_byte..end_byte, &replacement);
    state.set_undoer(undoer);
    state.cursor.set_char_range(Some(CCursorRange::two(
        CCursor::new(result_start),
        CCursor::new(result_start + result_len),
    )));
    state.store(ui.ctx(), editor_id);
}

fn paragraph_span(text: &str, selection: CCursorRange) -> (usize, usize, usize) {
    let (start, end) = char_bounds(selection);
    let start_byte = byte_offset(text, start);
    let end_byte = byte_offset(text, end);
    let line_start = text[..start_byte].rfind('\n').map_or(0, |index| index + 1);
    let end_for_line = if end_byte > start_byte && text.as_bytes().get(end_byte - 1) == Some(&b'\n')
    {
        end_byte - 1
    } else {
        end_byte
    };
    let line_end = text[end_for_line..]
        .find('\n')
        .map_or(text.len(), |index| end_for_line + index);
    (line_start, line_end, text[..line_start].chars().count())
}

fn format_paragraph_line(line: &str, kind: ParagraphKind, index: usize) -> String {
    let (indent, body) = indentation(line);
    let body = strip_block_prefix(body);
    match kind {
        ParagraphKind::Bullet => format!("{indent}- {body}"),
        ParagraphKind::Numbered => format!("{indent}{}. {body}", index + 1),
        ParagraphKind::Task => format!("{indent}- [ ] {body}"),
        ParagraphKind::Heading(level) => format!("{indent}{} {body}", "#".repeat(level as usize)),
        ParagraphKind::Body => format!("{indent}{body}"),
        ParagraphKind::Quote => format!("{indent}> {body}"),
    }
}

fn indentation(line: &str) -> (&str, &str) {
    let body_start = line.len() - line.trim_start_matches([' ', '\t']).len();
    (&line[..body_start], &line[body_start..])
}

fn strip_block_prefix(line: &str) -> &str {
    let mut line = line
        .strip_prefix("> ")
        .or_else(|| line.strip_prefix('>'))
        .unwrap_or(line);
    let heading_hashes = line
        .chars()
        .take_while(|character| *character == '#')
        .count();
    if heading_hashes > 0 && line.chars().nth(heading_hashes) == Some(' ') {
        line = &line[heading_hashes + 1..];
    }
    line = line
        .strip_prefix("- ")
        .or_else(|| line.strip_prefix("* "))
        .or_else(|| line.strip_prefix("+ "))
        .unwrap_or(line);
    let number_end = line
        .char_indices()
        .take_while(|(_, character)| character.is_ascii_digit())
        .last()
        .map(|(index, character)| index + character.len_utf8());
    if let Some(number_end) = number_end
        && let Some(rest) = line[number_end..].strip_prefix(". ")
    {
        line = rest;
    }
    line = line
        .strip_prefix("[ ] ")
        .or_else(|| line.strip_prefix("[x] "))
        .or_else(|| line.strip_prefix("[X] "))
        .unwrap_or(line);
    line
}

fn char_bounds(selection: CCursorRange) -> (usize, usize) {
    let range = selection.as_sorted_char_range();
    (range.start.0, range.end.0)
}

fn char_range(selection: CCursorRange) -> Range<usize> {
    let (start, end) = char_bounds(selection);
    start..end
}

fn byte_range_to_char_range(text: &str, range: Range<usize>) -> Range<usize> {
    text[..range.start].chars().count()..text[..range.end].chars().count()
}

fn menu_preview(text: &str, limit: usize) -> String {
    let mut preview: String = text.chars().take(limit).collect();
    if text.chars().nth(limit).is_some() {
        preview.push_str("...");
    }
    preview
}

fn byte_offset(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map_or(text.len(), |(byte_index, _)| byte_index)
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
            link.find("]]").map(|i| (i + 4, p.link))
        } else if let Some(link) = rest.strip_prefix('[') {
            link.find("](")
                .and_then(|mid| link[mid + 2..].find(')').map(|end| (mid + 4 + end, p.link)))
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
            ("[外](note)", p.link),
            ("[[Été]]", p.link),
            ("`λ`", p.warning),
            ("[[not a link]]\n", p.success),
        ] {
            let start = text.find(word).unwrap();
            let end = start + word.len();
            assert!(job.sections.iter().any(|s| {
                job.text[s.byte_range.start.0..s.byte_range.end.0].contains(word)
                    && s.byte_range.start.0 <= start
                    && end <= s.byte_range.end.0
                    && s.format.color == expected
            }));
        }
        assert_eq!(job.wrap.max_width, 160.0);
    }

    #[test]
    fn search_positions_use_character_offsets() {
        assert_eq!(line_start("αβ\n🍁\n", 2), 3);
        assert_eq!(line_start("αβ\n🍁\n", 3), 5);
        assert_eq!(line_start("αβ\n🍁\n", 9), 5);
    }

    #[test]
    fn plain_paste_consumes_the_paste_event_without_disturbing_other_events() {
        let mut input = egui::InputState::default();
        input.events = vec![
            egui::Event::Text("before".to_owned()),
            egui::Event::Paste("clipboard text".to_owned()),
            egui::Event::Text("after".to_owned()),
        ];

        assert_eq!(
            take_paste_event(&mut input).as_deref(),
            Some("clipboard text")
        );
        assert_eq!(input.events.len(), 2);
        assert!(matches!(&input.events[0], egui::Event::Text(text) if text == "before"));
        assert!(matches!(&input.events[1], egui::Event::Text(text) if text == "after"));
        assert_eq!(take_paste_event(&mut input), None);
    }
}
