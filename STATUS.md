# SigmaOS-debian-app-runner — Status, Connections & AI Agent Development Rules

> **Last Inspected:** 2026-12-08 | **Component ID:** `sigmaos-debian-app-runner` | **License:** `GPL-3.0-or-later`

## 1. Current Working Status

- **Description:** Manages debootstrap Debian chroots on SigmaOS, enabling native execution of Debian applications. Handles chroot creation, app installation, and sandboxed launch.
- **Working State:** **Implemented & Tested**
- **Component Metadata:** Name `SigmaOS-debian-app-runner` · Version `0.1.0` · Kind `component` · Category `unclassified`
- **Declared Maturity:** `Production` | **Active Registry (`COMPONENTS-ACTIVE.toml`):** No
- **Test Evidence:** Unit tested (AAA pattern)
- **Next Milestone:** ISO integration
- **Primary Language & Build:** `Rust` (`Cargo.toml`)
- **Codebase Footprint:** 3 source file(s), 887 non-empty LOC, 0 dedicated test file(s), Unit/Inline Tests: Yes
- **Rust Safety Guard:** Yes (`#![forbid(unsafe_code)]` present)
- **Cargo Crates:** `serde`, `serde_json`, `thiserror`
- **CI Workflows:** `ci.yml`
- **Git State:** Branch `main` · Remote `https://github.com/AaryanSinghChauhan09/SigmaOS-debian-app-runner.git` · Last Commit: `3093e7a (2026-12-08) fix: depends_on uses component name SigmaOS-debian-compat (fleet convention)` · Dirty Paths: 2

## 2. Connection Status (SigmaOS Fleet Interconnectivity)

- **Provides:** `debian-chroot-runner`, `debian-native-exec`
- **Consolidation / Suite Status:** Standalone (not part of a consolidated suite in `CONSOLIDATION.toml`)
- **Fleet Control Plane (`SigmaOS`):** `tools-sigmaos.sh` Present · `AGENTS.md` Present · `COMPONENTS.toml` Not Registered
- **GitHub Wiki Staging (`wiki/`):** Present & Clean
- **Reverse Dependents (0):** None
- **Declared Dependencies (1, 0 unresolved):**
- `SigmaOS-debian-compat` -> Resolved to sibling `SigmaOS-debian-compat` (Maturity: `Production`, LOC: 787)

## 3. AI Agent Rules for Future Development

### 3.1 Core SigmaOS Engineering Rules (Mandatory)

- **No Demo & No Stub:** Every scaffold or placeholder must be upgraded to real, tested, production-ready code. Never leave `todo!()`, `unimplemented!()`, or dummy outputs.
- **SigmaOS Identity Only:** Shipped code, comments, UI strings, and docs must carry SigmaOS identity only — never reference upstream/external project names in shipped code or UI.
- **Verification Gate:** Before marking any change done:
  - Enforce `#![forbid(unsafe_code)]` in crate root (`src/lib.rs` / `src/main.rs`).
  - Run `cargo fmt --all -- --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo build`, and `cargo test`.
- **Testing Standard (AAA + FIRST):** Write Fast, Isolated, Repeatable, Self-Validating, Timely tests using Arrange-Act-Assert, including deterministic failure-path tests.
- **Security & Git Hygiene:** Single `main` branch (feature branches only for tested work, merged after tests pass). Never commit secrets/keys/tokens; use env vars or SigmaOS secret manager. Maintain `GPL-3.0-or-later` licensing and SOLID/DRY/KISS/YAGNI principles.
- **Registry Sync:** Keep `COMPONENT.toml` truthful and run `make verify` in `SigmaOS` when changing `[contract]` `provides` or `depends_on`.

### 3.2 Domain-Specific Rules (Security, Auth, Access Control, Secrets & Audit)

Architectural and reliability patterns inspired by mature open-source components in this domain:

- **Comparable Open-Source Inspirations:** Linux-PAM & Polkit (pluggable auth & policy evaluation); HashiCorp Vault & age (secret leasing & modern encryption); AppArmor, bubblewrap & ClamAV (sandboxing & threat scanning).

- Fail closed on every policy, permission, signature, or credential check — never silently fall back to permissive mode.
- Never hardcode secrets, tokens, or keys; read from environment variables or the SigmaOS secret manager and zeroize after use.
- Use constant-time comparison for tokens/HMACs and append-only structured logging for security audit events.
- Write explicit negative/adversarial tests (privilege escalation, path traversal, expired/tampered tokens).

## 4. Future Development Plan (Open-Source Inspired Roadmap)

### 4.1 Immediate Actions (Stabilize & Verify)

- [ ] Deliver declared next milestone: ISO integration.

### 4.2 Architecture & Feature Roadmap (Security, Auth, Access Control, Secrets & Audit)

1. Implement capability-based sandboxing, constant-time secret verification, and tamper-evident audit trails (Polkit/age/bubblewrap pattern).
2. Expand negative/adversarial test suites covering privilege escalation, path traversal, and malformed policy rules.
3. Integrate automated secret-scanning and dependency-vulnerability audits into every PR/CI run.

## Debian-Edition Readiness

- [ ] On the Debian edition this should consume the system `debootstrap` +
      `apt` rather than reimplementing them; keep the chroot runner for the
      Arch track where apt is absent.
- [ ] App chroots must reuse `SigmaOS-debian-compat` link mapping and honor
      `apt` sandbox options (`APT::Sandbox::User`) for untrusted packages.

## Debian-track readiness (agent guide)

This component ships as a `sigmaos-*` `.deb` in the `trixie-sigmaos` apt
overlay: `scripts/build-deb.sh` builds it, `tests/build-deb.sh` verifies
control fields/payload, and the `deb-lintian` CI job gates on lintian
errors. Open release gates before it is "ready to use" on installed
systems:

1. **Signed publish** — the `.deb` must be ingested into the
   `trixie-sigmaos` reprepro suite by `SigmaOS-pkgs-deb`
   (`publish-deb.sh`) with a maintainer-held GPG signing key
   (`SIGMAOS_DEB_SIGN_KEY` from CI secrets, never committed).
2. **Repo hosting** — the suite must be served over HTTPS and referenced
   via `SIGMAOS_DEB_REPO_URL` when building the Debian live image.
3. **Installed-system verification** — `apt install sigmaos-*` on a
   clean trixie system; `piuparts` install/upgrade and `autopkgtest`
   smoke (`--help`, exit codes) are still TODO in CI.
4. **Parity upkeep** — keep differential tests vs the reference tool
   current as Debian point releases land; bump `COMPONENT.toml`
   `next_milestone` when a gate flips.

<!-- sigmaos-whats-next:begin -->

## What's next

- **Declared maturity:** `Production`
- **Next milestone:** ISO integration
- **Test evidence:** Unit tested (AAA pattern); tests/build-deb.sh PASS
- Declared next milestone: ISO integration
- Regression-watch: keep parity audits green, respond to fleet issues, and document behavior changes in `wiki/`.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

<!-- sigmaos-whats-next:end -->
