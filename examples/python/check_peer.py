"""Check both directions between a disposable Android emulator and the host API."""

import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import monotonic, sleep

from lotsofus import Client


def respond(peer: Client, runner: subprocess.Popen) -> None:
    """Wait for a test card on peer while runner is alive. Reply once or raise a fixed error."""
    deadline = monotonic() + 600
    while runner.poll() is None and monotonic() < deadline:
        threads = peer.call("conversations.list")
        if threads:
            account = threads[0]["accountId"]
            message = peer.call("messages.list", accountId=account)[0]
            card = message["text"]
            if message["outgoing"] or peer.call("contacts.verifyCard", card=card)["accountId"] != account:
                raise RuntimeError("Unexpected test sender")
            peer.call("messages.send", card=card, text="received")
            return
        sleep(0.25)
    raise RuntimeError("No authenticated emulator message")


def check(executable: Path, emulator: str) -> None:
    """Start executable on loopback and run a test on emulator. Raise on timeout or failure."""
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
            "integration_test/peer_test.dart",
        ]
        # Only disposable public values cross the command line.
        with subprocess.Popen(command, cwd=client) as runner:
            try:
                respond(peer, runner)
                if runner.wait(timeout=120):
                    raise RuntimeError("Emulator did not confirm receipt")
            finally:
                if runner.poll() is None:
                    runner.terminate()
    print("Host and emulator verified both directions")


if __name__ == "__main__":
    check(Path(sys.argv[1]), sys.argv[2])
