//! Colors, font and sizes from section 17 of the plan. Color always means sound.

use eframe::egui::style::{Selection, TextCursorStyle};
use eframe::egui::{
    Color32, Context, FontData, FontDefinitions, FontFamily, FontId, Id, Stroke, Theme, Visuals,
};
use eframe::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
use klybbi_link::Group;
use std::path::PathBuf;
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
                // While someone writes the name of a sound.
                selection: Selection {
                    bg_fill: colors.line,
                    stroke: Stroke::new(1.0, colors.text),
                },
                text_cursor: TextCursorStyle {
                    stroke: Stroke::new(1.5, colors.text),
                    ..Default::default()
                },
                ..theme.default_visuals()
            },
        );
    }
}

/// People name their sounds in any language, but our font only has Latin letters. For the
/// others, this takes a font of Windows. Some are large, so it reads one only when a name
/// needs it. Call it after these names are drawn.
pub fn add_letters<'a>(ctx: &Context, names: impl Iterator<Item = &'a str>) {
    let letters = names.flat_map(str::chars).filter(|c| !c.is_ascii());
    for file in missing(ctx, letters).into_iter().flat_map(fonts_of_windows) {
        let id = Id::new(("font of Windows", file));
        let tried = ctx.data_mut(|data| std::mem::replace(data.get_temp_mut_or(id, false), true));
        if !tried && let Ok(font) = std::fs::read(folder_of_fonts().join(file)) {
            let families = [regular(TEXT), medium(TEXT)].map(|font| InsertFontFamily {
                family: font.family,
                priority: FontPriority::Lowest,
            });
            let font = FontInsert::new(file, FontData::from_owned(font), families.into());
            ctx.add_font(font);
            // Draws everything again, so nobody sees it without the letters.
            ctx.request_discard("more letters");
            ctx.request_repaint();
            return;
        }
    }
}

/// Those that no font has yet. `has_glyph` of egui is wrong for the letters of our own font.
fn missing(ctx: &Context, letters: impl Iterator<Item = char>) -> Vec<char> {
    let mut letters: Vec<_> = letters.collect();
    if !letters.is_empty() {
        ctx.fonts_mut(|fonts| {
            let mut font = fonts.fonts.font(&medium(TEXT).family);
            let known = font.characters();
            letters.retain(|letter| !known.contains_key(letter));
        });
    }
    letters
}

/// The fonts that may have this letter, the best one first.
fn fonts_of_windows(letter: char) -> &'static [&'static str] {
    match u32::from(letter) {
        // India and its neighbors. Windows 11 has the first one, and Windows 10 the other.
        0x0900..=0x0DFF => &["Nirmala.ttc", "Nirmala.ttf"],
        // Thai, Lao and Khmer
        0x0E00..=0x0EFF | 0x1780..=0x17FF => &["LeelawUI.ttf"],
        // Burmese
        0x1000..=0x109F => &["mmrtext.ttf"],
        // Korean
        0x1100..=0x11FF | 0x3130..=0x318F | 0xAC00..=0xD7FF => &["malgun.ttf"],
        // Amharic
        0x1200..=0x137F => &["ebrima.ttf"],
        // Signs and emoji
        0x2010..=0x2BFF | 0x1_F000..=0x1_FAFF => &["seguisym.ttf", "seguiemj.ttf"],
        // Chinese and Japanese
        0x2E80..=0x9FFF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF | 0x2_0000..=0x3_FFFF => {
            &["msyh.ttc", "malgun.ttf"]
        }
        // Russian, Greek, Vietnamese, Arabic, Hebrew and more
        _ => &["segoeui.ttf"],
    }
}

fn folder_of_fonts() -> PathBuf {
    let windows = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    PathBuf::from(windows).join("Fonts")
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::RawInput;

    /// Draws a few times, and returns the fonts it has then, and the letters that are missing.
    fn letters(names: &[&str]) -> (Vec<String>, Vec<char>) {
        let ctx = Context::default();
        install(&ctx);
        for _ in 0..8 {
            let _ = ctx.run_ui(RawInput::default(), |ui| {
                add_letters(ui.ctx(), names.iter().copied());
            });
        }
        let fonts = ctx.fonts_mut(|fonts| fonts.definitions().font_data.clone());
        let letters = names.iter().flat_map(|name| name.chars());
        (fonts.into_keys().collect(), missing(&ctx, letters))
    }

    #[test]
    fn our_own_letters_need_no_other_font() {
        let (fonts, missing) = letters(&["Night train?", "Señor Ñ", "yağmur", "żółć – 5 €"]);
        assert_eq!(fonts, ["medium", "regular"]);
        assert!(missing.is_empty(), "{missing:?}");
    }

    #[test]
    fn names_can_be_in_any_language() {
        let (fonts, missing) = letters(&["Дождь", "Βροχή", "cũ rơi", "ㅎ 빗소리", "雨の音"]);
        assert!(fonts.contains(&"segoeui.ttf".into()), "{fonts:?}");
        let (_, others) = letters(&["雨声", "ฝน", "बारिश", "மழை", "مطر", "מים", "★ 🌧 🥁"]);
        for letter in missing.into_iter().chain(others) {
            // GitHub's Windows doesn't have all fonts.
            let mut files = fonts_of_windows(letter).iter();
            let is_here = files.any(|file| folder_of_fonts().join(file).exists());
            assert!(!is_here, "{letter} {:x}", u32::from(letter));
        }
    }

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
