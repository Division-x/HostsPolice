//! EXPERIMENTAL PoC — not production detection logic.
//!
//! Tray monitor that reports resolutions served from the Windows `hosts` file, using the
//! signals found in FX-02/FX-04 (build 26300.9974 only). Requires an elevated process (ETW).
//! `--console`: no tray; print one line per detection to stdout (lab automation).
//! `--for <secs>`: with `--console`, exit cleanly after that long and print counters to stderr.
//! `--service --for <secs> --out <file>`: FX-12 only; run the console capture as a Windows
//! service started by the SCM and write the counters (or the error) to `<file>`.
//! `--dump --for <secs>`: FX-13/FX-14 only; print raw binding fields of DNS-Client events (TSV).
//! With `--service`, `--dump --log <file>` appends the TSV to `<file>` instead (FX-14).
//! `--forge <victim_pid> <count> [name]`: FX-15 only; write forged DNS-Client 3018 events (attacker model).
//! `--loss-probe <raw|ferris|ferris-lost> <secs> <spin_us>`: DEP-01 only; is real-time ETW loss visible?
#![cfg_attr(windows, windows_subsystem = "windows")]

mod classify;
#[cfg(windows)]
mod dump;
#[cfg(windows)]
mod forge;
#[cfg(windows)]
mod lossprobe;
#[cfg(windows)]
mod svc;
#[cfg(windows)]
mod win;

#[cfg(windows)]
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let for_secs = args
        .iter()
        .position(|a| a == "--for")
        .and_then(|i| args.get(i + 1)?.parse().ok());
    if let Some(i) = args.iter().position(|a| a == "--loss-probe") {
        let num = |k: usize| args.get(i + k).and_then(|s| s.parse::<u64>().ok());
        let (Some(mode), Some(secs), Some(spin)) = (args.get(i + 1), num(2), num(3)) else {
            eprintln!("usage: --loss-probe <raw|ferris|ferris-lost> <secs> <spin_us>");
            std::process::exit(2);
        };
        if let Err(e) = lossprobe::run(mode, secs, spin) {
            eprintln!("hostspd PoC: {e}");
            std::process::exit(1);
        }
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--forge") {
        let num = |k: usize| args.get(i + k).and_then(|s| s.parse::<u32>().ok());
        let (Some(victim), Some(count)) = (num(1), num(2)) else {
            eprintln!("usage: --forge <victim_pid> <count> [name]");
            std::process::exit(2);
        };
        if let Err(e) = forge::run(
            victim,
            count,
            args.get(i + 3)
                .map_or("forged.fx15.hostspd.test", String::as_str),
        ) {
            eprintln!("hostspd PoC: {e}");
            std::process::exit(1);
        }
        return;
    }
    // --service first: under the SCM, the other flags (--dump, --for) are the service's options.
    if args.iter().any(|a| a == "--service") {
        if let Err(e) = svc::dispatch() {
            eprintln!("hostspd PoC: {e}");
            std::process::exit(1);
        }
        return;
    }
    if args.iter().any(|a| a == "--dump") {
        match dump::run(for_secs.unwrap_or(60), std::io::stdout()) {
            Ok(counters) => eprintln!("{counters}"),
            Err(e) => {
                eprintln!("hostspd PoC: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    let console = args.iter().any(|a| a == "--console");
    match win::run(console, for_secs) {
        Ok(counters) => eprintln!("{counters}"),
        Err(e) => {
            win::fatal(&e, console);
            std::process::exit(1);
        }
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("poc-hostspd-monitor runs on Windows only");
}
