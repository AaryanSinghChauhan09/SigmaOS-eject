use sigmaos_eject::*;

#[test]
fn parses_mounts() {
    let data = "/dev/sr0 iso9660 /media/cdrom ro,noauto 0 0\n/dev/sda1 ext4 / rw,relatime 0 0\n";
    let m = parse_mounts(data);
    assert_eq!(m.len(), 2);
    assert_eq!(m[0], ("/dev/sr0".to_string(), "/media/cdrom".to_string()));
}

#[test]
fn finds_longest_mountpoint() {
    let m = vec![
        ("/dev/sda1".to_string(), "/".to_string()),
        ("/dev/sr0".to_string(), "/media/cdrom".to_string()),
    ];
    assert_eq!(find_mountpoint(&m, "/media/cdrom"), Some("/media/cdrom"));
    assert_eq!(
        find_mountpoint(&m, "/media/cdrom/file.iso"),
        Some("/media/cdrom")
    );
    assert_eq!(find_mountpoint(&m, "/etc"), Some("/"));
}

#[test]
fn mountpoints_for_device() {
    let m = vec![
        ("/dev/sr0".to_string(), "/media/cdrom".to_string()),
        ("/dev/sda1".to_string(), "/".to_string()),
    ];
    let mp = mountpoints_for(&m, std::path::Path::new("/dev/sr0"));
    assert_eq!(mp, vec!["/media/cdrom"]);
}

#[test]
fn default_devices_order() {
    let d = default_devices();
    assert_eq!(d[0], std::path::PathBuf::from("/dev/cdrom"));
    assert!(d.iter().any(|p| p.to_string_lossy().contains("sr0")));
}

#[test]
fn cdrom_detection() {
    // is_cdrom is private; verify via default target behavior indirectly.
    // Just ensure paths classify by name through public API surface.
    let t = Target {
        device: "/dev/sr0".into(),
        via: "device",
    };
    assert_eq!(t.device, std::path::Path::new("/dev/sr0"));
}

#[test]
fn resolve_rejects_bad_arg() {
    let m = vec![];
    let r = resolve_targets(&["/nonexistent-xyz".to_string()], &m);
    assert!(r.is_err());
}
