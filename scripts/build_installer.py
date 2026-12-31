# SPDX-License-Identifier: GPL-3.0-or-later
"""Builds the Windows installer from one build of the application and its helpers.

usage: python scripts/build_installer.py [--skip-build] [--version X.Y.Z]
"""
import argparse, json, os, shutil, subprocess, sys, tempfile
from pathlib import Path

import sign

root = Path(__file__).resolve().parent.parent
desktop = root / "apps" / "desktop"
parser = argparse.ArgumentParser()
parser.add_argument("--skip-build", action="store_true")
parser.add_argument("--version")
parser.add_argument("--capture", metavar="FOLDER", help="no-elevation build for wizard screenshots")
args = parser.parse_args()
version = args.version or json.loads((desktop / "src-tauri" / "tauri.conf.json").read_text("utf-8"))["version"]

iscc = shutil.which("iscc") or next(
    (str(p) for base in ("ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA")
     for p in [Path(os.environ.get(base, "")) / ("Programs" if base == "LOCALAPPDATA" else "") / "Inno Setup 6" / "ISCC.exe"]
     if p.is_file()),
    None,
)
if not iscc:
    sys.exit("Inno Setup 6 (ISCC.exe) not found")

if not args.skip_build:
    # Run from the repository so that .cargo/config.toml (static C runtime) applies.
    subprocess.run(["cargo", "build", "--release", "--locked", "-p", "cli"], cwd=root, check=True)
    subprocess.run([shutil.which("npm"), "run", "tauri", "build", "--", "--no-bundle"], cwd=desktop, check=True)

# Signed only when the publisher's certificate is configured (docs/CODE_SIGNING.md).
signing = []
if not args.capture and sign.configured():
    release = desktop / "src-tauri" / "target" / "release"
    sign.sign([release / f"{name}.exe" for name in
               ("monthe-recovery", "monthe-reader", "monthe-formatter", "monthe-preview")]
              + [root / "target" / "release" / "monthe.exe"])
    # Inno Setup signs the installer and uninstaller through the same script; $q is its quote.
    signing = ["/DSign", f"/Smonthesign=$q{sys.executable}$q $q{root / 'scripts' / 'sign.py'}$q $f"]
else:
    print("Unsigned build: no certificate configured.")

with tempfile.TemporaryDirectory() as images:
    subprocess.run([sys.executable, str(root / "scripts" / "installer_images.py"), images], check=True)
    subprocess.run(
        [iscc, "/Qp", f"/DAppVersion={version}", f"/DImages={images}", *signing,
         *(["/DCapture", f"/O{args.capture}"] if args.capture else []),
         str(root / "installer" / "windows" / "monthe.iss")],
        check=True,
    )
print(Path(args.capture or root / "dist-release") / f"Monthe-Recovery-{version}-windows-x64-setup.exe")
