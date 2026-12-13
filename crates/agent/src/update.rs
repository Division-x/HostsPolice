//! ADR-0028: the update notice's decisions. Platform-independent: the caller does the request.
//!
//! - [`due`]: at most one request a day, from the time kept in the settings.
//! - [`highest`]: the highest acceptable release tag in an untrusted response body.
//! - The link the notice opens is [`RELEASES_URL`], never anything from the response.

/// The page the notice opens (ADR-0028 §4). A constant: no part of a response reaches it.
pub const RELEASES_URL: &str = "https://github.com/Division-x/HostsPolice/releases";
pub const API_HOST: &str = "api.github.com";
pub const API_PATH: &str = "/repos/Division-x/HostsPolice/releases?per_page=20";
/// Larger bodies are dropped, not parsed.
pub const MAX_BODY: usize = 512 * 1024;
pub const DAY_S: u64 = 24 * 60 * 60;

/// Whether a request may be made now: none yet, a day has passed, or the clock went back by more
/// than a day (then the kept time is in the future and would block the check for good).
pub fn due(last: u64, now: u64) -> bool {
    last == 0 || now >= last.saturating_add(DAY_S) || now.saturating_add(DAY_S) < last
}

/// A release version: `vMAJOR.MINOR.PATCH`, optionally `-preview.N`. A preview sorts before the
/// release of the same number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    major: u32,
    minor: u32,
    patch: u32,
    /// `u32::MAX` for a release, `N` for `-preview.N`.
    pre: u32,
}

impl Version {
    /// `v1.2.3` or `v1.2.3-preview.4` (the leading `v` optional for the agent's own version).
    /// Numbers are 1–9 digits without a leading zero; anything else is `None`.
    pub fn parse(s: &str) -> Option<Self> {
        let s = s.strip_prefix('v').unwrap_or(s);
        let (core, pre) = match s.split_once('-') {
            None => (s, u32::MAX),
            Some((c, p)) => (c, num(p.strip_prefix("preview.")?)?),
        };
        let mut it = core.split('.');
        let v = Self {
            major: num(it.next()?)?,
            minor: num(it.next()?)?,
            patch: num(it.next()?)?,
            pre,
        };
        it.next().is_none().then_some(v)
    }
}

impl Version {
    /// `[major, minor, patch]` of a release; `None` for a preview, which has no signed package.
    pub fn release(self) -> Option<hostspd_core::update::Version> {
        (self.pre == u32::MAX).then_some([self.major, self.minor, self.patch])
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        if self.pre != u32::MAX {
            write!(f, "-preview.{}", self.pre)?;
        }
        Ok(())
    }
}

fn num(s: &str) -> Option<u32> {
    let ok = (1..=9).contains(&s.len())
        && s.bytes().all(|b| b.is_ascii_digit())
        && (s == "0" || !s.starts_with('0'));
    if ok { s.parse().ok() } else { None }
}

/// The highest acceptable `"tag_name"` value in `body`, if any. Not a JSON parser: it looks for
/// the key followed by `:` and a string of tag characters only; anything else is skipped, so a
/// hostile body can at worst offer a wrong version (ADR-0028 security implications).
pub fn highest(body: &[u8]) -> Option<Version> {
    if body.len() > MAX_BODY {
        return None;
    }
    const KEY: &[u8] = b"\"tag_name\"";
    let mut best: Option<Version> = None;
    let mut i = 0;
    while let Some(at) = find(&body[i..], KEY) {
        i += at + KEY.len();
        let rest = &body[i..];
        let mut j = 0;
        while rest.get(j).is_some_and(|b| b.is_ascii_whitespace()) {
            j += 1;
        }
        if rest.get(j) != Some(&b':') {
            continue;
        }
        j += 1;
        while rest.get(j).is_some_and(|b| b.is_ascii_whitespace()) {
            j += 1;
        }
        if rest.get(j) != Some(&b'"') {
            continue;
        }
        j += 1;
        let start = j;
        while rest
            .get(j)
            .is_some_and(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
            && j - start <= 40
        {
            j += 1;
        }
        if rest.get(j) != Some(&b'"') {
            continue;
        }
        let v = std::str::from_utf8(&rest[start..j])
            .ok()
            .filter(|t| t.starts_with('v'))
            .and_then(Version::parse);
        if let Some(v) = v
            && best.is_none_or(|b| v > b)
        {
            best = Some(v);
        }
    }
    best
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// The version to tell the user about: the highest release above `current`.
pub fn newer(current: &str, body: &[u8]) -> Option<Version> {
    let cur = Version::parse(current)?;
    highest(body).filter(|v| *v > cur)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Version {
        Version::parse(s).unwrap()
    }

    #[test]
    fn once_a_day() {
        assert!(due(0, 5));
        assert!(!due(1_000, 1_000));
        assert!(!due(1_000, 1_000 + DAY_S - 1));
        assert!(due(1_000, 1_000 + DAY_S));
        // The clock went back a little: wait; by more than a day: the kept time cannot block.
        assert!(!due(10 * DAY_S, 10 * DAY_S - 60));
        assert!(due(10 * DAY_S, 8 * DAY_S));
        assert!(!due(u64::MAX, u64::MAX - 1));
    }

    #[test]
    fn versions_parse_strictly_and_order() {
        assert!(v("v0.1.0-preview.1") < v("v0.1.0-preview.2"));
        assert!(v("v0.1.0-preview.9") < v("v0.1.0"));
        assert!(v("v0.1.0") < v("v0.1.1-preview.1"));
        assert!(v("v0.9.0") < v("v0.10.0"));
        assert_eq!(v("0.0.0"), v("v0.0.0"));
        assert_eq!(v("v1.2.3-preview.4").to_string(), "1.2.3-preview.4");
        assert_eq!(v("v1.2.3").release(), Some([1, 2, 3]));
        assert_eq!(v("v1.2.3-preview.4").release(), None);
        for bad in [
            "",
            "v",
            "v1",
            "v1.2",
            "v1.2.3.4",
            "v01.2.3",
            "v1.2.3-rc.1",
            "v1.2.3-preview",
            "v1.2.3-preview.",
            "v1.2.3-preview.01",
            "v+1.2.3",
            "v1.2.3 ",
            "v1234567890.0.0",
            "v1.2.-3",
            "v١.2.3",
        ] {
            assert_eq!(Version::parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn highest_tag_from_a_real_shaped_body() {
        let body = br#"[{"url":"x","tag_name":"v0.1.0-preview.2","draft":false,"name":"tag_name"},
            {"tag_name" : "v0.1.0-preview.10"},{"tag_name":"v0.0.9"}]"#;
        assert_eq!(highest(body), Some(v("v0.1.0-preview.10")));
        assert_eq!(newer("0.0.0", body), Some(v("v0.1.0-preview.10")));
        assert_eq!(newer("0.1.0", body), None, "not above the current version");
    }

    #[test]
    fn hostile_or_broken_bodies_offer_nothing() {
        for body in [
            &b""[..],
            b"[]",
            b"not json at all",
            br#"{"message":"API rate limit exceeded"}"#,
            br#"{"tag_name": 1}"#,
            br#"{"tag_name": "v1.0.0"#,
            br#"{"tag_name": "1.0.0"}"#,
            br#"{"tag_name": "v1.0.0\"; rm -rf /"}"#,
            br#"{"tag_name": "v1.0.0/../../x"}"#,
            br#"{"tag_name": "https://evil.example/v9.9.9"}"#,
            br#"{"tag_name"}"#,
            br#""tag_name""#,
            "{\"tag_name\": \"v9.0.0\u{202e}\"}".as_bytes(),
        ] {
            assert_eq!(highest(body), None, "{:?}", String::from_utf8_lossy(body));
        }
        let mut huge = br#"[{"tag_name":"v9.9.9"}"#.to_vec();
        huge.resize(MAX_BODY + 1, b' ');
        assert_eq!(highest(&huge), None, "over the limit is dropped");
        let long = format!(r#"{{"tag_name":"v1.0.0-preview.{}"}}"#, "1".repeat(100));
        assert_eq!(highest(long.as_bytes()), None);
        assert_eq!(newer("not a version", br#"{"tag_name":"v1.0.0"}"#), None);
    }

    #[test]
    fn the_link_is_fixed() {
        assert_eq!(
            RELEASES_URL,
            "https://github.com/Division-x/HostsPolice/releases"
        );
    }
}
