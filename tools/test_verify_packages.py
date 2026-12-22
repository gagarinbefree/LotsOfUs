"""Check the downloadable package verifier using only disposable archives."""

import hashlib
import io
from pathlib import Path
import tarfile
import tempfile
import unittest
import zipfile

from verify_packages import APK, DESKTOP, LINUX, verify


class ReleaseTest(unittest.TestCase):
    """Keep package failures distinct from successful integrity checks."""

    def setUp(self):
        """Create three minimal synthetic distributions and schedule their removal."""
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        for name, entries in [(APK, ["AndroidManifest.xml",
                                      "lib/arm64-v8a/liblotsofus_bridge.so",
                                      "lib/armeabi-v7a/liblotsofus_bridge.so",
                                      "lib/x86_64/liblotsofus_bridge.so"]),
                              (DESKTOP, ["lotsofus.exe", "data/app.so",
                                         "flutter_windows.dll", "lotsofus_bridge.dll"])]:
            with zipfile.ZipFile(self.root / name, "w") as archive:
                for entry in entries:
                    archive.writestr(entry, b"example")
        with tarfile.open(self.root / LINUX, "w:gz") as archive:
            for name in ("lotsofus-api", "lotsofus-node"):
                info = tarfile.TarInfo(name)
                info.mode = 0o755
                info.size = 1
                archive.addfile(info, io.BytesIO(b"x"))
        self.manifest()

    def manifest(self):
        """Write the three current file hashes in the release workflow's order."""
        rows = [hashlib.sha256((self.root / name).read_bytes()).hexdigest() + "  " + name
                for name in (APK, DESKTOP, LINUX)]
        (self.root / "SHA256SUMS.txt").write_text("\n".join(rows) + "\n", encoding="ascii")

    def test_exact_set(self):
        """Accept all three packages and reject duplicate or extra manifest lines."""
        verify(self.root)
        path = self.root / "SHA256SUMS.txt"
        path.write_bytes(path.read_bytes() * 2)
        with self.assertRaises(ValueError):
            verify(self.root)

    def test_corruption(self):
        """Reject a changed APK before opening the archive."""
        (self.root / APK).write_bytes(b"broken")
        with self.assertRaises(ValueError):
            verify(self.root)

    def test_missing_bridge(self):
        """Reject a rehashed desktop archive without the native library."""
        with zipfile.ZipFile(self.root / DESKTOP, "w") as archive:
            archive.writestr("lotsofus.exe", b"sample")
        self.manifest()
        with self.assertRaises(ValueError):
            verify(self.root)

    def test_unexpected_linux_entries(self):
        """Reject an empty archive even when its checksum matches."""
        with tarfile.open(self.root / LINUX, "w:gz"):
            pass
        self.manifest()
        with self.assertRaises(ValueError):
            verify(self.root)


if __name__ == "__main__":
    unittest.main()
