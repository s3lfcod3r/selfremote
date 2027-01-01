//! Facts about this computer, after the person allowed it. No names of people and no serial numbers.
use std::ffi::CString;
use std::mem::MaybeUninit;

use selfremote_core::assist::{Disk, Facts};

const MOST_DISKS: usize = 16;
/// Pictures of discs and packages, not places to store something.
const NO_DISKS: [&str; 3] = ["squashfs", "iso9660", "udf"];

pub fn collect() -> Facts {
    let read = |path| std::fs::read_to_string(path).unwrap_or_default();
    let (total, free) = memory(&read("/proc/meminfo"));
    let mut places = places(&read("/proc/self/mounts"));
    if places.is_empty() {
        places.push("/".into());
    }
    Facts {
        system: system(&read("/etc/os-release")),
        computer: read("/proc/sys/kernel/hostname").trim().into(),
        processor: processor(&read("/proc/cpuinfo")),
        memory_bytes: total,
        memory_free_bytes: free,
        disks: places.iter().filter_map(|place| space(place)).collect(),
        running_s: running(&read("/proc/uptime")),
    }
}

fn system(os: &str) -> String {
    let field = |name: &str| os.lines().find_map(|l| l.strip_prefix(name)).map(|v| v.trim_matches('"').to_string()).filter(|v| !v.is_empty());
    field("PRETTY_NAME=").or_else(|| field("NAME=")).unwrap_or_else(|| "Linux".into())
}

fn processor(info: &str) -> String {
    info.lines().find_map(|l| l.strip_prefix("model name")?.split_once(':')).map(|(_, name)| name.split_whitespace().collect::<Vec<_>>().join(" ")).unwrap_or_default()
}

/// All of it, and what programs can still get.
fn memory(info: &str) -> (u64, u64) {
    let number = |name: &str| info.lines().find_map(|l| l.strip_prefix(name)?.split_whitespace().next()?.parse::<u64>().ok()).unwrap_or(0) * 1024;
    (number("MemTotal:"), number("MemAvailable:"))
}

fn running(uptime: &str) -> u64 {
    uptime.split('.').next().and_then(|s| s.trim().parse().ok()).unwrap_or(0)
}

/// Where disks of this computer are mounted, each only once. Shares in the network could take forever to answer.
fn places(mounts: &str) -> Vec<String> {
    let mut found: Vec<(&str, String)> = Vec::new();
    for line in mounts.lines() {
        let mut parts = line.split(' ');
        let (Some(device), Some(place), Some(kind)) = (parts.next(), parts.next(), parts.next()) else { continue };
        let is_disk = kind == "zfs" || device.starts_with("/dev/") && !device.starts_with("/dev/loop");
        let is_hidden = ["/boot", "/efi", "/etc", "/snap", "/var/snap"].iter().any(|p| place == *p || place.starts_with(&format!("{p}/")));
        if !is_disk || is_hidden || NO_DISKS.contains(&kind) {
            continue;
        }
        // All parts of a pool share its space.
        let device = if kind == "zfs" { device.split('/').next().unwrap_or(device) } else { device };
        let place = plain(place);
        match found.iter_mut().find(|f| f.0 == device) {
            Some(known) => if place.len() < known.1.len() { known.1 = place },
            None => found.push((device, place)),
        }
    }
    found.sort_by(|a, b| a.1.cmp(&b.1));
    found.into_iter().map(|f| f.1).take(MOST_DISKS).collect()
}

/// The system writes a space in a path as \040.
fn plain(place: &str) -> String {
    [("\\040", " "), ("\\011", "\t"), ("\\012", "\n"), ("\\134", "\\")].iter().fold(place.to_string(), |p, (code, sign)| p.replace(code, sign))
}

/// The path, but without the name of the person it may contain.
fn name(place: &str) -> String {
    let parts: Vec<&str> = place.split('/').filter(|p| !p.is_empty()).collect();
    match parts[..] {
        ["media", _, disk, ..] | ["run", "media", _, disk, ..] => disk.into(),
        ["home", ..] => "/home".into(),
        _ => place.into(),
    }
}

fn space(place: &str) -> Option<Disk> {
    let path = CString::new(place).ok()?;
    let mut all = MaybeUninit::<libc::statvfs>::zeroed();
    // SAFETY: both pointers are valid, and zeros are a valid value.
    let all = unsafe {
        if libc::statvfs(path.as_ptr(), all.as_mut_ptr()) != 0 {
            return None;
        }
        all.assume_init()
    };
    let (total, free) = (all.f_blocks as u64 * all.f_frsize as u64, all.f_bavail as u64 * all.f_frsize as u64);
    (total > 0).then(|| Disk { name: name(place), total_bytes: total, free_bytes: free })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_every_disk_once() {
        let mounts = "proc /proc proc rw 0 0\n/dev/nvme0n1p2 /home btrfs rw 0 0\n/dev/nvme0n1p2 / btrfs rw 0 0\n/dev/nvme0n1p1 /boot/efi vfat rw 0 0\n\
            /dev/loop3 /snap/core/1 squashfs ro 0 0\n//nas/share /mnt/nas cifs rw 0 0\n/dev/sdb1 /media/erika/Mein\\040Stick vfat rw 0 0\ntank/a /data zfs rw 0 0\ntank/b /data/more zfs rw 0 0\n";
        assert_eq!(places(mounts), ["/", "/data", "/media/erika/Mein Stick"]);
    }

    #[test]
    fn says_nothing_about_people() {
        assert_eq!(name("/media/erika/Mein Stick"), "Mein Stick");
        assert_eq!(name("/run/media/erika/USB"), "USB");
        assert_eq!((name("/home/erika"), name("/"), name("/data")), ("/home".into(), "/".into(), "/data".into()));
    }

    #[test]
    fn reads_what_the_system_says() {
        assert_eq!(system("NAME=\"Debian\"\nPRETTY_NAME=\"Debian GNU/Linux 13 (trixie)\"\n"), "Debian GNU/Linux 13 (trixie)");
        assert_eq!(system(""), "Linux");
        assert_eq!(processor("processor\t: 0\nmodel name\t: AMD  Ryzen 7\nmodel name\t: x\n"), "AMD Ryzen 7");
        assert_eq!(memory("MemTotal:       16000 kB\nMemFree:  1 kB\nMemAvailable:    8000 kB\n"), (16_384_000, 8_192_000));
        assert_eq!((running("3725.42 100.00\n"), running("")), (3725, 0));
        let here = collect();
        assert!(here.memory_bytes >= here.memory_free_bytes && !here.disks.is_empty() && here.running_s > 0);
    }
}
