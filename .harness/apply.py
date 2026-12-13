"""Render the two tracked agent and automation entry points."""
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[1]
SOURCES = ROOT / ".harness/src"
OUTPUTS = {"guide": "AGENTS.md", "ci": ".github/workflows/verify.yml"}


def apply(check):
    stale = []
    for source, target in OUTPUTS.items():
        content = (SOURCES / source).read_text(encoding="utf-8")
        path = ROOT / target
        if path.is_file() and path.read_text(encoding="utf-8") == content:
            continue
        stale.append(target)
        if not check:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(content, encoding="utf-8", newline="\n")
    if stale and check:
        raise SystemExit("Run python .harness/apply.py apply for " + ", ".join(stale))


if __name__ == "__main__":
    if sys.argv[1:] not in (["apply"], ["check"]):
        raise SystemExit("Use apply or check")
    apply(sys.argv[1] == "check")
