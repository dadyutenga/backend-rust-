"""Validate untrusted input by content, not by file name or declared type."""

from __future__ import annotations

from dataclasses import dataclass

from .errors import InputRejected


@dataclass(frozen=True)
class Limits:
    max_bytes: int = 25 * 1024 * 1024
    max_pages: int = 50
    max_page_points: float = 14_400.0  # 200 inches on a side
    max_render_pixels: int = 40_000_000


DEFAULT_LIMITS = Limits()


def sniff(data: bytes) -> str:
    """Return "pdf", "png" or "jpeg" from the leading bytes, or reject the input."""
    if b"%PDF-" in data[:1024]:
        return "pdf"
    if data.startswith(b"\x89PNG\r\n\x1a\n"):
        return "png"
    if data.startswith(b"\xff\xd8\xff"):
        return "jpeg"
    raise InputRejected("unsupported_type", "The file is not a PDF, PNG or JPEG.")


def check_size(data: bytes, limits: Limits) -> None:
    if not data:
        raise InputRejected("corrupt", "The file is empty.")
    if len(data) > limits.max_bytes:
        raise InputRejected("too_large", f"The file is larger than {limits.max_bytes} bytes.")
