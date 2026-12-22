"""Exercise the local LotsOfUs SDK with disposable sessions and no real credentials."""

import sys
from pathlib import Path

from lotsofus import Client, ClientError


def check(executable: Path) -> None:
    """Check registration and recovery with executable, raising a fixed error on failure."""
    with Client(executable) as first:
        if first.call("core.getVersion")["apiVersion"] != "1.10.0":
            raise RuntimeError("Unexpected API version")
        account = first.call("account.register", nickname="Robin")
        words = first.call("account.getRecoveryPhrase")["words"]
        first.call("account.confirmRecoveryPhrase")
        try:
            first.call("account.getRecoveryPhrase")
        except ClientError as error:
            if error.code != -32005:
                raise
        else:
            raise RuntimeError("Backup was not discarded")
    with Client(executable) as second:
        recovered = second.call("account.restore", words=words)
        if account["accountId"] != recovered["accountId"]:
            raise RuntimeError("Account changed")
        if account["journalId"] == recovered["journalId"]:
            raise RuntimeError("Journal reused")
        second.call("account.logout")
    print("Account restored with a fresh journal")


if __name__ == "__main__":
    check(Path(sys.argv[1]))
