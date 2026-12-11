<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/logo-readme-dark.png">
    <img src="assets/brand/logo-readme-light.png" alt="hostspd logo: an eye drawn by two arrows" width="240">
  </picture>
</p>

<h1 align="center">hostspd</h1>

<p align="center">
  <b>Know when your <code>hosts</code> file answered.</b><br>
  A small Windows tray utility, written in Rust, that tells you when a name resolution on your
  machine came from <code>C:\Windows\System32\drivers\etc\hosts</code> instead of DNS.
</p>

<p align="center">
  <a href="https://github.com/Division-x/HostsPolice/actions/workflows/ci.yml"><img src="https://github.com/Division-x/HostsPolice/actions/workflows/ci.yml/badge.svg?branch=dev" alt="CI"></a>
  &nbsp;<a href="LICENSE">GPL-3.0</a> · Windows 11 26H2 x64 · English / Español
</p>

> [!NOTE]
> **Work in progress.** The detection core and the tray app are built and validated in the lab
> (Phases 1 and 2). Phase 3, editing `hosts` safely, is under way: the elevated writer is done
> and the editor window is next. There is no installer yet (Phase 4). `hostspd` is a working name.

## Why

A line in `hosts` quietly wins over DNS: a test entry you forgot, a tool that blocks a domain, or
something you did not put there. Nothing on Windows tells you when that happens. hostspd will,
while you work:

- a popup names the host, the address and how sure it is;
- the same host is grouped, with a count, instead of a flood of popups;
- you can mute one host for a while, or everything from the tray;
- English or Spanish, its own popup or a Windows notification, and start at sign-in, if you
  want it.

And, being built now, a safe way to **edit `hosts`** (Phase 3):

- a table of entries that checks addresses and names as you type, and keeps every comment and
  blank line exactly as it was;
- saving asks for an administrator's approval (UAC), makes a backup first and clears Windows'
  DNS cache after;
- if another program changed the file since you opened it, it shows you what changed and asks
  before overwriting it;
- the last 20 backups can be restored from the editor.

## How it works

It **watches**; it never sits in the way. hostspd reads the events Windows' own DNS Client
already emits through ETW. It never sends a DNS query, never resolves a name, and never touches
the path your applications use, so if it stops, nothing else does.

```mermaid
flowchart LR
    app["Your app<br/>asks for a name"] --> dnscache["Windows DNS Client"]
    dnscache -- "answer from hosts or DNS" --> app
    dnscache -. "ETW events (read only)" .-> svc["hostspd service<br/>LocalService, one privilege"]
    svc -- "only your own events" --> agent["hostspd tray<br/>your session"]
    agent --> you(("You"))
    you -. "Save (UAC)" .-> writer["hostspd writer<br/>elevated, one save, then exits"]
    agent -- "new content + hash<br/>(private pipe)" --> writer
    writer -- "backup, replace, verify" --> hosts[("hosts")]
```

- The **service** runs with the least privilege that works (LocalService, one privilege) and
  works out which user and session asked.
- Each logged-on user gets their own **tray agent**, which only ever receives that user's
  detections. Other users' names never reach it.
- History (at most 100 entries) and mutes live **in memory only**. Nothing about what you
  resolve is written to disk or logs.
- Only the **writer** runs elevated, and only for one save at a time. It must sit in a folder only
  administrators can change, takes the new content and the hash of the file you edited, never
  a path or command, and refuses links, junctions and a file that changed under you
  ([ADR-0023](docs/adr/0023-hosts-writer.md), [lab evidence](experiments/WRT-01/README.md)).

### How sure is it?

| Shown as | Meaning |
|---|---|
| **Confirmed** | Windows' own events show this answer came from `hosts`. Never a guess. |
| **Inferred** | The name and address match your `hosts` file, but Windows gave no proof. |

When in doubt, hostspd says less, never more: unknown data or lost events lower the label,
they never raise it.

## Measured, not promised

Figures from the lab on Windows 11 26H2 (build 26300.9974), through the real service, two
identical runs ([evidence](experiments/LAB-004/README.md)):

| | Result | Budget |
|---|---|---|
| False "Confirmed" | **0** in 2,062 traps (550 where DNS gave the very same name and address) | 0 |
| Caught (apps asking for both IPv4 and IPv6, or bypassing the cache) | **550 / 550** | ≥ 95 % |
| Time to report (P95) | **65 ms** | ≤ 500 ms |
| Memory | **7.6 MB** | ≤ 15 MB |
| CPU while idle | **0.27–0.28 %** of one core | < 1 % |
| Leaks between users | **0** across 5 identities in 2 sessions | 0 |

The tray agent, with two users signed in and switching between them, in two identical runs on
build 26300.10248 ([evidence](experiments/LAB-011/README.md)): at most **39.1 MB** of memory and
**0.00 %** idle CPU per user, against a budget of 128 MB and 3 %.

## What it cannot see

Being honest about blind spots is part of the design:

- **Apps that do their own DNS**, such as Chrome with secure DNS (DoH) turned on, or `nslookup`.
  They read `hosts` themselves and bypass Windows, so there is nothing to observe.
- **Single-family lookups** (for example `curl`, `ping -4`) can only be *Inferred*.
- WSL, containers and VMs have not been measured.
- Windows 11 26H2 x64 only.

Default Chrome, Edge and Firefox use the Windows resolver and are covered.

## Roadmap

| | Phase | |
|---|---|---|
| ✅ | **0 · Feasibility** | Can Windows prove an answer came from `hosts`? Yes: [decision](docs/feasibility-decision.md) |
| ✅ | **1 · Detection core** | Classifier, ETW reader and service, validated against the budget |
| ✅ | **2 · Desktop** | Tray icon, popup, mutes, history, settings, English and Spanish |
| 🚧 | **3 · Hosts management** | Done: elevated writer, document model, editor design. Next: the editor window, then the exit run |
| ⏳ | 4 · Preview | MSI installer, update notice |
| ⏳ | 5 · v1.0 | Signed updates, security review |

Details: [docs/roadmap.md](docs/roadmap.md) and the [backlog](backlog/README.md).

## Contributing

Humans and AI agents follow the same rules: [AGENTS.md](AGENTS.md) and
[CONTRIBUTING.md](CONTRIBUTING.md). Decisions are recorded as [ADRs](docs/adr/README.md) and every
claim about Windows is backed by a lab [experiment](experiments/README.md).

| You want | Read |
|---|---|
| What the product must do | [docs/requirements.md](docs/requirements.md) |
| What is decided and what is not | [docs/architecture.md](docs/architecture.md), [docs/adr/](docs/adr/README.md) |
| What we know vs. what is claimed | [docs/research/](docs/research/README.md) |
| The Windows lab | [docs/lab/windows-lab.md](docs/lab/windows-lab.md) |

Checks before a PR:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo deny check
python3 scripts/check_doc_links.py
```

## License

[GNU General Public License v3.0](LICENSE). The logo is part of the project and shares its
licence ([assets/brand](assets/brand/README.md)).
