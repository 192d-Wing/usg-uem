//! Hardware + installed-app inventory snapshot.
//!
//! TODO(prod): query Win32_ComputerSystem, Win32_BIOS, Win32_OperatingSystem,
//! Win32_Tpm, Win32_DiskDrive, the registry's Uninstall hive
//! (HKLM + HKCU), and Get-WindowsUpdateLog. For MVP we emit a snapshot
//! with the sentinel values the backend accepts (`None` / empty arrays).

use uem_agent_wire::{HardwareInfo, InventorySnapshot, PlatformInfo};

pub fn collect_platform() -> PlatformInfo {
    PlatformInfo {
        os: std::env::consts::OS.to_string(),
        build: os_build_string(),
        arch: std::env::consts::ARCH.to_string(),
    }
}

pub fn collect_hardware() -> HardwareInfo {
    HardwareInfo {
        hostname: hostname(),
        serial: "UNKNOWN".into(),
        manufacturer: "UNKNOWN".into(),
        model: "UNKNOWN".into(),
    }
}

pub fn collect() -> InventorySnapshot {
    InventorySnapshot {
        tpm_present: None,
        secure_boot: None,
        bitlocker_state: None,
        cpu_model: None,
        cpu_cores: None,
        ram_bytes: None,
        network_adapters: serde_json::json!([]),
        disks: serde_json::json!([]),
        installed_apps: serde_json::json!([]),
        installed_updates: serde_json::json!([]),
    }
}

fn hostname() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "unknown-host".into())
}

fn os_build_string() -> String {
    if cfg!(windows) {
        "10.0.0.0".into()
    } else {
        std::env::var("OSTYPE").unwrap_or_else(|_| "unknown".into())
    }
}
