use crate::models::*;
use std::time::{Duration, Instant};
use sysinfo::{Disks, ProcessRefreshKind, ProcessesToUpdate, System};
use tokio::sync::watch;

#[derive(Clone)]
pub struct Snapshot {
    pub info: InfoDto,
    pub usage: UsageDto,
    pub uptime: UptimeDto,
    pub sampled: Instant,
}

pub struct SystemMonitor {
    sys: System,
    disks: Disks,
    storage: Vec<(String, u64, u64)>,
    hardware_model: String,
    operating_system: String,
}

impl SystemMonitor {
    pub fn start() -> Result<watch::Receiver<Snapshot>, String> {
        let mut monitor = Self::new()?;
        let (tx, rx) = watch::channel(monitor.snapshot());
        std::thread::spawn(move || {
            let mut last_inventory = Instant::now();
            while !tx.is_closed() {
                std::thread::sleep(Duration::from_secs(1));
                if last_inventory.elapsed() >= Duration::from_secs(10) {
                    monitor.sys.refresh_cpu_all();
                    Self::refresh_processes(&mut monitor.sys);
                    monitor.disks.refresh(true);
                    monitor.storage =
                        Self::get_filtered_disks(&monitor.disks, &monitor.hardware_model);
                    last_inventory = Instant::now();
                } else {
                    monitor.sys.refresh_cpu_usage();
                }
                monitor.sys.refresh_memory();
                if tx.send(monitor.snapshot()).is_err() {
                    break;
                }
            }
        });
        Ok(rx)
    }

    fn refresh_processes(sys: &mut System) {
        sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().without_tasks(),
        );
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            info: self.get_info(),
            usage: self.get_usage(),
            uptime: self.get_uptime(),
            sampled: Instant::now(),
        }
    }

    fn new() -> Result<Self, String> {
        let mut sys =
            System::new().map_err(|e| format!("Cannot initialize system monitor: {e}"))?;
        sys.refresh_cpu_all();
        sys.refresh_memory();
        Self::refresh_processes(&mut sys);
        let disks = Disks::new_with_refreshed_list()
            .map_err(|e| format!("Cannot initialize disk monitor: {e}"))?;
        let hardware_model = Self::get_hardware_storage_model();
        let storage = Self::get_filtered_disks(&disks, &hardware_model);
        Ok(Self {
            sys,
            disks,
            storage,
            hardware_model,
            operating_system: Self::get_os_info(),
        })
    }

    // Count mounted filesystems once, including bind mounts under different paths.
    fn filesystem_id(disk: &sysinfo::Disk) -> String {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if let Ok(meta) = std::fs::metadata(disk.mount_point()) {
                return format!("dev:{}", meta.dev());
            }
        }
        format!("mount:{}", disk.mount_point().display())
    }

    fn is_mac_root(path: &std::path::Path, fs: &std::ffi::OsStr, source: &std::ffi::OsStr) -> bool {
        path == std::path::Path::new("/host/mnt/mac") && fs == "virtiofs" && source == "mac"
    }

    /// Get list of active, unique, non-virtual disks.
    fn get_filtered_disks(disks: &Disks, hardware_model: &str) -> Vec<(String, u64, u64)> {
        // OrbStack exports the Mac root and aliases of its directories alongside
        // the VM backing store. Only the root share represents the Mac capacity.
        if let Some(root) = disks.iter().find(|disk| {
            Self::is_mac_root(disk.mount_point(), disk.file_system(), disk.name())
                && disk.total_space() > 0
        }) {
            return vec![(
                "Mac storage".into(),
                root.total_space(),
                root.available_space(),
            )];
        }

        let mut unique_disks = std::collections::HashSet::new();
        let mut result = Vec::new();

        for disk in disks {
            let fs = disk.file_system().to_string_lossy().to_lowercase();

            // Ignore virtual file systems to prevent double counting in Docker
            if fs == "overlay"
                || fs == "tmpfs"
                || fs == "devtmpfs"
                || fs == "shm"
                || fs == "squashfs"
            {
                continue;
            }

            let total = disk.total_space();
            if total > 0 && unique_disks.insert(Self::filesystem_id(disk)) {
                let name = if result.is_empty() && hardware_model != "Undefined" {
                    hardware_model.to_owned()
                } else {
                    disk.name().to_string_lossy().into_owned()
                };
                result.push((name, total, disk.available_space()));
            }
        }
        result
    }

    fn get_converted_capacity(bytes: u64) -> String {
        let bytes_f64 = bytes as f64;
        let mib = 1048576.0; // 1024^2
        let gib = 1073741824.0; // 1024^3
        let tib = 1099511627776.0; // 1024^4

        if (bytes_f64 / mib) > 999.0 {
            if (bytes_f64 / gib) > 999.0 {
                format!("{:.1} TiB", bytes_f64 / tib)
            } else {
                format!("{} GiB", (bytes_f64 / gib).round())
            }
        } else {
            format!("{} MiB", (bytes_f64 / mib).round())
        }
    }

    /// Try to determine the physical hardware model of the main storage drive
    fn get_hardware_storage_model() -> String {
        #[cfg(target_os = "windows")]
        {
            if let Ok(output) = std::process::Command::new("wmic")
                .args(["diskdrive", "get", "model"])
                .output()
            {
                let stdout = String::from_utf8_lossy(&output.stdout);
                let mut lines = stdout.lines().map(|l| l.trim()).filter(|l| !l.is_empty());
                lines.next(); // Skip "Model" header
                if let Some(model) = lines.next() {
                    return model.to_string();
                }
            }
        }

        #[cfg(target_os = "linux")]
        {
            if let Ok(entries) = std::fs::read_dir("/sys/block") {
                for entry in entries.flatten() {
                    let name = entry.file_name();
                    let name_str = name.to_string_lossy();
                    if name_str.starts_with("loop")
                        || name_str.starts_with("ram")
                        || name_str.starts_with("fd")
                        || name_str.starts_with("sr")
                    {
                        continue;
                    }
                    let model_path = entry.path().join("device/model");
                    if let Ok(model) = std::fs::read_to_string(model_path) {
                        let trimmed = model.trim().to_string();
                        if !trimmed.is_empty() {
                            return trimmed;
                        }
                    }
                }
            }
        }

        #[cfg(target_os = "macos")]
        {
            if let Ok(output) = std::process::Command::new("system_profiler")
                .args(["SPStorageDataType"])
                .output()
            {
                let stdout = String::from_utf8_lossy(&output.stdout);
                for line in stdout.lines() {
                    let trimmed = line.trim();
                    if trimmed.starts_with("Device Name:") || trimmed.starts_with("Media Name:") {
                        let parts: Vec<&str> = trimmed.split(':').collect();
                        if parts.len() == 2 {
                            let model = parts[1].trim().to_string();
                            if !model.is_empty() && model != "APPLE SSD" {
                                return model;
                            }
                        }
                    }
                }
            }
        }

        "Undefined".to_string()
    }

    fn os_release_label(content: &str) -> Option<String> {
        let field = |key: &str| {
            content
                .lines()
                .filter_map(|line| line.split_once('='))
                .find(|(name, _)| name.trim() == key)
                .map(|(_, value)| value.trim().trim_matches(['"', '\'']).trim())
                .filter(|value| !value.is_empty())
        };
        if let Some(label) = field("PRETTY_NAME") {
            return Some(label.to_owned());
        }
        let name = field("NAME")?;
        Some(match field("VERSION_ID") {
            Some(version) => format!("{name} {version}"),
            None => name.to_owned(),
        })
    }

    fn get_os_info() -> String {
        if let Ok(content) = std::fs::read_to_string("/host/etc/os-release")
            && let Some(label) = Self::os_release_label(&content)
        {
            return label;
        }

        let mut os_name = System::name().unwrap_or_else(|_| "Unknown".to_string());
        if os_name == "Darwin" || os_name == "Mac OS" || os_name == "Mac OS X" {
            os_name = "macOS".to_string();
        }

        let os_version = System::os_version().unwrap_or_default();
        format!("{os_name} {os_version}").trim().to_string()
    }

    /// Get static hardware information.
    pub fn get_info(&self) -> InfoDto {
        let sys = &self.sys;

        let (cpu_name, cpu_freq) = if let Some(cpu) = sys.cpus().first() {
            let cpu_brand = cpu
                .brand()
                .split('@')
                .next()
                .unwrap_or("Unknown")
                .trim()
                .to_string();
            let name = if cpu_brand.is_empty() {
                cpu.name().to_string()
            } else {
                cpu_brand
            };
            let freq = format!("{:.1} GHz", cpu.frequency() as f64 / 1000.0);
            (name, freq)
        } else {
            ("Unknown CPU".to_string(), "0.0 GHz".to_string())
        };

        let core_count = sys.cpus().len();
        let core_count_str = format!(
            "{} {}",
            core_count,
            if core_count == 1 { "Core" } else { "Cores" }
        );
        let cpu_bit_depth = if cfg!(target_pointer_width = "64") {
            "64-bit"
        } else {
            "32-bit"
        }
        .to_string();

        let processor = ProcessorDto {
            name: cpu_name,
            core_count: core_count_str,
            clock_speed: cpu_freq,
            bit_depth: cpu_bit_depth.clone(),
        };

        let total_ram_bytes = sys.total_memory();
        let total_ram_formatted = format!("{} RAM", Self::get_converted_capacity(total_ram_bytes));

        let proc_count = sys.processes().len();
        let proc_count_str = format!(
            "{} {}",
            proc_count,
            if proc_count > 1 { "Procs" } else { "Proc" }
        );

        let machine = MachineDto {
            operating_system: self.operating_system.clone(),
            total_ram: total_ram_formatted,
            ram_type_or_os_bit_depth: cpu_bit_depth.clone(), // sysinfo doesn't easily provide RAM DDR generation, fallback to bit-depth like Java version
            proc_count: proc_count_str,
        };

        let filtered = &self.storage;
        let total_storage_bytes = filtered
            .iter()
            .fold(0u64, |sum, (_, total, _)| sum.saturating_add(*total));
        let disk_count = filtered.len();

        let storage_total_formatted = format!(
            "{} Total",
            Self::get_converted_capacity(total_storage_bytes)
        );
        let disk_count_str = format!(
            "{} {}",
            disk_count,
            if disk_count == 1 { "Disk" } else { "Disks" }
        );

        // Sysinfo changed Windows swap behavior recently: it now returns ONLY the swap/paging file size
        // directly in `sys.total_swap()`! My manual subtraction of physical RAM broke it and caused it to show 0.
        let swap_bytes = sys.total_swap();

        let swap_amount = format!("{} Swap", Self::get_converted_capacity(swap_bytes));

        let storage = StorageDto {
            main_storage: filtered
                .first()
                .map(|(name, _, _)| name.clone())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "Disk".into()),
            total: storage_total_formatted,
            disk_count: disk_count_str,
            swap_amount,
        };

        InfoDto {
            processor,
            machine,
            storage,
        }
    }

    /// Get current dynamic hardware usage (CPU, RAM, Storage).
    pub fn get_usage(&self) -> UsageDto {
        let sys = &self.sys;

        let cpu_usage: f32 = sys.global_cpu_usage();

        let total_ram = sys.total_memory();
        let used_ram = sys.used_memory();
        let ram_usage = if total_ram > 0 {
            ((used_ram as f64 / total_ram as f64) * 100.0).round() as i32
        } else {
            0
        };

        let storage_usage = Self::storage_usage(&self.storage);

        UsageDto {
            processor: cpu_usage.round() as i32,
            ram: ram_usage,
            storage: storage_usage,
        }
    }

    fn storage_usage(storage: &[(String, u64, u64)]) -> i32 {
        let total: u128 = storage.iter().map(|(_, t, _)| u128::from(*t)).sum();
        let used: u128 = storage
            .iter()
            .map(|(_, t, a)| u128::from(t.saturating_sub(*a)))
            .sum();
        (used * 100 + total / 2).checked_div(total).unwrap_or(0) as i32
    }

    /// Get system uptime.
    pub fn get_uptime(&self) -> UptimeDto {
        let uptime_secs = System::uptime().unwrap_or(0);

        let days = uptime_secs / 86400;
        let hours = (uptime_secs % 86400) / 3600;
        let minutes = (uptime_secs % 3600) / 60;
        let seconds = uptime_secs % 60;

        UptimeDto {
            days: format!("{days:02}"),
            hours: format!("{hours:02}"),
            minutes: format!("{minutes:02}"),
            seconds: format!("{seconds:02}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_os_labels() {
        for (text, expected) in [
            ("PRETTY_NAME=\"OrbStack\"", Some("OrbStack")),
            (
                "NAME=Linux\nPRETTY_NAME='Linux Mint 22'",
                Some("Linux Mint 22"),
            ),
            (
                "PRETTY_NAME=\"\"\nNAME=Linux\nVERSION_ID=13",
                Some("Linux 13"),
            ),
            ("NAME=Linux", Some("Linux")),
            ("VERSION_ID=13", None),
        ] {
            assert_eq!(SystemMonitor::os_release_label(text).as_deref(), expected);
        }
    }

    #[test]
    fn mac_root_excludes_aliases_and_vm_disks() {
        let mounts = [
            ("/host/Users", "virtiofs", "mac"),
            ("/host/mnt/mac/System", "virtiofs", "mac"),
            ("/host/mnt/mac", "virtiofs", "mac"),
            ("/host/mnt/mac", "ext4", "/dev/sda1"),
            ("/host/opt/orbstack-guest/data", "btrfs", "/dev/vdb1"),
        ];
        let selected: Vec<_> = mounts
            .into_iter()
            .filter(|&(path, fs, source)| {
                SystemMonitor::is_mac_root(path.as_ref(), fs.as_ref(), source.as_ref())
            })
            .collect();
        assert_eq!(selected, [("/host/mnt/mac", "virtiofs", "mac")]);
    }

    #[test]
    fn storage_bounds() {
        assert_eq!(SystemMonitor::storage_usage(&[]), 0);
        assert_eq!(SystemMonitor::storage_usage(&[("a".into(), 0, 0)]), 0);
        assert_eq!(SystemMonitor::storage_usage(&[("a".into(), 8, 7)]), 13);
        assert_eq!(SystemMonitor::storage_usage(&[("a".into(), 10, 11)]), 0);
        assert_eq!(
            SystemMonitor::storage_usage(&[("a".into(), 100, 50), ("b".into(), 300, 50)]),
            75
        );
    }

    #[test]
    fn test_system_monitor() {
        let monitor = SystemMonitor::new().unwrap();

        let info = monitor.get_info();
        assert!(!info.processor.name.is_empty());
        assert!(!info.machine.operating_system.is_empty());

        let usage = monitor.get_usage();
        assert!(usage.processor >= 0 && usage.processor <= 100);
        assert!(usage.ram >= 0 && usage.ram <= 100);
        assert!(usage.storage >= 0 && usage.storage <= 100);

        let uptime = monitor.get_uptime();
        assert!(!uptime.days.is_empty());
        assert!(!uptime.hours.is_empty());
        assert!(!uptime.minutes.is_empty());
        assert!(!uptime.seconds.is_empty());
    }
}
