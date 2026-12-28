//! Colors, font and sizes from section 17 of the plan. Color always means sound.

use eframe::egui::{
    Color32, Context, FontData, FontDefinitions, FontFamily, FontId, Theme, Visuals,
};
use klybbi_link::Group;
use std::sync::Arc;

pub const WIDTH: f32 = 232.0;
pub const EDGE: f32 = 8.0;

pub const TEXT: f32 = 14.0;
pub const SMALL: f32 = 12.0;

/// The same colors as the website's `app.css`.
#[derive(Debug)]
pub struct Colors {
    pub background: Color32,
    /// A large quiet box.
    pub tile: Color32,
    /// Something that lies on a box, such as the chosen switch.
    pub raised: Color32,
    pub text: Color32,
    pub quiet: Color32,
    pub line: Color32,
    creamy: Color32,
    thocky: Color32,
    clacky: Color32,
    clicky: Color32,
}

const LIGHT: Colors = Colors {
    background: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    tile: Color32::from_rgb(0xF5, 0xF5, 0xF7),
    raised: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    text: Color32::from_rgb(0x1D, 0x1D, 0x1F),
    quiet: Color32::from_rgb(0x6E, 0x6E, 0x73),
    line: Color32::from_rgb(0xD2, 0xD2, 0xD7),
    creamy: Color32::from_rgb(0xB2, 0x79, 0x00),
    thocky: Color32::from_rgb(0x64, 0x50, 0xD6),
    clacky: Color32::from_rgb(0xCC, 0x3D, 0x47),
    clicky: Color32::from_rgb(0x0B, 0x6B, 0xBD),
};

const DARK: Colors = Colors {
    background: Color32::from_rgb(0x00, 0x00, 0x00),
    tile: Color32::from_rgb(0x16, 0x16, 0x17),
    raised: Color32::from_rgb(0x3A, 0x3A, 0x3D),
    text: Color32::from_rgb(0xF5, 0xF5, 0xF7),
    quiet: Color32::from_rgb(0xA1, 0xA1, 0xA6),
    line: Color32::from_rgb(0x42, 0x42, 0x45),
    creamy: Color32::from_rgb(0xFF, 0xCF, 0x5C),
    thocky: Color32::from_rgb(0xB9, 0xAB, 0xFF),
    clacky: Color32::from_rgb(0xFF, 0x9D, 0x95),
    clicky: Color32::from_rgb(0x8E, 0xCB, 0xFF),
};

/// Text on a `lit` color.
pub const ON_LIT: Color32 = LIGHT.text;

impl Colors {
    pub fn of(theme: Theme) -> &'static Self {
        match theme {
            Theme::Light => &LIGHT,
            Theme::Dark => &DARK,
        }
    }

    /// The color of a sound, for drawings. It is too light for text.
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

/// The color of a pressed key, the same in light and dark mode.
pub fn lit(group: Group) -> Color32 {
    match group {
        Group::Quiet => Color32::from_rgb(0xC7, 0xC7, 0xCC),
        _ => DARK.group(group),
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

    const GROUPS: [Group; 5] = [
        Group::Creamy,
        Group::Thocky,
        Group::Clacky,
        Group::Clicky,
        Group::Quiet,
    ];

    #[test]
    fn all_text_can_be_read() {
        for colors in [&LIGHT, &DARK] {
            for behind in [colors.background, colors.tile, colors.raised] {
                assert!(contrast(colors.text, behind) >= 4.5);
            }
            // Never on `raised`, where it is too dark in dark mode.
            for behind in [colors.background, colors.tile] {
                assert!(contrast(colors.quiet, behind) >= 4.5);
            }
        }
        for group in GROUPS {
            let contrast = contrast(ON_LIT, lit(group));
            assert!(contrast >= 4.5, "{group:?}: {contrast}");
        }
    }

    #[test]
    fn all_drawings_can_be_seen() {
        for colors in [&LIGHT, &DARK] {
            for behind in [colors.background, colors.tile, colors.raised] {
                for group in GROUPS {
                    let contrast = contrast(colors.group(group), behind);
                    assert!(contrast >= 3.0, "{group:?}: {contrast}");
                }
            }
        }
    }
}
