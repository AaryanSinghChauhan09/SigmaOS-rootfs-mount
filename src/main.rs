//! SigmaOS-rootfs-mount — fstab-driven mount CLI.
//!
//! Commands:
//!   fstab list|plan|up|down [file]
//!
//! fstab defaults to /etc/fstab. `up` mounts all non-noauto entries
//! parents-first; `down <target>` umounts a single target.

use std::process::ExitCode;

fn fail(msg: impl std::fmt::Display) -> ExitCode {
    eprintln!("sigmaos-rootfs-mount: {msg}");
    ExitCode::FAILURE
}

fn usage() -> ExitCode {
    eprintln!("usage: sigmaos-rootfs-mount fstab <list|plan|up|down> [file|target]");
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        usage();
    }
    let Some(cmd) = args.first().map(String::as_str) else {
        return usage();
    };
    if cmd != "fstab" {
        return usage();
    }
    let rest: Vec<String> = args.iter().skip(1).cloned().collect();
    let sub = rest.first().map(String::as_str).unwrap_or("plan");
    if sub == "down" {
        let target = rest.get(1).map(String::as_str).unwrap_or("/");
        let status = match std::process::Command::new("umount").arg(target).status() {
            Ok(s) => s,
            Err(err) => return fail(format!("cannot run umount: {err}")),
        };
        if !status.success() {
            return fail(format!("umount failed for {target}"));
        }
        return ExitCode::SUCCESS;
    }
    let file = rest.get(1).map(String::as_str).unwrap_or("/etc/fstab");
    let text = match std::fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) => return fail(format!("cannot read {file}: {e}")),
    };
    let entries = match rootfs_mount::fstab::parse(&text) {
        Ok(e) => e,
        Err(e) => return fail(e),
    };
    match sub {
        "list" => {
            for e in &entries {
                println!("{}", rootfs_mount::fstab::render(e).trim_end());
            }
            ExitCode::SUCCESS
        }
        "plan" => {
            for e in rootfs_mount::fstab::mount_order(&entries) {
                println!(
                    "mount -t {} -o {} {} {}",
                    e.fs_type, e.options, e.device, e.mount_point
                );
            }
            ExitCode::SUCCESS
        }
        "up" => {
            for e in rootfs_mount::fstab::mount_order(&entries) {
                if e.options.split(',').any(|o| o == "noauto") {
                    continue;
                }
                println!("mounting {} on {}", e.device, e.mount_point);
                let status = match std::process::Command::new("mount")
                    .args([
                        "-t",
                        &e.fs_type,
                        "-o",
                        &e.options,
                        &e.device,
                        &e.mount_point,
                    ])
                    .status()
                {
                    Ok(s) => s,
                    Err(err) => return fail(format!("cannot run mount: {err}")),
                };
                if !status.success() {
                    return fail(format!(
                        "mount failed for {} on {}",
                        e.device, e.mount_point
                    ));
                }
            }
            ExitCode::SUCCESS
        }
        _ => usage(),
    }
}
