# Contributing to Nemo

Thank you. Nemo is a desktop made by a small team, and it stays small by being careful: read [docs/handbook.md](docs/handbook.md) first
(where things go and why), then [docs/adr/](docs/adr/README.md) (decisions that are already made).

## The short version

1. Open an issue before a big change; small fixes can go straight to a pull request.
2. `tools/check.sh --fast` must pass (builds without warnings, i18n and docs in step, pictures, clippy, size and idle budgets, tests).
3. A change that people can see needs its picture looked at: `tools/golden.sh`, then `tools/golden.sh --update` after you looked.
4. A new setting needs a default, a row in `docs/CONFIG.md` and `docs/CONFIG.ru.md`, and a line in `CHANGELOG.md` and `CHANGELOG.ru.md`.
5. Every text a person reads is translated: Russian in the source, English in `PAIRS`, Brazilian Portuguese in `i18n_pt_br.rs`.
   Other languages are welcome and fall back to English until someone adds them.
6. An error says what happened, why if known, and what to do. An empty state has an icon, a sentence and an action.

## What we will not merge

- Telemetry, or anything that sends data out without a visible setting.
- A change that quietly makes the desktop heavier at idle (the budgets are tests).
- Security claims without the check that proves them; downloads that are not verified.
- A GUI toolkit in the shell or the apps ([ADR 0002](docs/adr/0002-own-pixel-renderer.md)).

## Security

Please do not report vulnerabilities in public issues: use the private report described in [docs/SECURITY.md](docs/SECURITY.md).

## Licence

By contributing you agree that your work is under the project's licence (see `LICENSE`). Nemo is a fork of Yami (MIT); the fork notice stays.
