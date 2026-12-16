//! The choices of the window, kept in `settings.json` in the configuration folder of Husk
//! (`%APPDATA%\husk` on Windows), next to `apps.user.toml`.

use serde::{Deserialize, Serialize};

const FILE: &str = "settings.json";

/// The looks of the window: the system's, light or dark.
pub const THEMES: [&str; 3] = ["auto", "light", "dark"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// Days without changes before a folder is an orphan.
    pub days: i64,
    /// Folders found by the heuristic below this size are not listed; 0 lists them all.
    pub min_mb: u64,
    /// Include the system folders.
    pub all: bool,
    /// The parent folder of the report files; the temporary folder when not set.
    pub report_dir: Option<String>,
    /// Open the HTML page after writing the report.
    pub open_report: bool,
    /// Look for a new version on GitHub at start and every few hours.
    pub updates: bool,
    /// One of [`THEMES`].
    pub theme: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            days: 90,
            min_mb: 0,
            all: false,
            report_dir: None,
            open_report: true,
            updates: true,
            theme: "auto".into(),
        }
    }
}

impl Settings {
    fn path() -> Option<String> {
        husk_core::dictionary::config_dir().map(|d| husk_core::pathutil::join(&d, FILE))
    }

    /// The saved settings; the defaults when there are none or they cannot be read.
    pub fn load() -> Self {
        Self::path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
            .map(Settings::checked)
            .unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = Self::path().ok_or_else(|| std::io::Error::other("no configuration folder"))?;
        std::fs::create_dir_all(husk_core::pathutil::dir(&path))?;
        std::fs::write(path, serde_json::to_string_pretty(self).map_err(std::io::Error::other)?)
    }

    /// The settings with values out of range replaced by the defaults.
    pub fn checked(mut self) -> Self {
        let d = Settings::default();
        if self.days < 1 {
            self.days = d.days;
        }
        if !THEMES.contains(&self.theme.as_str()) {
            self.theme = d.theme;
        }
        if self.report_dir.as_deref().is_some_and(|r| r.trim().is_empty()) {
            self.report_dir = None;
        }
        self
    }
}
