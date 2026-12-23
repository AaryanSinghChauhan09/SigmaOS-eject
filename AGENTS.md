# AGENTS.md — SigmaOS-eject

## Build & Test

```sh
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

## Rules

- No unsafe code (`#![forbid(unsafe_code)]`).
- No hardcoded secrets — env vars or secret manager only.
- GPL-3.0-or-later. SigmaOS identity only.
- Single `main` branch; tests follow AAA pattern.
- Component manifest: `COMPONENT.toml`. Interconnect: `tools-sigmaos.sh`.
- NO DEMO & NO STUB — real working code only.

## Component notes

- eject(1)-compatible removable-media tool: resolves targets from CLI
  args, mountpoints (`/proc/mounts`), or the default `/dev/cdrom` →
  `/dev/srN` scan; unmounts busy media first, then issues the Linux
  `CDROMEJECT` ioctl on the block device.
- `-r` restricts to CD-ROM devices, `-f` forces past errors, `-n` is
  a dry run that reports the resolved device without ejecting.

## Repository Skill

- Read `.agents/skills/sigmaos-eject-maintenance/SKILL.md` before changing code, tests, manifests, or documentation.
- Also load `~/.agents/skills/sigmaos-universal-component-maintenance/SKILL.md` (universal rules for all SigmaOS repos).
- Also load `~/.agents/skills/sigmaos-engineering-principles-extended/SKILL.md` (domain-specific rules).
- Also load `.agents/skills/sigmaos-debian-mint-parity/SKILL.md`, `.agents/skills/sigmaos-testing-and-verification/SKILL.md`, and `.agents/skills/sigmaos-docs-wiki-and-security/SKILL.md`.
