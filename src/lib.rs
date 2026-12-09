// SPDX-License-Identifier: GPL-3.0-or-later
//! SigmaOS Debian application runner.
//!
//! This module manages lightweight Debian chroots on SigmaOS (Arch-based),
//! enabling Debian applications to run natively via `chroot` + `bwrap`.
//!
//! # Architecture
//!
//! 1. A `DebianChroot` is a directory on the host containing a minimal Debian
//!    root filesystem created by `debootstrap`.
//! 2. Applications are installed inside the chroot using `apt` (via
//!    `chroot <dir> apt-get install <pkg>`).
//! 3. Applications are executed with `bwrap` (bubblewrap) or plain `chroot`,
//!    mounting `/proc`, `/sys`, `/dev`, and optionally sharing `$HOME` and
//!    X11/Wayland sockets for GUI apps.
//!
//! # Inspiration
//!
//! This mirrors how Debian-based distributions run applications in containers:
//! - `distrobox` / `toolbox` for user-space containers
//! - `schroot` on Debian for per-session chroots
//! - Mint's `apt install` model: install once, run anywhere

#![forbid(unsafe_code)]
#![deny(clippy::all)]

use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Errors from the Debian app runner.
#[derive(Debug, thiserror::Error)]
pub enum RunnerError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("chroot not initialized: {0}")]
    NotInitialized(String),
    #[error("chroot already exists at {0}")]
    AlreadyExists(String),
    #[error("command failed (exit {code}): {cmd}")]
    CommandFailed { cmd: String, code: i32 },
    #[error("command not found: {0} (install it with pacman -S {0})")]
    ToolNotFound(String),
    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
}

/// The Debian suite to use for the chroot base.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DebianSuite {
    /// Debian 12 (bookworm) — current stable.
    Bookworm,
    /// Debian 11 (bullseye).
    Bullseye,
    /// Debian 13 (trixie) — testing.
    Trixie,
    /// Ubuntu 22.04 LTS (Jammy).
    JammyJellyfish,
    /// Ubuntu 24.04 LTS (Noble).
    NobleNumbat,
    /// Custom suite name and mirror.
    Custom { suite: String, mirror: String },
}

impl DebianSuite {
    /// Return the suite name string (e.g. `bookworm`).
    pub fn suite_name(&self) -> &str {
        match self {
            Self::Bookworm => "bookworm",
            Self::Bullseye => "bullseye",
            Self::Trixie => "trixie",
            Self::JammyJellyfish => "jammy",
            Self::NobleNumbat => "noble",
            Self::Custom { suite, .. } => suite.as_str(),
        }
    }

    /// Return the debootstrap mirror URL.
    pub fn mirror(&self) -> &str {
        match self {
            Self::Bookworm | Self::Bullseye | Self::Trixie => "http://deb.debian.org/debian",
            Self::JammyJellyfish | Self::NobleNumbat => "http://archive.ubuntu.com/ubuntu",
            Self::Custom { mirror, .. } => mirror.as_str(),
        }
    }

    /// Return whether this suite is Ubuntu (vs Debian).
    pub fn is_ubuntu(&self) -> bool {
        matches!(self, Self::JammyJellyfish | Self::NobleNumbat)
    }
}

impl fmt::Display for DebianSuite {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.suite_name())
    }
}

/// Persistent metadata for a Debian chroot managed by SigmaOS.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChrootMeta {
    /// Directory on the host containing the chroot root.
    pub path: PathBuf,
    /// The Debian suite.
    pub suite: DebianSuite,
    /// Architecture (e.g. `amd64`).
    pub architecture: String,
    /// Packages installed inside the chroot (tracked by this manager).
    pub installed_packages: Vec<String>,
    /// Whether the chroot has been fully initialized by `debootstrap`.
    pub initialized: bool,
    /// Human-readable label.
    pub label: String,
}

impl ChrootMeta {
    /// Create a new metadata record (not yet initialized on disk).
    pub fn new(path: PathBuf, suite: DebianSuite, architecture: &str, label: &str) -> Self {
        Self {
            path,
            suite,
            architecture: architecture.to_string(),
            installed_packages: Vec::new(),
            initialized: false,
            label: label.to_string(),
        }
    }

    /// Return the path to the metadata JSON file inside the chroot dir.
    pub fn meta_path(&self) -> PathBuf {
        self.path.join(".sigmaos-chroot-meta.json")
    }

    /// Persist metadata to `<chroot>/.sigmaos-chroot-meta.json`.
    pub fn save(&self) -> Result<(), RunnerError> {
        let json = serde_json::to_string_pretty(self)?;
        std::fs::write(self.meta_path(), json)?;
        Ok(())
    }

    /// Load metadata from `<chroot>/.sigmaos-chroot-meta.json`.
    pub fn load(path: &Path) -> Result<Self, RunnerError> {
        let meta_path = path.join(".sigmaos-chroot-meta.json");
        let json = std::fs::read_to_string(meta_path)?;
        Ok(serde_json::from_str(&json)?)
    }
}

/// A debootstrap command specification — does not execute, just builds the
/// argument list so it can be validated/logged/tested without side effects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DebootstrapSpec {
    /// debootstrap binary (default: `debootstrap`).
    pub binary: String,
    /// Suite name.
    pub suite: String,
    /// Target directory.
    pub target: PathBuf,
    /// Mirror URL.
    pub mirror: String,
    /// Architecture flag.
    pub architecture: String,
    /// Include these packages in the debootstrap base.
    pub include: Vec<String>,
    /// Extra flags.
    pub extra_flags: Vec<String>,
}

impl DebootstrapSpec {
    /// Build a standard debootstrap spec for a `DebianChroot`.
    pub fn for_chroot(meta: &ChrootMeta) -> Self {
        let mut include = vec![
            "apt".to_string(),
            "ca-certificates".to_string(),
            "locales".to_string(),
        ];
        // Ubuntu needs universe
        if meta.suite.is_ubuntu() {
            include.push("software-properties-common".to_string());
        }
        Self {
            binary: "debootstrap".to_string(),
            suite: meta.suite.suite_name().to_string(),
            target: meta.path.clone(),
            mirror: meta.suite.mirror().to_string(),
            architecture: meta.architecture.clone(),
            include,
            extra_flags: vec![],
        }
    }

    /// Return the full argument list for the `debootstrap` invocation.
    pub fn args(&self) -> Vec<String> {
        let mut args = vec![format!("--arch={}", self.architecture)];
        if !self.include.is_empty() {
            args.push(format!("--include={}", self.include.join(",")));
        }
        for flag in &self.extra_flags {
            args.push(flag.clone());
        }
        args.push(self.suite.clone());
        args.push(self.target.to_string_lossy().into_owned());
        args.push(self.mirror.clone());
        args
    }

    /// Return the full shell-safe command string for display.
    pub fn display_command(&self) -> String {
        let args: Vec<String> = self.args().iter().map(|a| shell_quote(a)).collect();
        format!("{} {}", self.binary, args.join(" "))
    }
}

/// A `chroot` + `apt-get install` command specification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChrootAptSpec {
    /// Chroot root directory.
    pub chroot_path: PathBuf,
    /// Packages to install.
    pub packages: Vec<String>,
    /// Whether to run in non-interactive mode.
    pub noninteractive: bool,
}

impl ChrootAptSpec {
    /// Return the argument list for `chroot <dir> apt-get install`.
    pub fn args(&self) -> Vec<String> {
        let mut args = vec![self.chroot_path.to_string_lossy().into_owned()];
        if self.noninteractive {
            args.push("env".to_string());
            args.push("DEBIAN_FRONTEND=noninteractive".to_string());
        }
        args.push("apt-get".to_string());
        args.push("install".to_string());
        args.push("-y".to_string());
        args.push("--no-install-recommends".to_string());
        args.extend_from_slice(&self.packages);
        args
    }

    /// Display command for logging.
    pub fn display_command(&self) -> String {
        let args: Vec<String> = self.args().iter().map(|a| shell_quote(a)).collect();
        format!("chroot {}", args.join(" "))
    }
}

/// A `bwrap` (bubblewrap) run specification for launching a Debian
/// application inside a chroot with appropriate bind mounts.
#[derive(Debug, Clone)]
pub struct BwrapSpec {
    /// Chroot root directory (the Debian tree).
    pub chroot_path: PathBuf,
    /// Binary to run inside the chroot.
    pub executable: String,
    /// Arguments to pass to the executable.
    pub exec_args: Vec<String>,
    /// Whether to share the host X11 socket (`/tmp/.X11-unix`).
    pub share_x11: bool,
    /// Whether to share the host Wayland socket.
    pub share_wayland: bool,
    /// Whether to share the user's home directory.
    pub share_home: bool,
    /// Additional bind mounts: `(host_path, chroot_path)`.
    pub extra_binds: Vec<(PathBuf, PathBuf)>,
}

impl BwrapSpec {
    /// Return the full argument list for the `bwrap` invocation.
    pub fn args(&self) -> Vec<String> {
        let root = self.chroot_path.to_string_lossy();
        let mut args = vec![
            "--bind".to_string(),
            root.to_string(),
            "/".to_string(),
            // proc/sys/dev
            "--proc".to_string(),
            "/proc".to_string(),
            "--dev".to_string(),
            "/dev".to_string(),
            "--ro-bind".to_string(),
            "/sys".to_string(),
            "/sys".to_string(),
            // DNS resolver
            "--ro-bind".to_string(),
            "/etc/resolv.conf".to_string(),
            "/etc/resolv.conf".to_string(),
            // Hostname
            "--ro-bind".to_string(),
            "/etc/hostname".to_string(),
            "/etc/hostname".to_string(),
        ];

        if self.share_x11 {
            args.extend_from_slice(&[
                "--bind".to_string(),
                "/tmp/.X11-unix".to_string(),
                "/tmp/.X11-unix".to_string(),
            ]);
        }

        if self.share_wayland {
            if let Ok(xdg) = std::env::var("XDG_RUNTIME_DIR") {
                let wayland_sock = format!("{xdg}/wayland-0");
                // The runtime dir basename is the uid (`/run/user/<uid>`) —
                // hardcoding 1000 breaks every other user.
                let uid_dir = xdg.rsplit('/').next().unwrap_or("1000");
                let chroot_xdg = format!("/run/user/{uid_dir}");
                args.extend_from_slice(&[
                    "--bind".to_string(),
                    wayland_sock,
                    format!("{chroot_xdg}/wayland-0"),
                ]);
            }
        }

        if self.share_home {
            if let Ok(home) = std::env::var("HOME") {
                args.extend_from_slice(&["--bind".to_string(), home.clone(), home]);
            }
        }

        for (host, guest) in &self.extra_binds {
            args.extend_from_slice(&[
                "--bind".to_string(),
                host.to_string_lossy().into_owned(),
                guest.to_string_lossy().into_owned(),
            ]);
        }

        args.push("--".to_string());
        args.push(self.executable.clone());
        args.extend_from_slice(&self.exec_args);
        args
    }

    /// Display command for logging.
    pub fn display_command(&self) -> String {
        let args: Vec<String> = self.args().iter().map(|a| shell_quote(a)).collect();
        format!("bwrap {}", args.join(" "))
    }
}

/// An Xdg `.desktop` entry spec for launching a chrooted Debian app from
/// a Wayland/X11 application launcher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopEntry {
    /// Application name.
    pub name: String,
    /// Exec line for the launcher (points to `sigmaos-debian-run`).
    pub exec: String,
    /// Icon name or path.
    pub icon: Option<String>,
    /// Categories (e.g. `Application;Utility`).
    pub categories: Vec<String>,
    /// Whether the app needs a terminal.
    pub terminal: bool,
    /// Comment / description.
    pub comment: Option<String>,
}

impl DesktopEntry {
    /// Generate a `.desktop` entry that launches `sigmaos-debian-run` for the
    /// named application inside the given chroot label.
    pub fn for_chroot_app(
        app_name: &str,
        chroot_label: &str,
        binary: &str,
        icon: Option<&str>,
    ) -> Self {
        Self {
            name: app_name.to_string(),
            exec: format!(
                "sigmaos-debian-run --chroot {} run {} %F",
                shell_quote(chroot_label),
                shell_quote(binary),
            ),
            icon: icon.map(str::to_string),
            categories: vec!["Application".to_string()],
            terminal: false,
            comment: Some(format!("Debian application ({chroot_label} chroot)")),
        }
    }

    /// Render to `.desktop` file format.
    pub fn to_desktop_string(&self) -> String {
        let mut out = String::from("[Desktop Entry]\n");
        out.push_str("Type=Application\n");
        out.push_str(&format!("Name={}\n", self.name));
        out.push_str(&format!("Exec={}\n", self.exec));
        if let Some(ref icon) = self.icon {
            out.push_str(&format!("Icon={icon}\n"));
        }
        if !self.categories.is_empty() {
            out.push_str(&format!("Categories={}\n", self.categories.join(";")));
        }
        out.push_str(&format!("Terminal={}\n", self.terminal));
        if let Some(ref comment) = self.comment {
            out.push_str(&format!("Comment={comment}\n"));
        }
        out
    }
}

// ── Helpers ───────────────────────────────────────────────────────────────────

/// Return a shell-quoted version of a string (single-quote style).
pub fn shell_quote(s: &str) -> String {
    if s.chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/' | '='))
    {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', r"'\''"))
    }
}

/// Return the list of Arch packages needed on the host to support
/// `sigmaos-debian-run`:
/// - `debootstrap` — for creating the chroot
/// - `bubblewrap` — for sandboxed execution
/// - `arch-install-scripts` — provides `arch-chroot` (useful for bind mounts)
pub fn required_host_packages() -> &'static [&'static str] {
    &["debootstrap", "bubblewrap", "arch-install-scripts"]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use tempfile::tempdir;

    // ── DebianSuite ───────────────────────────────────────────────────────────

    #[test]
    fn suite_name_bookworm() {
        assert_eq!(DebianSuite::Bookworm.suite_name(), "bookworm");
    }

    #[test]
    fn suite_mirror_debian() {
        assert!(DebianSuite::Bookworm.mirror().contains("debian.org"));
    }

    #[test]
    fn suite_ubuntu_flag() {
        assert!(DebianSuite::JammyJellyfish.is_ubuntu());
        assert!(!DebianSuite::Bookworm.is_ubuntu());
    }

    #[test]
    fn suite_display() {
        assert_eq!(DebianSuite::Bullseye.to_string(), "bullseye");
    }

    // ── ChrootMeta ────────────────────────────────────────────────────────────

    #[test]
    fn chroot_meta_new() {
        let meta = ChrootMeta::new(
            PathBuf::from("/var/lib/sigmaos/debian/bookworm"),
            DebianSuite::Bookworm,
            "amd64",
            "default",
        );
        assert_eq!(meta.suite, DebianSuite::Bookworm);
        assert!(!meta.initialized);
        assert_eq!(meta.architecture, "amd64");
    }

    #[test]
    fn chroot_meta_save_and_load() {
        let dir = tempdir().unwrap();
        let path = dir.path().to_path_buf();
        let meta = ChrootMeta::new(path.clone(), DebianSuite::Bookworm, "amd64", "test");
        meta.save().unwrap();
        let loaded = ChrootMeta::load(&path).unwrap();
        assert_eq!(loaded.label, "test");
        assert_eq!(loaded.architecture, "amd64");
        assert_eq!(loaded.suite, DebianSuite::Bookworm);
    }

    #[test]
    fn chroot_meta_path() {
        let meta = ChrootMeta::new(
            PathBuf::from("/opt/chroots/test"),
            DebianSuite::Bookworm,
            "amd64",
            "test",
        );
        assert_eq!(
            meta.meta_path(),
            PathBuf::from("/opt/chroots/test/.sigmaos-chroot-meta.json")
        );
    }

    // ── DebootstrapSpec ───────────────────────────────────────────────────────

    #[test]
    fn debootstrap_spec_args() {
        let meta = ChrootMeta::new(
            PathBuf::from("/opt/debian"),
            DebianSuite::Bookworm,
            "amd64",
            "test",
        );
        let spec = DebootstrapSpec::for_chroot(&meta);
        let args = spec.args();
        assert!(args.iter().any(|a| a.contains("--arch=amd64")));
        assert!(args.contains(&"bookworm".to_string()));
        assert!(args.iter().any(|a| a.contains("debian.org")));
    }

    #[test]
    fn debootstrap_spec_includes_apt() {
        let meta = ChrootMeta::new(
            PathBuf::from("/opt/debian"),
            DebianSuite::Bookworm,
            "amd64",
            "test",
        );
        let spec = DebootstrapSpec::for_chroot(&meta);
        assert!(spec.include.contains(&"apt".to_string()));
    }

    #[test]
    fn debootstrap_display_command() {
        let meta = ChrootMeta::new(
            PathBuf::from("/opt/debian"),
            DebianSuite::Bookworm,
            "amd64",
            "test",
        );
        let spec = DebootstrapSpec::for_chroot(&meta);
        let cmd = spec.display_command();
        assert!(cmd.starts_with("debootstrap"));
        assert!(cmd.contains("amd64"));
        assert!(cmd.contains("bookworm"));
    }

    // ── ChrootAptSpec ─────────────────────────────────────────────────────────

    #[test]
    fn chroot_apt_spec_noninteractive() {
        let spec = ChrootAptSpec {
            chroot_path: PathBuf::from("/opt/debian"),
            packages: vec!["firefox-esr".to_string()],
            noninteractive: true,
        };
        let args = spec.args();
        assert!(args
            .iter()
            .any(|a| a.contains("DEBIAN_FRONTEND=noninteractive")));
        assert!(args.contains(&"firefox-esr".to_string()));
        assert!(args.contains(&"apt-get".to_string()));
    }

    #[test]
    fn chroot_apt_spec_interactive() {
        let spec = ChrootAptSpec {
            chroot_path: PathBuf::from("/opt/debian"),
            packages: vec!["vlc".to_string()],
            noninteractive: false,
        };
        let args = spec.args();
        assert!(!args.iter().any(|a| a.contains("DEBIAN_FRONTEND")));
        assert!(args.contains(&"vlc".to_string()));
    }

    // ── BwrapSpec ─────────────────────────────────────────────────────────────

    #[test]
    fn bwrap_spec_basic_args() {
        let spec = BwrapSpec {
            chroot_path: PathBuf::from("/opt/debian"),
            executable: "/usr/bin/firefox".to_string(),
            exec_args: vec![],
            share_x11: false,
            share_wayland: false,
            share_home: false,
            extra_binds: vec![],
        };
        let args = spec.args();
        assert!(args.contains(&"--bind".to_string()));
        assert!(args.contains(&"/opt/debian".to_string()));
        assert!(args.contains(&"/usr/bin/firefox".to_string()));
        assert!(args.contains(&"--proc".to_string()));
        assert!(args.contains(&"--dev".to_string()));
    }

    #[test]
    fn bwrap_spec_with_x11() {
        let spec = BwrapSpec {
            chroot_path: PathBuf::from("/opt/debian"),
            executable: "/usr/bin/gedit".to_string(),
            exec_args: vec![],
            share_x11: true,
            share_wayland: false,
            share_home: false,
            extra_binds: vec![],
        };
        let args = spec.args();
        assert!(args.iter().any(|a| a.contains(".X11-unix")));
    }

    #[test]
    fn bwrap_wayland_uses_xdg_uid_not_hardcoded_1000() {
        std::env::set_var("XDG_RUNTIME_DIR", "/run/user/1001");
        let spec = BwrapSpec {
            chroot_path: PathBuf::from("/opt/debian"),
            executable: "/usr/bin/foot".to_string(),
            exec_args: vec![],
            share_x11: false,
            share_wayland: true,
            share_home: false,
            extra_binds: vec![],
        };
        let args = spec.args();
        let joined = args.join(" ");
        assert!(joined.contains("/run/user/1001/wayland-0"));
        assert!(!joined.contains("/run/user/1000/wayland-0"));
        std::env::remove_var("XDG_RUNTIME_DIR");
    }

    #[test]
    fn bwrap_display_command_starts_with_bwrap() {
        let spec = BwrapSpec {
            chroot_path: PathBuf::from("/opt/debian"),
            executable: "/usr/bin/ls".to_string(),
            exec_args: vec![],
            share_x11: false,
            share_wayland: false,
            share_home: false,
            extra_binds: vec![],
        };
        assert!(spec.display_command().starts_with("bwrap "));
    }

    // ── DesktopEntry ──────────────────────────────────────────────────────────

    #[test]
    fn desktop_entry_for_chroot_app() {
        let entry =
            DesktopEntry::for_chroot_app("GIMP", "debian-bookworm", "/usr/bin/gimp", Some("gimp"));
        let desktop = entry.to_desktop_string();
        assert!(desktop.contains("[Desktop Entry]"));
        assert!(desktop.contains("Name=GIMP"));
        assert!(desktop.contains("sigmaos-debian-run"));
        assert!(desktop.contains("Icon=gimp"));
    }

    #[test]
    fn desktop_entry_type_is_application() {
        let entry = DesktopEntry::for_chroot_app("VLC", "debian", "/usr/bin/vlc", None);
        assert!(entry.to_desktop_string().contains("Type=Application"));
    }

    // ── shell_quote ───────────────────────────────────────────────────────────

    #[test]
    fn shell_quote_simple() {
        assert_eq!(shell_quote("simple"), "simple");
        assert_eq!(shell_quote("/usr/bin/app"), "/usr/bin/app");
    }

    #[test]
    fn shell_quote_with_spaces() {
        assert_eq!(shell_quote("hello world"), "'hello world'");
    }

    #[test]
    fn shell_quote_with_single_quote() {
        let q = shell_quote("it's");
        assert_eq!(q, "'it'\\''s'");
    }

    // ── required_host_packages ────────────────────────────────────────────────

    #[test]
    fn required_packages_includes_debootstrap() {
        assert!(required_host_packages().contains(&"debootstrap"));
    }

    #[test]
    fn required_packages_includes_bubblewrap() {
        assert!(required_host_packages().contains(&"bubblewrap"));
    }
}
