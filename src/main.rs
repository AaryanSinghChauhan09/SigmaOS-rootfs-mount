//! SigmaOS-rootfs-mount — CLI over the persistent mount store.
//!
//! Commands:
//!   mount add <id> <name> [kind] [detail]
//!   mount list
//!   event add <id> <subject> [detail] [timestamp]
//!   event list
//!   stats
//!   fstab list|plan|up|down [file]   fstab-driven mount operations
//!
//! Store location: `--store PATH`, `$SIGMAOS_ROOTFS_MOUNT_STORE`, else
//! `$XDG_STATE_HOME/sigmaos/rootfs-mount.db`.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use rootfs_mount::{Event, Mount, RootfsMount};

fn fail(msg: impl std::fmt::Display) -> ExitCode {
    eprintln!("sigmaos-rootfs-mount: {msg}");
    ExitCode::FAILURE
}

fn usage() -> ! {
    eprintln!(
        "usage: sigmaos-rootfs-mount [--store PATH] <command>\n\
         \n\
         commands:\n\
         \x20 mount add <id> <name> [kind] [detail]\n\
         \x20 mount list\n\
         \x20 event add <id> <subject> [detail] [timestamp]\n\
         \x20 event list\n\
         \x20 stats\n\
         \x20 fstab list|plan|up|down [file]"
    );
    std::process::exit(2);
}

fn store_path(args: &[String]) -> Result<(PathBuf, Vec<String>), ExitCode> {
    let mut path = std::env::var("SIGMAOS_ROOTFS_MOUNT_STORE")
        .map(PathBuf::from)
        .ok()
        .or_else(|| {
            std::env::var("XDG_STATE_HOME")
                .ok()
                .map(|d| PathBuf::from(d).join("sigmaos/rootfs-mount.db"))
        })
        .or_else(|| {
            std::env::var("HOME")
                .ok()
                .map(|h| PathBuf::from(h).join(".local/state/sigmaos/rootfs-mount.db"))
        })
        .unwrap_or_else(|| PathBuf::from("rootfs-mount.db"));
    let mut rest = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--store" {
            match it.next() {
                Some(p) => path = PathBuf::from(p),
                None => return Err(fail("--store requires a path")),
            }
        } else {
            rest.push(a.clone());
        }
    }
    Ok((path, rest))
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        usage();
    }
    let (path, rest) = match store_path(&args) {
        Ok(v) => v,
        Err(code) => return code,
    };
    let mut store = match RootfsMount::load_from(&path) {
        Ok(s) => s,
        Err(e) => return fail(format!("cannot load {}: {e}", path.display())),
    };
    let (cmd, rest) = match rest.split_first() {
        Some((c, sub)) => (c.as_str(), sub),
        None => usage(),
    };

    let mut dirty = false;
    match cmd {
        "mount" => match rest.first().map(String::as_str) {
            Some("add") => {
                let (id, name) = match (rest.get(1), rest.get(2)) {
                    (Some(i), Some(n)) => (i.clone(), n.clone()),
                    _ => usage(),
                };
                let kind = rest.get(3).cloned().unwrap_or_else(|| "default".into());
                let detail = rest.get(4).cloned().unwrap_or_default();
                match store.add_mount(Mount {
                    id,
                    name,
                    kind,
                    detail,
                }) {
                    Ok(()) => dirty = true,
                    Err(e) => return fail(e),
                }
            }
            Some("list") => {
                for it in store.mounts() {
                    println!("{}\t{}\t{}\t{}", it.id, it.name, it.kind, it.detail);
                }
            }
            _ => usage(),
        },
        "event" => match rest.first().map(String::as_str) {
            Some("add") => {
                let (id, subject) = match (rest.get(1), rest.get(2)) {
                    (Some(i), Some(s)) => (i.clone(), s.clone()),
                    _ => usage(),
                };
                let detail = rest.get(3).cloned().unwrap_or_default();
                let timestamp = match rest.get(4) {
                    Some(t) => match t.parse::<u64>() {
                        Ok(v) => v,
                        Err(_) => return fail(format!("invalid timestamp: {t}")),
                    },
                    None => now(),
                };
                match store.add_event(Event {
                    id,
                    subject,
                    detail,
                    timestamp,
                }) {
                    Ok(()) => dirty = true,
                    Err(e) => return fail(e),
                }
            }
            Some("list") => {
                for e in store.events() {
                    println!("{}\t{}\t{}\t{}", e.id, e.subject, e.timestamp, e.detail);
                }
            }
            _ => usage(),
        },
        "fstab" => {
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
            } else {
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
                    }
                    "plan" => {
                        for e in rootfs_mount::fstab::mount_order(&entries) {
                            println!(
                                "mount -t {} -o {} {} {}",
                                e.fs_type, e.options, e.device, e.mount_point
                            );
                        }
                    }
                    "up" => {
                        // Like `mount -a`: skip `noauto` entries, parents
                        // first, fail fast on the first error.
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
                    }
                    _ => usage(),
                }
            }
        }
        "stats" => {
            println!("mounts: {}", store.mount_count());
            println!("events: {}", store.event_count());
        }
        _ => usage(),
    }

    if dirty {
        if let Err(e) = store.save_to(&path) {
            return fail(format!("cannot save {}: {e}", path.display()));
        }
    }
    ExitCode::SUCCESS
}
