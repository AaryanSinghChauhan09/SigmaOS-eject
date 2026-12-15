//! SigmaOS-eject — eject(1)-compatible removable media tool.
//!
//! Resolves target block devices from CLI args, mountpoints, or the
//! default `/dev/cdrom` → `/dev/srN` scan, unmounts busy media, and
//! issues the Linux `CDROMEJECT` ioctl. `-r` restricts to CD-ROM
//! devices, `-f` forces past errors, `-n` is a dry run.

#![warn(missing_docs)]

use std::fs;
use std::os::unix::fs::FileTypeExt;
use std::path::{Path, PathBuf};

/// Errors raised by this component.
#[derive(Debug, thiserror::Error)]
pub enum ComponentError {
    /// I/O failure.
    #[error("{0}")]
    Io(#[from] std::io::Error),
    /// No ejectable device found.
    #[error("no ejectable device found")]
    NoDevice,
    /// Device refused to eject.
    #[error("{device}: {reason}")]
    EjectFailed {
        /// Device path.
        device: String,
        /// Reason.
        reason: String,
    },
}

/// Result alias.
pub type ComponentResult<T> = Result<T, ComponentError>;

/// eject option set.
#[derive(Debug, Clone, Default)]
pub struct EjectOptions {
    /// `-r`: only CD-ROM devices.
    pub cdrom_only: bool,
    /// `-f`: force (continue past failures, ignore busy).
    pub force: bool,
    /// `-n`: dry run — print what would happen.
    pub dry_run: bool,
    /// `-q`: quiet.
    pub quiet: bool,
    /// `-v`: verbose.
    pub verbose: bool,
}

/// A resolved target device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    /// Block device path.
    pub device: PathBuf,
    /// How it was resolved (for diagnostics).
    pub via: &'static str,
}

fn is_block_device(p: &Path) -> bool {
    fs::metadata(p)
        .map(|m| m.file_type().is_block_device())
        .unwrap_or(false)
}

fn is_cdrom(p: &Path) -> bool {
    // Heuristic: /dev/sr*, /dev/cdrom, /dev/scd*, ide cdrom names.
    let s = p.to_string_lossy();
    s.contains("/sr") || s.contains("cdrom") || s.contains("/scd")
}

/// Default device candidates in upstream order.
pub fn default_devices() -> Vec<PathBuf> {
    let mut v = vec![PathBuf::from("/dev/cdrom")];
    for i in 0..4 {
        v.push(PathBuf::from(format!("/dev/sr{i}")));
    }
    v
}

/// Parse `/proc/self/mounts` lines into (source, mountpoint) pairs.
pub fn parse_mounts(data: &str) -> Vec<(String, String)> {
    data.lines()
        .filter_map(|l| {
            let mut f = l.split_whitespace();
            let src = f.next()?;
            let _fstype = f.next()?;
            let mnt = f.next()?;
            Some((src.replace("\\040", " "), mnt.replace("\\040", " ")))
        })
        .collect()
}

/// Find the mountpoint that is the longest prefix of `path`.
pub fn find_mountpoint<'a>(mounts: &'a [(String, String)], path: &str) -> Option<&'a str> {
    mounts
        .iter()
        .filter(|(_, m)| {
            path == m.trim_end_matches('/')
                || path.starts_with(&format!("{}/", m.trim_end_matches('/')))
        })
        .max_by_key(|(_, m)| m.len())
        .map(|(_, m)| m.as_str())
}

/// Resolve CLI args to target devices.
///
/// Each arg may be a block device, a mountpoint/directory/file (resolved
/// through `/proc/self/mounts`), or a device name under /dev.
pub fn resolve_targets(
    args: &[String],
    mounts: &[(String, String)],
) -> ComponentResult<Vec<Target>> {
    let mut out = Vec::new();
    for a in args {
        let p = PathBuf::from(a);
        if is_block_device(&p) {
            out.push(Target {
                device: p,
                via: "device",
            });
            continue;
        }
        // Maybe a file/dir on a mounted filesystem.
        if let Ok(canon) = fs::canonicalize(&p) {
            let cs = canon.to_string_lossy().to_string();
            if let Some(mnt) = find_mountpoint(mounts, &cs) {
                if let Some((src, _)) = mounts.iter().find(|(_, m)| m == mnt) {
                    let dev = src.strip_prefix("/dev/").map(|_| src.clone());
                    if let Some(d) = dev {
                        let dp = PathBuf::from(&d);
                        if is_block_device(&dp) {
                            out.push(Target {
                                device: dp,
                                via: "mountpoint",
                            });
                            continue;
                        }
                    }
                }
            }
        }
        // Bare name → try /dev/<name>.
        let dev = PathBuf::from("/dev").join(a);
        if is_block_device(&dev) {
            out.push(Target {
                device: dev,
                via: "device",
            });
            continue;
        }
        return Err(ComponentError::EjectFailed {
            device: a.clone(),
            reason: "no such device or mountpoint".into(),
        });
    }
    Ok(out)
}

/// Devices to eject when no args given: first existing default candidate.
pub fn default_target(opts: &EjectOptions) -> ComponentResult<Target> {
    for d in default_devices() {
        if is_block_device(&d) && (!opts.cdrom_only || is_cdrom(&d)) {
            return Ok(Target {
                device: d,
                via: "default",
            });
        }
    }
    Err(ComponentError::NoDevice)
}

/// Mountpoints currently backed by `device`.
pub fn mountpoints_for<'a>(mounts: &'a [(String, String)], device: &Path) -> Vec<&'a str> {
    let ds = device.to_string_lossy();
    mounts
        .iter()
        .filter(|(src, _)| src == &ds)
        .map(|(_, m)| m.as_str())
        .collect()
}

/// Issue CDROMEJECT ioctl on an open fd. Safe wrapper kept thin.
pub fn cdrom_eject(fd: std::os::unix::io::RawFd) -> ComponentResult<()> {
    const CDROMEJECT: libc::c_ulong = 0x5306;
    let rc = unsafe { libc::ioctl(fd, CDROMEJECT, std::ptr::null_mut::<libc::c_void>()) };
    if rc < 0 {
        return Err(ComponentError::EjectFailed {
            device: format!("fd {fd}"),
            reason: std::io::Error::last_os_error().to_string(),
        });
    }
    Ok(())
}

/// Detach-unmount all mountpoints backed by `device`.
pub fn unmount_device(mounts: &[(String, String)], device: &Path) -> Vec<String> {
    let mut done = Vec::new();
    for mnt in mountpoints_for(mounts, device) {
        let c = std::ffi::CString::new(mnt).unwrap_or_default();
        let rc = unsafe { libc::umount2(c.as_ptr(), libc::MNT_DETACH) };
        if rc == 0 {
            done.push(mnt.to_string());
        }
    }
    done
}
