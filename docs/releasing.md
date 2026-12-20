# Releasing

Three workflows live in .github/workflows:

- ci.yml runs on every push and pull request: the reusable rust tests, the
  Python linters (ruff and pyrefly) and the pytest suite on Linux, macOS and
  Windows.
- rust-tests.yml is the reusable cargo fmt, clippy and test matrix.
- release.yml builds the wheels, publishes them and creates the GitHub release.

## Required configuration

The release workflow publishes to a private index, so the repository needs:

| Kind | Name | Purpose |
| --- | --- | --- |
| Variable | PYPI_REPOSITORY_URL | Upload endpoint (the legacy API); defaults to https://pypi.serik.at/legacy |
| Variable | PYPI_INDEX_URL | Install index used in the release notes; defaults to https://pypi.serik.at/simple/ |
| Secret | PYPI_PASSWORD | Upload token for the fixed __token__ user |
| Environment | pypi | Holds the secret and can carry protection rules |

Nothing else is required: the GitHub release uses the automatically provided
GITHUB_TOKEN with contents: write.

## Cutting a release

1. Bump the version in the workspace Cargo.toml (both crates/lukisan and
   crates/lukisan-python read it from version.workspace = true) and add a
   matching section to CHANGELOG.md.
2. Commit and tag: git tag v0.0.1 && git push origin v0.0.1.
3. The release workflow builds four platform wheels (manylinux, musllinux,
   macOS arm64, Windows x64) for three interpreters each:
   cp312-abi3, cp314-cp314t and cp315-abi3.abi3t.
4. Every wheel is installed into a clean environment and the pytest suite runs
   against it before anything is published.
5. The wheels are uploaded to the private index, then attached to a GitHub
   release whose body is generated from CHANGELOG.md by
   scripts/create_changelog.py.

The tag must match the crate version and a CHANGELOG.md section for it, or the
preflight job stops the run.

## Testing the release body locally

    VERSION=refs/tags/v0.0.1 python scripts/create_changelog.py --dry-run

Pass --version 0.0.1 instead of VERSION to test a version without a tag.

## Manual runs

A manual run (workflow_dispatch) defaults to a dry run: every wheel is built
and installed into a clean environment for the pytest suite, and the wheels are
left as workflow artifacts. Nothing is published.

Untick dry_run to behave like a tag push, but only when the workflow runs on a
v* tag; a branch run never publishes. Tag pushes have no dry run and always
publish the wheels and create the GitHub release.
