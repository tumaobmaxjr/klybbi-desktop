//! Writes `profile-spec/designs.json`. With a folder, it also writes the starting points
//! as sound packs, to type with them in the app:
//! `cargo run --release -p klybbi-core --example make_designs -- <folder>`

use klybbi_core::{DESIGN_VERSION, Design, STARTING_POINTS, SURPRISE};
use std::path::{Path, PathBuf};

const SLIDERS: [&str; 6] = ["depth", "click", "body", "spring", "length", "softness"];

fn main() -> std::io::Result<()> {
    let sliders = |values: [String; 6]| {
        let fields = SLIDERS.iter().zip(values);
        let fields: Vec<_> = fields
            .map(|(name, value)| format!("\"{name}\": {value}"))
            .collect();
        fields.join(", ")
    };
    let starting_points = STARTING_POINTS.map(|(category, design)| {
        let values = sliders(design.values().map(|value| value.to_string()));
        let category = category.name();
        format!("    {{ \"category\": \"{category}\", {values} }}")
    });
    let checks: Vec<_> = checked_designs()
        .into_iter()
        .map(|design| {
            let (values, sound) = (design.values(), design.checksum());
            format!("    {{ \"values\": {values:?}, \"sound\": {sound} }}")
        })
        .collect();
    let surprise = sliders(SURPRISE.map(|(low, high)| format!("[{low}, {high}]")));
    let json = [
        "{".to_owned(),
        "  \"about\": \"Made by core/examples/make_designs.rs. The rules are in DESIGN.md.\","
            .to_owned(),
        format!("  \"version\": {DESIGN_VERSION},"),
        format!(
            "  \"starting_points\": [\n{}\n  ],",
            starting_points.join(",\n")
        ),
        format!("  \"surprise\": {{ {surprise} }},"),
        format!("  \"checks\": [\n{}\n  ]\n}}\n", checks.join(",\n")),
    ];
    let spec = Path::new(env!("CARGO_MANIFEST_DIR")).join("../profile-spec/designs.json");
    std::fs::write(spec, json.join("\n"))?;

    if let Some(folder) = std::env::args_os().nth(1).map(PathBuf::from) {
        std::fs::create_dir_all(&folder)?;
        for (category, design) in STARTING_POINTS {
            let name = category.name();
            let pack = design.to_zip(&format!("Designed: {name}"), "Klybbi");
            std::fs::write(folder.join(name).with_extension("zip"), pack)?;
        }
    }
    Ok(())
}

/// The starting points, both ends of all sliders, and each slider alone at its end.
fn checked_designs() -> Vec<Design> {
    let mut values = vec![[0; 6], [100; 6], [50; 6]];
    for slider in 0..6 {
        let mut one = [50; 6];
        one[slider] = 100;
        values.push(one);
    }
    let designs = values
        .into_iter()
        .filter_map(|values| Design::new(DESIGN_VERSION, values));
    STARTING_POINTS
        .into_iter()
        .map(|(_, design)| design)
        .chain(designs)
        .collect()
}
