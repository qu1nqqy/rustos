// Управление памятью: таблицы страниц и физические фреймы (paging),
// куча ядра (allocator)

pub mod allocator;

use bootloader::bootinfo::{MemoryMap, MemoryRegionType};
use core::sync::atomic::{AtomicU64, Ordering};

static USABLE_BYTES: AtomicU64 = AtomicU64::new(0);

pub fn record_memory_map(map: &MemoryMap) {
    let bytes = map
        .iter()
        .filter(|region| region.region_type == MemoryRegionType::Usable)
        .map(|region| region.range.end_addr() - region.range.start_addr())
        .sum();
    USABLE_BYTES.store(bytes, Ordering::Relaxed);
}

pub fn usable_bytes() -> u64 {
    USABLE_BYTES.load(Ordering::Relaxed)
}

pub mod paging;
