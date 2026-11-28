//! Persistent user settings: JSON in the platform config dir, owner-only permissions.
//! Settings never contain file paths. A corrupt file is moved aside
//! (`settings.json.corrupt-<unix time>`) and defaults are used, so a bad write never stops the app.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const FILE_NAME: &str = "settings.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

/// Where cleaned files go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Output {
    /// `name.clean.ext` next to the original.
    #[default]
    Beside,
    /// A folder picked in a dialog each session.
    Folder,
    /// Replace the originals (the UI confirms every batch).
    Overwrite,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: Theme,
    /// "auto", "en" or "tr".
    pub language: String,
    pub output: Output,
    /// Opt-in: look for a newer release on launch.
    pub check_updates: bool,
    pub onboarding_done: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: Theme::System,
            language: "auto".into(),
            output: Output::Beside,
            check_updates: false,
            onboarding_done: false,
        }
    }
}

impl Settings {
    /// Clamp anything out of range (hand-edited or from another version).
    pub fn sanitized(mut self) -> Self {
        if !["auto", "en", "tr"].contains(&self.language.as_str()) {
            self.language = "auto".into();
        }
        self
    }

    pub fn load(dir: &Path) -> Settings {
        let path = dir.join(FILE_NAME);
        let Ok(bytes) = std::fs::read(&path) else { return Settings::default() };
        match serde_json::from_slice::<Settings>(&bytes) {
            Ok(s) => s.sanitized(),
            Err(_) => {
                let ts = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let _ = std::fs::rename(&path, dir.join(format!("{FILE_NAME}.corrupt-{ts}")));
                Settings::default()
            }
        }
    }

    pub fn save(&self, dir: &Path) -> Result<PathBuf, String> {
        create_private_dir(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
        let path = dir.join(FILE_NAME);
        let json = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        write_private(&path, &json).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
        Ok(path)
    }
}

fn create_private_dir(dir: &Path) -> std::io::Result<()> {
    let mut b = std::fs::DirBuilder::new();
    b.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
    b.create(dir)
}

/// Owner-only temp file, then rename over the target.
fn write_private(path: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let tmp = path.with_extension("json.tmp");
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    let mut f = o.open(&tmp)?;
    f.write_all(data)?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_private_and_safe() {
        let s = Settings::default();
        assert!(!s.check_updates, "network access must be opt-in");
        assert_eq!(s.output, Output::Beside, "never overwrite originals by default");
        assert_eq!(s.language, "auto");
    }

    #[test]
    fn roundtrip_and_permissions() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("cfg");
        let s = Settings { theme: Theme::Dark, language: "tr".into(), output: Output::Folder, ..Default::default() };
        let path = s.save(&dir).unwrap();
        assert_eq!(Settings::load(&dir), s);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
            assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);
        }
        let _ = path;
    }

    #[test]
    fn corrupt_file_is_moved_aside() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join(FILE_NAME), b"{not json").unwrap();
        assert_eq!(Settings::load(d.path()), Settings::default());
        assert!(!d.path().join(FILE_NAME).exists());
        let names: Vec<_> = std::fs::read_dir(d.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert!(names[0].to_string_lossy().starts_with("settings.json.corrupt-"));
    }

    #[test]
    fn unknown_and_bad_values() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join(FILE_NAME), br#"{"theme":"light","future_option":1,"language":"xx"}"#).unwrap();
        let s = Settings::load(d.path());
        assert_eq!(s.theme, Theme::Light);
        assert_eq!(s.language, "auto");
        assert_eq!(s.output, Output::Beside);
    }
}
