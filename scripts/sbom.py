# SPDX-License-Identifier: GPL-3.0-or-later
"""CycloneDX 1.5 inventory of every Rust and npm component (SEC-04). Standard library only.

usage: python scripts/sbom.py [output, default dist-release/sbom.cdx.json]
Reads the lock files through `cargo metadata --locked` and package-lock.json; Cargo may download the metadata of crates not built on this platform.
"""
import json, os, subprocess, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def rust(manifest):
    out = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--locked", "--manifest-path", manifest],
        capture_output=True, check=True,
    ).stdout
    for package in json.loads(out)["packages"]:
        yield "cargo", package["name"], package["version"], package.get("license")


def npm(lock):
    with open(lock, encoding="utf-8") as file:
        packages = json.load(file)["packages"]
    for path, info in packages.items():
        if path:
            yield "npm", path.split("node_modules/")[-1], info["version"], info.get("license")


def app_version():
    path = os.path.join(ROOT, "apps", "desktop", "src-tauri", "tauri.conf.json")
    with open(path, encoding="utf-8") as file:
        return json.load(file)["version"]


def main():
    target = sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, "dist-release", "sbom.cdx.json")
    found = {}
    sources = [
        rust(os.path.join(ROOT, "Cargo.toml")),
        rust(os.path.join(ROOT, "apps", "desktop", "src-tauri", "Cargo.toml")),
        npm(os.path.join(ROOT, "apps", "desktop", "package-lock.json")),
    ]
    for source in sources:
        for kind, name, version, licence in source:
            purl = f"pkg:{kind}/{name.replace('@', '%40')}@{version}"
            item = {"type": "library", "name": name, "version": version, "purl": purl}
            if licence:
                item["licenses"] = [{"expression": licence}]
            found[purl] = item
    document = {
        "bomFormat": "CycloneDX",
        "specVersion": "1.5",
        "version": 1,
        "metadata": {"component": {"type": "application", "name": "monthe-recovery", "version": app_version()}},
        "components": [found[key] for key in sorted(found)],
    }
    os.makedirs(os.path.dirname(os.path.abspath(target)), exist_ok=True)
    with open(target, "w", encoding="utf-8") as file:
        json.dump(document, file, indent=1)
    unlicensed = [c["name"] for c in document["components"] if "licenses" not in c]
    print(f"{len(found)} components, {len(unlicensed)} without a declared licence -> {target}")
    for name in unlicensed:
        print("  no licence:", name)


if __name__ == "__main__":
    main()
