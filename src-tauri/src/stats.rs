//! A light sample of the PC, pushed to the orb every couple of seconds.
//!
//! GPU temperature on an AMD RX 6600 is not available through a normal
//! user-mode API. `sysinfo` reports it only when the OS already exposes a
//! sensor. Otherwise the ring shows disk use instead, and the tooltip says so.

use serde::Serialize;
use sysinfo::{Components, Disks, System};
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PcStatus {
    pub cpu: f32,
    pub ram: f32,
    pub disk: f32,
    pub gpu_temp: Option<f32>,
    /// Empty when a GPU temperature was found.
    pub gpu_note: String,
}

pub fn sample(system: &mut System, disks: &mut Disks, components: &mut Components) -> PcStatus {
    system.refresh_cpu_usage();
    system.refresh_memory();
    disks.refresh(true);
    components.refresh(true);

    let cpu = system.global_cpu_usage();
    let total = system.total_memory().max(1);
    let ram = (system.used_memory() as f32 / total as f32) * 100.0;

    let mut disk_total = 0u64;
    let mut disk_available = 0u64;
    for disk in disks.list() {
        // The biggest volume is the one the user cares about (the system drive).
        if disk.total_space() > disk_total {
            disk_total = disk.total_space();
            disk_available = disk.available_space();
        }
    }
    let disk = if disk_total == 0 {
        0.0
    } else {
        ((disk_total.saturating_sub(disk_available)) as f32 / disk_total as f32) * 100.0
    };

    let mut gpu_temp = None;
    for component in components.iter() {
        let label = component.label().to_lowercase();
        let looks_like_gpu = label.contains("gpu")
            || label.contains("radeon")
            || label.contains("rx 6600")
            || label.contains("amd");
        if looks_like_gpu {
            if let Some(temp) = component.temperature() {
                gpu_temp = Some(temp);
                break;
            }
        }
    }
    let gpu_note = if gpu_temp.is_some() {
        String::new()
    } else {
        "GPU temperature isn't available without an AMD tool.".into()
    };

    PcStatus {
        cpu,
        ram,
        disk,
        gpu_temp,
        gpu_note,
    }
}

pub fn start(app: AppHandle) {
    thread::spawn(move || {
        // The first CPU reading is always 0. Take one, wait, then loop.
        let mut system = System::new();
        let mut disks = Disks::new_with_refreshed_list();
        let mut components = Components::new_with_refreshed_list();
        system.refresh_cpu_usage();
        thread::sleep(Duration::from_millis(400));
        let mut announced_hot = false;
        loop {
            let status = sample(&mut system, &mut disks, &mut components);
            let hot = status.cpu >= 90.0 || status.ram >= 92.0 || status.gpu_temp.unwrap_or(0.0) >= 90.0;
            if hot && !announced_hot {
                announced_hot = true;
                crate::notify(
                    &app,
                    "Sidekix",
                    &format!(
                        "PC is working hard. CPU {:.0}%, RAM {:.0}%.",
                        status.cpu, status.ram
                    ),
                );
                let _ = app.emit("orb-alert", true);
            } else if !hot {
                announced_hot = false;
            }
            let _ = app.emit("pc-status", &status);
            thread::sleep(Duration::from_millis(2500));
        }
    });
}
