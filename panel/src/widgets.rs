//! Every button is a key: it stands up until it is pressed or turned on.

use crate::theme::{Colors, SMALL, TEXT, medium, regular};
use eframe::egui::{
    Align2, Color32, CursorIcon, FontId, Painter, Rect, Response, Sense, Shape, Slider, Stroke,
    StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, WidgetType, pos2, vec2,
};
use std::f32::consts::FRAC_PI_2;

const ROUND: f32 = 8.0;
/// How far a key moves down.
const TRAVEL: f32 = 2.0;

pub enum Look {
    /// A key that only does something, such as "Got it".
    Plain,
    /// A key that is on or off. When it is on, it stays down in this color.
    Toggle(bool, Color32),
}

pub fn colors(ui: &Ui) -> &'static Colors {
    Colors::of(ui.ctx().theme())
}

/// Takes the next `height` of the panel, over its full width.
pub fn row(ui: &mut Ui, height: f32) -> Rect {
    let size = vec2(ui.available_width(), height);
    ui.allocate_exact_size(size, Sense::hover()).0
}

/// A key with one word on it. `name` is what screen readers say.
pub fn key(ui: &Ui, place: Rect, name: &str, word: &str, look: &Look) -> Response {
    let colors = colors(ui);
    let response = button(
        ui,
        place,
        name,
        match look {
            Look::Plain => None,
            Look::Toggle(on, _) => Some(*on),
        },
    );
    draw_key(ui.painter(), place, word, look, &response, colors);
    if response.has_focus() {
        focus(ui.painter(), place, colors);
    }
    response
}

fn draw_key(
    painter: &Painter,
    place: Rect,
    word: &str,
    look: &Look,
    response: &Response,
    colors: &Colors,
) {
    let (on, fill, content) = match look {
        Look::Toggle(true, color) => (true, *color, colors.key),
        _ => (false, colors.key, colors.text),
    };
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
        down
    } else {
        // The thicker line below is the side of the key.
        painter.rect_filled(place, ROUND, line);
        let top = Rect::from_min_max(place.min + vec2(1.0, 1.0), place.max - vec2(1.0, 3.0));
        painter.rect_filled(top, ROUND - 1.0, fill);
        top
    };
    let at = shown.center();
    painter.text(at, Align2::CENTER_CENTER, word, medium(SMALL), content);
}

/// A place to click. `on` is `None` if it can't be on or off.
fn button(ui: &Ui, place: Rect, name: &str, on: Option<bool>) -> Response {
    let response = ui
        .interact(place, ui.id().with(name), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| match on {
        None => WidgetInfo::labeled(WidgetType::Button, true, name),
        Some(on) => WidgetInfo::selected(WidgetType::Button, true, on, name),
    });
    response
}

/// Three dots that open the settings.
pub fn dots(ui: &Ui, place: Rect, name: &str) -> Response {
    let colors = colors(ui);
    let response = button(ui, place, name, None);
    let painter = ui.painter();
    let color = if response.hovered() {
        colors.text
    } else {
        colors.quiet
    };
    for x in [-5.0, 0.0, 5.0] {
        painter.circle_filled(place.center() + vec2(x, 0.0), 1.5, color);
    }
    if response.has_focus() {
        focus(painter, place.shrink(2.0), colors);
    }
    response
}

/// An arrow to the left, and the name of the page that is open.
pub fn back(ui: &Ui, place: Rect, page: &str) -> Response {
    let colors = colors(ui);
    let response = button(ui, place, "Back", None);
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(place, ROUND, colors.key);
    }
    let tip = pos2(place.left() + 16.0, place.center().y);
    let arrow = [vec2(5.0, -5.0), vec2(0.0, 0.0), vec2(5.0, 5.0)].map(|to| tip + to);
    painter.line(arrow.into(), Stroke::new(1.5, colors.text));
    let at = place.left_center() + vec2(38.0, 0.0);
    painter.text(at, Align2::LEFT_CENTER, page, medium(TEXT), colors.text);
    if response.has_focus() {
        focus(painter, place.shrink(4.0), colors);
    }
    response
}

/// A line of the settings. The whole line can be clicked. `on` is `None` if it only does
/// something, such as "Exit Klybbi".
pub fn setting(ui: &mut Ui, height: f32, name: &str, on: Option<bool>) -> Response {
    let place = row(ui, height);
    let colors = colors(ui);
    let response = button(ui, place, name, on);
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(place, ROUND, colors.key);
    }
    let at = place.left_center() + vec2(10.0, 0.0);
    painter.text(at, Align2::LEFT_CENTER, name, regular(TEXT), colors.text);
    if let Some(on) = on {
        let middle = pos2(place.right() - 26.0, place.center().y);
        let key = Rect::from_center_size(middle, vec2(40.0, 24.0));
        // Not in the color of the switch, because that color means sound.
        let look = Look::Toggle(on, colors.text);
        let word = if on { "On" } else { "Off" };
        draw_key(painter, key, word, &look, &response, colors);
    }
    if response.has_focus() {
        focus(painter, place.shrink(4.0), colors);
    }
    response
}

/// A switch in the list, as on the website: a small drawn switch and its name. Only the
/// chosen one has its color. `real` is the switch that was recorded.
pub fn switch_row(
    ui: &Ui,
    place: Rect,
    name: &str,
    real: &str,
    chosen: bool,
    color: Color32,
) -> Response {
    let colors = colors(ui);
    let response = button(ui, place, name, Some(chosen));
    let painter = ui.painter();
    if chosen {
        let line = Stroke::new(1.0, colors.line);
        painter.rect(place, ROUND, colors.key, line, StrokeKind::Inside);
    } else if response.hovered() {
        painter.rect_filled(place, ROUND, colors.key);
    }
    let (stem, cap) = if chosen {
        (color, colors.text)
    } else {
        (colors.quiet, colors.quiet)
    };
    let drawing = Rect::from_center_size(
        pos2(place.left() + 19.0, place.center().y),
        vec2(18.0, 21.0),
    );
    let down = response.is_pointer_button_down_on();
    draw_switch(painter, drawing, [colors.line, stem, cap], down);

    let font = if chosen { medium } else { regular }(TEXT);
    let at = place.left_center() + vec2(38.0, 0.0);
    painter.text(at, Align2::LEFT_CENTER, name, font, colors.text);
    let at = place.right_center() - vec2(10.0, 0.0);
    painter.text(at, Align2::RIGHT_CENTER, real, regular(SMALL), colors.quiet);
    if response.has_focus() {
        focus(painter, place.shrink(4.0), colors);
    }
    response
}

/// The same drawing as in the website's `Picker.svelte`, which is 24 wide and 28 high.
fn draw_switch(painter: &Painter, place: Rect, [case, stem, cap]: [Color32; 3], down: bool) {
    let size = place.width() / 24.0;
    let part = |points: &[(f32, f32)], lower: f32, color: Color32| {
        let points = points
            .iter()
            .map(|(x, y)| place.min + size * vec2(*x, y + lower))
            .collect();
        // The line in the same color makes the corners round.
        painter.add(Shape::convex_polygon(
            points,
            color,
            Stroke::new(1.5 * size, color),
        ));
    };
    let travel = if down { 3.0 } else { 0.0 };
    let sides = [
        (5.0, 14.0),
        (19.0, 14.0),
        (22.0, 20.0),
        (21.0, 28.0),
        (3.0, 28.0),
        (2.0, 20.0),
    ];
    part(&sides, 0.0, case);
    part(
        &[(10.0, 8.0), (14.0, 8.0), (14.0, 13.0), (10.0, 13.0)],
        travel,
        stem,
    );
    part(
        &[(8.0, 12.0), (16.0, 12.0), (16.0, 21.0), (8.0, 21.0)],
        travel,
        stem,
    );
    part(
        &[(6.0, 1.0), (18.0, 1.0), (21.0, 9.0), (3.0, 9.0)],
        travel,
        cap,
    );
}

/// The mascot, as in `installer/pictures.py`. It gets squished while something is pressed in
/// the panel, and sleeps while Klybbi is quiet.
pub fn mascot(ui: &Ui, place: Rect, asleep: bool) {
    const BODY: Rect = Rect::from_min_max(pos2(-27.0, -43.0), pos2(27.0, 0.0));
    let colors = colors(ui);
    let pressed = ui.input(|input| input.pointer.any_down() || !input.keys_down.is_empty());
    let id = ui.id().with("mascot");
    let squish = ui.ctx().animate_bool_with_time(id, pressed, 0.07);
    let size = place.width() / BODY.width();
    let size = size * vec2(1.0 + 0.12 * squish, 1.0 - 0.26 * squish);

    let part = |shape: Rect, above: f32, below: f32, color: Color32| {
        let points = round(shape, above, below)
            .map(|point| place.center_bottom() + size * point)
            .collect();
        ui.painter()
            .add(Shape::convex_polygon(points, color, Stroke::NONE));
    };
    let color = if asleep { colors.quiet } else { colors.text };
    part(BODY, 27.0, 9.0, color);
    for x in [-9.5, 9.5] {
        let (shape, round) = if asleep {
            (vec2(9.6, 4.0), 2.0)
        } else {
            (vec2(6.0, 11.0), 3.0)
        };
        let eye = Rect::from_center_size(pos2(x, -20.0), shape);
        part(eye, round, round, colors.background);
    }
}

/// The outline of `shape` with round corners, `above` at the top and `below` at the bottom.
fn round(shape: Rect, above: f32, below: f32) -> impl Iterator<Item = Vec2> {
    const STEPS: u8 = 12;
    let (top, bottom) = (shape.shrink(above), shape.shrink(below));
    [
        (top.left_top(), above),
        (top.right_top(), above),
        (bottom.right_bottom(), below),
        (bottom.left_bottom(), below),
    ]
    .into_iter()
    .zip([2.0, 3.0, 0.0, 1.0])
    .flat_map(|((middle, radius), quarter)| {
        (0..=STEPS).map(move |step| {
            let turn = quarter + f32::from(step) / f32::from(STEPS);
            middle.to_vec2() + radius * Vec2::angled(turn * FRAC_PI_2)
        })
    })
}

/// Shows where the keyboard is, for people who don't use a mouse.
fn focus(painter: &Painter, place: Rect, colors: &Colors) {
    let stroke = Stroke::new(2.0, colors.text);
    painter.rect_stroke(place.expand(2.0), ROUND + 2.0, stroke, StrokeKind::Outside);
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

/// Several lines of text, over the width of `place` that is left inside the panel.
pub fn paragraph(ui: &mut Ui, inside: f32, words: &str, color: Color32) {
    let width = ui.available_width() - 2.0 * inside;
    let lines = ui
        .painter()
        .layout(words.into(), regular(SMALL), color, width);
    let place = row(ui, lines.size().y).shrink2(vec2(inside, 0.0));
    ui.painter().galley(place.min, lines, color);
    read_aloud(ui, place, words);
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

    const HANDLE: Vec2 = vec2(14.0, 16.0);
    let painter = ui.painter();
    let (left, right) = (
        place.left() + HANDLE.x / 2.0,
        place.right() - HANDLE.x / 2.0,
    );
    let x = left + (right - left) * f32::from(*value) / 100.0;
    let y = place.center().y;
    let rail = |from: f32, to: f32, color| {
        let rail = Rect::from_min_max(pos2(from, y - 1.5), pos2(to, y + 1.5));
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
    painter.rect_filled(handle, 5.0, line);
    let low = if response.dragged() { 1.0 } else { 3.0 };
    let top = Rect::from_min_max(handle.min + vec2(1.0, 1.0), handle.max - vec2(1.0, low));
    painter.rect_filled(top, 4.0, colors.key);
    if response.has_focus() {
        focus(painter, handle, colors);
    }
    response
}
