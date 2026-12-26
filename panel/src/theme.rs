//! Colors, font and sizes from section 17 of the plan. Color always means sound.

use eframe::egui::{
    Color32, Context, FontData, FontDefinitions, FontFamily, FontId, Theme, Visuals,
};
use klybbi_link::Group;
use std::sync::Arc;

pub const WIDTH: f32 = 360.0;
pub const EDGE: f32 = 20.0;
/// Between keys that belong together.
pub const SMALL_GAP: f32 = 8.0;
/// Between parts of the panel.
pub const GAP: f32 = 18.0;

pub const TITLE: f32 = 20.0;
pub const TEXT: f32 = 15.0;
pub const SMALL: f32 = 13.0;

#[derive(Debug)]
pub struct Colors {
    pub background: Color32,
    pub key: Color32,
    pub text: Color32,
    pub quiet: Color32,
    pub line: Color32,
    creamy: Color32,
    thocky: Color32,
    clacky: Color32,
    clicky: Color32,
}

const LIGHT: Colors = Colors {
    background: Color32::from_rgb(0xF4, 0xF4, 0xF5),
    key: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    text: Color32::from_rgb(0x18, 0x18, 0x1A),
    quiet: Color32::from_rgb(0x65, 0x65, 0x6B),
    line: Color32::from_rgb(0xE3, 0xE3, 0xE6),
    creamy: Color32::from_rgb(0x8C, 0x6A, 0x2E),
    thocky: Color32::from_rgb(0x6E, 0x6A, 0x9E),
    clacky: Color32::from_rgb(0xB8, 0x50, 0x5A),
    clicky: Color32::from_rgb(0x3A, 0x76, 0xA6),
};

const DARK: Colors = Colors {
    background: Color32::from_rgb(0x11, 0x11, 0x12),
    key: Color32::from_rgb(0x1B, 0x1B, 0x1D),
    text: Color32::from_rgb(0xF2, 0xF2, 0xF3),
    quiet: Color32::from_rgb(0xA0, 0xA0, 0xA7),
    line: Color32::from_rgb(0x30, 0x30, 0x34),
    creamy: Color32::from_rgb(0xDD, 0xBB, 0x7C),
    thocky: Color32::from_rgb(0xA9, 0xA4, 0xDA),
    clacky: Color32::from_rgb(0xE7, 0x91, 0x99),
    clicky: Color32::from_rgb(0x86, 0xBC, 0xE6),
};

impl Colors {
    pub fn of(theme: Theme) -> &'static Self {
        match theme {
            Theme::Light => &LIGHT,
            Theme::Dark => &DARK,
        }
    }

    pub fn group(&self, group: Group) -> Color32 {
        match group {
            Group::Creamy => self.creamy,
            Group::Thocky => self.thocky,
            Group::Clacky => self.clacky,
            Group::Clicky => self.clicky,
            Group::Quiet => self.quiet,
        }
    }
}

pub fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("medium".into()))
}

pub fn install(ctx: &Context) {
    let mut fonts = FontDefinitions::empty();
    for (name, file, family) in [
        (
            "regular",
            include_bytes!("../fonts/Figtree-Regular.ttf").as_slice(),
            FontFamily::Proportional,
        ),
        (
            "medium",
            include_bytes!("../fonts/Figtree-Medium.ttf").as_slice(),
            FontFamily::Name("medium".into()),
        ),
    ] {
        let data = Arc::new(FontData::from_static(file));
        fonts.font_data.insert(name.into(), data);
        fonts.families.insert(family, vec![name.into()]);
    }
    let monospace = fonts.families.entry(FontFamily::Monospace).or_default();
    monospace.push("regular".into());
    ctx.set_fonts(fonts);

    for theme in [Theme::Light, Theme::Dark] {
        let colors = Colors::of(theme);
        ctx.set_visuals_of(
            theme,
            Visuals {
                panel_fill: colors.background,
                override_text_color: Some(colors.text),
                ..theme.default_visuals()
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How well two colors can be told apart, from 1 to 21, as in the WCAG rules.
    fn contrast(a: Color32, b: Color32) -> f32 {
        let light = |color: Color32| {
            let part = |value: u8| {
                let value = f32::from(value) / 255.0;
                if value <= 0.040_45 {
                    value / 12.92
                } else {
                    ((value + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * part(color.r()) + 0.7152 * part(color.g()) + 0.0722 * part(color.b())
        };
        let (a, b) = (light(a) + 0.05, light(b) + 0.05);
        a.max(b) / a.min(b)
    }

    #[test]
    fn all_text_can_be_read() {
        for colors in [&LIGHT, &DARK] {
            for behind in [colors.background, colors.key] {
                assert!(contrast(colors.text, behind) >= 4.5);
                assert!(contrast(colors.quiet, behind) >= 4.5);
            }
            // The text on a chosen switch.
            for group in [
                Group::Creamy,
                Group::Thocky,
                Group::Clacky,
                Group::Clicky,
                Group::Quiet,
            ] {
                let contrast = contrast(colors.key, colors.group(group));
                assert!(contrast >= 4.5, "{group:?}: {contrast}");
            }
        }
    }
}
