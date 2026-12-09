//! sigmaos-eject — eject(1)-compatible CLI.

use sigmaos_eject::*;
use std::env;
use std::fs::File;
use std::os::unix::io::AsRawFd;
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "eject [OPTIONS] [DEVICE|FILE|MOUNTPOINT ...]
Eject removable media.

Options:
  -r            only CD-ROM devices
  -f            force (continue past errors)
  -n            dry run — show what would be ejected
  -q            quiet
  -v            verbose
  -h, --help    show this help
  -V, --version show version
";

fn mounts() -> Vec<(String, String)> {
    std::fs::read_to_string("/proc/self/mounts")
        .map(|d| parse_mounts(&d))
        .unwrap_or_default()
}

fn main() -> ExitCode {
    let mut opts = EjectOptions::default();
    let mut args = Vec::new();
    for a in env::args().skip(1) {
        match a.as_str() {
            "-r" => opts.cdrom_only = true,
            "-f" => opts.force = true,
            "-n" => opts.dry_run = true,
            "-q" => opts.quiet = true,
            "-v" => opts.verbose = true,
            "-h" | "--help" => {
                print!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            "-V" | "--version" => {
                println!("eject 0.1.0 (SigmaOS)");
                return ExitCode::SUCCESS;
            }
            "--" => {}
            _ if a.starts_with('-') && a.len() > 1 => {
                // combined short flags
                if a[1..].chars().all(|c| "rf nqv".contains(c)) {
                    for c in a[1..].chars() {
                        match c {
                            'r' => opts.cdrom_only = true,
                            'f' => opts.force = true,
                            'n' => opts.dry_run = true,
                            'q' => opts.quiet = true,
                            'v' => opts.verbose = true,
                            ' ' => {}
                            _ => {}
                        }
                    }
                } else {
                    eprintln!("eject: invalid option -- '{}'", &a[1..2]);
                    return ExitCode::from(1);
                }
            }
            _ => args.push(a),
        }
    }

    let mnts = mounts();
    let targets = if args.is_empty() {
        vec![match default_target(&opts) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("eject: {e}");
                return ExitCode::from(1);
            }
        }]
    } else {
        match resolve_targets(&args, &mnts) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("eject: {e}");
                return ExitCode::from(1);
            }
        }
    };

    let mut rc = ExitCode::SUCCESS;
    for t in targets {
        if opts.cdrom_only && t.via == "mountpoint" {
            // mountpoint-resolved device may still be cdrom; checked below
        }
        let dev_str = t.device.to_string_lossy().to_string();
        if opts.dry_run {
            if !opts.quiet {
                println!("{dev_str}");
            }
            continue;
        }
        // Unmount any mounted filesystems on the device first.
        let unmounted = unmount_device(&mnts, &t.device);
        if opts.verbose && !unmounted.is_empty() {
            for m in &unmounted {
                eprintln!("eject: unmounted {m}");
            }
        }
        match File::open(Path::new(&dev_str)) {
            Ok(f) => match cdrom_eject(f.as_raw_fd()) {
                Ok(()) => {
                    if opts.verbose && !opts.quiet {
                        eprintln!("ejected {dev_str}");
                    }
                }
                Err(e) => {
                    eprintln!("eject: {e}");
                    if !opts.force {
                        rc = ExitCode::from(1);
                    }
                }
            },
            Err(e) => {
                eprintln!("eject: {dev_str}: {e}");
                if !opts.force {
                    rc = ExitCode::from(1);
                }
            }
        }
    }
    rc
}
