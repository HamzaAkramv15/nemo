# Quality: what is tested, how, and what is open

## Layers
| Layer | Where | Runs |
|---|---|---|
| Unit and property tests (`proptest`) of parsers and text matching | `shell/src/*`, `shell/px/src/*` | `cargo test`, the gate |
| Golden pictures (205), deterministic: fixed time zone, repo fonts only, no system icons | `tools/golden.sh` | the gate, CI |
| D-Bus on a private bus (`dbus-daemon`): the notification service answers the standard questions and handles the fixtures below | `shell/src/dbus.rs` (`bus_tests`) | `cargo test` (skips with a note when `dbus-daemon` is missing) |
| Ratchets: clippy, hard-coded colours, hard-coded numbers, detail audit, binary size | `tools/check.sh` | the gate, CI |
| Kill-the-shell and soak | `tools/resilience.sh`, `tools/soak.sh` | by hand, before a release |
| Real shell in a nested niri | `tools/e2e.sh` | by hand (not in CI yet, see below) |

## Notification hint compliance (Desktop Notifications spec 1.2)
| Item | State |
|---|---|
| `GetCapabilities`: actions, body, body-markup, icon-static, persistence, inline-reply | answered, tested |
| `GetServerInformation` (name, vendor, version, spec 1.2) | answered, tested |
| `Notify`: new id; replacing one's own id keeps it; another sender's id gives a new one | tested |
| actions as key/label pairs, an odd tail dropped, at most 8 | tested |
| hint `urgency` (0, 1, 2; default 1) | tested |
| hints `image-data`, `image_data`, `icon_data`, `image-path`, `image_path` | supported (decoded to a 48 px image) |
| markup in summary and body | stripped to text, never rendered; tested |
| a very long body | cut to 8192 characters with an ellipsis; tested |
| `expire_timeout` (-1 default, 0 never) | passed through; tested |
| `NotificationClosed`, `ActionInvoked` signals | sent to the sender only |
| hints `category`, `desktop-entry`, `sound-file`, `suppress-sound`, `resident`, `transient`, `x`/`y` | **not interpreted** (ignored without error) |

## Open findings, with an owner
| # | Finding | Owner (card) | State |
|---|---|---|---|
| 7 | two version numbering schemes | T5 | done (one version number) |
| 8 | screen reader in the apps | D4 (the bridge is in `nemo-px` now), X1 (each app adopts it) | library done; apps open |
| 9 | Arabic about 40 % translated, mirrored layouts in the apps | D4 + a native reviewer | open (shell sheet mirrored and pictured) |
| 18 | battery defaults | B1 | open |
| 19 | the battery picture | PW1 | open |

## Not done yet
- A nested-niri smoke test in CI (start the shell, open the launcher, settings and a popup, take a picture, check for a crash): `tools/e2e.sh` does it
  on a machine with niri; CI images have none, so it needs a job that installs niri first.
- `cargo fuzz` (the `proptest` suites stand in for it; a coverage-guided fuzzer for archive listing and bundle import is still to do).
- Tray and MPRIS integration tests on the private bus.
