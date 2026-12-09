#!/usr/bin/env python3
"""Rename Nemo to Neri in one repository (plan RB, ~/nemo/plans/specs/REBRAND-NERI.md).

  tools/rebrand.py [REPO]            dry run: every change grouped by file, nothing written
  tools/rebrand.py [REPO] --apply    write the changes and `git mv` the paths

The word is replaced only as a word («nemo-shell», «nemo_px», «Nemo», «NEMO_», «~/.config/nemo»), never inside a longer
word, keeping its case (nemo → neri, Nemo → Neri, NEMO → NERI); the joined D-Bus names («nemoagents») too.
Kept on purpose (see the spec): the signature namespace «nemo-release», the migration code (installer/legacy.sh), released
CHANGELOG sections, the config-golden fixtures of old versions, keys/, and the credits.
"""
import os, re, subprocess, sys

ROOT = os.path.abspath(sys.argv[1]) if len(sys.argv) > 1 and not sys.argv[1].startswith("--") else os.getcwd()
APPLY = "--apply" in sys.argv

SKIP_FILES = {"installer/legacy.sh", "installer/rename.sh", "tools/rebrand.py", "CHANGELOG.md", "CHANGELOG.ru.md"}
SKIP_DIRS = ("shell/data/config-golden/", "keys/", "dist/", "fonts/")
# protected spans: replaced by a placeholder before the rename and put back after
PROTECT = ["nemo-release", "nemo-vm", "NEMO_VM", "yami", "Yami", "YAMI", "Trendorin"]
# (?<=\[\dm): right after a terminal colour code («\x1b[1mnemo»), whose final «m» is not part of a word
WORD = re.compile(r"(?:(?<![A-Za-z])|(?<=\[\dm))(nemo|Nemo|NEMO)(?=agents|(?![A-Za-z]))")
CASE = {"nemo": "neri", "Nemo": "Neri", "NEMO": "NERI"}


def files():
    out = subprocess.run(["git", "-C", ROOT, "ls-files"], capture_output=True, text=True, check=True).stdout.split("\n")
    return [f for f in out if f and f not in SKIP_FILES and not f.startswith(SKIP_DIRS)]


def rename_text(t):
    keep = {}
    for i, p in enumerate(PROTECT):
        key = f"\x00{i}\x00"
        if p in t:
            keep[key] = p
            t = t.replace(p, key)
    t = WORD.sub(lambda m: CASE[m.group(1)], t)
    for k, v in keep.items():
        t = t.replace(k, v)
    return t


def changelog_unreleased(path):
    """only the «Unreleased» section of a changelog is current text; released sections stay as they were"""
    t = open(path, encoding="utf-8").read()
    m = re.search(r"\n## (?!Unreleased|Не выпущено)", t)
    head, rest = (t[: m.start()], t[m.start():]) if m else (t, "")
    return rename_text(head) + rest, t


def main():
    changed, moved, lines = 0, [], 0
    for f in files():
        p = os.path.join(ROOT, f)
        if os.path.islink(p) or not os.path.isfile(p):
            continue
        try:
            old = open(p, encoding="utf-8").read()
        except (UnicodeDecodeError, OSError):
            continue
        new = rename_text(old)
        if new != old:
            changed += 1
            n = sum(1 for a, b in zip(old.split("\n"), new.split("\n")) if a != b)
            lines += n
            print(f"  {n:5}  {f}")
            if APPLY:
                open(p, "w", encoding="utf-8").write(new)
        nf = rename_text(f)
        if nf != f:
            moved.append((f, nf))
    for c in ("CHANGELOG.md", "CHANGELOG.ru.md"):
        p = os.path.join(ROOT, c)
        if os.path.isfile(p):
            new, old = changelog_unreleased(p)
            if new != old:
                print(f"  unrel  {c}")
                if APPLY:
                    open(p, "w", encoding="utf-8").write(new)
    print(f"\n{changed} files, {lines} lines would change" if not APPLY else f"\n{changed} files, {lines} lines changed")
    for a, b in moved:
        print(f"  mv {a} -> {b}")
        if APPLY:
            os.makedirs(os.path.dirname(os.path.join(ROOT, b)) or ".", exist_ok=True)
            subprocess.run(["git", "-C", ROOT, "mv", a, b], check=True)
    print(f"{len(moved)} paths {'moved' if APPLY else 'would move'}")


if __name__ == "__main__":
    main()
