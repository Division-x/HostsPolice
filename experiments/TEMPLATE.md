# <ID>: <title>

| Field | Value |
|---|---|
| Experiment ID | <ID> (run N) |
| Backlog item | backlog/items/<ID>.md |
| Research question | |
| Hypothesis | (stated before running) |
| Related requirements | |
| Related ADRs | |
| Related claims | C-xx (evidence matrix) |
| Git commit | `<sha>` (clean tree: yes/no) |
| Windows | edition, DisplayVersion, build.UBR, arch |
| Environment | machine, identity, session, other relevant state (AC power, ETW sessions active, Defender) |
| Date / operator | YYYY-MM-DD / agent or person |
| Lab lock | acquired at … released at … |

## Preconditions
Initial state recorded (hashes, settings) — link to `raw/initial-state.*`.

## Procedure
Exact, reproducible steps; scripts in `procedure/`.

## Expected observations
What each hypothesis predicts (written before the run).

## Actual observations
What happened. Facts only.

## Raw evidence
`raw/…` with SHA-256 (`raw/SHA256SUMS`).

## Interpretation
What the observations mean for the claims. Separate from the facts above.

## Limitations
Build-specificity, sample size, environment quirks, anything not executed and why.

## Cleanup and rollback
Steps taken, and verification that the final state equals the initial state.

## Verdict
supported / refuted / inconclusive — per claim, for this build only.
