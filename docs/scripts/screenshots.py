"""Regenerate the documentation screenshots from the real SQL Studio window.

Run from any folder, on Windows, in isolated mode:

    python -I docs/scripts/screenshots.py            # English and Spanish
    python -I docs/scripts/screenshots.py --lang es  # one language
    python -I docs/scripts/screenshots.py --skip-run # only convert existing frames

For each language the script runs

    cargo run --locked --features visual-test -- --check-ui --docs-screenshots <lang>

inside the Visual Studio developer environment, with WGPU_BACKEND=vulkan and
SQLSTUDIO_TEST_SERVER=(localdb)\\MSSQLLocalDB. The pass (src/visual.rs) writes
target/docs-frames/<lang>/<scene>.png. This script checks that every scene of
the manifest was rendered, crops the scenes listed in CROPS, drops the alpha
channel, recompresses each image losslessly and writes
docs/public/screenshots/<lang>/<scene>.png.

Requirements: Rust, the .NET SDK, Visual Studio C++ tools with the x64 LLVM
component, SQL Server Express LocalDB, Git and Pillow for this Python.
Override the detected tools with VCVARS64 and LIBCLANG_PATH.
"""

import argparse
import os
import subprocess
import sys
import time
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
FRAMES = ROOT / "target" / "docs-frames"
OUTPUT = ROOT / "docs" / "public" / "screenshots"
LOCALDB = r"(localdb)\MSSQLLocalDB"
BUDGET = 30 * 1024 * 1024

# Every picture the documentation pages reference, in both languages.
SCENES = [
    "overview", "overview-dark", "sample-query",
    "connect-sql", "connect-entra", "explorer-connections", "environment-menu",
    "production-badge", "production-confirm",
    "editor-batches", "find-bar", "replace-bar", "go-to-line", "error-go-to-line",
    "format-before", "format-after", "completion-tables", "completion-columns",
    "palette", "palette-objects", "ask-ai-prompt", "ask-ai-diff",
    "snippets-picker", "snippet-placeholders", "snippet-save",
    "explain-error-messages", "explain-error",
    "results-sets", "messages", "grid-sort-filter", "grid-summary", "json-view",
    "parameters-dialog", "parameters-result",
    "open-transaction", "transaction-dialog", "query-history",
    "object-menu", "script-as", "reports",
    "plan-estimated", "plan-actual", "plan-explain", "plan-baseline", "plan-compare",
    "analysis-markers", "problems-panel", "no-where-confirm",
    "grid-edit", "grid-pending-changes", "grid-edit-conflict",
    "chart-bar", "chart-options", "chart-line",
    "schema-compare", "schema-compare-diff", "schema-sync-script",
    "export-dialog", "export-progress", "export-done",
    "activity-monitor", "activity-blocking", "activity-kill-confirm", "activity-kill-production",
    "ai-sign-in", "ai-ask", "ai-run-block", "ai-agent-task", "ai-approval", "ai-chat-history",
    "git-panel", "git-trust",
]

# (left, top, right, bottom) in window pixels, 1240 x 790. The whole window
# would make these small subjects hard to find.
CROPS = {
    # The Messages pane and the status bar with the open transaction badge.
    "open-transaction": (0, 395, 1240, 790),
    # The Messages pane with Go to line and Explain with assistant.
    "explain-error-messages": (0, 395, 1240, 790),
}


def visual_studio():
    """vcvars64.bat and the x64 libclang folder of the newest Visual Studio."""
    vcvars = os.environ.get("VCVARS64")
    libclang = os.environ.get("LIBCLANG_PATH")
    if vcvars and libclang:
        return Path(vcvars), Path(libclang)
    vswhere = Path(os.environ.get("ProgramFiles(x86)", r"C:\Program Files (x86)"))
    vswhere = vswhere / "Microsoft Visual Studio" / "Installer" / "vswhere.exe"
    found = subprocess.run(
        [str(vswhere), "-latest", "-products", "*", "-requires",
         "Microsoft.VisualStudio.Component.VC.Tools.x86.x64", "-property", "installationPath"],
        capture_output=True, text=True, check=True,
    ).stdout.strip()
    if not found:
        sys.exit("Visual Studio with the C++ x64 tools was not found. Set VCVARS64 and LIBCLANG_PATH.")
    install = Path(found)
    return (
        Path(vcvars) if vcvars else install / "VC" / "Auxiliary" / "Build" / "vcvars64.bat",
        Path(libclang) if libclang else install / "VC" / "Tools" / "Llvm" / "x64" / "bin",
    )


def cargo(arguments):
    """Runs cargo in the Visual Studio developer environment."""
    vcvars, libclang = visual_studio()
    for path in (vcvars, libclang):
        if not path.exists():
            sys.exit(f"Missing {path}")
    env = dict(os.environ)
    env.update(
        LIBCLANG_PATH=str(libclang),
        WGPU_BACKEND="vulkan",
        SQLSTUDIO_TEST_SERVER=LOCALDB,
    )
    # cmd /s strips the outer quotes and keeps the quoted vcvars path.
    command = f'cmd /d /s /c ""{vcvars}" >nul 2>nul && cargo {arguments}"'
    subprocess.run(command, cwd=ROOT, env=env, check=True)


def render(lang, attempts=2):
    """Renders one language. The window app always exits with 0, so the pass
    leaves <lang>.error.txt on failure and every frame must be new."""
    marker = FRAMES / f"{lang}.error.txt"
    for attempt in range(1, attempts + 1):
        marker.unlink(missing_ok=True)
        started = time.time()
        print(f"Rendering {lang}...", flush=True)
        cargo(f"run --locked --features visual-test -- --check-ui --docs-screenshots {lang}")
        problem = None
        if marker.exists():
            problem = marker.read_text(encoding="utf-8")
        else:
            stale = [
                name for name in SCENES
                if not (FRAMES / lang / f"{name}.png").exists()
                or (FRAMES / lang / f"{name}.png").stat().st_mtime < started
            ]
            if stale:
                problem = f"no frame for {', '.join(stale)}"
        if problem is None:
            return
        print(f"The {lang} pass failed (attempt {attempt}): {problem}", flush=True)
    sys.exit(f"The {lang} pass failed {attempts} times.")


def convert(lang, only=None):
    total = 0
    (OUTPUT / lang).mkdir(parents=True, exist_ok=True)
    for name in SCENES:
        if only and name not in only:
            continue
        source = FRAMES / lang / f"{name}.png"
        if not source.exists():
            sys.exit(f"Missing frame {source}")
        with Image.open(source) as frame:
            image = frame.convert("RGB")
        if name in CROPS:
            image = image.crop(CROPS[name])
        # Lossless, so every color is the app's own. A 256-color palette would
        # be a third of the size but tints large surfaces and small icons.
        target = OUTPUT / lang / f"{name}.png"
        image.save(target, optimize=True)
        size = target.stat().st_size
        total += size
        print(f"{lang}/{name}.png  {image.width}x{image.height}  {size / 1024:.0f} KiB")
    return total


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--lang", choices=["en", "es"], action="append")
    parser.add_argument("--skip-run", action="store_true", help="convert the frames already in target/docs-frames")
    parser.add_argument("--only", help="comma-separated scenes to write; the others keep their current images")
    args = parser.parse_args()
    languages = args.lang or ["en", "es"]
    only = set(filter(None, (args.only or "").split(",")))
    unknown = sorted(only - set(SCENES))
    if unknown:
        sys.exit(f"Unknown scenes: {', '.join(unknown)}")
    if not args.skip_run:
        # Build first, so each pass starts the app and driver as they will stay.
        cargo("build --locked --features visual-test")
        for lang in languages:
            render(lang)
    total = sum(convert(lang, only) for lang in languages)
    existing = sum(p.stat().st_size for p in OUTPUT.rglob("*.png"))
    print(f"Written {total / 1024 / 1024:.1f} MiB. All screenshots: {existing / 1024 / 1024:.1f} MiB.")
    if existing > BUDGET:
        sys.exit("The screenshots exceed the 30 MiB budget.")


if __name__ == "__main__":
    main()
