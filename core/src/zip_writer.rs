//! Writes a zip without compressing it. The `zip` crate can do this too, but in a browser
//! it needs JavaScript code around it.

const FILE: u32 = 0x0403_4B50;
const ENTRY: u32 = 0x0201_4B50;
const END: u32 = 0x0605_4B50;
/// The version of the zip format that is needed to read this: 2.0.
const NEEDS: u16 = 20;
/// January 1, 1980, so the same files always give the same zip.
const NO_DATE: u16 = 0x21;

#[derive(Default)]
pub(crate) struct ZipWriter {
    files: Vec<u8>,
    list: Vec<u8>,
    count: u16,
}

impl ZipWriter {
    pub(crate) fn add(&mut self, name: &str, bytes: &[u8]) {
        let start = size(self.files.len());
        let mut about = Vec::new();
        for value in [NEEDS, 0, 0, 0, NO_DATE] {
            about.extend(value.to_le_bytes());
        }
        for value in [crc32fast::hash(bytes), size(bytes.len()), size(bytes.len())] {
            about.extend(value.to_le_bytes());
        }
        about.extend((name.len() as u16).to_le_bytes());
        about.extend(0_u16.to_le_bytes());

        self.files.extend(FILE.to_le_bytes());
        self.files.extend(&about);
        self.files.extend(name.as_bytes());
        self.files.extend(bytes);

        self.list.extend(ENTRY.to_le_bytes());
        self.list.extend(NEEDS.to_le_bytes());
        self.list.extend(&about);
        // No comment, no disk number and no special attributes.
        self.list.extend([0; 10]);
        self.list.extend(start.to_le_bytes());
        self.list.extend(name.as_bytes());
        self.count += 1;
    }

    /// The list of files comes at the end.
    pub(crate) fn finish(mut self) -> Vec<u8> {
        let start = size(self.files.len());
        self.files.extend(&self.list);
        self.files.extend(END.to_le_bytes());
        self.files.extend([0; 4]);
        self.files.extend(self.count.to_le_bytes());
        self.files.extend(self.count.to_le_bytes());
        self.files.extend(size(self.list.len()).to_le_bytes());
        self.files.extend(start.to_le_bytes());
        self.files.extend([0; 2]);
        self.files
    }
}

fn size(length: usize) -> u32 {
    u32::try_from(length).expect("our packs are far smaller than 4 GB")
}
