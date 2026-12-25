//! Hardware detection and system profiling.

use crate::types::{CompatibilityTier, GpuVendor, SystemInfo};
use sysinfo::System;
use tracing::info;

#[cfg(windows)]
pub fn windows_memory() -> (u64, u64) {
    let mut system = System::new();
    system.refresh_memory();
    (system.total_memory(), system.available_memory())
}

/// Number of threads to use for CPU-bound LLM / Whisper work.
///
/// Token generation is memory-bandwidth bound and synchronizes all threads on
/// every op, so SMT siblings and slow efficiency cores make it *slower*. Like
/// llama.cpp's own default this counts physical performance cores: on Intel
/// hybrid CPUs (P+E cores) only the P-cores, otherwise all physical cores.
pub fn physical_cores() -> usize {
    use std::sync::OnceLock;
    static CORES: OnceLock<usize> = OnceLock::new();
    *CORES.get_or_init(|| {
        #[cfg(target_os = "linux")]
        if let Some(n) = linux_performance_cores() {
            return n;
        }
        System::new()
            .physical_core_count()
            .filter(|&n| n > 0)
            .or_else(|| std::thread::available_parallelism().ok().map(|n| n.get()))
            .unwrap_or(4)
    })
}

/// Physical P-cores on Intel hybrid CPUs (`/sys/devices/cpu_core/cpus` only
/// exists there). Counts distinct (package, core) pairs so SMT siblings of
/// the same core are counted once.
#[cfg(target_os = "linux")]
fn linux_performance_cores() -> Option<usize> {
    let list = std::fs::read_to_string("/sys/devices/cpu_core/cpus").ok()?;
    let mut cores = std::collections::HashSet::new();
    for part in list.trim().split(',') {
        let (lo, hi) = match part.split_once('-') {
            Some((a, b)) => (a.parse::<usize>().ok()?, b.parse::<usize>().ok()?),
            None => {
                let v = part.parse::<usize>().ok()?;
                (v, v)
            }
        };
        for cpu in lo..=hi {
            let topo = format!("/sys/devices/system/cpu/cpu{}/topology", cpu);
            let core = std::fs::read_to_string(format!("{}/core_id", topo)).ok()?;
            let pkg = std::fs::read_to_string(format!("{}/physical_package_id", topo))
                .unwrap_or_default();
            cores.insert((pkg.trim().to_string(), core.trim().to_string()));
        }
    }
    (!cores.is_empty()).then_some(cores.len())
}

/// Detect system hardware information.
pub fn detect_system_info() -> SystemInfo {
    #[cfg(windows)]
    let sys = {
        let mut system = System::new();
        system.refresh_memory();
        system.refresh_cpu_usage();
        system
    };
    #[cfg(not(windows))]
    let mut sys = System::new_all();
    #[cfg(not(windows))]
    sys.refresh_all();

    // Get RAM info
    let ram_bytes = sys.total_memory();
    let ram_available_bytes = sys.available_memory();

    // Get CPU info
    let cpu_cores = sys.cpus().len() as u32;
    let cpu_name = sys
        .cpus()
        .first()
        .map(|c| c.brand().to_string())
        .unwrap_or_default();

    // Detect GPU (basic detection via environment/known patterns)
    let (gpu_vendor, vram_bytes) = detect_gpu();

    // Get storage info (available space in data directory)
    let storage_available_bytes = get_available_storage();

    let info = SystemInfo {
        ram_bytes,
        ram_available_bytes,
        cpu_cores,
        cpu_name,
        gpu_vendor,
        vram_bytes,
        storage_available_bytes,
    };

    info!(
        "System detected: {} GB RAM ({} GB available), {} cores, GPU: {:?}",
        info.ram_bytes / 1024 / 1024 / 1024,
        info.ram_available_bytes / 1024 / 1024 / 1024,
        info.cpu_cores,
        info.gpu_vendor
    );

    info
}

/// Detect GPU vendor and VRAM.
fn detect_gpu() -> (GpuVendor, Option<u64>) {
    // Check for NVIDIA
    if std::path::Path::new("/dev/nvidia0").exists()
        || std::env::var("CUDA_VISIBLE_DEVICES").is_ok()
    {
        // Try to get VRAM from nvidia-smi
        if let Ok(output) = std::process::Command::new("nvidia-smi")
            .args(["--query-gpu=memory.total", "--format=csv,noheader,nounits"])
            .output()
        {
            if output.status.success() {
                if let Ok(mem_str) = String::from_utf8(output.stdout) {
                    if let Ok(mem_mb) = mem_str.trim().parse::<u64>() {
                        return (GpuVendor::Nvidia, Some(mem_mb * 1024 * 1024));
                    }
                }
            }
        }
        return (GpuVendor::Nvidia, None);
    }

    // Check for AMD
    if std::path::Path::new("/dev/dri/renderD128").exists() {
        // Check if it's AMD by looking for amdgpu
        if let Ok(entries) = std::fs::read_dir("/sys/class/drm") {
            for entry in entries.flatten() {
                let path = entry.path().join("device/vendor");
                if let Ok(vendor) = std::fs::read_to_string(&path) {
                    if vendor.trim() == "0x1002" {
                        // AMD vendor ID
                        return (GpuVendor::Amd, None);
                    }
                }
            }
        }
    }

    // Check for Apple Silicon (macOS with unified memory)
    #[cfg(target_os = "macos")]
    {
        if std::process::Command::new("sysctl")
            .args(["-n", "machdep.cpu.brand_string"])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).contains("Apple"))
            .unwrap_or(false)
        {
            // On Apple Silicon, GPU shares system RAM
            let sys = System::new_all();
            return (GpuVendor::AppleSilicon, Some(sys.total_memory() / 2));
        }
    }

    // Check for Intel Arc
    if let Ok(entries) = std::fs::read_dir("/sys/class/drm") {
        for entry in entries.flatten() {
            let path = entry.path().join("device/vendor");
            if let Ok(vendor) = std::fs::read_to_string(&path) {
                if vendor.trim() == "0x8086" {
                    // Intel vendor ID
                    // Could be integrated or Arc, assume Arc if discrete
                    let device_path = entry.path().join("device/device");
                    if let Ok(device) = std::fs::read_to_string(&device_path) {
                        // Arc GPUs have specific device IDs
                        let device_id = device.trim();
                        if device_id.starts_with("0x56") {
                            return (GpuVendor::IntelArc, None);
                        }
                    }
                }
            }
        }
    }

    (GpuVendor::None, None)
}

/// Get available storage space.
fn get_available_storage() -> u64 {
    let data_dir = dirs::data_local_dir().unwrap_or_else(|| std::path::PathBuf::from("."));

    #[cfg(unix)]
    {
        if let Some(stat) = nix_statfs(&data_dir) {
            return stat;
        }
    }

    #[cfg(not(unix))]
    {
        if let Some(available) = disk_available_for(&data_dir) {
            return available;
        }
    }

    // Fallback: assume 100GB available
    100 * 1024 * 1024 * 1024
}

/// Free space on the disk holding `path`: the disk whose mount point is the
/// longest prefix of the path (e.g. `C:\` for `C:\Users\me\AppData\Local`).
#[cfg(not(unix))]
fn disk_available_for(path: &std::path::Path) -> Option<u64> {
    let disks = sysinfo::Disks::new_with_refreshed_list();
    disks
        .list()
        .iter()
        .filter(|disk| path.starts_with(disk.mount_point()))
        .max_by_key(|disk| disk.mount_point().as_os_str().len())
        .map(|disk| disk.available_space())
}

#[cfg(unix)]
fn nix_statfs(path: &std::path::Path) -> Option<u64> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;

    let path_cstr = CString::new(path.as_os_str().as_bytes()).ok()?;

    // Use libc's `statfs`, which is the correctly-sized struct for this
    // platform. A hand-rolled struct is wrong on macOS (the real `statfs` is
    // ~2 KB — it embeds two MAXPATHLEN name fields), so `statfs()` writing into
    // an undersized buffer smashes the stack.
    let mut stat: libc::statfs = unsafe { std::mem::zeroed() };

    let result = unsafe { libc::statfs(path_cstr.as_ptr(), &mut stat) };

    if result == 0 {
        Some(stat.f_bavail as u64 * stat.f_bsize as u64)
    } else {
        None
    }
}

/// Calculate model compatibility based on system resources.
pub fn calculate_compatibility(
    model_ram_required: u64,
    model_vram_required: Option<u64>,
    system: &SystemInfo,
) -> CompatibilityTier {
    // Check VRAM if GPU is available and model specifies VRAM requirement
    if system.gpu_vendor != GpuVendor::None {
        if let (Some(vram), Some(required)) = (system.vram_bytes, model_vram_required) {
            if required > vram {
                // Falls back to RAM
            } else if required > vram * 80 / 100 {
                return CompatibilityTier::MayBeSlow;
            } else {
                return CompatibilityTier::RunsWell;
            }
        }
    }

    // Check RAM
    let available = system.ram_available_bytes;

    if model_ram_required > available {
        CompatibilityTier::WontFit
    } else if model_ram_required > available * 80 / 100 {
        CompatibilityTier::MayBeSlow
    } else {
        CompatibilityTier::RunsWell
    }
}

/// Live system stats for periodic updates.
#[derive(Debug, Clone)]
pub struct LiveStats {
    /// CPU usage as percentage (0-100)
    pub cpu_percent: f32,
    /// RAM used in bytes
    pub ram_used_bytes: u64,
    /// RAM total in bytes
    pub ram_total_bytes: u64,
    /// Storage available in bytes
    pub storage_available_bytes: u64,
}

/// Get live system stats (lightweight, for periodic updates).
pub fn get_live_stats() -> LiveStats {
    let mut sys = System::new();
    sys.refresh_memory();
    sys.refresh_cpu_usage();

    // CPU usage needs a brief delay to get accurate reading
    std::thread::sleep(std::time::Duration::from_millis(100));
    sys.refresh_cpu_usage();

    let cpu_percent = sys.global_cpu_usage();
    let ram_total = sys.total_memory();
    let ram_available = sys.available_memory();
    let ram_used = ram_total.saturating_sub(ram_available);

    LiveStats {
        cpu_percent,
        ram_used_bytes: ram_used,
        ram_total_bytes: ram_total,
        storage_available_bytes: get_available_storage(),
    }
}

/// Format bytes as human-readable string.
pub fn format_bytes(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;

    if bytes >= GB {
        format!("{:.1} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.1} KB", bytes as f64 / KB as f64)
    } else {
        format!("{} B", bytes)
    }
}

/// Estimate tokens per second based on hardware and model size.
pub fn estimate_tok_per_sec(model_params_billions: f32, system: &SystemInfo) -> f32 {
    // Very rough estimation based on common benchmarks
    // Actual performance varies significantly

    let base_tps = match system.gpu_vendor {
        GpuVendor::Nvidia => 40.0,       // CUDA is fast
        GpuVendor::Amd => 30.0,          // ROCm slightly slower
        GpuVendor::AppleSilicon => 35.0, // Metal is efficient
        GpuVendor::IntelArc => 25.0,     // Newer, less optimized
        GpuVendor::None => 8.0,          // CPU-only baseline
    };

    // Scale inversely with model size
    // 3B model is our baseline, larger models are slower
    let size_factor = 3.0 / model_params_billions;

    // CPU core bonus for CPU inference
    let core_bonus = if system.gpu_vendor == GpuVendor::None {
        (system.cpu_cores as f32 / 8.0).min(2.0)
    } else {
        1.0
    };

    (base_tps * size_factor * core_bonus).max(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_system_info() {
        let info = detect_system_info();
        assert!(info.ram_bytes > 0);
        assert!(info.cpu_cores > 0);
    }

    #[test]
    fn test_format_bytes() {
        assert_eq!(format_bytes(1024), "1.0 KB");
        assert_eq!(format_bytes(1024 * 1024), "1.0 MB");
        assert_eq!(format_bytes(1024 * 1024 * 1024), "1.0 GB");
    }

    #[test]
    fn test_calculate_compatibility() {
        let system = SystemInfo {
            ram_bytes: 16 * 1024 * 1024 * 1024,
            ram_available_bytes: 8 * 1024 * 1024 * 1024,
            cpu_cores: 8,
            cpu_name: "Test CPU".to_string(),
            gpu_vendor: GpuVendor::None,
            vram_bytes: None,
            storage_available_bytes: 100 * 1024 * 1024 * 1024,
        };

        // 4GB model should run well with 8GB available
        assert_eq!(
            calculate_compatibility(4 * 1024 * 1024 * 1024, None, &system),
            CompatibilityTier::RunsWell
        );

        // 7GB model may be slow
        assert_eq!(
            calculate_compatibility(7 * 1024 * 1024 * 1024, None, &system),
            CompatibilityTier::MayBeSlow
        );

        // 10GB model won't fit
        assert_eq!(
            calculate_compatibility(10 * 1024 * 1024 * 1024, None, &system),
            CompatibilityTier::WontFit
        );
    }
}
