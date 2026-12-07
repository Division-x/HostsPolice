//! The lab-only test sink (SVC-01). Without the `lab-sink` feature every method is a no-op and
//! the service writes nothing (ADR-0012). With it, `--sink <file>` gets one line per detection,
//! in the lab harness's format plus the SID, which FX-11 and FX-06 score:
//!
//! `<unix ms> <name> -> <addr>, ... | <class> | session <id> pid <pid> sid <S-1-...>`
//!
//! and `<file>.notes` gets state changes, controls and counters (no names).
use hostspd_core::Detection;
#[cfg(any(test, feature = "lab-sink"))]
use hostspd_core::{Class, Signal};

#[cfg(any(test, feature = "lab-sink"))]
pub fn label(c: Class) -> Option<&'static str> {
    match c {
        Class::Confirmed(Signal::S2BypassCache) => Some("Confirmed (S2 bypass-cache hit)"),
        Class::Confirmed(Signal::S1Companion) => Some("Confirmed (S1 hosts-only companion)"),
        Class::Inferred => Some("Inferred (matches hosts, no resolver signal)"),
        Class::Unknown => None,
    }
}

/// A binary SID as `S-1-...`; `None` if malformed.
#[cfg(any(test, feature = "lab-sink"))]
pub fn sid_string(b: &[u8]) -> Option<String> {
    let (&rev, rest) = b.split_first()?;
    let (&count, rest) = rest.split_first()?;
    let auth = rest.get(..6)?;
    let subs = rest.get(6..)?;
    if subs.len() != usize::from(count) * 4 {
        return None;
    }
    let authority = auth.iter().fold(0u64, |a, &x| (a << 8) | u64::from(x));
    let mut s = format!("S-{rev}-{authority}");
    for c in subs.as_chunks::<4>().0 {
        s.push_str(&format!("-{}", u32::from_le_bytes(*c)));
    }
    Some(s)
}

#[cfg(any(test, feature = "lab-sink"))]
pub fn detection_line(unix_ms: u128, d: &Detection) -> Option<String> {
    let label = label(d.class)?;
    let addrs: Vec<String> = d.addrs.iter().map(ToString::to_string).collect();
    let sid = sid_string(&d.identity.sid).unwrap_or_else(|| "?".into());
    Some(format!(
        "{unix_ms} {} -> {} | {label} | session {} pid {} sid {sid}",
        d.name,
        addrs.join(", "),
        d.identity.session,
        d.pid
    ))
}

#[cfg(feature = "lab-sink")]
mod imp {
    use std::fs::{File, OpenOptions};
    use std::io::{LineWriter, Write};
    use std::time::SystemTime;

    pub fn unix_ms() -> u128 {
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or_default()
    }

    /// Appends, so an SCM restart keeps what the previous instance wrote.
    pub fn open(path: &str) -> Option<LineWriter<File>> {
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .ok()
            .map(LineWriter::new)
    }

    pub fn write(w: &mut Option<LineWriter<File>>, line: &str) {
        if let Some(w) = w.as_mut() {
            let _ = writeln!(w, "{line}");
        }
    }
}

#[derive(Debug, Default)]
pub struct Sink {
    #[cfg(feature = "lab-sink")]
    out: Option<std::io::LineWriter<std::fs::File>>,
    #[cfg(feature = "lab-sink")]
    notes: Option<std::io::LineWriter<std::fs::File>>,
}

impl Sink {
    /// The sink named by `--sink <file>` in a `lab-sink` build; otherwise none.
    pub fn open() -> Self {
        #[cfg(feature = "lab-sink")]
        {
            let args: Vec<String> = std::env::args().collect();
            if let Some(p) = args
                .iter()
                .position(|a| a == "--sink")
                .and_then(|i| args.get(i + 1))
            {
                return Self {
                    out: imp::open(p),
                    notes: imp::open(&format!("{p}.notes")),
                };
            }
        }
        Self::default()
    }

    pub fn detection(&mut self, d: &Detection) {
        #[cfg(feature = "lab-sink")]
        if let Some(line) = detection_line(imp::unix_ms(), d) {
            imp::write(&mut self.out, &line);
        }
        #[cfg(not(feature = "lab-sink"))]
        let _ = d;
    }

    /// State changes and counters only: never names, addresses or SIDs.
    pub fn note(&mut self, text: &str) {
        #[cfg(feature = "lab-sink")]
        imp::write(&mut self.notes, &format!("{} {text}", imp::unix_ms()));
        #[cfg(not(feature = "lab-sink"))]
        let _ = text;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hostspd_core::Identity;

    #[test]
    fn sids_render_in_standard_form() {
        // S-1-5-20 (NetworkService) and S-1-5-21-1-2-3-1001.
        assert_eq!(
            sid_string(&[1, 1, 0, 0, 0, 0, 0, 5, 20, 0, 0, 0]).as_deref(),
            Some("S-1-5-20")
        );
        let mut b = vec![1, 5, 0, 0, 0, 0, 0, 5];
        for v in [21u32, 1, 2, 3, 1001] {
            b.extend(v.to_le_bytes());
        }
        assert_eq!(sid_string(&b).as_deref(), Some("S-1-5-21-1-2-3-1001"));
        assert_eq!(sid_string(&b[..b.len() - 1]), None);
        assert_eq!(sid_string(&[]), None);
    }

    #[test]
    fn detection_lines_keep_the_harness_format() {
        let d = Detection {
            identity: Identity {
                sid: vec![1, 1, 0, 0, 0, 0, 0, 5, 18, 0, 0, 0],
                session: 1,
            },
            pid: 42,
            name: "h4.hostspd.test".into(),
            qtype: 1,
            class: Class::Confirmed(Signal::S1Companion),
            addrs: vec!["192.0.2.10".parse().unwrap()],
        };
        assert_eq!(
            detection_line(7, &d).as_deref(),
            Some(
                "7 h4.hostspd.test -> 192.0.2.10 | Confirmed (S1 hosts-only companion) | \
                 session 1 pid 42 sid S-1-5-18"
            )
        );
        let unknown = Detection {
            class: Class::Unknown,
            ..d
        };
        assert_eq!(detection_line(7, &unknown), None);
    }

    #[test]
    fn a_product_build_writes_nothing() {
        // Without the feature the sink has no fields: nothing to write to.
        #[cfg(not(feature = "lab-sink"))]
        assert_eq!(std::mem::size_of::<Sink>(), 0);
    }
}
