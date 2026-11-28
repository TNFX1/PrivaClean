//! `privaclean scan|clean` in a terminal (Unix). Anything else starts the window.

use crate::files::{clean_one, scan_one, FieldView};
use crate::settings::Output;
use std::fmt::Write;
use std::path::Path;

const USAGE: &str = "usage:
  privaclean scan <files...>               show hidden data
  privaclean clean [--in-place] <files...> write name.clean.ext copies (or replace the files)
exit status: 0 all clean, 1 some files failed or kept data, 2 usage";

/// Entry point for `main`: `Some(exit code)` when a terminal command ran.
pub fn main() -> Option<i32> {
    let args: Vec<String> = std::env::args().collect();
    let (code, out) = run(&args)?;
    print!("{out}");
    Some(code)
}

fn fields(out: &mut String, f: &[FieldView]) {
    for x in f {
        let _ = writeln!(out, "  {:<9} {:<18} {}", x.category, x.key, x.value);
    }
}

/// `None`: not a terminal command (no args, or file paths for the window).
pub fn run(args: &[String]) -> Option<(i32, String)> {
    let cmd = args.get(1)?.as_str();
    let rest = &args[2..];
    let mut out = String::new();
    match cmd {
        "-h" | "--help" | "help" => Some((0, format!("{USAGE}\n"))),
        "scan" | "clean" => {
            let in_place = cmd == "clean" && rest.first().is_some_and(|a| a == "--in-place");
            let files = &rest[usize::from(in_place)..];
            if files.is_empty() {
                return Some((2, format!("{USAGE}\n")));
            }
            let mut code = 0;
            for f in files {
                let p = Path::new(f);
                let _ = writeln!(out, "{f}");
                if cmd == "scan" {
                    let s = scan_one(p);
                    match s.error {
                        Some(e) => {
                            code = 1;
                            let _ = writeln!(out, "  error: {e}");
                        }
                        None if s.fields.is_empty() => {
                            let _ = writeln!(out, "  nothing hidden found");
                        }
                        None => fields(&mut out, &s.fields),
                    }
                } else {
                    let output = if in_place { Output::Overwrite } else { Output::Beside };
                    let c = clean_one(p, output, None);
                    match (c.error, c.after.is_empty()) {
                        (Some(e), _) => {
                            code = 1;
                            let _ = writeln!(out, "  error: {e}");
                        }
                        (None, true) => {
                            let dest = c.dest.map(|d| d.display().to_string()).unwrap_or_default();
                            let _ = writeln!(out, "  clean: removed {} item(s) -> {dest}", c.before.len());
                        }
                        (None, false) => {
                            code = 1;
                            let _ = writeln!(out, "  written, but these stayed:");
                            fields(&mut out, &c.after);
                        }
                    }
                }
            }
            Some((code, out))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    fn dirty_jpeg(dir: &std::path::Path) -> std::path::PathBuf {
        let exif: &[u8] = b"Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x0f\0\x02\0\0\0\x08\0\0\0\x1a\0\0\0\0TestCam\0";
        let mut v = vec![0xFF, 0xD8, 0xFF, 0xE1];
        v.extend_from_slice(&((exif.len() + 2) as u16).to_be_bytes());
        v.extend_from_slice(exif);
        v.extend_from_slice(&include_bytes!("../tests/tiny.jpg")[2..]);
        let p = dir.join("IMG 1.jpg");
        fs::write(&p, v).unwrap();
        p
    }

    #[test]
    fn not_a_command_starts_the_window() {
        assert!(run(&s(&["privaclean"])).is_none());
        assert!(run(&s(&["privaclean", "/tmp/a.jpg"])).is_none());
    }

    #[test]
    fn usage() {
        let (code, out) = run(&s(&["privaclean", "scan"])).unwrap();
        assert_eq!(code, 2);
        assert!(out.contains("privaclean scan"));
        assert_eq!(run(&s(&["privaclean", "--help"])).unwrap().0, 0);
    }

    #[test]
    fn scan_prints_fields() {
        let d = tempfile::tempdir().unwrap();
        let p = dirty_jpeg(d.path());
        let (code, out) = run(&s(&["privaclean", "scan", p.to_str().unwrap()])).unwrap();
        assert_eq!(code, 0);
        assert!(out.contains("IMG 1.jpg") && out.contains("device") && out.contains("TestCam"), "{out}");
    }

    #[test]
    fn clean_writes_copy_then_in_place() {
        let d = tempfile::tempdir().unwrap();
        let p = dirty_jpeg(d.path());
        let (code, out) = run(&s(&["privaclean", "clean", p.to_str().unwrap()])).unwrap();
        assert_eq!(code, 0, "{out}");
        assert!(d.path().join("IMG 1.clean.jpg").exists() && out.contains("clean"));
        let (code, _) = run(&s(&["privaclean", "clean", "--in-place", p.to_str().unwrap()])).unwrap();
        assert_eq!(code, 0);
        assert!(!fs::read(&p).unwrap().windows(7).any(|w| w == b"TestCam"));
    }

    #[test]
    fn failures_give_exit_1() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("a.txt");
        fs::write(&t, b"x").unwrap();
        let (code, out) = run(&s(&["privaclean", "clean", t.to_str().unwrap()])).unwrap();
        assert_eq!(code, 1);
        assert!(out.contains("unsupported"), "{out}");
    }
}
