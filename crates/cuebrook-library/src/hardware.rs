use std::sync::{LazyLock, Mutex};

use serde::Serialize;
use sysinfo::System;

use crate::lock;

/// What this computer has, and how much of it is in use now.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hardware {
    pub processor: String,
    pub cores: usize,
    pub memory: u64,
    pub free_memory: u64,
    /// From 0 to 100, since the last time someone asked.
    pub busy: f32,
}

pub fn hardware() -> Hardware {
    // Kept between questions, because the use of the processor is what changed since the last one.
    static SYSTEM: LazyLock<Mutex<System>> = LazyLock::new(|| Mutex::new(System::new()));
    let mut system = lock(&SYSTEM);
    system.refresh_memory();
    system.refresh_cpu_all();
    Hardware {
        processor: system.cpus().first().map(|cpu| cpu.brand().trim().to_owned()).unwrap_or_default(),
        cores: std::thread::available_parallelism().map_or(1, usize::from),
        memory: system.total_memory(),
        free_memory: system.available_memory(),
        busy: system.global_cpu_usage(),
    }
}
