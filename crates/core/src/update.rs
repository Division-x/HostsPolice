//! Signed update (UPD-01, ADR-0032): what the agent and the elevated writer agree on.
//! Platform-independent; the signature itself is checked with Windows' CNG (`hostspd-win`).
//!
//! - [`PUBLIC_KEY`]: the project's release key (ECDSA P-256), the one the app ships with
//!   (invariant 8). Its PEM is `installer/release-signing.pub.pem`; a test keeps them equal.
//! - [`manifest`]: the exact bytes the release job signs (`scripts/release/sign.py`).
//! - [`asset_path`], [`redirect`]: where the agent downloads from, and the redirects it follows.
//! - [`parse_version`], [`is_newer`]: the writer installs only a version above its own.

/// A release version, `[major, minor, patch]`.
pub type Version = [u32; 3];

/// The release key's public half, `X || Y` (ADR-0032 §1).
///
/// A lab build made with `RUSTFLAGS=--cfg hostspd_update_test_key` uses [`TEST_KEY`] instead; CI
/// checks that the released binaries carry this key and not that one.
#[cfg(not(hostspd_update_test_key))]
pub const PUBLIC_KEY: [u8; 64] = RELEASE_KEY;
#[cfg(hostspd_update_test_key)]
pub const PUBLIC_KEY: [u8; 64] = TEST_KEY;

/// The owner's release key, 2026-12-13.
pub const RELEASE_KEY: [u8; 64] = [
    0x00, 0x12, 0x19, 0x9d, 0xc4, 0xb4, 0x52, 0xcc, 0xd7, 0xd3, 0xf1, 0xb7, 0x94, 0xf5, 0xef, 0x93,
    0xf3, 0xeb, 0xec, 0x6b, 0x4b, 0xc3, 0xbb, 0x3c, 0x7c, 0x79, 0xa7, 0xf4, 0x61, 0x37, 0x29, 0x0a,
    0x96, 0x31, 0x6b, 0x3d, 0xca, 0x0f, 0xde, 0xaf, 0x7b, 0x59, 0x93, 0x4d, 0xa1, 0x8e, 0x91, 0xb7,
    0x2f, 0xa5, 0xca, 0x81, 0x6e, 0x1f, 0x91, 0x99, 0xa5, 0xfb, 0x4c, 0x56, 0xcd, 0x1b, 0x72, 0xcd,
];

/// A test key for tests and lab builds. Its private half is public on purpose, in
/// `experiments/UPD-01/procedure/TEST-ONLY-update-key.pem`: anyone can sign for it, so it is
/// never in a released binary (CI's msi job checks).
/// [`TEST_SIGNATURE`] is its signature over `manifest([1, 2, 3], SHA-256("test msi"))`.
pub const TEST_KEY: [u8; 64] = [
    0xb1, 0x19, 0x92, 0xce, 0x20, 0xeb, 0xa5, 0x4f, 0x1d, 0xb3, 0x84, 0x13, 0x1e, 0xe3, 0xfe, 0x46,
    0x42, 0x5e, 0xa0, 0xcf, 0x01, 0x8c, 0xcd, 0xdd, 0x53, 0x1d, 0x79, 0xae, 0xe0, 0x62, 0x2d, 0x02,
    0x3d, 0x88, 0xbe, 0x14, 0xc1, 0x9d, 0xc6, 0xd5, 0xdf, 0x6f, 0xd8, 0x00, 0x29, 0xbf, 0x5c, 0x44,
    0x3c, 0x20, 0x47, 0xcf, 0xd3, 0xf0, 0xcd, 0x5c, 0xb0, 0x3b, 0xb0, 0x42, 0x63, 0x8c, 0xd9, 0xf1,
];

/// See [`TEST_KEY`].
pub const TEST_SIGNATURE: [u8; 64] = [
    0xe2, 0x31, 0x06, 0xe8, 0x50, 0x59, 0x93, 0x6c, 0x9d, 0xc8, 0x04, 0x7a, 0x8c, 0x80, 0xb1, 0x51,
    0xc0, 0xbd, 0x96, 0x86, 0x40, 0x15, 0xcb, 0x63, 0x6e, 0xd1, 0x09, 0x63, 0x93, 0x41, 0x97, 0xa8,
    0x61, 0x87, 0xa0, 0xe2, 0xce, 0xe9, 0x17, 0x0f, 0x55, 0x6b, 0x78, 0x10, 0x5d, 0x32, 0x29, 0x2f,
    0x4d, 0xc2, 0x34, 0x31, 0x16, 0xd7, 0xc3, 0x52, 0xed, 0x7e, 0x7b, 0x4b, 0xf9, 0x94, 0xc7, 0xb4,
];

/// Largest package accepted, by the agent's download and by the writer.
pub const MAX_MSI: usize = 32 * 1024 * 1024;
/// A signature: `r || s`, 32 bytes each, big-endian.
pub const SIG_LEN: usize = 64;
/// Redirects the download follows at most.
pub const MAX_REDIRECTS: usize = 3;
/// The download's first host.
pub const DOWNLOAD_HOST: &str = "github.com";

/// The signed bytes: three lines, each ending in `\n`.
pub fn manifest(v: Version, msi_sha256: &[u8; 32]) -> Vec<u8> {
    let hex: String = msi_sha256.iter().map(|b| format!("{b:02x}")).collect();
    format!(
        "HostsPolice update 1\nversion {}.{}.{}\nsha256 {hex}\n",
        v[0], v[1], v[2]
    )
    .into_bytes()
}

/// `HostsPolice-X.Y.Z-x64.msi`, the release asset and the writer's file name.
pub fn msi_name(v: Version) -> String {
    format!("HostsPolice-{}.{}.{}-x64.msi", v[0], v[1], v[2])
}

/// The path on [`DOWNLOAD_HOST`] of the package (`sig`: of its `.sig`), built from the version
/// only.
pub fn asset_path(v: Version, sig: bool) -> String {
    format!(
        "/Division-x/HostsPolice/releases/download/v{}.{}.{}/{}{}",
        v[0],
        v[1],
        v[2],
        msi_name(v),
        if sig { ".sig" } else { "" }
    )
}

/// A redirect's `Location` the download may follow: `https://`, no user or port, host
/// [`DOWNLOAD_HOST`] or ending in `.githubusercontent.com`, printable ASCII only. Returns the host
/// and the path with its query.
pub fn redirect(location: &str) -> Option<(String, String)> {
    let rest = location.strip_prefix("https://")?;
    if !rest.bytes().all(|b| b.is_ascii_graphic()) {
        return None;
    }
    let (host, path) = rest.split_at(rest.find('/')?);
    let host = host.to_ascii_lowercase();
    let host_ok = !host.is_empty()
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
        && !host.contains("..")
        && (host == DOWNLOAD_HOST
            || host
                .strip_suffix(".githubusercontent.com")
                .is_some_and(|sub| !sub.is_empty() && !sub.ends_with('.')));
    (host_ok && !path.starts_with("//")).then(|| (host, path.to_string()))
}

/// `X.Y.Z`, numbers without leading zeros, at most 9 digits each.
pub fn parse_version(s: &str) -> Option<Version> {
    let mut it = s.split('.').map(|n| {
        let ok = (1..=9).contains(&n.len())
            && n.bytes().all(|b| b.is_ascii_digit())
            && (n == "0" || !n.starts_with('0'));
        ok.then(|| n.parse().ok()).flatten()
    });
    let v = [it.next()??, it.next()??, it.next()??];
    it.next().is_none().then_some(v)
}

/// The writer's version rule: only a version above the installed one (no replay, no downgrade).
pub fn is_newer(v: Version, own: &str) -> bool {
    parse_version(own).is_some_and(|o| v > o)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_is_the_signed_text() {
        let sha = [0xab; 32];
        assert_eq!(
            manifest([0, 1, 12], &sha),
            format!(
                "HostsPolice update 1\nversion 0.1.12\nsha256 {}\n",
                "ab".repeat(32)
            )
            .into_bytes()
        );
    }

    #[test]
    fn assets_come_from_the_version_only() {
        assert_eq!(msi_name([0, 1, 3]), "HostsPolice-0.1.3-x64.msi");
        assert_eq!(
            asset_path([0, 1, 3], false),
            "/Division-x/HostsPolice/releases/download/v0.1.3/HostsPolice-0.1.3-x64.msi"
        );
        assert_eq!(
            asset_path([10, 0, 0], true),
            "/Division-x/HostsPolice/releases/download/v10.0.0/HostsPolice-10.0.0-x64.msi.sig"
        );
    }

    #[test]
    fn redirects_only_to_github() {
        let ok = |l: &str, h: &str, p: &str| {
            assert_eq!(redirect(l), Some((h.to_string(), p.to_string())), "{l}");
        };
        ok(
            "https://objects.githubusercontent.com/github-production-release-asset/1?X-Amz=a&b=c",
            "objects.githubusercontent.com",
            "/github-production-release-asset/1?X-Amz=a&b=c",
        );
        ok(
            "https://release-assets.githubusercontent.com/x",
            "release-assets.githubusercontent.com",
            "/x",
        );
        ok("https://GitHub.com/a", "github.com", "/a");
        for bad in [
            "http://github.com/a",
            "https://github.com",
            "https://github.com:444/a",
            "https://user@github.com/a",
            "https://evil.com/github.com/a",
            "https://github.com.evil.com/a",
            "https://githubusercontent.com/a",
            "https://.githubusercontent.com/a",
            "https://a..githubusercontent.com/a",
            "https://evilgithubusercontent.com/a",
            "https://x.githubusercontent.com.evil/a",
            "https://github.com//evil.com/a",
            "https://github.com/a b",
            "https://github.com/a\r\nHost: x",
            "/relative/path",
            "//github.com/a",
            "",
            "https://gíthub.com/a",
        ] {
            assert_eq!(redirect(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn versions() {
        assert_eq!(parse_version("0.1.2"), Some([0, 1, 2]));
        assert_eq!(parse_version("10.20.300"), Some([10, 20, 300]));
        for bad in [
            "",
            "1",
            "1.2",
            "1.2.3.4",
            "01.2.3",
            "1.2.3-preview.1",
            "v1.2.3",
            "1.2.3 ",
            "1..3",
            "1.2.-3",
            "1234567890.0.0",
            "+1.2.3",
        ] {
            assert_eq!(parse_version(bad), None, "{bad:?}");
        }
        assert!(is_newer([0, 1, 3], "0.1.2"));
        assert!(is_newer([0, 2, 0], "0.1.9"));
        assert!(is_newer([1, 0, 0], "0.99.99"));
        assert!(
            !is_newer([0, 1, 2], "0.1.2"),
            "the same version is a replay"
        );
        assert!(!is_newer([0, 1, 1], "0.1.2"), "a downgrade");
        assert!(!is_newer([0, 0, 99], "0.1.0"));
        assert!(!is_newer([9, 9, 9], "not a version"));
    }

    /// The constant is the committed PEM's key (an uncompressed point after the fixed P-256
    /// SubjectPublicKeyInfo prefix).
    #[test]
    fn the_key_is_the_committed_pem() {
        let pem = include_str!("../../../installer/release-signing.pub.pem");
        let b64: String = pem.lines().filter(|l| !l.starts_with("-----")).collect();
        let der = base64(&b64);
        assert_eq!(der.len(), 91);
        assert_eq!(der[26], 0x04, "uncompressed point");
        assert_eq!(der[27..], RELEASE_KEY);
        #[cfg(not(hostspd_update_test_key))]
        assert_eq!(PUBLIC_KEY, RELEASE_KEY);
        assert_ne!(TEST_KEY, RELEASE_KEY);
    }

    fn base64(s: &str) -> Vec<u8> {
        const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = Vec::new();
        let (mut acc, mut bits) = (0u32, 0);
        for c in s.bytes().filter(|&c| c != b'=') {
            acc = acc << 6 | A.iter().position(|&a| a == c).unwrap() as u32;
            bits += 6;
            if bits >= 8 {
                bits -= 8;
                out.push((acc >> bits) as u8);
            }
        }
        out
    }
}
