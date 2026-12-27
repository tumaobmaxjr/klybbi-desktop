//! Makes license keys. Only for the person who sells Klybbi.
//!
//! It works in the folder `Klybbi Keys` in the user's own folder, far away from git:
//!
//! - `secret.key` makes the keys. Whoever has it can make keys too, and without it nobody
//!   can make a key that works. It is never shown.
//! - `sales.csv` is the list of all keys, which opens in Excel.
//!
//! `klybbi-keymaker --new-secret` makes the secret, once for the whole life of Klybbi, and
//! shows its public half for `PUBLIC` in `license/src/lib.rs`.

use anyhow::{Context, Result, bail, ensure};
use klybbi_license::{License, fits, make, public};
use std::fs::{self, OpenOptions};
use std::io::{Write, stdin, stdout};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

const COLUMNS: &str = "Number,Date,Name,Paid,Reference,Key";

fn main() {
    let result = match std::env::args().nth(1).as_deref() {
        None => folder().and_then(|folder| sell(&folder)),
        Some("--new-secret") => folder().and_then(|folder| new_secret(&folder)),
        Some(_) => Err(anyhow::anyhow!("The only option is --new-secret.")),
    };
    if let Err(error) = result {
        println!("\n{error:#}");
        // Otherwise the window closes before anyone can read it.
        let _ = ask("\nPress Enter to close.");
        std::process::exit(1);
    }
}

fn folder() -> Result<PathBuf> {
    let home = std::env::home_dir().context("Windows has no folder for you")?;
    Ok(home.join("Klybbi Keys"))
}

fn sell(folder: &Path) -> Result<()> {
    let secret = read_secret(folder)?;
    ensure!(
        fits(&secret),
        "secret.key is not the one that belongs to Klybbi, so its keys would not work. Put \
         your backup of it in {}.",
        folder.display()
    );
    println!("Klybbi key maker\nPress Enter without a name to stop.");
    loop {
        let name = ask("\nBuyer's name: ")?;
        if name.is_empty() {
            return Ok(());
        }
        let paid = ask("Paid in pesos (0 for a free key): ")?;
        let Some(paid) = pesos(&paid) else {
            println!("That is not a number, so no key was made.");
            continue;
        };
        let reference = if paid > 0.0 {
            ask("Reference number of the payment: ")?
        } else {
            String::new()
        };

        let number = next_number(&read_sales(folder)?)?;
        let key = match make(
            &License {
                number,
                name: name.clone(),
            },
            &secret,
        ) {
            Ok(key) => key,
            Err(problem) => {
                println!("{problem} No key was made.");
                continue;
            }
        };
        // First on the list, so no key is ever lost or has the number of another one.
        add_sale(
            folder,
            &sale(number, &today(), &name, paid, &reference, &key),
        )?;
        println!("\nKey {number} for {name}:\n\n{key}\n");
        match copy(&key) {
            Ok(()) => println!("It is copied. Paste it in the chat with Ctrl+V."),
            Err(_) => println!("Select the key above and copy it."),
        }
    }
}

/// People also type `₱149` or `1,490`.
fn pesos(text: &str) -> Option<f64> {
    let text = text.trim_start_matches('₱').replace(',', "");
    let amount = text.trim().parse::<f64>().ok()?;
    (amount.is_finite() && amount >= 0.0).then_some(amount)
}

fn ask(question: &str) -> Result<String> {
    print!("{question}");
    stdout().flush()?;
    let mut answer = String::new();
    stdin().read_line(&mut answer)?;
    Ok(answer.trim().into())
}

fn new_secret(folder: &Path) -> Result<()> {
    let file = secret_file(folder);
    ensure!(!file.exists(), "{} already exists.", file.display());
    fs::create_dir_all(folder)?;
    let mut secret = [0; 32];
    getrandom::fill(&mut secret).context("Windows gave no random numbers")?;
    let mut out = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&file)?;
    for byte in secret {
        write!(out, "{byte:02x}")?;
    }
    out.sync_all()?;
    ensure!(
        read_secret(folder)? == secret,
        "the file was not saved well"
    );
    println!("Saved {}\n\n{:?}", file.display(), public(&secret));
    Ok(())
}

fn secret_file(folder: &Path) -> PathBuf {
    folder.join("secret.key")
}

fn read_secret(folder: &Path) -> Result<[u8; 32]> {
    let file = secret_file(folder);
    let text = fs::read_to_string(&file)
        .with_context(|| format!("Can't open {}. Put your backup there", file.display()))?;
    let damaged = || format!("{} is damaged. Use your backup.", file.display());
    let text = text.trim();
    ensure!(text.len() == 64 && text.is_ascii(), damaged());
    let mut secret = [0; 32];
    for (at, byte) in secret.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * at..2 * at + 2], 16).with_context(damaged)?;
    }
    Ok(secret)
}

fn sales_file(folder: &Path) -> PathBuf {
    folder.join("sales.csv")
}

fn read_sales(folder: &Path) -> Result<String> {
    let file = sales_file(folder);
    if !file.exists() {
        return Ok(String::new());
    }
    fs::read_to_string(&file).with_context(|| format!("Can't read {}", file.display()))
}

/// One more than the highest number on the list.
fn next_number(sales: &str) -> Result<u32> {
    let mut highest = 0;
    for line in sales.lines().skip(1).filter(|line| !line.trim().is_empty()) {
        let number = line.split([',', ';']).next().unwrap_or_default();
        let Ok(number) = number.trim_matches('"').parse::<u32>() else {
            bail!("sales.csv has a line that doesn't start with a number: {line}");
        };
        highest = highest.max(number);
    }
    Ok(highest + 1)
}

fn sale(number: u32, date: &str, name: &str, paid: f64, reference: &str, key: &str) -> String {
    let text = |text: &str| format!("\"{}\"", text.replace('"', "\"\""));
    // With the #, Excel doesn't shorten long numbers.
    let reference = match reference {
        "" => String::new(),
        reference => text(&format!("#{reference}")),
    };
    format!("{number},{date},{},{paid:.2},{reference},{key}", text(name))
}

fn add_sale(folder: &Path, sale: &str) -> Result<()> {
    let file = sales_file(folder);
    let new = !file.exists();
    let mut out = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&file)
        .with_context(|| format!("No key was made. Close {} in Excel first", file.display()))?;
    if new {
        // The first character tells Excel that names can have letters such as ñ.
        writeln!(out, "\u{feff}{COLUMNS}")?;
    }
    writeln!(out, "{sale}")?;
    out.sync_all()?;
    Ok(())
}

fn copy(text: &str) -> Result<()> {
    let mut clip = Command::new("clip").stdin(Stdio::piped()).spawn()?;
    let mut to_clip = clip.stdin.take().context("clip can't listen")?;
    to_clip.write_all(text.as_bytes())?;
    drop(to_clip);
    ensure!(clip.wait()?.success(), "clip failed");
    Ok(())
}

/// The date in the Philippines, such as 2026-12-27.
fn today() -> String {
    const PHILIPPINES: u64 = 8 * 60 * 60;
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    date((now.unwrap_or_default().as_secs() + PHILIPPINES) / 86_400)
}

fn date(mut days: u64) -> String {
    let (mut year, mut month) = (1970, 0);
    let leap =
        |year: u64| year.is_multiple_of(4) && !year.is_multiple_of(100) || year.is_multiple_of(400);
    while days >= 365 + u64::from(leap(year)) {
        days -= 365 + u64::from(leap(year));
        year += 1;
    }
    let february = 28 + u64::from(leap(year));
    for length in [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31] {
        month += 1;
        if days < length {
            break;
        }
        days -= length;
    }
    format!("{year}-{month:02}-{:02}", days + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A new empty folder that is removed at the end of the test.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let name = format!("klybbi-keymaker-test-{}-{name}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn every_key_gets_the_next_number() {
        let folder = Folder::new("numbers");
        for number in 1..=3 {
            let next = next_number(&read_sales(&folder.0).unwrap()).unwrap();
            assert_eq!(next, number);
            let name = "Juan, \"JJ\" Peña";
            let sale = sale(next, "2026-12-27", name, 149.0, "0012345678901234", "KEY");
            add_sale(&folder.0, &sale).unwrap();
        }
        let sales = read_sales(&folder.0).unwrap();
        assert_eq!(sales.lines().count(), 4);
        let line = "3,2026-12-27,\"Juan, \"\"JJ\"\" Peña\",149.00,\"#0012345678901234\",KEY";
        assert_eq!(sales.lines().last(), Some(line));
    }

    #[test]
    fn a_list_that_was_changed_in_excel_still_works() {
        assert_eq!(next_number("Number;Date\r\n7;x\r\n2;x\r\n\r\n").unwrap(), 8);
        assert!(next_number("Number,Date\nhello,x\n").is_err());
    }

    #[test]
    fn a_secret_is_never_replaced() {
        let folder = Folder::new("secret");
        new_secret(&folder.0).unwrap();
        let secret = read_secret(&folder.0).unwrap();
        assert!(new_secret(&folder.0).is_err());
        assert_eq!(read_secret(&folder.0).unwrap(), secret);
        assert_ne!(secret, [0; 32]);

        fs::write(secret_file(&folder.0), "short").unwrap();
        assert!(read_secret(&folder.0).is_err());
    }

    #[test]
    fn an_amount_has_to_be_an_amount() {
        for (text, amount) in [("149", 149.0), ("₱ 1,490.50", 1_490.5), ("0", 0.0)] {
            assert_eq!(pesos(text), Some(amount));
        }
        for text in ["", "free", "-5", "nan", "inf"] {
            assert_eq!(pesos(text), None, "{text}");
        }
    }

    #[test]
    fn dates_are_right() {
        for (days, text) in [
            (0, "1970-01-01"),
            (59, "1970-03-01"),
            (19_782, "2024-02-29"),
            (20_814, "2026-12-27"),
            (20_818, "2026-12-31"),
            (20_819, "2027-01-01"),
        ] {
            assert_eq!(date(days), text);
        }
    }
}
