# ADR-0028: Update notice

- **Status:** Accepted (owner, 2026-12-12)
- **Date:** 2026-12-12
- **Decision owner:** project owner (Accepted needs the project owner)
- **Related requirements:** OD-21, invariant 6, invariant 8
- **Related experiments / work items:** UPD-00
- **Supersedes:** —
- **Superseded by:** —

## Context
OD-21 (owner, 2026-12-12) asks for an update notice:
- at most one request a day to the public GitHub releases API;
- a notice with a link;
- nothing downloaded or run;
- an off switch in the settings.

It is the product's first network access. ADR-0022 lists the settings, so a new one needs an ADR.

## Decision
1. **Who and when:** the agent, as the signed-in user.
   - It checks 5 minutes after it starts, then every 24 hours while it runs.
   - Before a request it reads `update_checked` (Unix seconds) from its settings file and skips
     the request if less than 24 hours have passed.
   - The time is written before the request is sent, so a failure still counts as that day's
     request.
   - The time is not sensitive (invariant 6): it holds no hostname, IP, path or SID.
2. **The request:** one HTTPS `GET https://api.github.com/repos/Division-x/HostsPolice/releases?per_page=20`
   through WinHTTP. WinHTTP is part of Windows: it follows the system proxy and validates the
   certificate through Schannel.
   - Headers: `User-Agent: HostsPolice/<version>` (GitHub requires one) and
     `Accept: application/vnd.github+json`. Nothing else: no cookie, no token, no identifier.
   - Timeouts of 10 s for each phase. The response is read up to 512 KiB, and a larger one is
     dropped.
   - Redirects are not followed.
3. **Reading the answer** without a JSON crate:
   - A bounded scanner takes the string values of `"tag_name"` keys.
   - Only `vMAJOR.MINOR.PATCH`, optionally followed by `-preview.N`, is accepted.
   - The highest one is compared with the agent's own version.
   - Anything else is ignored: a malformed, hostile, empty or rate-limited (HTTP 403/429)
     answer, or no network. In every such case nothing is shown and nothing is retried before
     the next day.
4. **The notice:** when a higher version exists, the tray menu shows "HostsPolice X is available"
   with a button that opens `https://github.com/Division-x/HostsPolice/releases` in the default
   browser.
   - The URL is a constant in the code, never taken from the response.
   - The notice says no more than that: it does not install anything.
5. **Off switch:** the setting `update_check = on|off`, default `on`, with a switch in the settings
   window. When it is off, no request is made at all.
6. **Nothing downloaded or run** (invariant 8). The only data the request carries are the
   product version and the user's IP address, which GitHub sees.
7. The parsing, the version comparison and the once-a-day rule live in a platform-independent
   module with unit tests. The WinHTTP calls live in `hostspd-win` (feature
   `Win32_Networking_WinHttp`, declarations only). No new crate.

## Alternatives
- **`releases/latest`:** it skips pre-releases, and the preview ships as pre-releases (OD-22).
- **An HTTP crate (`ureq`, `reqwest`) and `serde_json`:** new dependencies and a TLS stack of
  their own, for one request a day.
- **The service checks:** it runs as LocalService with no user to show a notice to, and gaining
  network access would widen its surface.
- **Checking at every start:** a day with several sign-ins would make several requests.

## Evidence
- DOC: GitHub REST API, "List releases" (public, no token, 60 requests per hour per IP).
- DOC: WinHTTP uses the system proxy settings and Schannel certificate validation.
- To be measured: LAB-015 or UPD-00's lab run, a real request from the lab.

## Consequences
- One request a day at most per user. The notice appears in the tray menu only.
- Users who turn it off learn about releases elsewhere.

## Security implications
- The response is untrusted. It is bounded, only a version string is taken from it, and that
  version never reaches a shell, a path or a URL.
- A rogue answer can at worst show a false "version X is available" notice, whose link still
  points to the real releases page.
- No privilege is involved: the agent runs as the user.

## Validation requirements
- Unit tests:
  - parsing: valid, malformed, hostile (huge, nested, escaped, non-ASCII), empty;
  - version comparison;
  - the 24-hour rule, including the clock going backwards.
- Lab: one real check with the switch on, showing the notice against a lower local version;
  with the switch off, no request is made (checked by the absence of WinHTTP traffic).
