// SPDX-License-Identifier: GPL-3.0-or-later
//! SigmaOS-rootfs-mount: rootfs mount component model.
//!
//! fstab(5) parsing, mount-point ordering, and fstab-driven
//! mount/umount operations (see fstab.rs).

#![forbid(unsafe_code)]

pub mod fstab;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fstab_module() {
        let entries = fstab::parse("/dev/sda1 / ext4 rw 0 1\n").unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].mount_point, "/");
    }
}
