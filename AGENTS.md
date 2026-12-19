# Gatefold repository instructions

- Write short commit subjects that describe the change. When code exists,
  write the full change description and its checks in `changelog.md`.
- A merge to `main` makes a release. A branch that changes code must set a
  new version in `Cargo.toml` and `Cargo.lock`. It must also add a
  `## X.Y.Z` section to `changelog.md`. Increase the patch number for a fix
  and the minor number for a feature. Increase the major number for a
  breaking change to the API or the settings. Read
  `docs/design/releases.md`.
- Keep agreed plans in `docs/planning`. Document implemented features in
  `docs/design`. Put operator instructions in `docs/usage`.
- Write all documentation in Simplified Technical English (ASD-STE100).
  Use the `asd-ste100` skill and its linter before you commit a change to
  the documentation.
- The target is a Raspberry Pi Zero 2 W (512 MB RAM, 4 × Cortex-A53). Keep
  memory and CPU limits in mind:
  - Do not decode a full-size photo at full resolution when a scaled decode
    is sufficient.
  - Do not keep more than one full-size image in memory at a time.
- Keep secrets (tokens, passwords, client IDs) masked. Keep them out of logs,
  screenshots, fixtures and source assets. Review data and review accounts
  must be synthetic.
- When you report results, keep these two types of checks separate:
  - desktop checks (simulator, mock services)
  - checks on the Pi, with real accounts or the physical panel
