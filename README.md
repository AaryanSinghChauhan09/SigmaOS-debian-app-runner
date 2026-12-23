# SigmaOS-debian-app-runner

SigmaOS Debian app runner — manages debootstrap Debian chroots for running Debian apps natively on SigmaOS.

## Usage

```sh
cargo run -- sigmaos-debian-run --help
```

Part of the SigmaOS component fleet. See the repository wiki for documentation.

## Packaging

`scripts/build-deb.sh` builds the binary with cargo and packs it as
`sigmaos-debian-app-runner_<ver>_<arch>.deb` via `dpkg-deb` for the SigmaOS Debian overlay
(`SigmaOS-pkgs-deb`, suite `trixie-sigmaos`). The binary
installs as `/usr/bin/sigmaos-debian-app-runner` — never the upstream archive name — so
it cannot collide with the corresponding Debian package.
`tests/build-deb.sh` verifies the package. Flags: `--debug`,
`--output=DIR`, `--version=VER` (default `0.1.0-1` from `Cargo.toml`).

## What's next

- Declared next milestone: ISO integration
- Regression-watch: keep parity audits green, respond to fleet issues, and document behavior changes in `wiki/`.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

## See Also

## Depends on

- [SigmaOS-debian-compat](https://github.com/AaryanSinghChauhan09/SigmaOS-debian-compat) — Debian application compatibility layer for SigmaOS: LSB compliance, multiarch library path mapping, ldconfig shim generation, and runtime link compatibility checks.
