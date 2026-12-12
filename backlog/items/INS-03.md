# INS-03: Running agents keep the old version after an upgrade

- **Status:** In progress (owner 2026-12-12: an update must restart the agent)
- **Owner:** Division-x
- **Type:** Fix

## Objective
Decide and implement what happens to agents that are running when the MSI is upgraded, as
ADR-0025 §6 asked if the Restart Manager did not close them.

## Context
LAB-014 run5 (2026-12-12) upgraded 0.0.0 to a 0.0.1 with rebuilt binaries, while agents ran in
two sessions:
- `msiexec` returned 0, and no restart was pending (`PendingFileRenameOperations` empty).
- `hostspd-agent.exe` on disk was 0.0.1's.
- Both agents kept their PIDs, so they went on running 0.0.0's code against the 0.0.1 service
  until their user signs in again.

Nothing failed, because the pipe protocol has not changed. ADR-0020 rule 3 assumes that "the
agent and the service ship together in one MSI, so a mismatch means a broken install". This run
shows that a mismatch also follows an ordinary upgrade. Once the protocol version is raised, an
old agent would show "service unavailable" until its user signs in again.

## Dependencies
LAB-014.

## Acceptance criteria
- [ ] A decision recorded (ADR or ADR-0025 amendment), from options such as:
  - the agent registers with the Restart Manager (`RegisterApplicationRestart`) and exits on its
    shutdown message, so the MSI closes and restarts it;
  - the agent notices the binary changed and restarts itself;
  - the service refuses an old agent with a typed reason, and the agent tells the user to sign
    in again.
- [ ] Implemented with a regression test; LAB-014's upgrade step checks the agents' version after
      the upgrade.

## Definition of Done
See `AGENTS.md` → Definition of Done.
