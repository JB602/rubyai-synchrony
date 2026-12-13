use std::sync::Arc;

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Layout, Painter, Pos2, Rect, Response,
    RichText, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, pos2,
    text::{Galley, LayoutJob},
    vec2,
};

use crate::{
    theme::{PRODUCT_DESCRIPTOR, PRODUCT_MARK, Palette, gemstone, paint_cut_panel, paint_stipple},
    vault::GraphData,
};

#[derive(Default)]
pub struct GraphState {
    pub zoom: f32,
    pub pan: Vec2,
    positions: Vec<Pos2>,
    last_clicked: Option<(egui::Id, String)>,
}

pub struct GraphResponse {
    pub clicked: Option<String>,
    pub double_clicked: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    PanelLeft,
    PanelRight,
    Settings,
    Plus,
    Search,
    Star,
    StarFilled,
    Files,
    Inbox,
    Graph,
    Tags,
    Bookmark,
    Folder,
    Refresh,
    Close,
    Minimize,
    Maximize,
    Restore,
    ChevronDown,
    ChevronRight,
    Split,
    Book,
    Pencil,
    Fit,
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    Command,
    Calendar,
    Play,
    Palette,
    Sun,
    Moon,
}

pub fn paint_icon(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32, width: f32) {
    let point = |x: f32, y: f32| {
        Pos2::new(
            rect.min.x + x / 24.0 * rect.width(),
            rect.min.y + y / 24.0 * rect.height(),
        )
    };
    let line = |points: &[(f32, f32)]| {
        painter.add(egui::Shape::line(
            points.iter().map(|(x, y)| point(*x, *y)).collect(),
            Stroke::new(width, color),
        ));
    };
    let closed = |points: &[(f32, f32)]| {
        painter.add(egui::Shape::closed_line(
            points.iter().map(|(x, y)| point(*x, *y)).collect(),
            Stroke::new(width, color),
        ));
    };
    let circle = |x: f32, y: f32, radius: f32| {
        painter.circle_stroke(
            point(x, y),
            radius / 24.0 * rect.width(),
            Stroke::new(width, color),
        );
    };

    match icon {
        Icon::Inbox => {
            closed(&[
                (3.0, 12.0),
                (6.5, 5.0),
                (17.5, 5.0),
                (21.0, 12.0),
                (21.0, 19.0),
                (3.0, 19.0),
            ]);
            line(&[
                (3.0, 12.0),
                (8.0, 12.0),
                (9.5, 15.0),
                (14.5, 15.0),
                (16.0, 12.0),
                (21.0, 12.0),
            ]);
        }
        Icon::PanelLeft => {
            painter.rect_stroke(
                Rect::from_min_max(point(3.0, 3.0), point(21.0, 21.0)),
                CornerRadius::same(2),
                Stroke::new(width, color),
                StrokeKind::Inside,
            );
            line(&[(9.0, 3.0), (9.0, 21.0)]);
        }
        Icon::PanelRight => {
            painter.rect_stroke(
                Rect::from_min_max(point(3.0, 3.0), point(21.0, 21.0)),
                CornerRadius::same(2),
                Stroke::new(width, color),
                StrokeKind::Inside,
            );
            line(&[(15.0, 3.0), (15.0, 21.0)]);
        }
        Icon::Settings => {
            for (y, knob) in [(6.0, 9.0), (12.0, 15.0), (18.0, 10.0)] {
                line(&[(3.0, y), (knob - 3.0, y)]);
                line(&[(knob + 3.0, y), (21.0, y)]);
                circle(knob, y, 2.25);
            }
        }
        Icon::Plus => {
            line(&[(5.0, 12.0), (19.0, 12.0)]);
            line(&[(12.0, 5.0), (12.0, 19.0)]);
        }
        Icon::Search => {
            circle(10.5, 10.5, 6.5);
            line(&[(15.2, 15.2), (21.0, 21.0)]);
        }
        Icon::Star | Icon::StarFilled => {
            closed(&[
                (12.0, 3.0),
                (15.0, 9.0),
                (21.0, 10.0),
                (17.0, 14.0),
                (18.0, 21.0),
                (12.0, 18.0),
                (6.0, 21.0),
                (7.0, 14.0),
                (3.0, 10.0),
                (9.0, 9.0),
            ]);
            if icon == Icon::StarFilled {
                painter.circle_filled(point(12.0, 12.5), width * 2.2, color);
            }
        }
        Icon::Files => {
            closed(&[
                (6.0, 3.0),
                (14.0, 3.0),
                (19.0, 8.0),
                (19.0, 21.0),
                (5.0, 21.0),
                (5.0, 3.0),
            ]);
            line(&[(14.0, 3.0), (14.0, 8.0), (19.0, 8.0)]);
            line(&[(8.0, 13.0), (16.0, 13.0)]);
            line(&[(8.0, 17.0), (14.0, 17.0)]);
        }
        Icon::Graph => {
            circle(6.0, 6.0, 2.2);
            circle(18.0, 6.0, 2.2);
            circle(12.0, 18.0, 2.2);
            line(&[(7.4, 7.8), (10.8, 15.8)]);
            line(&[(16.6, 7.8), (13.2, 15.8)]);
            line(&[(8.2, 6.0), (15.8, 6.0)]);
        }
        Icon::Tags => {
            line(&[(9.0, 3.0), (7.0, 21.0)]);
            line(&[(17.0, 3.0), (15.0, 21.0)]);
            line(&[(3.0, 9.0), (21.0, 9.0)]);
            line(&[(3.0, 15.0), (21.0, 15.0)]);
        }
        Icon::Bookmark => {
            closed(&[
                (6.0, 3.0),
                (18.0, 3.0),
                (18.0, 21.0),
                (12.0, 16.0),
                (6.0, 21.0),
            ]);
        }
        Icon::Folder => {
            closed(&[
                (3.0, 7.0),
                (10.0, 7.0),
                (12.0, 9.0),
                (21.0, 9.0),
                (21.0, 20.0),
                (3.0, 20.0),
                (3.0, 7.0),
            ]);
        }
        Icon::Refresh => {
            let mut arc = Vec::new();
            for step in 0..=26 {
                let angle = -1.0 + step as f32 / 26.0 * 5.9;
                arc.push(point(12.0 + 8.0 * angle.cos(), 12.0 + 8.0 * angle.sin()));
            }
            painter.add(egui::Shape::line(arc, Stroke::new(width, color)));
            line(&[(17.5, 3.0), (20.5, 7.0), (16.0, 8.0)]);
        }
        Icon::Close => {
            line(&[(5.0, 5.0), (19.0, 19.0)]);
            line(&[(19.0, 5.0), (5.0, 19.0)]);
        }
        Icon::Minimize => line(&[(5.0, 17.0), (19.0, 17.0)]),
        Icon::Maximize => closed(&[(5.0, 5.0), (19.0, 5.0), (19.0, 19.0), (5.0, 19.0)]),
        Icon::Restore => {
            line(&[
                (8.0, 8.0),
                (8.0, 4.0),
                (20.0, 4.0),
                (20.0, 16.0),
                (16.0, 16.0),
            ]);
            closed(&[(4.0, 8.0), (16.0, 8.0), (16.0, 20.0), (4.0, 20.0)]);
        }
        Icon::ChevronDown => line(&[(6.0, 9.0), (12.0, 15.0), (18.0, 9.0)]),
        Icon::ChevronRight => line(&[(9.0, 6.0), (15.0, 12.0), (9.0, 18.0)]),
        Icon::Split => {
            painter.rect_stroke(
                Rect::from_min_max(point(3.0, 4.0), point(21.0, 20.0)),
                CornerRadius::same(2),
                Stroke::new(width, color),
                StrokeKind::Inside,
            );
            line(&[(12.0, 4.0), (12.0, 20.0)]);
        }
        Icon::Book => {
            line(&[
                (3.0, 5.0),
                (9.0, 5.0),
                (12.0, 8.0),
                (15.0, 5.0),
                (21.0, 5.0),
                (21.0, 19.0),
                (15.0, 19.0),
                (12.0, 16.0),
                (9.0, 19.0),
                (3.0, 19.0),
                (3.0, 5.0),
            ]);
        }
        Icon::Pencil => {
            closed(&[
                (4.0, 20.0),
                (5.0, 14.0),
                (16.0, 3.0),
                (21.0, 8.0),
                (10.0, 19.0),
            ]);
            line(&[(14.0, 5.0), (19.0, 10.0)]);
        }
        Icon::Fit => {
            line(&[(4.0, 9.0), (4.0, 4.0), (9.0, 4.0)]);
            line(&[(15.0, 4.0), (20.0, 4.0), (20.0, 9.0)]);
            line(&[(4.0, 15.0), (4.0, 20.0), (9.0, 20.0)]);
            line(&[(20.0, 15.0), (20.0, 20.0), (15.0, 20.0)]);
        }
        Icon::ArrowLeft => {
            line(&[(19.0, 12.0), (5.0, 12.0)]);
            line(&[(11.0, 6.0), (5.0, 12.0), (11.0, 18.0)]);
        }
        Icon::ArrowRight => {
            line(&[(5.0, 12.0), (19.0, 12.0)]);
            line(&[(13.0, 6.0), (19.0, 12.0), (13.0, 18.0)]);
        }
        Icon::ArrowUp => {
            line(&[(12.0, 19.0), (12.0, 5.0)]);
            line(&[(6.0, 11.0), (12.0, 5.0), (18.0, 11.0)]);
        }
        Icon::Command => {
            circle(7.0, 7.0, 2.0);
            circle(17.0, 7.0, 2.0);
            circle(7.0, 17.0, 2.0);
            circle(17.0, 17.0, 2.0);
            line(&[(9.0, 7.0), (15.0, 7.0)]);
            line(&[(9.0, 17.0), (15.0, 17.0)]);
            line(&[(7.0, 9.0), (7.0, 15.0)]);
            line(&[(17.0, 9.0), (17.0, 15.0)]);
        }
        Icon::Calendar => {
            painter.rect_stroke(
                Rect::from_min_max(point(3.0, 5.0), point(21.0, 21.0)),
                CornerRadius::same(2),
                Stroke::new(width, color),
                StrokeKind::Inside,
            );
            line(&[(8.0, 2.0), (8.0, 7.0)]);
            line(&[(16.0, 2.0), (16.0, 7.0)]);
            line(&[(3.0, 10.0), (21.0, 10.0)]);
        }
        Icon::Play => {
            painter.add(egui::Shape::convex_polygon(
                vec![point(7.0, 4.0), point(20.0, 12.0), point(7.0, 20.0)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Palette => {
            closed(&[
                (4.0, 12.0),
                (5.0, 8.0),
                (8.0, 5.0),
                (12.0, 4.0),
                (16.0, 5.0),
                (19.0, 8.0),
                (20.0, 12.0),
                (18.0, 14.0),
                (15.0, 14.0),
                (14.0, 16.0),
                (14.0, 19.0),
                (10.0, 20.0),
                (7.0, 18.0),
                (5.0, 15.0),
            ]);
            for (x, y) in [(8.0, 9.0), (12.0, 7.0), (16.0, 9.0), (9.0, 13.0)] {
                painter.circle_filled(point(x, y), width * 1.2, color);
            }
        }
        Icon::Sun => {
            circle(12.0, 12.0, 4.0);
            for (x1, y1, x2, y2) in [
                (12.0, 1.0, 12.0, 4.0),
                (12.0, 20.0, 12.0, 23.0),
                (1.0, 12.0, 4.0, 12.0),
                (20.0, 12.0, 23.0, 12.0),
                (4.2, 4.2, 6.3, 6.3),
                (17.7, 17.7, 19.8, 19.8),
                (19.8, 4.2, 17.7, 6.3),
                (6.3, 17.7, 4.2, 19.8),
            ] {
                line(&[(x1, y1), (x2, y2)]);
            }
        }
        Icon::Moon => {
            closed(&[
                (20.0, 15.0),
                (18.0, 19.0),
                (14.0, 21.0),
                (10.0, 20.0),
                (7.0, 17.0),
                (6.0, 13.0),
                (8.0, 8.0),
                (12.0, 5.0),
                (16.0, 5.0),
                (18.0, 7.0),
                (15.0, 8.0),
                (13.0, 12.0),
                (14.0, 16.0),
                (17.0, 18.0),
            ]);
        }
    }
}

fn line_galley(
    painter: &Painter,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
) -> Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap.max_width = width.max(0.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    painter.layout_job(job)
}

fn paint_control(
    painter: &Painter,
    rect: Rect,
    response: &Response,
    active: bool,
    framed: bool,
    p: &Palette,
) {
    let focused = response.has_focus();
    let pressed = response.is_pointer_button_down_on();
    let (fill, rim) = if active || pressed {
        (p.active, p.accent)
    } else if focused || response.hovered() {
        (p.hover, if focused { p.accent } else { p.faint })
    } else if framed {
        (p.panel_alt, p.border)
    } else {
        return;
    };
    paint_cut_panel(painter, rect, 5.0, fill, Stroke::new(1.0, rim));
    if active && rect.width() >= 16.0 && rect.height() >= 16.0 {
        painter.line_segment(
            [
                rect.left_top() + vec2(2.5, 5.0),
                rect.left_bottom() + vec2(2.5, -6.0),
            ],
            Stroke::new(1.5, p.accent),
        );
    }
}

pub fn small_icon_button(ui: &mut Ui, icon: Icon, tooltip: &str, p: &Palette) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(25.0), Sense::click());
    paint_control(ui.painter(), rect.shrink(1.0), &response, false, false, p);
    paint_icon(
        ui.painter(),
        Rect::from_center_size(rect.center(), Vec2::splat(14.0)),
        icon,
        if response.hovered() { p.text } else { p.muted },
        1.45,
    );
    response.on_hover_text(tooltip)
}

pub fn icon_pill(ui: &mut Ui, icon: Icon, text: &str, active: bool, p: &Palette) -> Response {
    pill(
        ui,
        icon,
        text,
        active,
        p,
        p.ui_size(12.5).min(18.0),
        p.ui_size(27.0).clamp(27.0, 42.0),
        p.ui_size(196.0).min(320.0),
    )
}

pub fn titlebar_pill(ui: &mut Ui, icon: Icon, text: &str, active: bool, p: &Palette) -> Response {
    pill(
        ui,
        icon,
        text,
        active,
        p,
        p.ui_size(12.5).min(18.0),
        33.0,
        220.0,
    )
}

fn pill(
    ui: &mut Ui,
    icon: Icon,
    text: &str,
    active: bool,
    p: &Palette,
    font_size: f32,
    height: f32,
    max_width: f32,
) -> Response {
    let max_width = ui.available_width().clamp(0.0, max_width);
    let icon_size = (font_size * 1.1).clamp(14.0, 19.0);
    let side_padding = (height * 0.37).clamp(10.0, 14.0);
    let gap = (font_size * 0.48).clamp(6.0, 9.0);
    let text_width = (max_width - 2.0 * side_padding - icon_size - gap).max(0.0);
    let galley = line_galley(
        ui.painter(),
        text,
        FontId::proportional(font_size),
        p.text,
        text_width,
    );
    let width = (galley.size().x + 2.0 * side_padding + icon_size + gap).min(max_width);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let painter = ui.painter().with_clip_rect(rect);
    paint_control(&painter, rect.shrink(1.0), &response, active, true, p);
    paint_icon(
        &painter,
        Rect::from_center_size(
            pos2(
                rect.left() + (side_padding + icon_size * 0.5).min(width * 0.5),
                rect.center().y,
            ),
            Vec2::splat(icon_size),
        ),
        icon,
        if active { p.accent } else { p.muted },
        1.45,
    );
    let elided = galley.elided || width < 36.0;
    if width >= 36.0 {
        painter.galley(
            pos2(
                rect.left() + side_padding + icon_size + gap,
                rect.center().y - galley.size().y / 2.0,
            ),
            galley,
            p.text,
        );
    }
    if elided {
        response.on_hover_text(text)
    } else {
        response
    }
}

pub fn icon_label(ui: &mut Ui, icon: Icon, text: &str, p: &Palette) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
        paint_icon(
            ui.painter(),
            Rect::from_center_size(rect.center(), Vec2::splat(14.0)),
            icon,
            p.success,
            1.4,
        );
        ui.add(
            egui::Label::new(RichText::new(text).size(p.ui_size(12.0)).color(p.muted)).truncate(),
        );
    });
}

pub fn detail_icon_button(
    ui: &mut Ui,
    icon: Icon,
    title: &str,
    detail: &str,
    active: bool,
    p: &Palette,
) -> Response {
    let width = ui.available_width().max(0.0);
    let row_height = p.ui_size(44.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, row_height), Sense::click());
    let painter = ui.painter().with_clip_rect(rect);
    paint_control(
        &painter,
        rect.shrink2(vec2(3.0, 1.0)),
        &response,
        active,
        false,
        p,
    );
    paint_icon(
        &painter,
        Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), Vec2::splat(15.0)),
        icon,
        if active { p.accent } else { p.muted },
        1.4,
    );
    let mut elided = width < 40.0;
    if !elided {
        for (text, color, size, y) in [
            (title, p.text, p.ui_size(12.0), p.ui_size(13.0)),
            (detail, p.muted, p.ui_size(11.0), p.ui_size(30.0)),
        ] {
            let line = line_galley(
                &painter,
                text,
                FontId::proportional(size),
                color,
                width - 40.0,
            );
            elided |= line.elided;
            painter.galley(
                pos2(rect.left() + 31.0, rect.top() + y - line.size().y / 2.0),
                line,
                color,
            );
        }
    }
    if elided {
        response.on_hover_text(format!("{title}\n{detail}"))
    } else {
        response
    }
}

fn paint_graph_field(painter: &Painter, rect: Rect, pan: Vec2, zoom: f32, p: &Palette) {
    painter.rect_filled(rect, CornerRadius::ZERO, p.bg);

    let origin = rect.center() + pan;
    let spacing = (34.0 * zoom.sqrt()).clamp(22.0, 58.0);
    let minor_grid = Stroke::new(1.0, p.faint.gamma_multiply(0.12));
    let major_grid = Stroke::new(1.0, p.faint.gamma_multiply(0.21));
    let tick_stroke = Stroke::new(1.0, p.faint.gamma_multiply(0.35));

    let first_x = ((rect.left() - origin.x) / spacing).floor() as i32 - 1;
    let last_x = ((rect.right() - origin.x) / spacing).ceil() as i32 + 1;
    for tick in first_x..=last_x {
        let x = origin.x + tick as f32 * spacing;
        let major = tick.rem_euclid(4) == 0;
        painter.line_segment(
            [pos2(x, rect.top()), pos2(x, rect.bottom())],
            if major { major_grid } else { minor_grid },
        );
        let length = if major { 5.0 } else { 3.0 };
        painter.line_segment(
            [pos2(x, rect.bottom()), pos2(x, rect.bottom() - length)],
            tick_stroke,
        );
    }

    let first_y = ((rect.top() - origin.y) / spacing).floor() as i32 - 1;
    let last_y = ((rect.bottom() - origin.y) / spacing).ceil() as i32 + 1;
    for tick in first_y..=last_y {
        let y = origin.y + tick as f32 * spacing;
        let major = tick.rem_euclid(4) == 0;
        painter.line_segment(
            [pos2(rect.left(), y), pos2(rect.right(), y)],
            if major { major_grid } else { minor_grid },
        );
        let length = if major { 5.0 } else { 3.0 };
        painter.line_segment(
            [pos2(rect.left(), y), pos2(rect.left() + length, y)],
            tick_stroke,
        );
    }

    let axis_stroke = Stroke::new(1.0, p.accent.gamma_multiply(0.16));
    if (rect.left()..=rect.right()).contains(&origin.x) {
        painter.line_segment(
            [pos2(origin.x, rect.top()), pos2(origin.x, rect.bottom())],
            axis_stroke,
        );
    }
    if (rect.top()..=rect.bottom()).contains(&origin.y) {
        painter.line_segment(
            [pos2(rect.left(), origin.y), pos2(rect.right(), origin.y)],
            axis_stroke,
        );
    }

    painter.rect_stroke(
        rect,
        CornerRadius::ZERO,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
}

fn paint_graph_node(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    ink: Color32,
    focus: bool,
    p: &Palette,
) {
    let vertices = |r| {
        [
            vec2(-0.20, -1.0),
            vec2(0.72, -0.70),
            vec2(1.0, 0.08),
            vec2(0.43, 0.94),
            vec2(-0.65, 0.76),
            vec2(-1.0, -0.12),
            vec2(-0.72, -0.72),
        ]
        .map(|v| center + v * r)
    };
    let [a, b, c, d, e, f, g] = vertices(radius);
    if focus {
        painter.add(Shape::convex_polygon(
            vertices(radius + 3.5).to_vec(),
            p.bg,
            Stroke::new(1.0, ink.gamma_multiply(0.72)),
        ));
    }
    painter.add(Shape::convex_polygon(
        vec![a, b, c, d, e, f, g],
        ink,
        Stroke::new(1.0, p.bg),
    ));
    let joint = center + vec2(0.04, -0.06) * radius;
    painter.add(Shape::convex_polygon(
        vec![g, a, b, joint],
        ink.lerp_to_gamma(p.text, 0.18),
        Stroke::NONE,
    ));
    painter.add(Shape::convex_polygon(
        vec![joint, c, d, e],
        ink.lerp_to_gamma(p.bg, 0.24),
        Stroke::NONE,
    ));
    painter.add(Shape::convex_polygon(
        vec![joint, e, f, g],
        ink.lerp_to_gamma(p.text, 0.38),
        Stroke::NONE,
    ));
}

fn paint_graph_edge(
    painter: &Painter,
    from: Pos2,
    to: Pos2,
    from_radius: f32,
    to_radius: f32,
    bend_sign: f32,
    tier: u8,
    p: &Palette,
) {
    let direction = to - from;
    if direction.length_sq() < 1.0 {
        return;
    }
    let unit = direction.normalized();
    let start = from + unit * (from_radius + 2.0);
    let end = to - unit * (to_radius + 5.0);
    let segment = end - start;
    if segment.length_sq() < 1.0 {
        return;
    }

    let normal = vec2(-segment.y, segment.x).normalized();
    let bend = (segment.length() * 0.055).clamp(3.0, 10.0) * bend_sign;
    let hinge = start + segment * 0.55 + normal * bend;
    let (width, ink) = match tier {
        2 => (1.65, p.accent.gamma_multiply(0.94)),
        1 => (1.30, p.success.gamma_multiply(0.88)),
        _ => (0.85, p.faint.gamma_multiply(0.36)),
    };
    painter.add(Shape::line(
        vec![start, hinge, end],
        Stroke::new(width, ink),
    ));

    if tier > 0 {
        let tangent = (end - hinge).normalized();
        let head_length = (5.0 + width * 1.5).min(8.0);
        let head_width = 2.3 + width * 0.65;
        let base = end - tangent * head_length;
        let side = vec2(-tangent.y, tangent.x) * head_width;
        painter.add(Shape::convex_polygon(
            vec![end, base + side, base - side],
            ink,
            Stroke::NONE,
        ));
    }
}

impl GraphState {
    pub fn show(
        &mut self,
        ui: &mut Ui,
        data: &GraphData,
        selected: Option<&str>,
        p: &Palette,
    ) -> GraphResponse {
        if !self.zoom.is_finite() || self.zoom <= 0.0 {
            self.zoom = 1.0;
        }
        let available = ui.available_size_before_wrap();
        let width = if available.x.is_finite() {
            available.x.max(1.0)
        } else {
            520.0
        };
        let height = if available.y.is_finite() {
            available.y.max(1.0)
        } else {
            360.0
        };
        let desired = vec2(
            width,
            if width < 330.0 {
                height.min(width * 1.24)
            } else {
                height
            },
        );
        let (response, painter) = ui.allocate_painter(desired, Sense::click_and_drag());
        let rect = response.rect;

        if response.dragged() {
            self.pan += response.drag_delta();
        }
        let pointer = response.hover_pos();
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll.abs() > 0.01 {
                let previous_zoom = self.zoom;
                let next_zoom = (previous_zoom * (scroll * 0.0015).exp()).clamp(0.45, 2.8);
                if let Some(pointer) = pointer {
                    let cursor_offset = pointer - rect.center();
                    let factor = next_zoom / previous_zoom;
                    self.pan = cursor_offset - (cursor_offset - self.pan) * factor;
                }
                self.zoom = next_zoom;
            }
        }
        paint_graph_field(&painter, rect, self.pan, self.zoom, p);

        if data.nodes.is_empty() {
            self.positions.clear();
            self.last_clicked = None;
            if rect.width() >= 60.0 && rect.height() >= 56.0 {
                let center = rect.center();
                let symbol = Rect::from_center_size(center - vec2(0.0, 13.0), Vec2::splat(36.0));
                paint_cut_panel(
                    &painter,
                    symbol,
                    6.0,
                    p.panel_alt,
                    Stroke::new(1.0, p.border),
                );
                paint_icon(&painter, symbol.shrink(8.0), Icon::Graph, p.accent, 1.5);
                painter.text(
                    center + vec2(0.0, 17.0),
                    Align2::CENTER_CENTER,
                    "No notes",
                    FontId::monospace(11.0),
                    p.muted,
                );
            }
            return GraphResponse {
                clicked: None,
                double_clicked: None,
            };
        }

        let overview = graph_overview(data, selected);
        let view = overview.as_ref().unwrap_or(data);
        let center = rect.center() + self.pan;
        let base_radius = (rect.width().min(rect.height()) * 0.34)
            .max(70.0_f32.min(rect.width().min(rect.height()) * 0.45));
        let radius = base_radius * self.zoom;
        self.positions.clear();
        let count = view.nodes.len();
        let selected = selected.and_then(|path| view.nodes.iter().position(|n| n.path == path));
        let center_index = selected.unwrap_or(0);
        let mut selected_neighbors = vec![false; count];
        if let Some(selected) = selected {
            for &(a, b) in &view.edges {
                if a == selected && b < count {
                    selected_neighbors[b] = true;
                } else if b == selected && a < count {
                    selected_neighbors[a] = true;
                }
            }
        }
        let neighbor_count = selected_neighbors
            .iter()
            .filter(|related| **related)
            .count();
        let mut neighbor_slot = 0;
        let scale = (count as f32).sqrt().max(1.0);
        for (index, &is_selected_neighbor) in selected_neighbors.iter().enumerate() {
            let offset = if index == center_index {
                Vec2::ZERO
            } else if is_selected_neighbor && neighbor_count > 0 {
                let angle = -std::f32::consts::FRAC_PI_2
                    + neighbor_slot as f32 * std::f32::consts::TAU / neighbor_count as f32;
                neighbor_slot += 1;
                vec2(angle.cos(), angle.sin()) * 0.46
            } else {
                // The first note takes the selected note's old slot instead of occupying the center twice.
                let slot = (if index == 0 { center_index } else { index }) as f32;
                let angle = slot * 2.399_963_1;
                let distance = 0.65 + (slot.sqrt() / scale).min(1.0) * 0.30;
                vec2(angle.cos(), angle.sin()) * distance
            };
            self.positions.push(center + offset * radius);
        }
        let radii: Vec<f32> = view
            .nodes
            .iter()
            .map(|node| {
                (4.5 + (node.degree as f32).sqrt() * 1.7).clamp(5.0, 13.0) * self.zoom.sqrt()
            })
            .collect();
        let hovered = pointer.and_then(|pointer| {
            self.positions
                .iter()
                .zip(&radii)
                .enumerate()
                .filter_map(|(i, (&pos, &r))| {
                    let d = pointer.distance(pos);
                    (d <= r + 5.0).then_some((i, d))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(i, _)| i)
        });
        if hovered.is_some() && !response.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        } else if response.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }

        let mut related = vec![false; count];
        for pass in 0..3 {
            for &(a, b) in &view.edges {
                let (Some(&pa), Some(&pb)) = (self.positions.get(a), self.positions.get(b)) else {
                    continue;
                };
                let tier = if selected == Some(a) || selected == Some(b) {
                    2
                } else if hovered == Some(a) || hovered == Some(b) {
                    1
                } else {
                    0
                };
                if tier != pass {
                    continue;
                }
                if tier != 0 {
                    related[a] = true;
                    related[b] = true;
                }
                let delta = pb - pa;
                if !rect.intersects(Rect::from_two_pos(pa, pb).expand(12.0))
                    || delta.length_sq() < 1.0
                {
                    continue;
                }
                paint_graph_edge(
                    &painter,
                    pa,
                    pb,
                    radii[a],
                    radii[b],
                    if a < b { 1.0 } else { -1.0 },
                    tier,
                    p,
                );
            }
        }

        if let Some(index) = selected {
            related[index] = true;
        }
        if let Some(index) = hovered {
            related[index] = true;
        }

        let node_order = (0..count)
            .filter(|&i| Some(i) != selected && Some(i) != hovered)
            .chain(selected)
            .chain(hovered.filter(|&i| Some(i) != selected));
        for i in node_order {
            let pos = self.positions[i];
            let focus = Some(i) == selected || Some(i) == hovered;
            if rect.expand(radii[i] + 4.0).contains(pos) {
                let ink = if Some(i) == selected {
                    p.accent
                } else if focus || related[i] {
                    p.success
                } else {
                    p.faint
                };
                paint_graph_node(&painter, pos, radii[i], ink, focus, p);
            }
        }

        let zoom = Rect::from_min_size(rect.right_bottom() - vec2(53.0, 28.0), vec2(46.0, 20.0));
        let mut labels = vec![zoom];
        let bounds = rect.shrink(7.0);
        let width = (rect.width() * 0.42).clamp(36.0, 172.0);
        let label_limit = if count > 48 { 12 } else { 18 };
        let label_order = selected
            .into_iter()
            .chain(hovered.filter(|&i| Some(i) != selected))
            .chain((0..count).filter(|&i| Some(i) != selected && Some(i) != hovered && related[i]))
            .take(label_limit);
        let mut hover_tooltip = hovered.is_some();
        for i in label_order {
            let pos = self.positions[i];
            if !bounds.contains(pos) {
                continue;
            }
            let focus = Some(i) == selected || Some(i) == hovered;
            let color = if focus { p.text } else { p.muted };
            let galley = line_galley(
                &painter,
                &view.nodes[i].title,
                FontId::proportional(if focus { 12.5 } else { 11.5 }),
                color,
                width,
            );
            let size = galley.size() + vec2(12.0, 5.0);
            let r = radii[i] + if focus { 8.0 } else { 5.0 };
            let candidates = [
                pos + vec2(r, -size.y * 0.5),
                pos + vec2(-size.x * 0.5, r),
                pos + vec2(-r - size.x, -size.y * 0.5),
                pos + vec2(-size.x * 0.5, -r - size.y),
            ];
            let Some(label) = candidates
                .into_iter()
                .map(|min| Rect::from_min_size(min, size))
                .find(|&label| {
                    bounds.contains_rect(label)
                        && !labels
                            .iter()
                            .any(|used| label.expand(2.0).intersects(*used))
                        && !self.positions.iter().zip(&radii).enumerate().any(
                            |(index, (&node, &radius))| {
                                index != i && label.expand(radius + 2.0).contains(node)
                            },
                        )
                })
            else {
                continue;
            };
            let (fill, outline) = if Some(i) == selected {
                (p.active, p.accent)
            } else if Some(i) == hovered {
                (p.panel_alt, p.success)
            } else {
                (p.panel, p.border)
            };
            paint_cut_panel(&painter, label, 4.0, fill, Stroke::new(1.0, outline));
            if Some(i) == hovered {
                hover_tooltip = galley.elided;
            }
            painter.galley(label.min + vec2(6.0, 2.5), galley, color);
            labels.push(label);
        }
        if bounds.contains_rect(zoom) {
            paint_cut_panel(&painter, zoom, 4.0, p.panel_alt, Stroke::new(1.0, p.border));
            painter.text(
                zoom.center(),
                Align2::CENTER_CENTER,
                format!("{:.0}%", self.zoom * 100.0),
                FontId::monospace(11.0),
                p.muted,
            );
        }

        if overview.is_some() {
            let label = if view.nodes.len() == data.nodes.len() {
                format!("Links: {}/{}", view.edges.len(), data.edges.len())
            } else {
                format!(
                    "Subset: {}/{} nodes, {}/{} links",
                    view.nodes.len(),
                    data.nodes.len(),
                    view.edges.len(),
                    data.edges.len()
                )
            };
            let text = painter.layout_no_wrap(label, FontId::monospace(10.0), p.muted);
            let badge = Rect::from_min_size(
                rect.left_top() + vec2(8.0, 8.0),
                text.size() + vec2(12.0, 8.0),
            );
            paint_cut_panel(
                &painter,
                badge,
                3.0,
                p.panel_alt,
                Stroke::new(1.0, p.border),
            );
            painter.galley(badge.min + vec2(6.0, 4.0), text, p.muted);
        }

        if let Some(i) = hovered.filter(|_| hover_tooltip) {
            response.clone().on_hover_text(&view.nodes[i].title);
        }
        let mut result = GraphResponse {
            clicked: None,
            double_clicked: None,
        };
        if response.clicked() {
            let hit = hovered.map(|i| view.nodes[i].path.clone());
            if response.double_clicked() {
                // A single click recenters the layout before the second click lands.
                result.double_clicked = self
                    .last_clicked
                    .take()
                    .filter(|(id, path)| {
                        *id == response.id && view.nodes.iter().any(|n| n.path == *path)
                    })
                    .map(|(_, path)| path)
                    .or(hit);
            } else {
                self.last_clicked = hit.clone().map(|path| (response.id, path));
                result.clicked = hit;
            }
        }
        result
    }
}

const GRAPH_OVERVIEW_NODE_LIMIT: usize = 512;
const GRAPH_OVERVIEW_EDGE_LIMIT: usize = 2048;

fn graph_overview(data: &GraphData, selected: Option<&str>) -> Option<GraphData> {
    if data.nodes.len() <= GRAPH_OVERVIEW_NODE_LIMIT
        && data.edges.len() <= GRAPH_OVERVIEW_EDGE_LIMIT
    {
        return None;
    }
    if data.nodes.is_empty() {
        return Some(GraphData::default());
    }

    let count = data.nodes.len();
    let selected_index =
        selected.and_then(|path| data.nodes.iter().position(|node| node.path == path));
    let center = selected_index.unwrap_or(0);
    let mut neighbors = vec![false; count];
    if selected_index.is_some() {
        for &(a, b) in &data.edges {
            if a == center && b < count {
                neighbors[b] = true;
            } else if b == center && a < count {
                neighbors[a] = true;
            }
        }
    }

    let mut indices = Vec::with_capacity(GRAPH_OVERVIEW_NODE_LIMIT);
    let mut included = vec![false; count];
    indices.push(center);
    included[center] = true;
    for (index, is_neighbor) in neighbors.iter().copied().enumerate() {
        if is_neighbor && !included[index] && indices.len() < GRAPH_OVERVIEW_NODE_LIMIT {
            indices.push(index);
            included[index] = true;
        }
    }
    for (index, is_included) in included.iter_mut().enumerate() {
        if indices.len() == GRAPH_OVERVIEW_NODE_LIMIT {
            break;
        }
        if !*is_included {
            indices.push(index);
            *is_included = true;
        }
    }

    let mut remap = vec![usize::MAX; count];
    let nodes = indices
        .iter()
        .enumerate()
        .map(|(view_index, &source_index)| {
            remap[source_index] = view_index;
            data.nodes[source_index].clone()
        })
        .collect();
    let mut edges = Vec::with_capacity(GRAPH_OVERVIEW_EDGE_LIMIT);
    for selected_edges in [true, false] {
        for &(a, b) in &data.edges {
            if a >= count
                || b >= count
                || !included[a]
                || !included[b]
                || ((selected_index.is_some() && (a == center || b == center)) != selected_edges)
            {
                continue;
            }
            edges.push((remap[a], remap[b]));
            if edges.len() == GRAPH_OVERVIEW_EDGE_LIMIT {
                break;
            }
        }
        if edges.len() == GRAPH_OVERVIEW_EDGE_LIMIT {
            break;
        }
    }
    Some(GraphData { nodes, edges })
}

pub fn titlebar_button(
    ui: &mut Ui,
    icon: Icon,
    tooltip: &str,
    active: bool,
    p: &Palette,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(33.0), Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), tooltip));
    let emphasized = active || icon == Icon::Plus;
    paint_control(
        ui.painter(),
        rect.shrink(1.0),
        &response,
        emphasized,
        true,
        p,
    );
    paint_icon(
        ui.painter(),
        Rect::from_center_size(rect.center(), Vec2::splat(20.0)),
        icon,
        if emphasized { p.accent } else { p.text },
        1.65,
    );
    response.on_hover_text(tooltip)
}

pub fn brand(ui: &mut Ui, p: &Palette, compact: bool) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        gemstone(ui, 32.0);
        if compact {
            ui.label(
                RichText::new(PRODUCT_MARK)
                    .size(p.ui_size(16.0).min(20.0))
                    .strong()
                    .color(p.text),
            );
        } else {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(
                    RichText::new(PRODUCT_MARK)
                        .size(p.ui_size(16.5).min(20.0))
                        .strong()
                        .color(p.text),
                );
                ui.label(
                    RichText::new(PRODUCT_DESCRIPTOR)
                        .monospace()
                        .size(p.ui_size(10.0).min(14.0))
                        .color(p.accent),
                );
            });
        }
    });
}

pub fn section_label(ui: &mut Ui, text: &str, p: &Palette) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let (mark, _) = ui.allocate_exact_size(vec2(7.0, 12.0), Sense::hover());
        ui.painter().line_segment(
            [
                mark.left_bottom() - vec2(0.0, 2.0),
                mark.right_top() + vec2(0.0, 2.0),
            ],
            Stroke::new(1.5, p.accent),
        );
        ui.add(
            egui::Label::new(
                RichText::new(text.to_uppercase())
                    .monospace()
                    .size(p.ui_size(11.0))
                    .color(p.muted),
            )
            .truncate(),
        );
        divider(ui, p);
    });
    ui.add_space(2.0);
}

pub fn empty_state(ui: &mut Ui, icon: Icon, title: &str, detail: &str, p: &Palette) {
    ui.vertical_centered(|ui| {
        ui.add_space((ui.available_height() * 0.12).clamp(8.0, 34.0));
        let size = ui.available_width().clamp(0.0, 52.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
        paint_cut_panel(
            ui.painter(),
            rect,
            9.0,
            p.panel_alt,
            Stroke::new(1.0, p.border),
        );
        let corner = Rect::from_min_max(
            rect.left_top() + vec2(4.0, 4.0),
            rect.center() - vec2(5.0, 5.0),
        );
        paint_stipple(ui.painter(), corner, p.success.gamma_multiply(0.72), 8);
        paint_icon(ui.painter(), rect.shrink(size * 0.26), icon, p.accent, 1.65);
        ui.add_space(6.0);
        ui.add(
            egui::Label::new(
                RichText::new(title)
                    .size(p.ui_size(16.0))
                    .strong()
                    .color(p.text),
            )
            .wrap(),
        );
        ui.add(egui::Label::new(RichText::new(detail).size(p.ui_size(12.0)).color(p.muted)).wrap());
    });
}

pub fn sidebar_row(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    selected: bool,
    indent: f32,
    p: &Palette,
) -> Response {
    sidebar_row_inner(ui, Some(icon), label, selected, indent, None, false, p)
}

pub fn plain_sidebar_row(
    ui: &mut Ui,
    label: &str,
    selected: bool,
    indent: f32,
    p: &Palette,
) -> Response {
    sidebar_row_inner(ui, None, label, selected, indent, None, false, p)
}

pub fn folder_sidebar_row(
    ui: &mut Ui,
    label: &str,
    expanded: bool,
    indent: f32,
    p: &Palette,
) -> Response {
    sidebar_row_inner(
        ui,
        Some(if expanded {
            Icon::ChevronDown
        } else {
            Icon::ChevronRight
        }),
        label,
        false,
        indent,
        None,
        true,
        p,
    )
}

pub fn outline_row(ui: &mut Ui, label: &str, level: u8, p: &Palette) -> Response {
    let indent = level.saturating_sub(1).min(4) as f32 * 10.0;
    sidebar_row_inner(
        ui,
        Some(Icon::ChevronRight),
        label,
        false,
        indent,
        None,
        false,
        p,
    )
}

fn sidebar_row_inner(
    ui: &mut Ui,
    icon: Option<Icon>,
    label: &str,
    selected: bool,
    indent: f32,
    trailing: Option<Icon>,
    emphasized: bool,
    p: &Palette,
) -> Response {
    let width = ui.available_width().max(0.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 25.0), Sense::click());
    let hovered = response.hovered();
    let painter = ui.painter().with_clip_rect(rect);
    paint_control(
        &painter,
        rect.shrink2(vec2(3.0, 1.0)),
        &response,
        selected,
        false,
        p,
    );
    let label_end = rect.right() - if trailing.is_some() { 24.0 } else { 10.0 };
    let indent = indent.clamp(0.0, (label_end - rect.left() - 58.0).max(0.0));
    let color = if selected {
        p.accent
    } else if hovered {
        p.text
    } else if emphasized {
        p.text
    } else {
        p.muted
    };
    let icon_color = if emphasized && !selected && !hovered {
        p.faint
    } else {
        color
    };
    if let Some(icon) = icon {
        paint_icon(
            &painter,
            Rect::from_center_size(
                Pos2::new(rect.left() + 13.0 + indent, rect.center().y),
                Vec2::splat(14.0),
            ),
            icon,
            icon_color,
            1.4,
        );
    }
    let label_start = rect.left() + 27.0 + indent;
    let label_color = if selected || hovered || emphasized {
        p.text
    } else {
        p.muted
    };
    let label_width = label_end - label_start;
    let mut elided = label_width <= 0.0;
    if !elided {
        let galley = line_galley(
            &painter,
            label,
            FontId::proportional(p.ui_size(12.5)),
            label_color,
            label_width,
        );
        elided = galley.elided;
        let text_rect = Rect::from_min_max(
            pos2(label_start, rect.top()),
            pos2(label_end, rect.bottom()),
        );
        painter.with_clip_rect(text_rect).galley(
            pos2(label_start, rect.center().y - galley.size().y * 0.5),
            galley,
            label_color,
        );
    }
    if let Some(trailing) = trailing {
        if width >= 42.0 {
            paint_icon(
                &painter,
                Rect::from_center_size(
                    pos2(rect.right() - 14.0, rect.center().y),
                    Vec2::splat(12.0),
                ),
                trailing,
                if hovered { p.text } else { p.faint },
                1.35,
            );
        }
    }
    if elided {
        response.on_hover_text(label)
    } else {
        response
    }
}

pub fn divider(ui: &mut Ui, p: &Palette) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0, p.border),
    );
}

pub fn metadata_grid(ui: &mut Ui, properties: &[(String, String)], p: &Palette) {
    if properties.is_empty() {
        ui.label(
            RichText::new("No properties")
                .size(p.ui_size(12.0))
                .color(p.faint),
        );
        return;
    }
    for (key, value) in properties {
        let row_width = ui.available_width().max(1.0);
        ui.allocate_ui_with_layout(
            Vec2::new(row_width, 24.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(72.0, 24.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(key).size(p.ui_size(12.0)).color(p.faint),
                            )
                            .truncate(),
                        );
                    },
                );
                ui.add_space(8.0);
                let value_width = ui.available_width().max(1.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(value_width, 24.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(value).size(p.ui_size(12.0)).color(p.muted),
                            )
                            .truncate(),
                        )
                        .on_hover_text(value);
                    },
                );
            },
        );
    }
}

pub fn note_icon(title: &str) -> Icon {
    let lower = title.to_lowercase();
    if lower.contains("daily") || lower.contains("journal") {
        Icon::Calendar
    } else if lower.contains("project") {
        Icon::Folder
    } else if lower.contains("idea") {
        Icon::Graph
    } else {
        Icon::Files
    }
}

pub fn relative_time(timestamp: u64) -> String {
    let now = crate::vault::unix_now();
    if timestamp == 0 {
        return "not saved".to_owned();
    }
    let age = now.saturating_sub(timestamp);
    match age {
        0..=59 => "just now".to_owned(),
        60..=3_599 => format!("{}m ago", age / 60),
        3_600..=86_399 => format!("{}h ago", age / 3_600),
        86_400..=604_799 => format!("{}d ago", age / 86_400),
        _ => format!("{}d ago", age / 86_400),
    }
}

pub fn shortcut_label(ui: &mut Ui, keys: &str, p: &Palette) {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        for key in keys.split('+').rev() {
            ui.add(
                egui::Label::new(
                    RichText::new(format!(" {key} "))
                        .monospace()
                        .size(p.ui_size(10.5))
                        .color(p.muted)
                        .background_color(p.panel_alt),
                )
                .extend(),
            );
        }
    });
}

#[cfg(test)]
mod graph_overview_tests {
    use super::{GRAPH_OVERVIEW_EDGE_LIMIT, GRAPH_OVERVIEW_NODE_LIMIT, graph_overview};
    use crate::vault::{GraphData, GraphNode};

    fn dense_graph(node_count: usize, edges_per_node: usize) -> GraphData {
        let nodes = (0..node_count)
            .map(|index| GraphNode {
                path: format!("N{index:05}.md"),
                title: format!("Node {index:05}"),
                degree: edges_per_node,
            })
            .collect();
        let mut edges = Vec::with_capacity(node_count * edges_per_node);
        for index in 0..node_count {
            for offset in 1..=edges_per_node {
                edges.push((index, (index + offset) % node_count));
            }
        }
        GraphData { nodes, edges }
    }

    #[test]
    fn dense_overview_is_bounded_deterministic_and_keeps_selected_neighbors_first() {
        let mut data = dense_graph(25_000, 4);
        let selected = 12_345;
        for neighbor in 1..=1_000 {
            data.edges.push((selected, neighbor));
        }

        let first = graph_overview(&data, Some("N12345.md")).unwrap();
        let second = graph_overview(&data, Some("N12345.md")).unwrap();
        assert_eq!(first.nodes.len(), GRAPH_OVERVIEW_NODE_LIMIT);
        assert_eq!(first.edges.len(), GRAPH_OVERVIEW_EDGE_LIMIT);
        assert_eq!(
            first
                .nodes
                .iter()
                .map(|node| &node.path)
                .collect::<Vec<_>>(),
            second
                .nodes
                .iter()
                .map(|node| &node.path)
                .collect::<Vec<_>>()
        );
        assert_eq!(first.edges, second.edges);
        assert_eq!(first.nodes[0].path, "N12345.md");
        for neighbor in 1..GRAPH_OVERVIEW_NODE_LIMIT {
            assert_eq!(first.nodes[neighbor].path, format!("N{neighbor:05}.md"));
        }
        assert!(
            first
                .edges
                .iter()
                .all(|&(a, b)| { a < first.nodes.len() && b < first.nodes.len() })
        );
        let selected_edges = first
            .edges
            .iter()
            .take_while(|&&(a, b)| a == 0 || b == 0)
            .count();
        assert!(selected_edges > 0);
        assert!(
            first.edges[selected_edges..]
                .iter()
                .all(|&(a, b)| a != 0 && b != 0)
        );
    }

    #[test]
    fn ordinary_graph_uses_original_data_without_overview_copy() {
        let data = dense_graph(32, 3);
        assert!(graph_overview(&data, Some("N00012.md")).is_none());
    }

    #[test]
    fn edge_only_overflow_is_capped_and_keeps_selected_edges() {
        let nodes = (0..3)
            .map(|index| GraphNode {
                path: format!("N{index}.md"),
                title: format!("Node {index}"),
                degree: 3_000,
            })
            .collect();
        let data = GraphData {
            nodes,
            edges: vec![(0, 1); GRAPH_OVERVIEW_EDGE_LIMIT + 500],
        };
        let overview = graph_overview(&data, Some("N0.md")).unwrap();
        assert_eq!(overview.nodes.len(), 3);
        assert_eq!(overview.edges.len(), GRAPH_OVERVIEW_EDGE_LIMIT);
        assert!(overview.edges.iter().all(|&(a, b)| a == 0 || b == 0));
    }
}
