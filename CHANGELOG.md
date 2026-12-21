# Changelog

## Unreleased

### Added

- ship changelog.Debian.gz in .deb payload (2026-12-20, `e3dfc96`)
- add .deb packaging for the SigmaOS Debian overlay (2026-12-20, `0fcc6bb`)

### Fixed

- strip ELF payload and repair changelog test (2026-12-20, `8185496`)
- reference common-licenses/GPL-3 in copyright (2026-12-20, `3977066`)
- enforce #![forbid(unsafe_code)] in bin and add AAA CLI tests (2026-12-19, `7f683e3`)
- --help prints usage to stdout and exits 0 (2026-12-15, `5435044`)
- depends_on uses component name SigmaOS-debian-compat (fleet convention) (2026-12-08, `3093e7a`)

### Changed

- derive Wayland guest path from XDG_RUNTIME_DIR uid (2026-12-09, `44547dd`)
- Initial commit: SigmaOS-debian-app-runner component (2026-12-07, `ba082da`)
