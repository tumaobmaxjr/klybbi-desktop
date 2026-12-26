//! Packs the built-in switch into a zip, so it is loaded in the same way as any other.

use std::fs;
use std::io::Write;
use std::path::Path;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

fn main() {
    let source = Path::new("../profiles/custard");
    let target = Path::new(&std::env::var_os("OUT_DIR").unwrap()).join("custard.zip");
    println!("cargo:rerun-if-changed={}", source.display());

    let mut zip = ZipWriter::new(fs::File::create(target).unwrap());
    let mut add = |folder: &Path, prefix: &str| {
        let mut files: Vec<_> = fs::read_dir(folder)
            .unwrap()
            .map(|file| file.unwrap().path())
            .filter(|path| path.is_file())
            .collect();
        files.sort();
        for path in files {
            println!("cargo:rerun-if-changed={}", path.display());
            let name = path.file_name().unwrap().to_str().unwrap();
            zip.start_file(format!("{prefix}{name}"), SimpleFileOptions::default())
                .unwrap();
            zip.write_all(&fs::read(&path).unwrap()).unwrap();
        }
    };
    add(source, "");
    add(&source.join("sounds"), "sounds/");
    zip.finish().unwrap();
}
