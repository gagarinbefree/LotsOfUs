"""Synchronous example binding for the LotsOfUs v1 pipe protocol."""

import json
import subprocess
from pathlib import Path
from typing import Any


class ClientError(Exception):
    """Expose the API error number and its fixed public classification."""

    def __init__(self, code: int, message: str) -> None:
        """Store code and initialize the exception with the public message."""
        super().__init__(message)
        self.code = code


class Client:
    """Own a single local session. Use one instance per account and calling thread."""

    def __init__(self, executable: Path) -> None:
        """Start the trusted executable with private pipes or raise an OS error."""
        self._process = subprocess.Popen(
            [str(executable.resolve(strict=True))],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            text=True, encoding="utf-8",
        )
        self._id = 0

    def __enter__(self) -> "Client":
        """Return this session when entering its context manager."""
        return self

    def __exit__(self, exc_type, exc, traceback) -> None:
        """Close the child on exit and propagate any exc with its exc_type and traceback."""
        self.close()

    def call(self, method: str, **params: Any) -> Any:
        """Send method with named params. Return its result or raise ClientError or OSError."""
        self._id += 1
        request = dict(jsonrpc="2.0", id=self._id, method=method, params=params)
        source, target = self._process.stdout, self._process.stdin
        if source is None or target is None or target.closed:
            raise OSError("Session closed")
        target.write(json.dumps(request, ensure_ascii=False, allow_nan=False) + "\n")
        target.flush()
        try:
            reply = json.loads(source.readline())
        except ValueError:
            raise OSError("Missing or invalid response") from None
        if reply.get("id") != self._id or reply.get("jsonrpc") != "2.0":
            raise OSError("Unexpected API response")
        if "error" in reply:
            error = reply["error"]
            raise ClientError(error["code"], error["message"])
        return reply["result"]

    def close(self) -> None:
        """Close the pipes and wait for device disposal, terminating a stalled child."""
        try:
            self._process.communicate(timeout=5)
        except subprocess.TimeoutExpired:
            self._process.kill()
            self._process.communicate()
