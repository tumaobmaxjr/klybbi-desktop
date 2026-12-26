//! Every button is a key: it stands up until it is pressed or turned on.

use crate::theme::{Colors, regular};
use eframe::egui::{
    Align2, Color32, CursorIcon, FontId, Mesh, Painter, Pos2, Rect, Response, Sense, Shape, Slider,
    Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, WidgetType, pos2, vec2,
};

const ROUND: f32 = 8.0;
/// How far a key moves down.
const TRAVEL: f32 = 2.0;

pub enum Look {
    /// A key that only does something, such as "All switches".
    Plain,
    /// A key that is on or off. When it is on, it stays down in this color.
    Toggle(bool, Color32),
    /// Also on or off, but only its picture shows it.
    Marked(bool),
}

pub fn colors(ui: &Ui) -> &'static Colors {
    Colors::of(ui.ctx().theme())
}

/// Takes the next `height` of the panel, over its full width.
pub fn row(ui: &mut Ui, height: f32) -> Rect {
    let size = vec2(ui.available_width(), height);
    ui.allocate_exact_size(size, Sense::hover()).0
}

/// `name` is what screen readers say. `paint` gets the place for the content and its color.
pub fn key(
    ui: &Ui,
    place: Rect,
    name: &str,
    look: &Look,
    paint: impl FnOnce(&Painter, Rect, Color32),
) -> Response {
    let colors = colors(ui);
    let response = ui
        .interact(place, ui.id().with(name), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| match look {
        Look::Plain => WidgetInfo::labeled(WidgetType::Button, true, name),
        Look::Toggle(on, _) | Look::Marked(on) => {
            WidgetInfo::selected(WidgetType::Button, true, *on, name)
        }
    });

    let painter = ui.painter();
    let (fill, content) = match look {
        Look::Toggle(true, color) => (*color, colors.key),
        _ => (colors.key, colors.text),
    };
    let on = matches!(look, Look::Toggle(true, _));
    let line = if on {
        fill
    } else if response.hovered() {
        colors.quiet
    } else {
        colors.line
    };
    let shown = if on || response.is_pointer_button_down_on() {
        let down = place.with_min_y(place.min.y + TRAVEL);
        painter.rect(
            down,
            ROUND,
            fill,
            Stroke::new(1.0, line),
            StrokeKind::Inside,
        );
        down.shrink(1.0)
    } else {
        // The thicker line below is the side of the key.
        painter.rect_filled(place, ROUND, line);
        let top = Rect::from_min_max(place.min + vec2(1.0, 1.0), place.max - vec2(1.0, 3.0));
        painter.rect_filled(top, ROUND - 1.0, fill);
        top
    };
    paint(painter, shown, content);
    if response.has_focus() {
        focus(painter, place, colors);
    }
    response
}

/// Shows where the keyboard is, for people who don't use a mouse.
fn focus(painter: &Painter, place: Rect, colors: &Colors) {
    let stroke = Stroke::new(2.0, colors.text);
    painter.rect_stroke(place.expand(2.0), ROUND + 2.0, stroke, StrokeKind::Outside);
}

/// A key with one word in the middle.
pub fn word_key(
    ui: &Ui,
    place: Rect,
    name: &str,
    word: &str,
    font: FontId,
    look: &Look,
) -> Response {
    key(ui, place, name, look, |painter, place, color| {
        painter.text(place.center(), Align2::CENTER_CENTER, word, font, color);
    })
}

/// Text that screen readers find too.
pub fn text(ui: &mut Ui, place: Rect, align: Align2, words: &str, font: FontId, color: Color32) {
    let at = align.pos_in_rect(&place);
    let painted = ui.painter().text(at, align, words, font, color);
    read_aloud(ui, painted, words);
}

/// Tells screen readers about painted text.
pub fn read_aloud(ui: &Ui, place: Rect, words: &str) {
    let label = ui.interact(place, ui.id().with(("text", words)), Sense::hover());
    label.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, words));
}

/// Changes `value` from 0 to 100. Works with the mouse, the arrow keys and screen readers.
pub fn slider(ui: &mut Ui, place: Rect, name: &str, value: &mut u8) -> Response {
    let colors = colors(ui);
    // The standard slider does all the work, but we paint it.
    let builder = UiBuilder::new().max_rect(place);
    let response = ui
        .scope_builder(builder, |ui| {
            ui.set_opacity(0.0);
            ui.spacing_mut().slider_width = place.width();
            ui.spacing_mut().interact_size.y = place.height();
            ui.add(Slider::new(value, 0..=100).show_value(false))
        })
        .inner
        .on_hover_cursor(CursorIcon::PointingHand);
    let shown = *value;
    response.widget_info(|| WidgetInfo::slider(true, f64::from(shown), name));

    const HANDLE: Vec2 = vec2(18.0, 20.0);
    let painter = ui.painter();
    let (left, right) = (
        place.left() + HANDLE.x / 2.0,
        place.right() - HANDLE.x / 2.0,
    );
    let x = left + (right - left) * f32::from(*value) / 100.0;
    let y = place.center().y;
    let rail = |from: f32, to: f32, color| {
        let rail = Rect::from_min_max(pos2(from, y - 2.0), pos2(to, y + 2.0));
        painter.rect_filled(rail, 2.0, color);
    };
    rail(place.left(), place.right(), colors.line);
    rail(place.left(), x, colors.text);

    let handle = Rect::from_center_size(pos2(x, y), HANDLE);
    let line = if response.hovered() || response.dragged() {
        colors.text
    } else {
        colors.quiet
    };
    painter.rect_filled(handle, 6.0, line);
    let low = if response.dragged() { 1.0 } else { 3.0 };
    let top = Rect::from_min_max(handle.min + vec2(1.0, 1.0), handle.max - vec2(1.0, low));
    painter.rect_filled(top, 5.0, colors.key);
    if response.has_focus() {
        focus(painter, handle, colors);
    }
    response
}

/// A small key that says On or Off.
pub fn switch(ui: &Ui, place: Rect, name: &str, on: bool) -> Response {
    let word = if on { "On" } else { "Off" };
    let look = Look::Toggle(on, colors(ui).text);
    word_key(ui, place, name, word, regular(crate::theme::TEXT), &look)
}

pub fn pin(painter: &Painter, place: Rect, color: Color32) {
    let at = |x: f32, y: f32| place.center() + vec2(x - 9.0, y - 9.0);
    let stroke = Stroke::new(1.5, color);
    let head = [
        (6.0, 2.0),
        (12.0, 2.0),
        (11.0, 7.0),
        (14.0, 10.0),
        (4.0, 10.0),
        (7.0, 7.0),
    ];
    painter.add(Shape::closed_line(
        head.map(|(x, y)| at(x, y)).into(),
        stroke,
    ));
    painter.line_segment([at(9.0, 10.0), at(9.0, 16.0)], stroke);
}

pub fn arrow_back(painter: &Painter, place: Rect, color: Color32) {
    let at = |x: f32, y: f32| place.center() + vec2(x, y);
    let points = vec![at(3.0, -6.0), at(-3.0, 0.0), at(3.0, 6.0)];
    painter.line(points, Stroke::new(1.5, color));
}

pub fn star(painter: &Painter, center: Pos2, color: Color32, filled: bool) {
    let point = |index: usize| {
        let radius = if index.is_multiple_of(2) { 8.5 } else { 3.8 };
        let angle = std::f32::consts::PI * (index as f32 / 5.0 - 0.5);
        center + radius * vec2(angle.cos(), angle.sin())
    };
    if filled {
        // Only shapes without inner corners can be filled as one, so it is ten triangles.
        let mut inside = Mesh::default();
        inside.colored_vertex(center, color);
        for index in 0..10 {
            inside.colored_vertex(point(index), color);
            inside.add_triangle(0, index as u32 + 1, (index as u32 + 1) % 10 + 1);
        }
        painter.add(inside);
    }
    let outline = (0..10).map(point).collect();
    painter.add(Shape::closed_line(outline, Stroke::new(1.5, color)));
}
