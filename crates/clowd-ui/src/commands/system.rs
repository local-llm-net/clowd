//! System information commands

use serde::Serialize;
use sysinfo::System;

use clowd_core::hardware::detect_system_info;

/// System information returned to the frontend
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemInfo {
    pub cpu_name: String,
    pub ram_total: String,
    pub ram_available: String,
    pub gpu_name: String,
    pub storage_available: String,
}

/// Live system statistics
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveStats {
    #[cfg(windows)]
    pub auto_threads: i32,
    #[cfg(windows)]
    pub auto_prompt_threads: i32,
    #[cfg(windows)]
    pub auto_profile: &'static str,
    pub cpu_usage: String,
    pub ram_usage: String,
    pub storage_free: String,
}

/// Get static system information
#[cfg_attr(windows, tauri::command(async))]
#[cfg_attr(not(windows), tauri::command)]
pub fn get_system_info() -> SystemInfo {
    let info = detect_system_info();

    SystemInfo {
        cpu_name: info.cpu_name,
        ram_total: format_bytes(info.ram_bytes),
        ram_available: format_bytes(info.ram_available_bytes),
        #[cfg(not(windows))]
        gpu_name: format!("{:?}", info.gpu_vendor),
        #[cfg(windows)]
        gpu_name: super::windows::adapters().to_owned(),
        storage_available: format_bytes(info.storage_available_bytes),
    }
}

/// Get live system statistics
#[tauri::command]
pub fn get_live_stats() -> LiveStats {
    #[cfg(windows)]
    static SAMPLER: std::sync::LazyLock<std::sync::Mutex<System>> =
        std::sync::LazyLock::new(|| std::sync::Mutex::new(System::new()));
    #[cfg(windows)]
    let mut sys = SAMPLER.lock().unwrap_or_else(|e| e.into_inner());
    #[cfg(windows)]
    let first = sys.cpus().is_empty();
    #[cfg(not(windows))]
    let mut sys = System::new();
    sys.refresh_memory();
    sys.refresh_cpu_all();

    let total_mem = sys.total_memory();
    let used_mem = sys.used_memory();
    let ram_percent = if total_mem > 0 {
        (used_mem as f64 / total_mem as f64 * 100.0) as u32
    } else {
        0
    };

    // Get disk info
    let disks = sysinfo::Disks::new_with_refreshed_list();
    let storage_free: u64 = disks.iter().map(|d| d.available_space()).sum();

    #[cfg(windows)]
    let profile = super::windows::current_profile();
    LiveStats {
        #[cfg(windows)]
        auto_threads: profile.generation,
        #[cfg(windows)]
        auto_prompt_threads: profile.prompt,
        #[cfg(windows)]
        auto_profile: profile.name,
        #[cfg(windows)]
        cpu_usage: if first {
            "—".into()
        } else {
            format!("{}%", sys.global_cpu_usage() as u32)
        },
        #[cfg(not(windows))]
        cpu_usage: format!("{}%", sys.global_cpu_usage() as u32),
        ram_usage: format!("{}%", ram_percent),
        storage_free: format_bytes(storage_free),
    }
}

/// Format bytes to human readable string
fn format_bytes(bytes: u64) -> String {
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
