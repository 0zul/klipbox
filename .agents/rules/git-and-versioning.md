---
description: Git branching, per-file emoji conventional commits, and SemVer rules for Klipbox.
---

# Git & Versioning Rules

- **Active Branch**: Keep all ongoing development commits on the `dev` branch unless explicitly asked to merge or switch branches.
- **One File Per Commit**: Stage and commit **each modified or newly created file in its own separate commit**. Never bundle multiple files into a single commit.
- **Commit Message Format**: Use **Conventional Commits with a leading emoji**, e.g.:
  - `✨ feat(scope): ...`
  - `🐛 fix(scope): ...`
  - `🎨 style(scope): ...`
  - `♻️ refactor(scope): ...`
  - `📦 chore: ...`
- **Accurate SemVer in `Cargo.toml`**:
  - Bump the **minor version** (`0.X.0`) whenever a new user-facing feature is added.
  - Bump the **patch version** (`0.X.Y`) whenever a bug fix or polish fix is made.
  - Commit `Cargo.toml` in its own commit alongside the feature/fix commits.
