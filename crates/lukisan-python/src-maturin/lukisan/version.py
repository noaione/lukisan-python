"""Version reporting for the bundled encoders."""

from __future__ import annotations

from dataclasses import dataclass

from lukisan._lukisan import jpegli_version as _jpegli_version

__all__ = ["JpegliVersion", "jpegli_version"]


@dataclass(frozen=True, slots=True)
class JpegliVersion:
    """Version information for the bundled jpegli encoder."""

    version: str
    """Base jpegli version, as major.minor.patch."""
    libjpeg_version: int
    """libjpeg ABI version the encoder headers were generated for."""
    git_sha: str | None
    """Commit SHA of the vendored jpegli-redux checkout, when available."""


def jpegli_version() -> JpegliVersion:
    """Returns the version of the JPEG encoder bundled in this build."""
    version, libjpeg_version, git_sha = _jpegli_version()
    return JpegliVersion(
        version=version,
        libjpeg_version=libjpeg_version,
        git_sha=git_sha,
    )
