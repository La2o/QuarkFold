"""Build and verify unsigned desktop candidates. Run from the repository root."""
import hashlib
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import zipfile

NOTICE = "THIRD-PARTY-NOTICES.txt"
PREVIOUS_NOTICE = "acef8509b7673dbc960b3476c17c263c2465715a303622bc6590ba5012733139"
TERMS = ("LICENSE.md", "AUTHORS.md", "COMMERCIAL.md", "CLA.md", "CAB-NOTICES.txt", "RELINK.md")
VERSION = tomllib.loads(Path("Cargo.toml").read_text("utf8"))["workspace"]["package"]["version"]
OUT = Path("candidate")


def check(ok, message):
    if not ok:
        raise ValueError(message)


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def dependencies(lock):
    packages = tomllib.loads(lock.read_text("utf8"))["package"]
    return {(p["name"], p["version"], p["source"], p.get("checksum"))
            for p in packages if "source" in p}


def prepare():
    check(re.fullmatch(r"(?:0|[1-9]\d*)(?:\.(?:0|[1-9]\d*)){2}", VERSION, re.ASCII),
          "Expected a stable numeric version")
    expected = "v" + VERSION
    if os.environ.get("EXPECTED_TAG"):
        check(os.environ["EXPECTED_TAG"] == expected, f"Expected {expected}")
    if os.environ.get("GITHUB_REF_TYPE") == "tag":
        check(os.environ["GITHUB_REF"] == f"refs/tags/{expected}", f"Expected {expected}")
    previous = Path("previous")
    later = Path("CAB-NOTICES.txt").read_text("utf8")
    for filename in ("Cargo.lock", "zarr/Cargo.lock", "android/native/Cargo.lock"):
        lock = Path(filename)
        expected_deps = dependencies(previous / lock)
        if filename == "Cargo.lock":
            # Only the optional v7 research example uses BLAKE3.
            # The release workflow also checks the actual shipped dependency tree.
            expected_deps.add(("blake3", "1.8.9", "registry+https://github.com/rust-lang/crates.io-index",
                               "68fe79e887dd9b3d00ffb29973ff39df3d99b81e6fefbde49636989bd56264d6"))
        # CAB-NOTICES.txt ships beside the pinned notices and holds the terms of later libraries.
        added = {f"{name}-{version}" for name, version, *_ in dependencies(lock) - expected_deps}
        missing = sorted(name for name in added if f"----- {name}/" not in later)
        check(not missing, f"Add notices for {', '.join(missing)} in {filename}")
        packages = tomllib.loads(lock.read_text("utf8"))["package"]
        check([p["version"] for p in packages if p["name"] == "quarkfold-engine"] == [VERSION],
              f"Engine version mismatch in {filename}")
    runtime = Path("packaging/linux/RUNTIME-LICENSE.txt")
    check(sha(runtime) == sha(previous / runtime), "Review updated runtime license")
    notices = Path(NOTICE)
    check(sha(notices) == PREVIOUS_NOTICE, "Unexpected v0.9.0 notice digest")
    header = f"QuarkFold {VERSION} |".encode()
    notices.write_bytes(notices.read_bytes().replace(b"QuarkFold 0.9.0 |", header, 1))
    print(f"Checked {expected} and dependency inventories")


def windows_assets():
    installer = Path(f"artifacts/QuarkFold-{VERSION}-Windows-x64-Setup.exe")
    shutil.copyfile(installer, OUT / "QuarkFold-Windows-x64-Setup.exe")
    package = Path("artifacts/explorer/QuarkFold-Explorer-x64.msix")
    # Hosted Windows builds run on Server, where the Windows 11 menu
    # does not register. Verify the actual installer payload there too.
    seven_zip = shutil.which("7z") or r"C:\Program Files\7-Zip\7z.exe"
    embedded = subprocess.check_output([
        seven_zip, "x", "-so", str(installer), "-r", f"Explorer-{sha(package).upper()}.msix"
    ])
    check(embedded == package.read_bytes(), "Missing or mismatched Explorer MSIX in Setup")
    with zipfile.ZipFile(package) as z:
        check(z.testzip() is None, "Damaged MSIX")
        check(f'Version="{VERSION}.0"'.encode() in z.read("AppxManifest.xml"), "MSIX version")
        check(z.read("quarkfold-desktop.exe") == Path("target/release/quarkfold-desktop.exe").read_bytes(),
              "MSIX desktop mismatch")
    shutil.copyfile(package, OUT / package.name)


def package():
    windows = sys.platform == "win32"
    suffix = ".exe" if windows else ""
    binaries = [name + suffix for name in ("quarkfold", "quarkfold-desktop")]
    stage = Path("QuarkFold")
    stage.mkdir()
    OUT.mkdir()
    for name in binaries:
        shutil.copy2(Path("target/release") / name, stage / name)
    for name in (*TERMS, NOTICE):
        shutil.copy2(name, stage / name)
    with tempfile.TemporaryDirectory() as temp:
        extracted = Path(temp)
        if windows:
            windows_assets()
            archive = shutil.make_archive(str(OUT / "QuarkFold-Windows-x64"), "zip", stage)
            with zipfile.ZipFile(archive) as z:
                z.extractall(extracted)
        else:
            platform = {"darwin": "macOS-arm64", "linux": "Linux-x64"}[sys.platform]
            archive = OUT / f"QuarkFold-{platform}.tar.gz"
            with tarfile.open(archive, "w:gz") as tar:
                tar.add(stage)
            with tarfile.open(archive) as tar:
                tar.extractall(extracted, filter="data")
            extracted /= stage.name
        check({p.name: sha(p) for p in extracted.iterdir()} == {p.name: sha(p) for p in stage.iterdir()},
              "Portable package changed in transit")
        cli = extracted / binaries[0]
        version = subprocess.check_output([cli, "--version"], text=True).strip()
        check(version == f"quarkfold {VERSION}", "Packaged CLI version mismatch")
        subprocess.run([sys.executable, "-B", "scripts/qfold_compat.py", "--cli", cli], check=True)


def manifest():
    names = {NOTICE, "QuarkFold-Windows-x64-Setup.exe", "QuarkFold-Windows-x64.zip",
             "QuarkFold-Explorer-x64.msix", "QuarkFold-Linux-x64.tar.gz",
             "QuarkFold-x86_64.AppImage", "QuarkFold-macOS-arm64.tar.gz"}
    check({p.name for p in OUT.iterdir()} == names, "Unexpected candidate assets")
    check(all((OUT / n).stat().st_size > 0 for n in names), "Empty candidate asset")
    with zipfile.ZipFile(OUT / "QuarkFold-Windows-x64.zip") as z:
        check(z.read(NOTICE) == (OUT / NOTICE).read_bytes(), "Windows notices differ")
    for archive in OUT.glob("*.tar.gz"):
        with tarfile.open(archive) as tar:
            check(tar.extractfile(f"QuarkFold/{NOTICE}").read() == (OUT / NOTICE).read_bytes(),
                  f"Notices differ in {archive.name}")
    lines = [f"{sha(OUT / n)}  {n}\n" for n in sorted(names)]
    (OUT / "SHA256SUMS.txt").write_text("".join(lines), encoding="ascii", newline="\n")
    summary = f"Unsigned desktop checks for v{VERSION} at {os.environ['GITHUB_SHA']}"
    print(summary)
    with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf8") as out:
        print(f"## {summary}\n\nNo release published. Local signing and maintainer review required.\n", file=out)
        print("```text\n" + "".join(lines) + "```", file=out)


if __name__ == "__main__":
    {"prepare": prepare, "package": package, "manifest": manifest}[sys.argv[1]]()
