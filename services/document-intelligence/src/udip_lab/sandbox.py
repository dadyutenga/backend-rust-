"""Parse untrusted files in a resource-limited child process.

This bounds CPU, memory, file size and open files and strips the environment. It does NOT isolate
the network or the filesystem: production needs a container or nsjail around it (docs/SECURITY.md).
"""

from __future__ import annotations

import json
import resource
import subprocess
import sys
import tempfile
from pathlib import Path

from .errors import InputRejected

WORKER = Path(__file__).with_name("worker.py")


class SandboxFailure(Exception):
    """The worker timed out, crashed or exceeded its limits."""


def _limits(memory_bytes: int, cpu_seconds: int):
    def apply() -> None:
        resource.setrlimit(resource.RLIMIT_AS, (memory_bytes, memory_bytes))
        resource.setrlimit(resource.RLIMIT_CPU, (cpu_seconds, cpu_seconds))
        resource.setrlimit(resource.RLIMIT_FSIZE, (1_000_000, 1_000_000))
        resource.setrlimit(resource.RLIMIT_NOFILE, (64, 64))
        resource.setrlimit(resource.RLIMIT_CORE, (0, 0))

    return apply


def extract_sandboxed(
    data: bytes,
    *,
    filename: str | None = None,
    timeout: float = 60.0,
    memory_bytes: int = 2 * 1024**3,
    cpu_seconds: int = 30,
) -> dict:
    with tempfile.TemporaryDirectory(prefix="udip-sandbox-") as scratch:
        source = Path(scratch) / "input.bin"
        source.write_bytes(data)
        try:
            done = subprocess.run(
                [sys.executable, "-I", str(WORKER), str(source), filename or ""],
                capture_output=True,
                timeout=timeout,
                cwd=scratch,
                env={},
                preexec_fn=_limits(memory_bytes, cpu_seconds),
            )
        except subprocess.TimeoutExpired as error:
            raise SandboxFailure(f"parsing exceeded {timeout} seconds") from error

    if done.returncode == 3:
        refusal = json.loads(done.stdout)
        raise InputRejected(refusal["error"], refusal["message"])
    if done.returncode != 0:
        raise SandboxFailure(f"worker exited with {done.returncode}: {done.stderr.decode(errors='replace')[-300:]}")
    return json.loads(done.stdout)
