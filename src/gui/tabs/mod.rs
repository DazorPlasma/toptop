//! Individual dashboard tab views for the `zgui` desktop interface.

/// CPU and RAM telemetry tab with live charts and per-core utilization grid.
pub(crate) mod cpu_ram;
/// Disks, mounts, I/O throughput, and interactive storage breakdown tab.
pub(crate) mod disks;
/// System overview dashboard tab.
pub(crate) mod general;
/// GPU telemetry, clocks, thermals, power, and OpenGL stack tab.
pub(crate) mod gpu;
/// Network interfaces and active connections tab.
pub(crate) mod network;
/// Interactive process manager, search, sorting, detail panel, and signaling tab.
pub(crate) mod processes;
