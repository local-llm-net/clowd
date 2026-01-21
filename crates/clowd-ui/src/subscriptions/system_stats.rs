use std::time::Duration;

use iced::Subscription;
use iced::time;

use crate::messages::Message;
use crate::state::LiveStats;

/// Subscription for periodic system stats updates
pub fn system_stats_subscription() -> Subscription<Message> {
    // Update system stats every 2 seconds
    time::every(Duration::from_secs(2)).map(|_| {
        // Get live stats
        let stats = get_live_stats();
        tracing::debug!("Stats update: CPU={}, RAM={}, Disk={}", stats.cpu_usage, stats.ram_usage, stats.storage_free);
        Message::SystemStatsUpdated(stats)
    })
}

/// Get current system stats
fn get_live_stats() -> LiveStats {
    use sysinfo::System;

    let mut sys = System::new_all();
    sys.refresh_all();

    let cpu_usage = format!("{:.0}%", sys.global_cpu_usage());

    let total_memory = sys.total_memory();
    let used_memory = sys.used_memory();
    let ram_usage = format!(
        "{:.1} / {:.1} GB",
        used_memory as f64 / 1024.0 / 1024.0 / 1024.0,
        total_memory as f64 / 1024.0 / 1024.0 / 1024.0
    );

    let disks = sysinfo::Disks::new_with_refreshed_list();
    // Try to find root partition, fall back to disk with most available space
    let storage_free = disks
        .iter()
        .filter(|d| {
            let mount = d.mount_point();
            mount == std::path::Path::new("/")
                || mount == std::path::Path::new("C:\\")
                || mount.to_string_lossy().starts_with("/home")
        })
        .map(|d| d.available_space())
        .max()  // Take the largest available
        .or_else(|| {
            // Fall back to any disk with most available space
            disks.iter().map(|d| d.available_space()).max()
        })
        .map(|bytes| format!("{:.1} GB", bytes as f64 / 1024.0 / 1024.0 / 1024.0))
        .unwrap_or_else(|| "N/A".to_string());

    LiveStats {
        cpu_usage,
        ram_usage,
        storage_free,
    }
}
