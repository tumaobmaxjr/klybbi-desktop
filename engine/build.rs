//! Packs every switch in `profiles/` into a zip, so each one is loaded in the same way as
//! a pack that people made.

use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

fn main() {
    let profiles = Path::new("../profiles");
    let target = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    println!("cargo:rerun-if-changed={}", profiles.display());

    let mut list = String::from("pub const SWITCHES: &[(&str, &[u8])] = &[\n");
    for switch in sorted(profiles).iter().filter(|path| path.is_dir()) {
        let name = switch.file_name().unwrap().to_str().unwrap();
        fs::write(target.join(name).with_extension("zip"), pack(switch)).unwrap();
        writeln!(list, "    ({name:?}, include_bytes!(\"{name}.zip\")),").unwrap();
    }
    list.push_str("];\n");
    fs::write(target.join("switches.rs"), list).unwrap();

    // What Windows shows in the Start menu and Task Manager.
    println!("cargo:rerun-if-changed=../installer/klybbi.ico");
    winresource::WindowsResource::new()
        .set_icon("../installer/klybbi.ico")
        .set("FileDescription", "Klybbi")
        .set("ProductName", "Klybbi")
        .compile()
        .unwrap();
}

fn pack(switch: &Path) -> Vec<u8> {
    let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (folder, prefix) in [(switch.to_owned(), ""), (switch.join("sounds"), "sounds/")] {
        for path in sorted(&folder).iter().filter(|path| path.is_file()) {
            let name = path.file_name().unwrap().to_str().unwrap();
            zip.start_file(format!("{prefix}{name}"), SimpleFileOptions::default())
                .unwrap();
            zip.write_all(&fs::read(path).unwrap()).unwrap();
        }
    }
    zip.finish().unwrap().into_inner()
}

fn sorted(folder: &Path) -> Vec<PathBuf> {
    let files = fs::read_dir(folder).unwrap();
    let mut files: Vec<_> = files.map(|file| file.unwrap().path()).collect();
    files.sort();
    files
}
