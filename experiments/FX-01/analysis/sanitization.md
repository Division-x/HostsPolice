# Sanitization record (FX-01)

Only one raw file needed sanitizing. All others are byte-for-byte as produced on the lab.

| File | Rule | Original |
|---|---|---|
| `raw/logman-provider.txt` | Everything from the `PID / Imagen` table to the end of file (61 process rows: live PIDs and image paths, including the interactive user's profile path, plus the trailing "command completed" line) replaced by one `[SANITIZED: …]` line. Keyword and level sections untouched. | SHA-256 `D985D4F84200375DF2F200B71E07289C8B819D4FA480F3E672DC86DA64D16062`, kept on the lab at `<LAB_ROOT>\Workspace\hostspd\FX-01\run1\logman-provider.txt` |

Why: the process table lists which processes currently have the provider registered. It is
machine state, not provider schema, and it contains a real user name. It is also not
deterministic across runs in general (PIDs), although both runs on 2026-12-05 matched.

Grep check after sanitizing: no match for the lab user name, the SSH account name, the machine name or
`S-1-5-21` in `raw/`.
