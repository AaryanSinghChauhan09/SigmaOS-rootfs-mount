//! fstab(5) parsing and mount-order planning.
//!
//! Parses `/etc/fstab`-format files and orders entries so parents are
//! mounted before their children — the ordering `mount -a` applies when
//! bringing up a filesystem tree.

use std::fmt;

/// One fstab record: `<file system> <mount point> <type> <options> <dump> <pass>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FstabEntry {
    pub device: String,
    pub mount_point: String,
    pub fs_type: String,
    pub options: String,
    pub dump: u32,
    pub pass: u32,
}

/// Filesystem types that are not mounted via `mount(8)` — they are
/// activated by `swapon` and have no mount point semantics in fstab
/// ordering.
pub const NON_MOUNT_TYPES: &[&str] = &["swap", "none"];

#[derive(Debug)]
pub enum FstabError {
    /// A non-empty line did not have all six fstab fields.
    BadLine(usize),
}

impl fmt::Display for FstabError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadLine(n) => write!(f, "fstab line {n}: expected 6 fields"),
        }
    }
}
impl std::error::Error for FstabError {}

/// Decode the octal escapes fstab uses in device and mount-point fields
/// (`\040` space, `\011` tab, `\012` newline, `\134` backslash).
fn unescape(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 3 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 4], 8) {
                out.push(v);
                i += 4;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Parse fstab(5) text into entries. Blank lines and `#` comments are
/// skipped. Swap and `none`-typed entries are excluded — they are not
/// mount targets.
pub fn parse(text: &str) -> Result<Vec<FstabEntry>, FstabError> {
    let mut entries = Vec::new();
    for (idx, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 6 {
            return Err(FstabError::BadLine(idx + 1));
        }
        let fs_type = fields[2].to_lowercase();
        if NON_MOUNT_TYPES.contains(&fs_type.as_str()) {
            continue;
        }
        entries.push(FstabEntry {
            device: unescape(fields[0]),
            mount_point: unescape(fields[1]),
            fs_type,
            options: fields[3].to_string(),
            dump: fields[4].parse().unwrap_or(0),
            pass: fields[5].parse().unwrap_or(0),
        });
    }
    Ok(entries)
}

/// Order entries so every mount point's ancestors come first — e.g.
/// `/` before `/boot`, `/boot` before `/boot/efi`. Sort is by mount-point
/// depth then lexicographically: an ancestor always has fewer `/`
/// separators, or ties only with `/` vs a top-level dir where `/` sorts
/// first anyway. Ties beyond that keep a deterministic order.
pub fn mount_order(entries: &[FstabEntry]) -> Vec<FstabEntry> {
    let mut out: Vec<FstabEntry> = entries.to_vec();
    out.sort_by(|a, b| {
        let da = a.mount_point.matches('/').count();
        let db = b.mount_point.matches('/').count();
        da.cmp(&db).then_with(|| a.mount_point.cmp(&b.mount_point))
    });
    out
}

/// Render an fstab entry back to fstab(5) line format.
pub fn render(e: &FstabEntry) -> String {
    format!(
        "{} {} {} {} {} {}\n",
        e.device, e.mount_point, e.fs_type, e.options, e.dump, e.pass
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_typical_fstab_aaa() {
        // Arrange
        let text = "# comment\n\n/dev/sda1 / ext4 rw,relatime 0 1\nUUID=abc /boot vfat rw 0 2\n";
        // Act
        let entries = parse(text).unwrap();
        // Assert
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].device, "/dev/sda1");
        assert_eq!(entries[1].fs_type, "vfat");
    }

    #[test]
    fn skips_swap_and_comments_aaa() {
        // Arrange
        let text = "/dev/sda2 none swap sw 0 0\n# /swapfile none swap sw 0 0\n";
        // Act
        let entries = parse(text).unwrap();
        // Assert
        assert!(entries.is_empty());
    }

    #[test]
    fn decodes_octal_escapes_aaa() {
        // Arrange
        let text = "/dev/disk/by-label/My\\040Disk /mnt/my\\011dir ext4 rw 0 0\n";
        // Act
        let entries = parse(text).unwrap();
        // Assert
        assert_eq!(entries[0].device, "/dev/disk/by-label/My Disk");
        assert_eq!(entries[0].mount_point, "/mnt/my\tdir");
    }

    #[test]
    fn rejects_malformed_line_aaa() {
        // Arrange / Act / Assert
        assert!(matches!(
            parse("/dev/sda1 / ext4 rw\n"),
            Err(FstabError::BadLine(1))
        ));
    }

    #[test]
    fn mount_order_parents_first_aaa() {
        // Arrange — deliberately scrambled order.
        let entries = parse(
            "/dev/sda3 /boot/efi vfat rw 0 2\n/dev/sda1 / ext4 rw 0 1\n/dev/sda2 /boot ext4 rw 0 2\n",
        )
        .unwrap();
        // Act
        let ordered = mount_order(&entries);
        // Assert — / before /boot before /boot/efi.
        let points: Vec<&str> = ordered.iter().map(|e| e.mount_point.as_str()).collect();
        assert_eq!(points, ["/", "/boot", "/boot/efi"]);
    }

    #[test]
    fn render_roundtrip_aaa() {
        // Arrange
        let entries = parse("/dev/sda1 / ext4 rw,relatime 0 1\n").unwrap();
        // Act / Assert
        assert_eq!(render(&entries[0]), "/dev/sda1 / ext4 rw,relatime 0 1\n");
    }
}
