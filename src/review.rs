use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Layout, Margin, Rect, RichText, ScrollArea,
    Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};

use crate::theme::{self, Palette};

const MAX_PREVIEW_BYTES: usize = 48 * 1024;
const MAX_PREVIEW_LINES: usize = 320;
const MAX_LINE_BYTES: usize = 2 * 1024;
const ROW_HEIGHT: f32 = 23.0;

#[derive(Default)]
pub struct Review {
    selected: Option<String>,
    full_text: bool,
    full_text_id: Option<String>,
}

pub enum Action {
    Apply(String),
    Reject(String),
}

#[derive(Clone, Copy)]
enum CellKind {
    Equal,
    Removed,
    Added,
    Empty,
}

struct DiffRow<'a> {
    before: Option<&'a str>,
    after: Option<&'a str>,
    before_kind: CellKind,
    after_kind: CellKind,
}

enum DiffOp<'a> {
    Equal(&'a str),
    Removed(&'a str),
    Added(&'a str),
}

impl Review {
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        open: &mut bool,
        items: &[crate::agent::Proposal],
        status: Option<&str>,
        p: &crate::theme::Palette,
    ) -> Option<Action> {
        if !*open {
            return None;
        }

        let selected_id = self
            .selected
            .clone()
            .filter(|id| items.iter().any(|item| item.id == *id))
            .or_else(|| items.first().map(|item| item.id.clone()));
        self.selected = selected_id.clone();

        let selected_item = selected_id
            .as_deref()
            .and_then(|id| items.iter().find(|item| item.id == id));
        if self.full_text_id.as_deref() != selected_id.as_deref() {
            self.full_text = false;
            self.full_text_id = None;
        }
        let mut action = None;
        let mut close_requested = false;
        let screen = ctx.content_rect().size();
        let window_size = vec2(
            (screen.x - 72.0).clamp(760.0, 1120.0),
            (screen.y - 72.0).clamp(460.0, 760.0),
        );

        let response = egui::Modal::new(egui::Id::unique("ruby-agent-review"))
            .frame(
                egui::Frame::new()
                    .fill(p.panel)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(CornerRadius::same(6))
                    .shadow(theme::WINDOW_SHADOW),
            )
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(window_size, Sense::hover());
                let header = Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + 60.0));
                let mut header_ui = pane(ui, "proposal-header", header);
                show_header(
                    &mut header_ui,
                    items.len(),
                    selected_id.as_deref(),
                    None,
                    p,
                    &mut close_requested,
                );

                let body = Rect::from_min_max(
                    rect.left_top() + vec2(12.0, 69.0),
                    rect.right_bottom() - vec2(12.0, 53.0),
                );
                if items.is_empty() {
                    show_empty(&mut pane(ui, "proposal-empty", body), None, p);
                } else {
                    let width = (body.width() * 0.24).clamp(174.0, 252.0);
                    let queue = Rect::from_min_size(body.min, vec2(width, body.height()));
                    let detail = Rect::from_min_max(body.min + vec2(width + 10.0, 0.0), body.max);
                    show_queue(
                        &mut pane(ui, "proposal-queue", queue),
                        items,
                        selected_id.as_deref(),
                        &mut self.selected,
                        p,
                    );
                    show_detail(
                        &mut pane(ui, "proposal-detail", detail),
                        selected_item,
                        p,
                        &mut self.full_text,
                        &mut self.full_text_id,
                    );
                }
                let footer = Rect::from_min_max(
                    pos2(rect.left() + 14.0, rect.bottom() - 45.0),
                    rect.right_bottom() - vec2(14.0, 5.0),
                );
                let full_text_opened =
                    selected_id.is_some() && self.full_text_id.as_deref() == selected_id.as_deref();
                show_footer(
                    &mut pane(ui, "proposal-footer", footer),
                    items.len(),
                    selected_item,
                    full_text_opened,
                    status,
                    p,
                    &mut action,
                );
            });

        if close_requested || response.should_close() {
            *open = false;
        }
        action
    }
}

fn pane(ui: &mut Ui, id: &'static str, rect: Rect) -> Ui {
    let mut pane = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(id)
            .max_rect(rect)
            .layout(Layout::top_down(Align::Min)),
    );
    pane.set_clip_rect(ui.clip_rect().intersect(rect));
    pane
}

fn show_header(
    ui: &mut Ui,
    item_count: usize,
    selected_id: Option<&str>,
    status: Option<&str>,
    p: &Palette,
    close_requested: &mut bool,
) {
    let width = ui.available_width();
    ui.allocate_ui_with_layout(
        vec2(width, 58.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            let band = ui.max_rect();
            ui.painter().rect_filled(band, CornerRadius::ZERO, p.panel);
            let texture = Rect::from_min_max(
                pos2((band.right() - 230.0).max(band.left()), band.top()),
                band.right_bottom(),
            );
            theme::paint_stipple(ui.painter(), texture, p.accent.gamma_multiply(0.24), 7);
            ui.painter().line_segment(
                [band.left_bottom(), band.right_bottom()],
                Stroke::new(1.0, p.border),
            );

            ui.add_space(14.0);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("AGENT / REVIEW")
                        .monospace()
                        .size(p.ui_size(10.5))
                        .strong()
                        .color(p.accent),
                );
                ui.label(
                    RichText::new("Proposal inbox")
                        .size(p.ui_size(17.0))
                        .strong()
                        .color(p.text),
                );
            });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if crate::widgets::small_icon_button(
                    ui,
                    crate::widgets::Icon::Close,
                    "Close review",
                    p,
                )
                .clicked()
                {
                    *close_requested = true;
                }

                if let Some(status) = status.filter(|status| !status.trim().is_empty()) {
                    ui.label(
                        RichText::new(compact_text(status, 180))
                            .monospace()
                            .size(p.ui_size(10.5))
                            .color(p.muted),
                    );
                    ui.add_space(14.0);
                }

                let queue_label = selected_id
                    .and_then(|id| (!id.is_empty()).then_some("SELECTED"))
                    .unwrap_or(if item_count == 0 { "EMPTY" } else { "QUEUE" });
                ui.label(
                    RichText::new(format!("{}  {:02}", queue_label, item_count))
                        .monospace()
                        .size(p.ui_size(10.5))
                        .color(p.faint),
                );
            });
        },
    );
}

fn show_queue(
    ui: &mut Ui,
    items: &[crate::agent::Proposal],
    selected_id: Option<&str>,
    selected: &mut Option<String>,
    p: &Palette,
) {
    let frame = egui::Frame::new()
        .fill(p.bg)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::same(10));
    frame.show(ui, |ui| {
        ui.set_min_height((ui.available_height() - 20.0).max(1.0));
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("PROPOSALS")
                    .monospace()
                    .size(p.ui_size(10.5))
                    .strong()
                    .color(p.muted),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{:02}", items.len()))
                        .monospace()
                        .size(p.ui_size(10.5))
                        .color(p.accent),
                );
            });
        });
        ui.add_space(8.0);
        theme::paint_stipple(
            ui.painter(),
            Rect::from_min_size(ui.cursor().left_top(), vec2(ui.available_width(), 2.0)),
            p.accent.gamma_multiply(0.4),
            5,
        );
        ui.add_space(5.0);

        ScrollArea::vertical()
            .id_salt("agent-review-proposals")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (index, item) in items.iter().enumerate() {
                    let selected_now = selected_id == Some(item.id.as_str());
                    ui.push_id(("proposal", index), |ui| {
                        let width = ui.available_width();
                        let (rect, response) =
                            ui.allocate_exact_size(vec2(width, 72.0), Sense::click());
                        let fill = if selected_now {
                            p.active
                        } else if response.hovered() {
                            p.hover
                        } else {
                            p.panel
                        };
                        theme::paint_cut_panel(
                            ui.painter(),
                            rect,
                            3.0,
                            fill,
                            Stroke::new(1.0, if selected_now { p.accent } else { p.border }),
                        );
                        if selected_now {
                            ui.painter().rect_filled(
                                Rect::from_min_max(
                                    rect.left_top(),
                                    pos2(rect.left() + 3.0, rect.bottom()),
                                ),
                                CornerRadius::ZERO,
                                p.accent,
                            );
                        }

                        let content = rect.shrink2(vec2(12.0, 7.0));
                        ui.scope_builder(
                            egui::UiBuilder::new()
                                .max_rect(content)
                                .layout(Layout::top_down(Align::Min)),
                            |ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(compact_text(&item.path, 180))
                                            .monospace()
                                            .size(p.ui_size(11.5))
                                            .strong()
                                            .color(if selected_now { p.text } else { p.muted }),
                                    )
                                    .truncate(),
                                );
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(compact_text(
                                            if item.reason.trim().is_empty() {
                                                "No reason supplied"
                                            } else {
                                                &item.reason
                                            },
                                            220,
                                        ))
                                        .size(p.ui_size(11.0))
                                        .color(p.faint),
                                    )
                                    .truncate(),
                                );
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(if item.revision.trim().is_empty() {
                                            "UNVERSIONED"
                                        } else {
                                            &item.revision
                                        })
                                        .monospace()
                                        .size(p.ui_size(9.5))
                                        .color(if selected_now { p.accent } else { p.faint }),
                                    )
                                    .truncate(),
                                );
                            },
                        );

                        if response.clicked() {
                            *selected = Some(item.id.clone());
                        }
                    });
                }
            });
    });
}

fn show_detail(
    ui: &mut Ui,
    item: Option<&crate::agent::Proposal>,
    p: &Palette,
    full_text: &mut bool,
    full_text_id: &mut Option<String>,
) {
    let panel_size = ui.available_size();
    let frame = egui::Frame::new()
        .fill(p.bg)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::same(14));
    frame.show(ui, |ui| {
        ui.set_min_size((panel_size - vec2(28.0, 28.0)).max(Vec2::splat(1.0)));
        if let Some(item) = item {
            let full_open = *full_text && full_text_id.as_deref() == Some(item.id.as_str());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("TARGET")
                        .monospace()
                        .size(p.ui_size(10.0))
                        .strong()
                        .color(p.accent),
                );
                ui.add(
                    egui::Label::new(
                        RichText::new(compact_text(&item.path, 600))
                            .monospace()
                            .size(p.ui_size(12.0))
                            .color(p.text),
                    )
                    .truncate(),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let label = if full_open { "DIFF VIEW" } else { "FULL TEXT" };
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(label)
                                    .monospace()
                                    .size(p.ui_size(9.5))
                                    .strong()
                                    .color(if full_open { p.success } else { p.accent }),
                            )
                            .frame(false)
                            .corner_radius(2),
                        )
                        .on_hover_text(if full_open {
                            "Return to diff"
                        } else {
                            "Open complete before and after text"
                        })
                        .clicked()
                    {
                        if full_open {
                            *full_text = false;
                        } else {
                            *full_text = true;
                            *full_text_id = Some(item.id.clone());
                        }
                    }
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new(if item.revision.trim().is_empty() {
                            "UNVERSIONED".to_owned()
                        } else {
                            format!("REV {}", compact_text(&item.revision, 8))
                        })
                        .monospace()
                        .size(p.ui_size(10.0))
                        .color(p.faint),
                    )
                    .on_hover_text(&item.revision);
                });
            });
            ui.add_space(9.0);

            if full_open {
                show_reason(ui, item, p);
                ui.add_space(9.0);
                show_full_text(ui, item, p);
            } else {
                let detail_height = ui.available_height().max(1.0);
                ScrollArea::vertical()
                    .id_salt(("agent-review-detail", item.id.as_str()))
                    .auto_shrink([false, false])
                    .max_height(detail_height)
                    .show(ui, |ui| {
                        show_reason(ui, item, p);
                        ui.add_space(12.0);
                        show_diff(ui, item, p);
                    });
            }
        } else {
            ui.vertical_centered(|ui| {
                ui.add_space(80.0);
                ui.label(RichText::new("Select a proposal").strong().color(p.text));
                ui.label(RichText::new("The selected patch will appear here.").color(p.faint));
            });
        }
    });
}

fn show_reason(ui: &mut Ui, item: &crate::agent::Proposal, p: &Palette) {
    ui.label(
        RichText::new("REASON")
            .monospace()
            .size(p.ui_size(10.0))
            .strong()
            .color(p.muted),
    );
    ui.add(
        egui::Label::new(
            RichText::new(if item.reason.trim().is_empty() {
                "No reason supplied"
            } else {
                &item.reason
            })
            .size(p.ui_size(12.5))
            .color(p.text),
        )
        .wrap(),
    );
}

fn show_full_text(ui: &mut Ui, item: &crate::agent::Proposal, p: &Palette) {
    let width = ui.available_width();
    let height = ui.available_height().max(160.0);
    let gap = 8.0;
    let column_width = ((width - gap) * 0.5).max(1.0);
    ui.allocate_ui_with_layout(
        vec2(width, height),
        Layout::left_to_right(Align::Min),
        |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.allocate_ui_with_layout(
                vec2(column_width, height),
                Layout::top_down(Align::Min),
                |ui| full_text_column(ui, "BEFORE", &item.before, p.accent, p),
            );
            ui.add_space(gap);
            ui.allocate_ui_with_layout(
                vec2(column_width, height),
                Layout::top_down(Align::Min),
                |ui| full_text_column(ui, "AFTER", &item.after, p.success, p),
            );
        },
    );
}

fn full_text_column(ui: &mut Ui, title: &str, text: &str, ink: Color32, p: &Palette) {
    let frame = egui::Frame::new()
        .fill(p.panel)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(3))
        .inner_margin(Margin::same(1));
    frame.show(ui, |ui| {
        ui.set_min_height((ui.available_height() - 2.0).max(1.0));
        let header_height = 27.0;
        let header_width = ui.available_width();
        ui.allocate_ui_with_layout(
            vec2(header_width, header_height),
            Layout::left_to_right(Align::Center),
            |ui| diff_header_cell(ui, header_width, title, ink, p),
        );
        let lines = source_lines(text);
        ScrollArea::both()
            .id_salt(("agent-review-full-text", title))
            .auto_shrink([false, false])
            .show_rows(ui, ROW_HEIGHT, lines.len().max(1), |ui, range| {
                for line in range {
                    let value = lines.get(line).copied().unwrap_or_default();
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("{:>3}", line + 1))
                                .monospace()
                                .size(p.ui_size(10.0))
                                .color(p.faint),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(value)
                                    .monospace()
                                    .size(p.ui_size(11.0))
                                    .color(p.text),
                            )
                            .extend(),
                        );
                    });
                }
            });
    });
}

fn show_diff(ui: &mut Ui, item: &crate::agent::Proposal, p: &Palette) {
    let (rows, clipped) = diff_rows(&item.before, &item.after);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("CONTENT DELTA")
                .monospace()
                .size(p.ui_size(10.0))
                .strong()
                .color(p.muted),
        );
        ui.add_space(10.0);
        ui.label(
            RichText::new("- removed")
                .monospace()
                .size(p.ui_size(9.5))
                .color(p.accent),
        );
        ui.label(
            RichText::new("+ added")
                .monospace()
                .size(p.ui_size(9.5))
                .color(p.success),
        );
        if clipped {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new("PREVIEW LIMITED")
                        .monospace()
                        .size(p.ui_size(9.5))
                        .color(p.warning),
                );
            });
        }
    });
    ui.add_space(5.0);

    egui::Frame::new()
        .fill(p.panel)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(3))
        .inner_margin(Margin::same(1))
        .show(ui, |ui| {
            let width = ui.available_width();
            let column_width = ((width - 1.0) * 0.5).max(1.0);
            ui.allocate_ui_with_layout(
                vec2(width, 27.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    diff_header_cell(ui, column_width, "BEFORE", p.accent, p);
                    ui.add_space(1.0);
                    diff_header_cell(ui, column_width, "AFTER", p.success, p);
                },
            );

            if rows.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space(22.0);
                    ui.label(
                        RichText::new("No content in either version")
                            .monospace()
                            .size(p.ui_size(11.0))
                            .color(p.faint),
                    );
                    ui.add_space(22.0);
                });
                return;
            }

            ScrollArea::vertical()
                .id_salt(("agent-review-diff", item.id.as_str()))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let mut before_line = 0;
                    let mut after_line = 0;
                    for row in rows {
                        let before_number = row.before.map(|_| {
                            before_line += 1;
                            before_line
                        });
                        let after_number = row.after.map(|_| {
                            after_line += 1;
                            after_line
                        });
                        let width = ui.available_width();
                        let column_width = ((width - 1.0) * 0.5).max(1.0);
                        ui.allocate_ui_with_layout(
                            vec2(width, ROW_HEIGHT),
                            Layout::left_to_right(Align::Min),
                            |ui| {
                                ui.spacing_mut().item_spacing.x = 0.0;
                                diff_cell(
                                    ui,
                                    column_width,
                                    before_number,
                                    row.before,
                                    row.before_kind,
                                    p,
                                );
                                ui.add_space(1.0);
                                diff_cell(
                                    ui,
                                    column_width,
                                    after_number,
                                    row.after,
                                    row.after_kind,
                                    p,
                                );
                            },
                        );
                    }
                });
        });
}

fn diff_header_cell(ui: &mut Ui, width: f32, label: &str, ink: Color32, p: &Palette) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 27.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::ZERO, p.panel_alt);
    ui.painter()
        .line_segment([rect.left_top(), rect.left_bottom()], Stroke::new(2.0, ink));
    ui.painter().text(
        rect.left_center() + vec2(10.0, 0.0),
        Align2::LEFT_CENTER,
        label,
        FontId::monospace(10.0),
        ink,
    );
}

fn diff_cell(
    ui: &mut Ui,
    width: f32,
    line_number: Option<usize>,
    text: Option<&str>,
    kind: CellKind,
    p: &Palette,
) {
    let (rect, response) = ui.allocate_exact_size(vec2(width, ROW_HEIGHT), Sense::hover());
    let (fill, ink) = match kind {
        CellKind::Equal => (p.panel_alt, p.faint),
        CellKind::Removed => (p.accent_soft, p.accent),
        CellKind::Added => (p.success.gamma_multiply(0.16), p.success),
        CellKind::Empty => (p.bg, p.faint),
    };
    ui.painter().rect_filled(rect, CornerRadius::ZERO, fill);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::ZERO,
        Stroke::new(0.5, p.border),
        StrokeKind::Inside,
    );
    if !matches!(kind, CellKind::Equal | CellKind::Empty) {
        ui.painter()
            .line_segment([rect.left_top(), rect.left_bottom()], Stroke::new(2.0, ink));
    }

    let number = line_number.map_or_else(String::new, |number| format!("{number:>3}"));
    ui.painter().text(
        rect.left_center() + vec2(8.0, 0.0),
        Align2::LEFT_CENTER,
        number,
        FontId::monospace(10.0),
        p.faint,
    );
    let prefix = match kind {
        CellKind::Removed => "-",
        CellKind::Added => "+",
        CellKind::Equal | CellKind::Empty => " ",
    };
    ui.painter().text(
        rect.left_center() + vec2(37.0, 0.0),
        Align2::LEFT_CENTER,
        prefix,
        FontId::monospace(11.0),
        ink,
    );

    let value = text.map_or_else(String::new, |text| compact_line(text, MAX_LINE_BYTES));
    let clip = rect.shrink2(vec2(54.0, 2.0));
    ui.painter().with_clip_rect(clip).text(
        clip.left_center(),
        Align2::LEFT_CENTER,
        value,
        FontId::monospace(11.0),
        if text.is_some() { p.text } else { p.faint },
    );
    if let Some(text) = text {
        if bounded_text(text, MAX_LINE_BYTES).1 {
            let _ = response.on_hover_text(text);
        }
    }
}

fn show_empty(ui: &mut Ui, status: Option<&str>, p: &Palette) {
    let height = ui.available_height();
    ui.vertical_centered(|ui| {
        ui.add_space((height * 0.20).clamp(20.0, 100.0));
        let (mark, _) = ui.allocate_exact_size(Vec2::splat(64.0), Sense::hover());
        theme::paint_cut_panel(
            ui.painter(),
            mark,
            10.0,
            p.panel_alt,
            Stroke::new(1.0, p.border),
        );
        theme::paint_stipple(
            ui.painter(),
            mark.shrink(8.0),
            p.success.gamma_multiply(0.65),
            7,
        );
        ui.painter().line_segment(
            [
                mark.left_center() + vec2(16.0, 0.0),
                mark.right_center() - vec2(16.0, 0.0),
            ],
            Stroke::new(2.0, p.success),
        );
        ui.add_space(12.0);
        ui.label(
            RichText::new("NO PROPOSALS")
                .monospace()
                .size(p.ui_size(14.0))
                .strong()
                .color(p.text),
        );
        ui.add(
            egui::Label::new(
                RichText::new("No proposals are currently waiting for review.")
                    .size(p.ui_size(12.0))
                    .color(p.muted),
            )
            .wrap(),
        );
        if let Some(status) = status.filter(|status| !status.trim().is_empty()) {
            ui.add_space(8.0);
            ui.label(
                RichText::new(compact_text(status, 180))
                    .monospace()
                    .size(p.ui_size(10.0))
                    .color(p.faint),
            );
        }
    });
}

fn show_footer(
    ui: &mut Ui,
    item_count: usize,
    selected: Option<&crate::agent::Proposal>,
    full_text_opened: bool,
    status: Option<&str>,
    p: &Palette,
    action: &mut Option<Action>,
) {
    let width = ui.available_width();
    ui.allocate_ui_with_layout(
        vec2(width, 39.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.label(
                RichText::new(if item_count == 0 {
                    "REVIEW QUEUE / EMPTY"
                } else {
                    "REVIEW QUEUE / HUMAN DECISION"
                })
                .monospace()
                .size(p.ui_size(9.5))
                .color(p.faint),
            );
            if let Some(status) = status.filter(|status| !status.trim().is_empty()) {
                ui.add_space(10.0);
                ui.label(
                    RichText::new(compact_text(status, 160))
                        .size(p.ui_size(10.0))
                        .color(p.faint),
                );
            }

            if let Some(item) = selected {
                let apply_ready = !proposal_is_limited(item) || full_text_opened;
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let apply = ui
                        .add_enabled(
                            apply_ready,
                            egui::Button::new(
                                RichText::new("APPLY")
                                    .monospace()
                                    .size(p.ui_size(11.0))
                                    .strong()
                                    .color(p.bg),
                            )
                            .min_size(vec2(116.0, 32.0))
                            .fill(p.success)
                            .stroke(Stroke::new(1.0, p.success))
                            .corner_radius(2),
                        )
                        .on_hover_text(if apply_ready {
                            "Apply this proposal"
                        } else {
                            "Open full text before applying"
                        });
                    if apply.clicked() {
                        *action = Some(Action::Apply(item.id.clone()));
                    }
                    ui.add_space(6.0);
                    let reject = ui
                        .add_sized(
                            vec2(116.0, 32.0),
                            egui::Button::new(
                                RichText::new("REJECT")
                                    .monospace()
                                    .size(p.ui_size(11.0))
                                    .strong()
                                    .color(p.accent),
                            )
                            .fill(p.panel_alt)
                            .stroke(Stroke::new(1.0, p.accent))
                            .corner_radius(2),
                        )
                        .on_hover_text("Reject this proposal");
                    if reject.clicked() {
                        *action = Some(Action::Reject(item.id.clone()));
                    }
                });
            }
        },
    );
}

fn diff_rows<'a>(before: &'a str, after: &'a str) -> (Vec<DiffRow<'a>>, bool) {
    let (before_lines, before_clipped) = bounded_lines(before);
    let (after_lines, after_clipped) = bounded_lines(after);
    let ops = diff_ops(&before_lines, &after_lines);
    let mut rows = Vec::new();
    let mut index = 0;
    while index < ops.len() {
        match ops[index] {
            DiffOp::Equal(line) => {
                rows.push(DiffRow {
                    before: Some(line),
                    after: Some(line),
                    before_kind: CellKind::Equal,
                    after_kind: CellKind::Equal,
                });
                index += 1;
            }
            _ => {
                let start = index;
                while index < ops.len() && !matches!(ops[index], DiffOp::Equal(_)) {
                    index += 1;
                }
                let mut removed = Vec::new();
                let mut added = Vec::new();
                for op in &ops[start..index] {
                    match *op {
                        DiffOp::Removed(line) => removed.push(line),
                        DiffOp::Added(line) => added.push(line),
                        DiffOp::Equal(_) => {}
                    }
                }
                for pair in 0..removed.len().max(added.len()) {
                    let before = removed.get(pair).copied();
                    let after = added.get(pair).copied();
                    rows.push(DiffRow {
                        before,
                        after,
                        before_kind: if before.is_some() {
                            CellKind::Removed
                        } else {
                            CellKind::Empty
                        },
                        after_kind: if after.is_some() {
                            CellKind::Added
                        } else {
                            CellKind::Empty
                        },
                    });
                }
            }
        }
    }
    (rows, before_clipped || after_clipped)
}

fn diff_ops<'a>(before: &[&'a str], after: &[&'a str]) -> Vec<DiffOp<'a>> {
    let width = after.len() + 1;
    let mut lcs = vec![0_u16; (before.len() + 1) * width];
    for left in (0..before.len()).rev() {
        for right in (0..after.len()).rev() {
            let index = left * width + right;
            lcs[index] = if before[left] == after[right] {
                lcs[(left + 1) * width + right + 1] + 1
            } else {
                lcs[(left + 1) * width + right].max(lcs[left * width + right + 1])
            };
        }
    }

    let mut ops = Vec::with_capacity(before.len() + after.len());
    let (mut left, mut right) = (0, 0);
    while left < before.len() && right < after.len() {
        if before[left] == after[right] {
            ops.push(DiffOp::Equal(before[left]));
            left += 1;
            right += 1;
        } else if lcs[(left + 1) * width + right] >= lcs[left * width + right + 1] {
            ops.push(DiffOp::Removed(before[left]));
            left += 1;
        } else {
            ops.push(DiffOp::Added(after[right]));
            right += 1;
        }
    }
    while left < before.len() {
        ops.push(DiffOp::Removed(before[left]));
        left += 1;
    }
    while right < after.len() {
        ops.push(DiffOp::Added(after[right]));
        right += 1;
    }
    ops
}

fn bounded_lines(text: &str) -> (Vec<&str>, bool) {
    let (preview, bytes_clipped) = bounded_text(text, MAX_PREVIEW_BYTES);
    if preview.is_empty() {
        return (Vec::new(), bytes_clipped);
    }
    let mut lines: Vec<&str> = preview.split('\n').take(MAX_PREVIEW_LINES + 1).collect();
    let lines_clipped = lines.len() > MAX_PREVIEW_LINES;
    if lines_clipped {
        lines.truncate(MAX_PREVIEW_LINES);
    }
    (lines, bytes_clipped || lines_clipped)
}

fn source_lines(text: &str) -> Vec<&str> {
    if text.is_empty() {
        vec![""]
    } else {
        text.split('\n').collect()
    }
}

fn proposal_is_limited(item: &crate::agent::Proposal) -> bool {
    text_is_limited(&item.before) || text_is_limited(&item.after)
}

fn text_is_limited(text: &str) -> bool {
    bounded_text(text, MAX_PREVIEW_BYTES).1
        || text.split('\n').nth(MAX_PREVIEW_LINES).is_some()
        || text.split('\n').any(|line| line.len() > MAX_LINE_BYTES)
}

fn compact_text(text: &str, max_bytes: usize) -> String {
    let (preview, clipped) = bounded_text(text, max_bytes);
    if clipped {
        format!("{preview}...")
    } else {
        preview.to_owned()
    }
}

fn compact_line(text: &str, max_bytes: usize) -> String {
    let (preview, clipped) = bounded_text(text, max_bytes);
    if clipped {
        format!("{preview}...")
    } else {
        preview.to_owned()
    }
}

fn bounded_text(text: &str, max_bytes: usize) -> (&str, bool) {
    if text.len() <= max_bytes {
        return (text, false);
    }
    let mut end = max_bytes.min(text.len());
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    (&text[..end], true)
}
