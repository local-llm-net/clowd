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
    pub cpu_usage: String,
    pub ram_usage: String,
    pub storage_free: String,
}

/// Get static system information
#[tauri::command]
pub fn get_system_info() -> SystemInfo {
    let info = detect_system_info();

    SystemInfo {
        cpu_name: info.cpu_name,
        ram_total: format_bytes(info.ram_bytes),
        ram_available: format_bytes(info.ram_available_bytes),
        gpu_name: format!("{:?}", info.gpu_vendor),
        storage_available: format_bytes(info.storage_available_bytes),
    }
}

/// Get live system statistics
#[tauri::command]
pub fn get_live_stats() -> LiveStats {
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
    let storage_free: u64 = disks.iter()
        .map(|d| d.available_space())
        .sum();

    LiveStats {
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
