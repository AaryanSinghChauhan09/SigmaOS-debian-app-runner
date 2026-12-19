// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]
//! `sigmaos-debian-run` — CLI front-end for the SigmaOS Debian chroot runner.
//!
//! Commands:
//!   create   --path DIR --suite SUITE [--arch ARCH] [--label LABEL]
//!   install  --chroot DIR PKG...
//!   run      --chroot DIR [--plain] BINARY [ARGS...]
//!   desktop  APP_NAME CHROOT_DIR BINARY [--icon ICON]

use sigmaos_debian_app_runner::{
    BwrapSpec, ChrootAptSpec, ChrootMeta, DebianSuite, DebootstrapSpec, DesktopEntry,
};
use std::path::{Path, PathBuf};
use std::process::Command;

const USAGE: &str = "Usage: sigmaos-debian-run <command> [options]\n\
         \n\
         Commands:\n\
         \x20 create   --path DIR --suite SUITE [--arch ARCH] [--label LABEL]\n\
         \x20 install  --chroot DIR PKG...\n\
         \x20 run      --chroot DIR [--plain] BINARY [ARGS...]\n\
         \x20 desktop  APP_NAME CHROOT_DIR BINARY [--icon ICON]\n\
         \n\
         Suites: bookworm bullseye trixie jammy noble\n\
         --plain uses plain chroot instead of bwrap for `run`.";

fn usage() -> ! {
    eprintln!("{USAGE}");
    std::process::exit(2);
}

fn help() -> ! {
    println!("{USAGE}");
    std::process::exit(0);
}

fn parse_suite(s: &str) -> DebianSuite {
    match s {
        "bookworm" => DebianSuite::Bookworm,
        "bullseye" => DebianSuite::Bullseye,
        "trixie" => DebianSuite::Trixie,
        "jammy" => DebianSuite::JammyJellyfish,
        "noble" => DebianSuite::NobleNumbat,
        other => {
            eprintln!("unknown suite '{other}' (expected bookworm|bullseye|trixie|jammy|noble)");
            std::process::exit(2);
        }
    }
}

/// Split args into (positionals, flag-values). Recognized value flags consume
/// the following token; `--` ends flag parsing.
fn split_args(args: &[String]) -> (Vec<String>, Vec<(String, String)>) {
    let value_flags = [
        "--path", "--suite", "--arch", "--label", "--chroot", "--icon",
    ];
    let mut pos = Vec::new();
    let mut flags = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "--" {
            pos.extend(args[i + 1..].iter().cloned());
            break;
        }
        if value_flags.contains(&a.as_str()) {
            if let Some(v) = args.get(i + 1) {
                flags.push((a.clone(), v.clone()));
                i += 2;
                continue;
            }
        }
        if a.starts_with('-') && a.len() > 1 {
            // boolean flags like --plain are ignored here
            i += 1;
            continue;
        }
        pos.push(a.clone());
        i += 1;
    }
    (pos, flags)
}

fn flag_value(flags: &[(String, String)], flag: &str) -> Option<String> {
    flags
        .iter()
        .find(|(k, _)| k == flag)
        .map(|(_, v)| v.clone())
}

fn has_flag(args: &[String], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
}

fn cmd_create(args: &[String]) {
    let (_, flags) = split_args(args);
    let path = flag_value(&flags, "--path").unwrap_or_else(|| {
        eprintln!("create requires --path DIR");
        std::process::exit(2);
    });
    let suite_s = flag_value(&flags, "--suite").unwrap_or_else(|| {
        eprintln!("create requires --suite SUITE");
        std::process::exit(2);
    });
    let arch = flag_value(&flags, "--arch").unwrap_or_else(|| "amd64".to_string());
    let label = flag_value(&flags, "--label").unwrap_or_else(|| {
        Path::new(&path)
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "debian".to_string())
    });

    let meta = ChrootMeta::new(PathBuf::from(&path), parse_suite(&suite_s), &arch, &label);
    let spec = DebootstrapSpec::for_chroot(&meta);
    eprintln!("creating chroot: {}", spec.display_command());
    meta.save().unwrap_or_else(|e| {
        eprintln!("failed to write chroot metadata: {e}");
        std::process::exit(1);
    });
    let status = Command::new(&spec.binary)
        .args(spec.args())
        .status()
        .unwrap_or_else(|e| {
            eprintln!("failed to execute {}: {e}", spec.binary);
            std::process::exit(127);
        });
    std::process::exit(status.code().unwrap_or(1));
}

fn cmd_install(args: &[String]) {
    let (packages, flags) = split_args(args);
    let chroot = flag_value(&flags, "--chroot").unwrap_or_else(|| {
        eprintln!("install requires --chroot DIR");
        std::process::exit(2);
    });
    if packages.is_empty() {
        eprintln!("install requires at least one package name");
        std::process::exit(2);
    }
    let spec = ChrootAptSpec {
        chroot_path: PathBuf::from(&chroot),
        packages,
        noninteractive: true,
    };
    eprintln!("{}", spec.display_command());
    let status = Command::new("sudo")
        .arg("chroot")
        .arg(&spec.chroot_path)
        .arg("env")
        .arg("DEBIAN_FRONTEND=noninteractive")
        .arg("apt-get")
        .arg("install")
        .arg("-y")
        .arg("--no-install-recommends")
        .args(&spec.packages)
        .status()
        .unwrap_or_else(|e| {
            eprintln!("failed to run chroot apt-get: {e}");
            std::process::exit(127);
        });
    std::process::exit(status.code().unwrap_or(1));
}

fn cmd_run(args: &[String]) {
    let (rest, flags) = split_args(args);
    let chroot = flag_value(&flags, "--chroot").unwrap_or_else(|| {
        eprintln!("run requires --chroot DIR");
        std::process::exit(2);
    });
    let plain = has_flag(args, "--plain");
    let (binary, exec_args) = match rest.split_first() {
        Some((b, a)) => (b.clone(), a.to_vec()),
        None => {
            eprintln!("run requires a binary to execute");
            std::process::exit(2);
        }
    };

    let meta = ChrootMeta::load(Path::new(&chroot)).unwrap_or_else(|e| {
        eprintln!("cannot load chroot metadata for {chroot}: {e}");
        std::process::exit(1);
    });
    if !meta.initialized {
        eprintln!("chroot '{}' is not initialized", meta.label);
        std::process::exit(1);
    }

    if plain {
        let status = Command::new("sudo")
            .arg("chroot")
            .arg(&meta.path)
            .arg(&binary)
            .args(&exec_args)
            .status()
            .unwrap_or_else(|e| {
                eprintln!("chroot exec failed: {e}");
                std::process::exit(127);
            });
        std::process::exit(status.code().unwrap_or(1));
    }

    let spec = BwrapSpec {
        chroot_path: meta.path.clone(),
        executable: binary,
        exec_args,
        share_x11: true,
        share_wayland: true,
        share_home: true,
        extra_binds: Vec::new(),
    };
    eprintln!("{}", spec.display_command());
    let argv = spec.args();
    let status = Command::new("bwrap")
        .args(&argv[1..])
        .status()
        .unwrap_or_else(|e| {
            eprintln!("bwrap exec failed (is bubblewrap installed?): {e}");
            std::process::exit(127);
        });
    std::process::exit(status.code().unwrap_or(1));
}

fn cmd_desktop(args: &[String]) {
    let (pos, flags) = split_args(args);
    if pos.len() < 3 {
        eprintln!("desktop requires: APP_NAME CHROOT_DIR BINARY [--icon ICON]");
        std::process::exit(2);
    }
    let icon = flag_value(&flags, "--icon");
    let entry = DesktopEntry::for_chroot_app(&pos[0], &pos[1], &pos[2], icon.as_deref());
    print!("{}", entry.to_desktop_string());
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first() else {
        usage();
    };
    let rest = &args[1..];
    match cmd.as_str() {
        "create" => cmd_create(rest),
        "install" => cmd_install(rest),
        "run" => cmd_run(rest),
        "desktop" => cmd_desktop(rest),
        "-h" | "--help" | "help" => help(),
        other => {
            eprintln!("unknown command: {other}");
            usage();
        }
    }
}
