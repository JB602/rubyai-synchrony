use eframe::egui::{self, Align2, FontId, Rect, Response, Sense, Stroke, Ui, Vec2, pos2, vec2};

use crate::{
    theme::{self, Palette},
    widgets::{Icon, paint_icon},
};

pub fn rule(ui: &mut Ui, p: &Palette) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter()
        .hline(rect.x_range(), rect.center().y, Stroke::new(1.0, p.border));
}

pub fn rail_button(ui: &mut Ui, icon: Icon, label: &str, selected: bool, p: &Palette) -> Response {
    let (r, response) = ui.allocate_exact_size(vec2(45.0, 42.0), Sense::click());
    let painter = ui.painter();
    if selected || response.hovered() || response.has_focus() {
        let tile = r.shrink2(vec2(5.0, 3.0));
        painter.rect_filled(tile, 4.0, if selected { p.active } else { p.hover });
        if selected {
            painter.vline(
                r.left() + 1.0,
                r.center().y - 11.0..=r.center().y + 11.0,
                Stroke::new(2.0, p.accent),
            );
        }
        if response.has_focus() {
            painter.rect_stroke(
                tile,
                4.0,
                Stroke::new(1.0, p.accent),
                egui::StrokeKind::Inside,
            );
        }
    }
    paint_icon(
        painter,
        Rect::from_center_size(r.center(), Vec2::splat(19.0)),
        icon,
        if selected {
            p.accent
        } else if response.hovered() {
            p.text
        } else {
            p.muted
        },
        1.55,
    );
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, selected, label));
    response.on_hover_text(label)
}

pub struct TabResponse {
    pub select: Response,
    pub close: bool,
}

pub fn tab(
    ui: &mut Ui,
    title: &str,
    icon: Icon,
    selected: bool,
    dirty: bool,
    pinned: bool,
    p: &Palette,
) -> TabResponse {
    let font = FontId::proportional(p.ui_size(12.5).min(18.0));
    let mut job = egui::text::LayoutJob::simple_singleline(
        title.to_owned(),
        font,
        egui::Color32::PLACEHOLDER,
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(p.ui_size(132.0).min(160.0));
    let label = ui.fonts_mut(|fonts| fonts.layout_job(job));
    let width = (label.size().x + 66.0).clamp(114.0, 198.0);
    let (r, _) = ui.allocate_exact_size(vec2(width, 35.0), Sense::hover());
    let select = ui.interact(
        Rect::from_min_max(
            r.min,
            pos2(r.right() - if pinned { 0.0 } else { 27.0 }, r.bottom()),
        ),
        ui.scope_id().with("select-tab"),
        Sense::click(),
    );
    let close = (!pinned).then(|| {
        ui.interact(
            Rect::from_min_max(pos2(r.right() - 27.0, r.top()), r.max),
            ui.scope_id().with("close-tab"),
            Sense::click(),
        )
    });
    let paint = ui.painter().with_clip_rect(r);
    let hovered = select.hovered() || close.as_ref().is_some_and(Response::hovered);
    if selected || hovered || select.has_focus() {
        paint.rect_filled(r, 0.0, if selected { p.panel_alt } else { p.hover });
        theme::paint_chrome_dither(
            &paint,
            r,
            if selected {
                p.accent.gamma_multiply(0.08)
            } else {
                p.text.gamma_multiply(0.035)
            },
        );
    }
    paint.vline(
        r.right() - 0.5,
        r.top() + 7.0..=r.bottom() - 7.0,
        Stroke::new(1.0, p.border),
    );
    if selected {
        paint.hline(r.x_range(), r.bottom() - 1.5, Stroke::new(3.0, p.accent));
    }
    if select.has_focus() {
        paint.rect_stroke(
            select.rect.shrink(2.0),
            2.0,
            Stroke::new(1.0, p.accent),
            egui::StrokeKind::Inside,
        );
    }
    let mid = r.center().y;
    paint_icon(
        &paint,
        Rect::from_center_size(pos2(r.left() + 15.0, mid), Vec2::splat(14.0)),
        icon,
        if selected { p.accent } else { p.faint },
        1.4,
    );
    paint.galley(
        pos2(r.left() + 28.0, mid - label.size().y / 2.0),
        label,
        if selected || hovered { p.text } else { p.muted },
    );
    let end = pos2(r.right() - 14.0, mid);
    if dirty && !close.as_ref().is_some_and(Response::hovered) {
        paint.add(egui::Shape::convex_polygon(
            vec![
                end - vec2(4.0, 0.0),
                end - vec2(0.0, 4.0),
                end + vec2(4.0, 0.0),
                end + vec2(0.0, 4.0),
            ],
            p.warning,
            Stroke::NONE,
        ));
    } else {
        if let Some(close) = &close {
            if close.hovered() || close.has_focus() {
                paint.rect_filled(Rect::from_center_size(end, Vec2::splat(20.0)), 3.0, p.hover);
            }
        }
        paint_icon(
            &paint,
            Rect::from_center_size(end, Vec2::splat(13.0)),
            if pinned { Icon::Bookmark } else { Icon::Close },
            p.faint,
            1.4,
        );
    }
    select.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, selected, title));
    TabResponse {
        select: select.on_hover_text(title),
        close: close.is_some_and(|r| {
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Close tab"));
            r.on_hover_text("Close tab").clicked()
        }),
    }
}

pub fn split_label(ui: &mut Ui, label: &str, p: &Palette) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 25.0), Sense::hover());
    ui.painter().rect_filled(r, 0.0, p.panel);
    ui.painter()
        .hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, p.border));
    ui.painter().text(
        r.left_center() + vec2(12.0, 0.0),
        Align2::LEFT_CENTER,
        label,
        FontId::monospace(10.5),
        p.muted,
    );
}

pub fn command_row(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    key: &str,
    selected: bool,
    p: &Palette,
) -> Response {
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
    let painter = ui.painter().with_clip_rect(r);
    if selected || response.hovered() || response.has_focus() {
        painter.rect_filled(r, 4.0, if selected { p.active } else { p.hover });
    }
    let ink = if selected { p.accent } else { p.muted };
    paint_icon(
        &painter,
        Rect::from_center_size(r.left_center() + vec2(16.0, 0.0), Vec2::splat(15.0)),
        icon,
        ink,
        1.5,
    );
    let key_x = if key.is_empty() {
        r.right() - 10.0
    } else {
        r.right() - 120.0
    };
    if !key.is_empty() {
        painter.text(
            r.right_center() - vec2(10.0, 0.0),
            Align2::RIGHT_CENTER,
            key,
            FontId::monospace(11.0),
            p.muted,
        );
    }
    let mut job = egui::text::LayoutJob::simple_singleline(
        label.to_owned(),
        FontId::proportional(14.0),
        p.text,
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width((key_x - r.left() - 32.0).max(0.0));
    let title = ui.fonts_mut(|f| f.layout_job(job));
    painter.galley(
        r.left_center() + vec2(32.0, -title.size().y * 0.5),
        title,
        p.text,
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, selected, label)
    });
    response
}
