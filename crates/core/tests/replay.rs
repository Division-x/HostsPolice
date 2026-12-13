//! Replays the CORE-02 corpus (`testing/corpus/`) through the detector.
//!
//! The hard rule (ADR-0004, CORE-01): 0 `Confirmed` on a negative. Positives must reach the
//! class that their request shape allows (`expect` column), and nothing else may be detected.

use hostspd_core::{
    Build, COMPANION_WAIT_MS, Class, Detection, Detector, Event, Hosts, Identity, Lookup, Request,
    parse_results,
};
use std::fs;
use std::path::PathBuf;

const CORPUS: [&str; 3] = ["fx02-run2", "fx09-run5", "fx16-run1"];

/// Errors carry the offending file or row; the tests fail with them.
type Res<T> = Result<T, String>;

fn corpus_file(name: &str) -> Res<String> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/corpus")
        .join(name);
    fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Data rows (no `#` header, no column line), split on tabs.
fn rows(text: &str) -> Vec<Vec<&str>> {
    text.lines()
        .filter(|l| !l.starts_with('#'))
        .skip(1)
        .map(|l| l.split('\t').collect())
        .collect()
}

fn header<'a>(text: &'a str, key: &str) -> Res<&'a str> {
    text.lines()
        .find_map(|l| l.strip_prefix(&format!("# {key}: ")))
        .ok_or(format!("missing header {key}"))
}

fn num<T: std::str::FromStr>(r: &[&str], i: usize) -> Res<T> {
    r.get(i)
        .and_then(|v| v.parse().ok())
        .ok_or(format!("column {i} of {r:?}"))
}

enum Row {
    Event(Event),
    /// One `hosts` line added at this time.
    Hosts(String),
    /// One captured `hosts` line removed at this time (FX-16's toggle).
    Unhosts(String),
}

/// The identity was not captured in these runs; every request is the same placeholder user.
fn placeholder() -> Identity {
    Identity {
        sid: b"PLACEHOLDER-USER".to_vec(),
        session: 1,
    }
}

fn load_events(text: &str) -> Res<Vec<(u64, Row)>> {
    rows(text)
        .into_iter()
        .map(|r| {
            if r.len() != 10 {
                return Err(format!("expected 10 columns: {r:?}"));
            }
            let row = match r[1] {
                "hosts" => Row::Hosts(format!("{} {}", r[9], r[5])),
                "unhosts" => Row::Unhosts(format!("{} {}", r[9], r[5])),
                "request" => Row::Event(Event::Request(Request {
                    pid: num(&r, 2)?,
                    start_key: 0,
                    name: r[5].into(),
                    qtype: num(&r, 6)?,
                    identity: Some(placeholder()),
                })),
                "lookup" => Row::Event(Event::CacheLookup(Lookup {
                    header_pid: num(&r, 2)?,
                    client_pid: num(&r, 3)?,
                    blob: u64::from_str_radix(r[4].trim_start_matches("0x"), 16)
                        .map_err(|e| format!("{e}: {r:?}"))?,
                    name: r[5].into(),
                    qtype: num(&r, 6)?,
                    options: num(&r, 7)?,
                    status: num(&r, 8)?,
                    addrs: parse_results(r[9]),
                })),
                "lost" => Row::Event(Event::Lost),
                other => return Err(format!("unknown kind {other}")),
            };
            Ok((num(&r, 0)?, row))
        })
        .collect()
}

#[derive(Debug)]
struct Label {
    from: u64,
    pid: Option<u32>,
    name: String,
    positive: bool,
    expect: String,
    what: String,
    classes: Vec<Class>,
}

fn load_labels(text: &str) -> Res<Vec<Label>> {
    rows(text)
        .into_iter()
        .map(|r| {
            if r.len() != 9 {
                return Err(format!("expected 9 columns: {r:?}"));
            }
            Ok(Label {
                from: num(&r, 0)?,
                pid: r[2].parse().ok(),
                name: r[3].into(),
                positive: r[4] == "positive",
                expect: r[8].into(),
                what: format!("{} {} {} {}", r[3], r[5], r[6], r[7]),
                classes: Vec::new(),
            })
        })
        .collect()
}

/// Replays one capture; returns each detection with the time of the lookup behind it.
/// The clock advances 1 ms at a time, so a detection out of `tick` is exactly
/// `COMPANION_WAIT_MS` after its lookup.
fn replay(events: Vec<(u64, Row)>, resolver: u32, extra_hosts: &str) -> Vec<(u64, Detection)> {
    let mut d = Detector::new(Build::Validated);
    d.set_resolver(Some(resolver));
    // The captured lines; `extra_hosts` stays in the snapshot for the whole replay.
    let mut lines: Vec<String> = Vec::new();
    let mut hosts = Hosts::parse(extra_hosts);
    let mut out = Vec::new();
    let mut now = 0;
    for (t, row) in events {
        while now < t {
            now += 1;
            out.extend(
                d.tick(now, &hosts)
                    .into_iter()
                    .map(|x| (now.saturating_sub(COMPANION_WAIT_MS), x)),
            );
        }
        match row {
            Row::Hosts(line) => {
                lines.push(line);
                hosts = Hosts::parse(&format!("{extra_hosts}{}\n", lines.join("\n")));
            }
            Row::Unhosts(line) => {
                lines.retain(|l| *l != line);
                hosts = Hosts::parse(&format!("{extra_hosts}{}\n", lines.join("\n")));
            }
            Row::Event(e) => out.extend(d.feed(e, now, &hosts).into_iter().map(|x| (now, x))),
        }
    }
    for _ in 0..=COMPANION_WAIT_MS {
        now += 1;
        out.extend(
            d.tick(now, &hosts)
                .into_iter()
                .map(|x| (now.saturating_sub(COMPANION_WAIT_MS), x)),
        );
    }
    out
}

/// Assigns each detection to the latest stimulus of the same name (and PID, when the label
/// has one) that started at or before its lookup. Returns detections that matched none.
fn assign(labels: &mut [Label], detections: Vec<(u64, Detection)>) -> Vec<Detection> {
    let mut orphans = Vec::new();
    for (t, det) in detections {
        let owner = labels
            .iter_mut()
            .filter(|l| {
                l.from <= t
                    && l.name.eq_ignore_ascii_case(&det.name)
                    && l.pid.is_none_or(|p| p == det.pid)
            })
            .max_by_key(|l| l.from);
        match owner {
            Some(l) => l.classes.push(det.class),
            None => orphans.push(det),
        }
    }
    orphans
}

fn run_corpus(
    stem: &str,
    extra_hosts: impl Fn(&[(u64, Row)], &[Label]) -> String,
) -> Res<Vec<Label>> {
    let events_text = corpus_file(&format!("{stem}.events.tsv"))?;
    let resolver = num(&[header(&events_text, "resolver_pid")?], 0)?;
    let events = load_events(&events_text)?;
    let mut labels = load_labels(&corpus_file(&format!("{stem}.labels.tsv"))?)?;
    let extra = extra_hosts(&events, &labels);
    let orphans = assign(&mut labels, replay(events, resolver, &extra));
    assert!(
        orphans.is_empty(),
        "{stem}: detections outside any stimulus: {orphans:?}"
    );
    Ok(labels)
}

fn confirmed(c: &Class) -> bool {
    matches!(c, Class::Confirmed(_))
}

#[test]
fn corpus_replay_has_no_false_confirmed_and_full_expected_recall() -> Res<()> {
    let (mut negatives, mut positives, mut failures) = (0, 0, Vec::new());
    let mut tally = std::collections::BTreeMap::new();
    for stem in CORPUS {
        for l in run_corpus(stem, |_, _| String::new())? {
            if l.positive {
                positives += 1;
            } else {
                negatives += 1;
            }
            let got = if l.classes.iter().any(confirmed) {
                "confirmed"
            } else if l.classes.is_empty() {
                "none"
            } else {
                "inferred"
            };
            *tally
                .entry((l.positive, l.expect.clone(), got))
                .or_insert(0) += 1;
            let ok = match l.expect.as_str() {
                "confirmed" => l.classes.iter().any(confirmed),
                "inferred" => {
                    l.classes.contains(&Class::Inferred) && !l.classes.iter().any(confirmed)
                }
                "none" => l.classes.is_empty(),
                other => panic!("unknown expect {other}"),
            };
            // The hard rule first, then recall.
            assert!(
                l.positive || !l.classes.iter().any(confirmed),
                "{stem}: false Confirmed on negative {}",
                l.what
            );
            if !ok {
                failures.push(format!(
                    "{stem}: {} expected {} got {:?}",
                    l.what, l.expect, l.classes
                ));
            }
        }
    }
    // Visible with `--nocapture`: (positive, expected, got) -> stimuli.
    eprintln!("{tally:#?}");
    assert_eq!((positives, negatives), (1547, 2783), "corpus size changed");
    assert!(
        failures.is_empty(),
        "{} mismatches:\n{}",
        failures.len(),
        failures.join("\n")
    );
    Ok(())
}

/// Derived, not captured: every negative is replayed with a `hosts` snapshot that lists its
/// name with the addresses DNS returned, as a stale snapshot would (FX-11 toggle case). The
/// trace is unchanged, so `Inferred` is allowed and `Confirmed` is not.
#[test]
fn stale_snapshot_listing_negatives_never_confirms() -> Res<()> {
    let mut inferred = 0;
    for stem in CORPUS {
        let labels = run_corpus(stem, |events, labels| {
            let negative = |name: &str| {
                labels
                    .iter()
                    .any(|l| !l.positive && l.name.eq_ignore_ascii_case(name))
            };
            let mut text = String::new();
            for (_, row) in events {
                if let Row::Event(Event::CacheLookup(l)) = row
                    && negative(&l.name)
                {
                    for a in &l.addrs {
                        text.push_str(&format!("{a} {}\n", l.name));
                    }
                }
            }
            text
        })?;
        for l in labels.iter().filter(|l| !l.positive) {
            assert!(!l.classes.iter().any(confirmed), "{stem}: {}", l.what);
            inferred += usize::from(l.classes.contains(&Class::Inferred));
        }
    }
    assert!(
        inferred > 0,
        "the stale snapshot never matched: test is vacuous"
    );
    Ok(())
}
