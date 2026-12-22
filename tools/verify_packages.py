"""Validate LotsOfUs release packages without executing or extracting any file."""

import argparse
import hashlib
from pathlib import Path
import tarfile
import zipfile

APK = "LotsOfUs-Android.apk"
DESKTOP = "LotsOfUs-Windows-x64.zip"
LINUX = "LotsOfUs-Linux-x64.tar.gz"


def check_zip(path: Path, required: set[str]) -> None:
    """Read the ZIP at path and reject missing or empty required files and CRC failures."""
    with zipfile.ZipFile(path) as archive:
        names = archive.namelist()
        if len(set(names)) != len(names) or not required.issubset(names):
            raise ValueError("Missing or repeated ZIP entry")
        if any(archive.getinfo(name).file_size == 0 for name in required) or archive.testzip():
            raise ValueError("Empty or damaged package component")


def verify(root: Path) -> None:
    """Check all packages in root against SHA256SUMS and reject incomplete distributions."""
    expected = []
    for name in (APK, DESKTOP, LINUX):
        with (root / name).open("rb") as stream:
            digest = hashlib.file_digest(stream, "sha256").hexdigest()
        expected.append(f"{digest}  {name}")
    if (root / "SHA256SUMS.txt").read_text(encoding="ascii").splitlines() != expected:
        raise ValueError("Unexpected release checksums")
    check_zip(root / APK, {"AndroidManifest.xml"} | {
        f"lib/{abi}/liblotsofus_bridge.so" for abi in ("arm64-v8a", "armeabi-v7a", "x86_64")
    })
    check_zip(root / DESKTOP, {"data/app.so", "lotsofus.exe", "lotsofus_bridge.dll",
                               "flutter_windows.dll"})
    with tarfile.open(root / LINUX, "r:gz") as archive:
        if sorted(archive.getnames()) != ["lotsofus-api", "lotsofus-node"]:
            raise ValueError("Unexpected Linux distribution")
        if any(not entry.isfile() or not entry.mode & 0o111 or not entry.size for entry in archive):
            raise ValueError("Expected two nonempty Linux executables")


def main() -> None:
    """Parse the package directory and exit unsuccessfully on any integrity or format error."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    try:
        verify(parser.parse_args().directory)
    except (OSError, EOFError, ValueError, zipfile.BadZipFile, tarfile.TarError):
        parser.exit(1, "Release verification failed. Check the original downloads.\n")
    print("Release checksums and package contents verified.")


if __name__ == "__main__":
    main()
