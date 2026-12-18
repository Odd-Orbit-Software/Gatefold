# Gatefold repository instructions

- Use short, descriptive commit subjects. Put detailed change descriptions and
  relevant verification in `changelog.md` once code exists.
- Keep agreed plans in `docs/planning`. Document implemented features in
  `docs/design`, and put operator instructions in `docs/usage`.
- The target is a Raspberry Pi Zero 2 W (512 MB RAM, 4 × Cortex-A53). Keep
  memory and CPU budgets in mind: never decode a full-size photo at full
  resolution when a scaled decode will do, and never hold more than one
  full-size image in memory at a time.
- Keep secrets (tokens, passwords, client IDs) masked and out of logs,
  screenshots, fixtures and source assets. Review data and accounts must be
  synthetic.
- Keep desktop validation (simulator, mocked services) separate from Pi,
  real-account and physical-panel validation when reporting results.
