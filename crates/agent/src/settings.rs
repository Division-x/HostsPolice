//! The agent's preferences (AGT-02, ADR-0022): `%APPDATA%\hostspd\settings.ini`, one per user.
//! Platform-independent; the caller passes the path.
//!
//! - Only enumerated preferences: [`Settings`] has no string field, so no hostname, mute,
//!   history, SID or path can be written (ADR-0012).
//! - Strict reading: a missing file is defaults; anything not exactly the format is
//!   [`Loaded::Unreadable`], and the file is kept. It is moved aside, never over another file,
//!   only by the first [`Store::save`] after that.
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

/// Larger files are unreadable, not read.
pub const MAX_BYTES: u64 = 4096;
const VERSION: &str = "1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Language {
    /// The Windows display language.
    #[default]
    Auto,
    En,
    Es,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Alerts {
    /// The hostspd card (F-11 default).
    #[default]
    Popup,
    /// A Windows toast (FX-19, ADR-0022).
    Native,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    pub language: Language,
    pub alerts: Alerts,
    pub sound: bool,
    /// ADR-0028: ask GitHub's releases API once a day (default on).
    pub update_check: bool,
    /// ADR-0028: Unix seconds of the last request, 0 if none. Not a preference; not sensitive.
    pub update_checked: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Language::default(),
            alerts: Alerts::default(),
            sound: false,
            update_check: true,
            update_checked: 0,
        }
    }
}

impl Language {
    const ALL: [(Self, &'static str); 3] =
        [(Self::Auto, "auto"), (Self::En, "en"), (Self::Es, "es")];
}
impl Alerts {
    const ALL: [(Self, &'static str); 2] = [(Self::Popup, "popup"), (Self::Native, "native")];
}
const BOOL: [(bool, &str); 2] = [(false, "off"), (true, "on")];

fn word<T: Copy + PartialEq>(all: &[(T, &'static str)], v: T) -> &'static str {
    all.iter().find(|(x, _)| *x == v).map_or("", |(_, w)| w)
}

fn value<T: Copy>(all: &[(T, &'static str)], w: &str) -> Option<T> {
    all.iter().find(|(_, x)| *x == w).map(|(v, _)| *v)
}

impl Settings {
    pub fn to_text(self) -> String {
        format!(
            "# hostspd settings: preferences only\nversion = {VERSION}\nlanguage = {}\nalerts = {}\nsound = {}\nupdate_check = {}\nupdate_checked = {}\n",
            word(&Language::ALL, self.language),
            word(&Alerts::ALL, self.alerts),
            word(&BOOL, self.sound),
            word(&BOOL, self.update_check),
            self.update_checked,
        )
    }

    /// Strict: every line blank, a `#` comment, or one known `key = value` once; `version = 1`
    /// required. Missing preference keys keep their default.
    pub fn parse(text: &str) -> Option<Self> {
        let mut s = Self::default();
        let mut seen: Vec<&str> = Vec::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (k, v) = line.split_once('=')?;
            let (k, v) = (k.trim(), v.trim());
            if seen.contains(&k) {
                return None;
            }
            match k {
                "version" if v == VERSION => {}
                "language" => s.language = value(&Language::ALL, v)?,
                "alerts" => s.alerts = value(&Alerts::ALL, v)?,
                "sound" => s.sound = value(&BOOL, v)?,
                "update_check" => s.update_check = value(&BOOL, v)?,
                // Digits only, at most 20: no sign, no spaces, no overflow.
                "update_checked" if !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()) => {
                    s.update_checked = v.parse().ok()?;
                }
                _ => return None,
            }
            seen.push(k);
        }
        seen.contains(&"version").then_some(s)
    }
}

/// What [`Store::load`] found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loaded {
    Missing,
    Read(Settings),
    /// Corrupt, unknown version, too large or not readable: defaults apply, the file is kept.
    Unreadable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveError {
    /// The unreadable file could not be kept aside: every name was taken.
    NoNameToKeep,
    Io(io::ErrorKind),
}

/// The settings file and whether an unreadable original still has to be kept aside.
#[derive(Debug)]
pub struct Store {
    path: PathBuf,
    keep_original: bool,
}

impl Store {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            keep_original: false,
        }
    }

    /// `%APPDATA%\hostspd\settings.ini`, if `APPDATA` is set.
    pub fn default_path() -> Option<PathBuf> {
        std::env::var_os("APPDATA").map(|d| Path::new(&d).join("hostspd").join("settings.ini"))
    }

    /// Whether the next save would first move an unreadable original aside.
    pub fn keeps_original(&self) -> bool {
        self.keep_original
    }

    pub fn load(&mut self) -> Loaded {
        let r = match fs::File::open(&self.path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Loaded::Missing,
            Err(_) => Loaded::Unreadable,
            Ok(f) => {
                let mut buf = Vec::new();
                match f.take(MAX_BYTES + 1).read_to_end(&mut buf) {
                    Ok(n) if n as u64 <= MAX_BYTES => String::from_utf8(buf)
                        .ok()
                        .and_then(|t| Settings::parse(&t))
                        .map_or(Loaded::Unreadable, Loaded::Read),
                    _ => Loaded::Unreadable,
                }
            }
        };
        self.keep_original = r == Loaded::Unreadable;
        r
    }

    /// Writes `s` through a temporary file. After an unreadable load, first moves the original
    /// to the first free `settings.unreadable[-N].ini`; returns that name's path.
    pub fn save(&mut self, s: Settings) -> Result<Option<PathBuf>, SaveError> {
        let io = |e: io::Error| SaveError::Io(e.kind());
        let dir = self.path.parent().unwrap_or(Path::new("."));
        fs::create_dir_all(dir).map_err(io)?;
        let mut kept = None;
        if self.keep_original && self.path.exists() {
            let free = (1..=9)
                .map(|n| match n {
                    1 => dir.join("settings.unreadable.ini"),
                    n => dir.join(format!("settings.unreadable-{n}.ini")),
                })
                .find(|p| !p.exists())
                .ok_or(SaveError::NoNameToKeep)?;
            // ponytail: exists-then-rename races another agent of the same user; both run
            // only on a user's click.
            fs::rename(&self.path, &free).map_err(io)?;
            kept = Some(free);
        }
        self.keep_original = false;
        let tmp = self.path.with_extension("ini.tmp");
        fs::write(&tmp, s.to_text()).map_err(io)?;
        fs::rename(&tmp, &self.path).map_err(io)?;
        Ok(kept)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Vec<Settings> {
        let mut v = Vec::new();
        for (language, _) in Language::ALL {
            for (alerts, _) in Alerts::ALL {
                for (sound, _) in BOOL {
                    for (update_check, _) in BOOL {
                        v.push(Settings {
                            language,
                            alerts,
                            sound,
                            update_check,
                            update_checked: 1_765_500_000,
                        });
                    }
                }
            }
        }
        v
    }

    fn dir(name: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("hostspd-settings-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    /// ADR-0012: the file holds these preference lines (and ADR-0028's time) and nothing else.
    #[test]
    fn file_holds_preferences_only() {
        const ALLOWED: &[&str] = &[
            "# hostspd settings: preferences only",
            "version = 1",
            "language = auto",
            "language = en",
            "language = es",
            "alerts = popup",
            "alerts = native",
            "sound = off",
            "sound = on",
            "update_check = off",
            "update_check = on",
        ];
        // ADR-0028: the one number, digits only.
        let checked = |l: &str| {
            l.strip_prefix("update_checked = ")
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        };
        for s in all() {
            let text = s.to_text();
            for line in text.lines() {
                assert!(
                    ALLOWED.contains(&line) || checked(line),
                    "unexpected line {line:?}"
                );
            }
            assert!(!text.contains('\\') && !text.contains('/') && !text.contains("S-1-"));
            assert_eq!(Settings::parse(&text), Some(s), "round trip");
        }
    }

    #[test]
    fn unreadable_texts_are_rejected() {
        let ok = Settings::default().to_text();
        for bad in [
            "",
            "# only a comment\n",
            "language = es\n",
            "version = 2\nlanguage = es\n",
            "version = 1\nversion = 1\n",
            "version = 1\nlanguage = fr\n",
            "version = 1\nlanguage = es\nlanguage = en\n",
            "version = 1\nhost = example.test\n",
            "version = 1\nmute = example.test\n",
            "version = 1\nsound\n",
            "version = 1\nsound = yes\n",
            "version = 1\nupdate_check = yes\n",
            "version = 1\nupdate_checked = -1\n",
            "version = 1\nupdate_checked = 1e9\n",
            "version = 1\nupdate_checked = \n",
            "version = 1\nupdate_checked = 99999999999999999999999\n",
            "version = 1\n[section]\n",
        ] {
            assert_eq!(Settings::parse(bad), None, "{bad:?}");
        }
        assert_eq!(Settings::parse(&ok), Some(Settings::default()));
        assert_eq!(
            Settings::parse(" version=1 \r\n\r\n  sound =on\r\n"),
            Some(Settings {
                sound: true,
                ..Settings::default()
            }),
            "spacing and CRLF are fine"
        );
    }

    #[test]
    fn missing_file_is_defaults_and_save_round_trips() {
        let d = dir("missing");
        let mut st = Store::new(d.join("settings.ini"));
        assert_eq!(st.load(), Loaded::Missing);
        let s = Settings {
            language: Language::Es,
            alerts: Alerts::Native,
            sound: true,
            update_check: false,
            update_checked: 42,
        };
        assert_eq!(st.save(s), Ok(None));
        let mut again = Store::new(d.join("settings.ini"));
        assert_eq!(again.load(), Loaded::Read(s));
        assert!(!d.join("settings.ini.tmp").exists());
        let _ = fs::remove_dir_all(&d);
    }

    /// AGT-02: a corrupt or unknown-version file is never overwritten silently.
    #[test]
    fn unreadable_file_is_kept_until_a_save_then_moved_aside() {
        let d = dir("corrupt");
        fs::create_dir_all(&d).unwrap();
        let p = d.join("settings.ini");
        let bad = "version = 7\nlanguage = es\n";
        fs::write(&p, bad).unwrap();
        let mut st = Store::new(p.clone());
        assert_eq!(st.load(), Loaded::Unreadable);
        assert_eq!(fs::read_to_string(&p).unwrap(), bad, "load leaves it alone");

        fs::write(d.join("settings.unreadable.ini"), "older").unwrap();
        let kept = st.save(Settings::default()).unwrap();
        assert_eq!(kept, Some(d.join("settings.unreadable-2.ini")));
        assert_eq!(
            fs::read_to_string(d.join("settings.unreadable-2.ini")).unwrap(),
            bad
        );
        assert_eq!(
            fs::read_to_string(d.join("settings.unreadable.ini")).unwrap(),
            "older"
        );
        assert_eq!(
            Store::new(p.clone()).load(),
            Loaded::Read(Settings::default())
        );

        // Only once: the next save just writes.
        assert_eq!(st.save(Settings::default()), Ok(None));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn no_free_name_means_no_save() {
        let d = dir("full");
        fs::create_dir_all(&d).unwrap();
        let p = d.join("settings.ini");
        fs::write(&p, "garbage").unwrap();
        fs::write(d.join("settings.unreadable.ini"), "x").unwrap();
        for n in 2..=9 {
            fs::write(d.join(format!("settings.unreadable-{n}.ini")), "x").unwrap();
        }
        let mut st = Store::new(p.clone());
        assert_eq!(st.load(), Loaded::Unreadable);
        assert_eq!(st.save(Settings::default()), Err(SaveError::NoNameToKeep));
        assert_eq!(fs::read_to_string(&p).unwrap(), "garbage");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn too_large_or_not_utf8_is_unreadable() {
        let d = dir("large");
        fs::create_dir_all(&d).unwrap();
        let p = d.join("settings.ini");
        let mut big = Settings::default().to_text();
        big.push_str(&"#".repeat(MAX_BYTES as usize));
        fs::write(&p, &big).unwrap();
        assert_eq!(Store::new(p.clone()).load(), Loaded::Unreadable);
        fs::write(&p, [0xff, 0xfe, b'v']).unwrap();
        assert_eq!(Store::new(p.clone()).load(), Loaded::Unreadable);
        let _ = fs::remove_dir_all(&d);
    }
}
