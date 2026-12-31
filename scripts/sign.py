# SPDX-License-Identifier: GPL-3.0-or-later
"""Signs Windows files with the publisher's certificate, only when one is configured.

usage: python scripts/sign.py FILE...

Configured through environment variables (see docs/CODE_SIGNING.md):
  MONTHE_SIGN_THUMBPRINT    SHA-1 thumbprint of a certificate in the Windows store
                            (hardware token or cloud key provider), or
  MONTHE_SIGN_PFX_BASE64    a .pfx file in base64, with MONTHE_SIGN_PFX_PASSWORD.
Optional: MONTHE_SIGN_TIMESTAMP (RFC 3161 server), MONTHE_SIGNTOOL (path to signtool.exe).
Without a certificate nothing is signed and the build goes on.
"""
import base64, os, shutil, subprocess, sys, tempfile
from pathlib import Path


def value(name):
    return os.environ.get(name, "").strip()


def configured():
    """True when a certificate is given. A half given one stops the build."""
    thumbprint, pfx = value("MONTHE_SIGN_THUMBPRINT"), value("MONTHE_SIGN_PFX_BASE64")
    if thumbprint and pfx:
        sys.exit("Set MONTHE_SIGN_THUMBPRINT or MONTHE_SIGN_PFX_BASE64, not both")
    if value("MONTHE_SIGN_PFX_PASSWORD") and not pfx:
        sys.exit("MONTHE_SIGN_PFX_PASSWORD is set but MONTHE_SIGN_PFX_BASE64 is empty")
    return bool(thumbprint or pfx)


def signtool():
    found = value("MONTHE_SIGNTOOL") or shutil.which("signtool")
    if not found:
        kits = Path(os.environ.get("ProgramFiles(x86)", "")) / "Windows Kits" / "10" / "bin"
        versions = sorted(kits.glob("10.*/x64/signtool.exe"), key=lambda p: [int(n) for n in p.parts[-3].split(".")])
        found = str(versions[-1]) if versions else None
    if not found:
        sys.exit("signtool.exe not found: install the Windows SDK or set MONTHE_SIGNTOOL")
    return found


def run(arguments, what):
    # The command line can carry the password: never print it.
    if subprocess.run(arguments).returncode != 0:
        sys.exit(f"signtool could not {what}")


def sign(files):
    if not configured():
        return False
    tool = signtool()
    stamp = value("MONTHE_SIGN_TIMESTAMP") or "http://timestamp.digicert.com"
    with tempfile.TemporaryDirectory() as folder:
        if value("MONTHE_SIGN_THUMBPRINT"):
            identity = ["/sha1", value("MONTHE_SIGN_THUMBPRINT").replace(" ", "")]
        else:
            pfx = Path(folder) / "certificate.pfx"
            pfx.write_bytes(base64.b64decode(value("MONTHE_SIGN_PFX_BASE64"), validate=True))
            identity = ["/f", str(pfx), "/p", os.environ.get("MONTHE_SIGN_PFX_PASSWORD", "")]
        for file in files:
            run([tool, "sign", "/fd", "sha256", "/tr", stamp, "/td", "sha256", "/d", "Monthe Recovery",
                 "/du", "https://monthenetwork.com", *identity, str(file)], f"sign {file}")
            # A signature that Windows does not trust must not pass for a release.
            run([tool, "verify", "/pa", str(file)], f"verify {file}")
    return True


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    if not sign(sys.argv[1:]):
        print("No certificate configured: files left unsigned.")
