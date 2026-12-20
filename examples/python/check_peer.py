"""Check both directions between a disposable Android emulator and the host API."""

import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import monotonic, sleep

from lotsofus import Client


def android(adb: str, emulator: str, *args: str) -> str:
    """Run shell args via adb on the disposable emulator and return private output in memory only."""
    return subprocess.run([adb, "-s", emulator, "shell", *args], check=True, stdout=subprocess.PIPE,
                          stderr=subprocess.DEVNULL, timeout=12, text=True, errors="replace").stdout


def respond(peer: Client, runner: subprocess.Popen, emulator: str, adb: str | None) -> None:
    """Reply through peer during runner. With adb verify notifications on emulator or raise a fixed error."""
    deadline = monotonic() + 600
    while runner.poll() is None and monotonic() < deadline:
        threads = peer.call("conversations.list")
        if threads:
            account = threads[0]["accountId"]
            message = peer.call("messages.list", accountId=account)[0]
            card = message["text"]
            if message["outgoing"] or peer.call("contacts.verifyCard", card=card)["accountId"] != account:
                raise RuntimeError("Unexpected test sender")
            package = "org.lotsofus.lotsofus"
            if adb:
                if "isForeground=true" not in android(adb, emulator, "dumpsys", "activity", "services", package):
                    raise RuntimeError("Foreground service unavailable")
                android(adb, emulator, "input", "keyevent", "KEYCODE_HOME")
                sleep(2)
                if any(package in line and "mResumedActivity" in line for line in
                       android(adb, emulator, "dumpsys", "activity", "activities").splitlines()):
                    raise RuntimeError("Activity did not background")
            peer.call("messages.send", card=card, text="received")
            if adb:
                try:
                    for _ in range(24):
                        notices = android(adb, emulator, "dumpsys", "notification").splitlines()
                        if any("NotificationRecord(" in line and package in line and "id=42 " in line
                               for line in notices):
                            print("Background activity notification verified")
                            break
                        sleep(0.5)
                    else:
                        raise RuntimeError("No generic incoming notification")
                finally:
                    android(adb, emulator, "am", "start", "-n", package + "/.MainActivity")
            return
        sleep(0.25)
    raise RuntimeError("No authenticated emulator message")


def check(executable: Path, emulator: str, adb: str | None = None) -> None:
    """Test executable on emulator. Optional adb enables the background test. Raise on failure."""
    if not re.fullmatch(r"emulator-[0-9]+", emulator):
        raise ValueError("Use a disposable Android emulator")
    client = Path(__file__).resolve().parents[2] / "client"
    with TemporaryDirectory() as root, Client(executable) as peer:
        peer.call("account.register", nickname="Host")
        peer.call("account.confirmRecoveryPhrase")
        peer.call("archive.open", root=str(Path(root).resolve()))
        endpoint = peer.call("network.start")["addresses"][0]
        # Android Emulator's built-in alias for the host loopback interface.
        address = endpoint.replace("/ip4/127.0.0.1/", "/ip4/10.0.2.2/")
        card = peer.call("account.getContactCard")["card"]
        command = [
            "flutter.bat" if os.name == "nt" else "flutter",
            "test", "--no-pub", "-d", emulator, "--reporter", "expanded",
            f"--dart-define=TEST_ENDPOINT={address}", f"--dart-define=TEST_CARD={card}",
            f"--dart-define=TEST_BACKGROUND={'true' if adb else 'false'}",
            "integration_test/peer_test.dart",
        ]
        # Only disposable public values cross the command line.
        if adb and subprocess.run([adb, "-s", emulator, "shell", "pm", "path", "org.lotsofus.lotsofus"],
                                  stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=8).returncode == 0:
            raise RuntimeError("Use a disposable emulator with no existing app")
        with subprocess.Popen(command, cwd=client) as runner:
            try:
                if adb:
                    package = "org.lotsofus.lotsofus"
                    deadline = monotonic() + 600
                    while runner.poll() is None and monotonic() < deadline:
                        if subprocess.run([adb, "-s", emulator, "shell", "pidof", package],
                                          stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                                          timeout=8).returncode == 0:
                            android(adb, emulator, "pm", "grant", package, "android.permission.POST_NOTIFICATIONS")
                            break
                        sleep(0.5)
                respond(peer, runner, emulator, adb)
                if runner.wait(timeout=120):
                    raise RuntimeError("Emulator did not confirm receipt")
            finally:
                if runner.poll() is None:
                    runner.terminate()
    print("Host and emulator verified both directions")


if __name__ == "__main__":
    check(Path(sys.argv[1]), sys.argv[2], sys.argv[3] if len(sys.argv) > 3 else None)
