#!/usr/bin/env python3
"""Has MeshCore / Meshtastic / Reticulum released something newer than what
LunarCore was last checked against?

LunarCore does not contain those projects' firmware -- it re-implements their
protocols -- so there is nothing to download and install from them. What an
upstream release can do is change a protocol detail. This script tells you
when to look: it compares the newest upstream release tags with the versions
recorded in tools/upstream.json.

    python3 tools/upstream_check.py            # report
    python3 tools/upstream_check.py --accept   # record the newest versions as
                                               # verified (after apptest.sh passes)
Exit status is 1 when something newer exists. Needs git and internet access.
"""
import json, os, re, subprocess, sys

HERE = os.path.dirname(os.path.abspath(__file__))
PATH = os.path.join(HERE, "upstream.json")


def vkey(v):
    return [int(x) for x in re.findall(r"\d+", v)]


def newest(repo, prefix):
    out = subprocess.run(
        ["git", "ls-remote", "--tags", "--refs", "https://github.com/%s.git" % repo],
        capture_output=True, text=True, timeout=60, check=True).stdout
    best = None
    for line in out.splitlines():
        tag = line.split("refs/tags/")[-1]
        if prefix:
            if not tag.startswith(prefix):
                continue
            tag = tag[len(prefix):]
        m = re.match(r"^(\d+(?:\.\d+){1,2})(?:\.[0-9a-f]{7})?$", tag)
        if not m:
            continue
        v = m.group(1)
        if best is None or vkey(v) > vkey(best):
            best = v
    return best


def main():
    data = json.load(open(PATH))
    stale = False
    for name, e in data.items():
        if name.startswith("_"):
            continue
        try:
            latest = newest(e["repo"], e["tag_prefix"])
        except Exception as ex:
            print("%-11s could not check (%s)" % (name, ex.__class__.__name__))
            continue
        if latest is None:
            print("%-11s no release tags found" % name)
        elif vkey(latest) > vkey(e["verified"]):
            stale = True
            print("%-11s NEWER: %s (verified against %s)  https://github.com/%s/releases" % (
                name, latest, e["verified"], e["repo"]))
            if "--accept" in sys.argv:
                e["verified"] = latest
        else:
            print("%-11s up to date (%s)" % (name, e["verified"]))
    if "--accept" in sys.argv:
        json.dump(data, open(PATH, "w"), indent=2)
        open(PATH, "a").write("\n")
        print("recorded.")
    elif stale:
        print("\nSomething moved upstream: run tools/apptest.sh against the board, read the\n"
              "release notes for protocol changes, then re-run with --accept.")
    return 1 if stale and "--accept" not in sys.argv else 0


if __name__ == "__main__":
    sys.exit(main())
