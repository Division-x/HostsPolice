//! Snapshot of the Windows `hosts` file, used only to decide `Inferred` (ADR-0004).
//!
//! The snapshot never upgrades a class: a lookup with a resolver signal is `Confirmed` whether
//! or not the snapshot lists it, and a stale or truncated snapshot can only cost an `Inferred`.

use std::collections::HashMap;
use std::net::IpAddr;

/// Most names kept from one `hosts` file. Later names are ignored and `truncated` is set.
/// ponytail: unmeasured placeholder cap; set it from the F-40 memory benchmarks.
pub const MAX_NAMES: usize = 250_000;
/// Most addresses kept per name. A name listed more often keeps its first addresses.
pub const MAX_ADDRS_PER_NAME: usize = 16;

/// Parsed `hosts`: lower-case name without a trailing dot → addresses.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hosts {
    names: HashMap<String, Vec<IpAddr>>,
    /// Names or addresses were dropped because a cap was reached.
    pub truncated: bool,
}

impl Hosts {
    /// Parses `hosts` text: `address name [name …]`, `#` starts a comment, malformed lines and
    /// fields are skipped. Never fails; anything it cannot read is ignored.
    pub fn parse(text: &str) -> Self {
        let mut hosts = Self::default();
        for line in text.lines() {
            let line = line.split('#').next().unwrap_or_default();
            let mut fields = line.split_whitespace();
            let Some(Ok(addr)) = fields.next().map(str::parse::<IpAddr>) else {
                continue;
            };
            for name in fields {
                let name = normalize(name);
                if name.is_empty() {
                    continue;
                }
                let full = hosts.names.len() >= MAX_NAMES;
                match hosts.names.get_mut(&name) {
                    Some(addrs) if addrs.len() < MAX_ADDRS_PER_NAME => {
                        if !addrs.contains(&addr) {
                            addrs.push(addr);
                        }
                    }
                    Some(_) => hosts.truncated = true,
                    None if full => hosts.truncated = true,
                    None => {
                        hosts.names.insert(name, vec![addr]);
                    }
                }
            }
        }
        hosts
    }

    /// Whether `hosts` maps `name` (any case, optional trailing dot) to `addr`.
    pub fn maps(&self, name: &str, addr: IpAddr) -> bool {
        self.names
            .get(&normalize(name))
            .is_some_and(|addrs| addrs.contains(&addr))
    }

    /// Number of distinct names.
    pub fn len(&self) -> usize {
        self.names.len()
    }

    /// No names at all.
    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }
}

fn normalize(name: &str) -> String {
    name.trim_end_matches('.').to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap_or(IpAddr::from([0, 0, 0, 0]))
    }

    #[test]
    fn parses_names_comments_and_skips_garbage() {
        let h = Hosts::parse(
            "# comment\n\
             192.0.2.10 A.hostspd.test b.hostspd.test. # tail\n\
             \t2001:db8::10\ta.hostspd.test\r\n\
             not-an-ip c.hostspd.test\n\
             198.51.100.1\n\
             fe80::1%3 zone.hostspd.test\n\
             192.0.2.10 a.hostspd.test\n",
        );
        assert!(h.maps("a.hostspd.test", ip("192.0.2.10")));
        assert!(h.maps("A.HOSTSPD.TEST.", ip("2001:db8::10")));
        assert!(h.maps("b.hostspd.test", ip("192.0.2.10")));
        assert!(!h.maps("a.hostspd.test", ip("198.51.100.1")));
        assert!(!h.maps("c.hostspd.test", ip("192.0.2.10")));
        assert!(!h.maps("zone.hostspd.test", ip("fe80::1")));
        assert_eq!(h.len(), 2);
        assert!(!h.truncated);
    }

    #[test]
    fn caps_names_and_addresses() {
        let mut text = String::new();
        for i in 0..=MAX_ADDRS_PER_NAME {
            text.push_str(&format!("10.0.0.{i} many.hostspd.test\n"));
        }
        let h = Hosts::parse(&text);
        assert!(h.truncated);
        assert!(h.maps("many.hostspd.test", ip("10.0.0.0")));
        assert!(!h.maps(
            "many.hostspd.test",
            ip(&format!("10.0.0.{MAX_ADDRS_PER_NAME}"))
        ));

        let text: String = (0..=MAX_NAMES)
            .map(|i| format!("192.0.2.1 n{i}.hostspd.test\n"))
            .collect();
        let h = Hosts::parse(&text);
        assert_eq!(h.len(), MAX_NAMES);
        assert!(h.truncated);
    }
}
