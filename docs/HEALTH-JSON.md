# The health JSON (what Neri Monitor reads)

Three commands print JSON with `--json`. Each answer carries `"schema": 1`. A reader ignores fields it does not know; a larger schema number means the reader
should say "update". The words (`what`, `why`, `fix`, `detail`, `title`) are in the language of the session (`lang`), the same words the text mode prints.
The shape is pinned by tests in `shell/src/{health,doctor,resilience}.rs` and by fixtures in the monitor (`neri-monitor/tests/fixtures`).

## `neri health --json`
```json
{ "schema": 1, "at": 1796225382, "lang": "en",
  "findings": [ { "id": "disk", "severity": "warning", "what": "…", "why": "…", "fix": "…" } ] }
```
`severity`: `info` | `warning` | `error`. `id` is stable (`gpu`, `versions`, `units`, `disk`, `battery`, `update`, `crashes`, `safe`, `screen`, `sound`, `agents`,
`scripts`, `sysunits`, `offline`, `config`, `niri`). Exit code 1 when there is a warning or an error, 0 otherwise; the JSON is printed either way.

## `neri doctor --json`
```json
{ "schema": 1, "at": 1796225382, "lang": "en", "problems": 0,
  "sections": [ { "title": "programs", "rows": [ { "status": "ok", "name": "niri", "detail": "the compositor", "fix": "" } ] } ] }
```
`status`: `ok` | `note` | `warn` | `bad`. `fix` is the command that fixes the row, when the check knows one. The rows are produced by the same code as the text, so they cannot differ.

## `neri resilience --json`
```json
{ "schema": 1, "at": 1796225382, "safe_mode": false, "startup_ms": 87,
  "exits": [ { "at": 1796200000, "code": 139, "clean": false } ],
  "panics": [ { "at": 1796200000, "message": "thread 'main' panicked at …" } ],
  "snapshots": [ { "n": 1, "at": 1796185477, "reason": "auto" } ], "last_good": true,
  "broken_files": [], "session_units": "inactive" }
```
`snapshots[].n` is the number `neri config restore N` takes (`last-good` also works). `startup_ms` is null when the shell has not recorded one yet.
