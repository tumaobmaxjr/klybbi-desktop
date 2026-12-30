//! The buttons, the list and the slider, with the same shapes as on the website.

use crate::theme::{Colors, SMALL, TEXT, medium, regular};
use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{
    Align, Align2, Color32, CursorIcon, FontId, Frame, Galley, Id, Margin, Painter, Pos2, Rect,
    Response, Sense, Shadow, Shape, Slider, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, Vec2,
    WidgetInfo, WidgetType, emath::easing, epaint::QuadraticBezierShape, pos2, vec2,
};
use std::f32::consts::FRAC_PI_2;
use std::sync::Arc;

/// The corners of a box.
pub const TILE_ROUND: f32 = 16.0;
/// The corners of something in a box, `PAD` away from its edge.
const ROUND: f32 = TILE_ROUND - PAD;
/// Between the edge of a box and what is in it.
pub const PAD: f32 = 4.0;
/// The middle of the icon at the start of a row, and the start of the text after it.
pub const ICON: f32 = 19.0;
pub const NAME: f32 = 38.0;
/// How wide the button "Edit" is.
pub const EDIT: f32 = 44.0;

pub enum Look {
    /// A button that does the most important thing, such as "Got it".
    Main,
    /// A button that is on or off. When it is on, it has this color, with these letters.
    Toggle(bool, Color32, Color32),
}

pub fn colors(ui: &Ui) -> &'static Colors {
    Colors::of(ui.ctx().theme())
}

/// Takes the next `height` of the panel, over its full width.
pub fn row(ui: &mut Ui, height: f32) -> Rect {
    let size = vec2(ui.available_width(), height);
    ui.allocate_exact_size(size, Sense::hover()).0
}

/// A round button with one word on it. `name` is what screen readers say.
pub fn pill(ui: &Ui, place: Rect, name: &str, word: &str, look: &Look) -> Response {
    let colors = colors(ui);
    let on = match look {
        Look::Main => None,
        Look::Toggle(on, ..) => Some(*on),
    };
    let response = button(ui, place, name, on);
    draw_pill(ui.painter(), place, word, look, &response, colors.tile);
    if response.has_focus() {
        focus(ui.painter(), place, colors);
    }
    response
}

/// `off` is the color of a button that is not on.
fn draw_pill(
    painter: &Painter,
    place: Rect,
    word: &str,
    look: &Look,
    response: &Response,
    off: Color32,
) {
    let colors = Colors::of(response.ctx.theme());
    let (fill, letters) = match look {
        Look::Main => (colors.text, colors.background),
        Look::Toggle(true, color, letters) => (*color, *letters),
        Look::Toggle(false, ..) => (off, colors.text),
    };
    let mut painter = painter.clone();
    let mut size = 1.0;
    if response.is_pointer_button_down_on() {
        size = 0.97;
    } else if response.hovered() {
        painter.set_opacity(0.85);
    }
    let place = place.scale_from_center(size);
    painter.rect_filled(place, place.height() / 2.0, fill);
    let font = medium(SMALL);
    painter.text(place.center(), Align2::CENTER_CENTER, word, font, letters);
}

/// A large quiet box.
pub fn tile(ui: &Ui, place: Rect) {
    ui.painter().rect_filled(place, TILE_ROUND, colors(ui).tile);
}

/// Hides what sticks out of the round corners of a box that scrolls.
pub fn cut_corners(ui: &Ui, place: Rect) {
    let around = Stroke::new(6.0, colors(ui).background);
    ui.painter()
        .rect_stroke(place, TILE_ROUND, around, StrokeKind::Outside);
}

/// What lies behind the chosen switch. It slides there from the one before.
pub fn chosen_field(ui: &Ui, place: Rect) {
    let shadow = Shadow {
        offset: [0, 1],
        blur: 4,
        spread: 0,
        color: Color32::from_black_alpha(0x1F),
    };
    ui.painter().add(shadow.as_shape(place, ROUND));
    ui.painter().rect_filled(place, ROUND, colors(ui).raised);
}

/// False for people who turned off animations in Windows.
fn moves(ui: &Ui) -> bool {
    ui.style().animation_time > 0.0
}

/// Goes to `goal` in a third of a second, and slows down at the end. The first time, and for
/// people who don't want things to move, it is there at once.
pub fn glide(ui: &Ui, id: Id, goal: f32) -> f32 {
    const SECONDS: f64 = 0.35;
    #[derive(Clone, Copy)]
    struct Glide {
        from: f32,
        goal: f32,
        start: f64,
    }
    let now = ui.input(|input| input.time);
    let at = |glide: Glide| {
        let part = ((now - glide.start) / SECONDS).clamp(0.0, 1.0) as f32;
        glide.from + (glide.goal - glide.from) * easing::cubic_out(part)
    };
    let there = Glide {
        from: goal,
        goal,
        start: now,
    };
    let mut glide = ui.data(|data| data.get_temp(id)).unwrap_or(there);
    if !moves(ui) {
        glide = there;
    } else if glide.goal != goal {
        glide = Glide {
            from: at(glide),
            ..there
        };
    }
    ui.data_mut(|data| data.insert_temp(id, glide));
    if glide.from != goal && now < glide.start + SECONDS {
        ui.ctx().request_repaint();
    }
    at(glide)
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

/// A button that is only a word, for something that is done now and then. It lies in `place`
/// on the side that `align` says.
pub fn word(ui: &mut Ui, place: Rect, align: Align2, name: &str, enabled: bool) -> Response {
    let colors = colors(ui);
    let words = ui
        .painter()
        .layout_no_wrap(name.into(), regular(SMALL), Color32::PLACEHOLDER);
    let place = align.align_size_within_rect(vec2(words.size().x + 16.0, place.height()), place);
    let response = if enabled {
        button(ui, place, name, None)
    } else {
        let off = ui.interact(place, ui.id().with(name), Sense::hover());
        off.widget_info(|| WidgetInfo::labeled(WidgetType::Button, false, name));
        off
    };
    let color = if !enabled {
        colors.quiet.gamma_multiply(0.5)
    } else if response.hovered() {
        colors.text
    } else {
        colors.quiet
    };
    let at = Align2::CENTER_CENTER.align_size_within_rect(words.size(), place);
    ui.painter().galley(at.min, words, color);
    if response.has_focus() {
        focus(ui.painter(), place.shrink(4.0), colors);
    }
    response
}

/// A field to write a name in, at the top of a page.
pub fn name_field(
    ui: &mut Ui,
    place: Rect,
    label: &str,
    longest: usize,
    name: &mut String,
) -> Response {
    let colors = colors(ui);
    ui.painter().rect_filled(place, ROUND, colors.tile);
    let field = TextEdit::singleline(name)
        .frame(Frame::NONE)
        .margin(Margin::ZERO)
        .font(medium(TEXT))
        .hint_text(label)
        .char_limit(longest)
        .vertical_align(Align::Center)
        .desired_width(f32::INFINITY);
    let response = ui.put(place.shrink2(vec2(10.0, 0.0)), field);
    let ctx = ui.ctx();
    ctx.accesskit_node_builder(response.id, |node| node.set_label(label));
    if response.has_focus() {
        focus(ui.painter(), place.shrink(2.0), colors);
    }
    response
}

/// An arrow to the left, and the name of the page that is open.
pub fn back(ui: &Ui, place: Rect, page: &str) -> Response {
    let colors = colors(ui);
    let response = button(ui, place, "Back", None);
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(place, ROUND, colors.tile);
    }
    let tip = pos2(place.left() + PAD + ICON - 3.0, place.center().y);
    let arrow = [vec2(5.0, -5.0), vec2(0.0, 0.0), vec2(5.0, 5.0)].map(|to| tip + to);
    painter.line(arrow.into(), Stroke::new(1.5, colors.text));
    let at = place.left_center() + vec2(PAD + NAME, 0.0);
    painter.text(at, Align2::LEFT_CENTER, page, medium(TEXT), colors.text);
    if response.has_focus() {
        focus(painter, place.shrink(4.0), colors);
    }
    response
}

/// A line of the settings, in a box. The whole line can be clicked. `on` is `None` if it only
/// does something, such as "Exit Klybbi".
pub fn setting(ui: &Ui, place: Rect, name: &str, on: Option<bool>) -> Response {
    let colors = colors(ui);
    let response = button(ui, place, name, on);
    let painter = ui.painter();
    if on.is_none() && response.hovered() {
        painter.rect_filled(place, ROUND, colors.raised);
    }
    let at = place.left_center() + vec2(10.0, 0.0);
    painter.text(at, Align2::LEFT_CENTER, name, regular(TEXT), colors.text);
    if let Some(on) = on {
        let middle = pos2(place.right() - 26.0, place.center().y);
        let pill = Rect::from_center_size(middle, vec2(40.0, 24.0));
        // Not in the color of the switch, because that color means sound.
        let look = Look::Toggle(on, colors.text, colors.background);
        let word = if on { "On" } else { "Off" };
        draw_pill(painter, pill, word, &look, &response, colors.raised);
    }
    if response.has_focus() {
        focus(painter, place.shrink(4.0), colors);
    }
    response
}

/// The line in the list that makes a new sound.
pub fn new_row(ui: &Ui, place: Rect, name: &str) -> Response {
    let colors = colors(ui);
    let response = button(ui, place, name, None);
    let painter = ui.painter();
    let color = if response.hovered() {
        colors.text
    } else {
        colors.quiet
    };
    let middle = pos2(place.left() + ICON, place.center().y);
    for arm in [vec2(5.5, 0.0), vec2(0.0, 5.5)] {
        painter.line_segment([middle - arm, middle + arm], Stroke::new(1.5, color));
    }
    let at = place.left_center() + vec2(NAME, 0.0);
    painter.text(at, Align2::LEFT_CENTER, name, medium(TEXT), color);
    if response.has_focus() {
        focus(painter, place.shrink(4.0), colors);
    }
    response
}

/// Opens the sliders of the switch in this line of the list. `name` is what screen readers say.
pub fn edit(ui: &Ui, line: Rect, name: &str, chosen: bool) -> Response {
    let colors = colors(ui);
    let place = line.with_min_x(line.right() - EDIT);
    let response = button(ui, place, name, None);
    let color = if chosen || response.hovered() {
        colors.text
    } else {
        colors.quiet
    };
    let painter = ui.painter();
    painter.text(
        place.center(),
        Align2::CENTER_CENTER,
        "Edit",
        regular(SMALL),
        color,
    );
    if response.has_focus() {
        focus(painter, place.shrink(6.0), colors);
    }
    response
}

/// A switch in the list: a small drawn switch and its name. Only the chosen one has its
/// color, and lies on the `chosen_field`. `real` is the switch that was recorded. `free` is
/// the room at the end that stays empty.
pub fn switch_row(
    ui: &Ui,
    place: Rect,
    name: &str,
    real: &str,
    free: f32,
    chosen: bool,
    color: Color32,
) -> Response {
    let colors = colors(ui);
    let response = button(ui, place, name, Some(chosen));
    let painter = ui.painter();
    let words = if chosen || response.hovered() {
        colors.text
    } else {
        colors.quiet
    };
    let (stem, cap) = if chosen {
        (color, colors.text)
    } else {
        (colors.quiet, colors.quiet)
    };
    let drawing = Rect::from_center_size(
        pos2(place.left() + ICON, place.center().y),
        vec2(18.0, 21.0),
    );
    let behind = if chosen { colors.raised } else { colors.tile };
    let case = behind.lerp_to_gamma(colors.quiet, 0.35);
    let down = response.is_pointer_button_down_on();
    draw_switch(painter, drawing, [case, stem, cap], down);

    let line = Rect::from_min_max(
        place.left_top() + vec2(NAME, 0.0),
        place.right_bottom() - vec2(free, 0.0),
    );
    let names = both_names(ui, line.width(), name, real);
    let sides = [Align2::LEFT_CENTER, Align2::RIGHT_CENTER];
    for (name, side) in names.into_iter().zip(sides) {
        let at = side.align_size_within_rect(name.size(), line).min;
        painter.galley(at, name, words);
    }
    if response.has_focus() {
        focus(painter, place.shrink(4.0), colors);
    }
    response
}

/// Our name of a switch and the real one, for a line of this width. Those of the built-in
/// switches always fit, but people can write anything in their own sounds.
pub fn both_names(ui: &Ui, width: f32, name: &str, real: &str) -> [Arc<Galley>; 2] {
    const BETWEEN: f32 = 6.0;
    let cut = |words: &str, font, width| {
        let mut line = LayoutJob::simple_singleline(words.into(), font, Color32::PLACEHOLDER);
        line.wrap = TextWrapping::truncate_at_width(width);
        ui.fonts_mut(|fonts| fonts.layout_job(line))
    };
    // A long real name leaves the other one almost half of the line.
    let least = cut(name, medium(TEXT), 0.45 * width).size().x;
    let real = cut(real, regular(SMALL), width - least - BETWEEN);
    let left = width - real.size().x - BETWEEN;
    [cut(name, medium(TEXT), left), real]
}

/// Like the website's `SwitchDrawing.svelte`, but simple enough for a small size. It is drawn
/// for 24 wide and 28 high.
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
    let squish = ui
        .ctx()
        .animate_bool_with_time(id, pressed && moves(ui), 0.07);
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

/// The website's loudspeaker. It is crossed out while Klybbi is quiet.
pub fn loudspeaker(ui: &Ui, middle: Pos2, quiet: bool) {
    let color = colors(ui).quiet;
    // It is drawn for 24 wide and 24 high.
    let size = 20.0 / 24.0;
    let at = |x: f32, y: f32| middle + size * vec2(x - 12.0, y - 12.0);
    let line = Stroke::new(1.75 * size, color);
    let painter = ui.painter();
    for part in [
        vec![at(4.0, 9.5), at(7.5, 9.5), at(7.5, 14.5), at(4.0, 14.5)],
        vec![at(7.5, 9.5), at(12.5, 5.0), at(12.5, 19.0), at(7.5, 14.5)],
    ] {
        painter.add(Shape::convex_polygon(part, color, line));
    }
    if quiet {
        painter.line_segment([at(16.5, 9.5), at(21.5, 14.5)], line);
        painter.line_segment([at(21.5, 9.5), at(16.5, 14.5)], line);
        return;
    }
    for [from, bend, to] in [
        [(16.0, 9.0), (18.5, 12.0), (16.0, 15.0)],
        [(18.5, 6.5), (23.0, 12.0), (18.5, 17.5)],
    ] {
        let points = [from, bend, to].map(|(x, y)| at(x, y));
        painter.add(QuadraticBezierShape::from_points_stroke(
            points,
            false,
            Color32::TRANSPARENT,
            line,
        ));
    }
}

/// Shows where the keyboard is, for people who don't use a mouse.
fn focus(painter: &Painter, place: Rect, colors: &Colors) {
    let stroke = Stroke::new(2.0, colors.text);
    let round = ROUND.min(place.height() / 2.0) + 2.0;
    painter.rect_stroke(place.expand(2.0), round, stroke, StrokeKind::Outside);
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
/// `color` is for the part before the handle.
pub fn slider(ui: &mut Ui, place: Rect, name: &str, value: &mut u8, color: Color32) -> Response {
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

    const HANDLE: f32 = 16.0;
    let painter = ui.painter();
    let (left, right) = (place.left() + HANDLE / 2.0, place.right() - HANDLE / 2.0);
    let x = left + (right - left) * f32::from(*value) / 100.0;
    let y = place.center().y;
    let rail = |from: f32, to: f32, color| {
        let rail = Rect::from_min_max(pos2(from, y - 2.0), pos2(to, y + 2.0));
        painter.rect_filled(rail, 2.0, color);
    };
    rail(place.left(), place.right(), colors.line);
    rail(place.left(), x, color);

    let handle = Rect::from_center_size(pos2(x, y), Vec2::splat(HANDLE));
    for (offset, blur, spread, dark) in [([0, 0], 0, 1, 0x24), ([0, 2], 6, 0, 0x33)] {
        let shadow = Shadow {
            offset,
            blur,
            spread,
            color: Color32::from_black_alpha(dark),
        };
        painter.add(shadow.as_shape(handle, HANDLE / 2.0));
    }
    painter.circle_filled(handle.center(), HANDLE / 2.0, Color32::WHITE);
    if response.has_focus() {
        focus(painter, handle, colors);
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Context, RawInput};

    #[test]
    fn gliding_never_jumps_and_can_be_turned_off() {
        let ctx = Context::default();
        let at = |time: f64, goal: f32| {
            let mut at = 0.0;
            let input = RawInput {
                time: Some(time),
                ..Default::default()
            };
            let _ = ctx.run_ui(input, |ui| at = glide(ui, Id::new("test"), goal));
            at
        };
        assert_eq!(at(0.0, 10.0), 10.0);
        assert_eq!(at(1.0, 50.0), 10.0);
        let on_the_way = at(1.1, 50.0);
        assert!(on_the_way > 10.0 && on_the_way < 50.0, "{on_the_way}");
        assert_eq!(at(1.1, 10.0), on_the_way);
        assert!((at(2.0, 10.0) - 10.0).abs() < 0.01);

        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        assert_eq!(at(2.1, 50.0), 50.0);
    }
}
