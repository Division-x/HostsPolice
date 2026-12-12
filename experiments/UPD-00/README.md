# UPD-00: the update notice on the lab

| | |
|---|---|
| Item | [UPD-00](../../backlog/items/UPD-00.md), [ADR-0028](../../docs/adr/0028-update-notice.md) |
| Windows | Windows 11 Home 26H2, build 26300.10251 |
| Commit | `fd06041` (run2); MSI from CI run 49009250109 |
| Date | 2026-12-12 |

## Procedure
[`procedure/run.sh`](procedure/run.sh) reuses LAB-014's driver. It does the following:
1. Takes the lab lock and installs the CI-built MSI.
2. Starts `hostspd-user-a`'s agent three times, for 330 s each. The first check is due 5 minutes
   after the start.
3. Before each pass it writes the user's `settings.ini`:
   - `update_check = on`, never checked;
   - `update_check = off`;
   - `on`, checked 60 s before.
4. The request is observed as the DNS client's query for `api.github.com`. Its Operational log is
   enabled for the run and put back afterwards.
5. Then the teardown and the state compare.

## Results

| Run | Result | Notes |
|---|---|---|
| run1 | FAIL 1 | Every check passed except "api.github.com resolved". That check read the DNS cache, whose entry lives 60 s: not evidence either way |
| run2 | **PASS 10/10** | **on:** `update_checked` set, 2 DNS queries for `api.github.com`. **off:** nothing kept, no query. **Checked 60 s before:** time unchanged, no query. The DNS log was put back and the state restored |

Lab battery on the PR's final commit: see the PR.

## Limitations
- No release exists yet, so the API answered with no tags and no notice could show. The notice
  and its link are checked by unit tests only, until REL-01 publishes the first preview
  (LAB-015).
- The request is seen through its DNS query, not its HTTP status. Parsing and the bounds on hostile
  bodies are covered by unit tests (`crates/agent/src/update.rs`).
