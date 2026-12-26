//! Processes from the kernel, their GPU use from the counters Task Manager reads.

use std::ffi::c_void;
use std::ptr;

use windows_sys::Wdk::System::SystemInformation::{
    NtQuerySystemInformation, SystemProcessInformation,
};
use windows_sys::Win32::System::Performance::{
    PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PdhAddEnglishCounterW,
    PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
};
use windows_sys::core::GUID;

use crate::gpu::Gpu;
use crate::procs::{Lists, Proc, Tracker, gpu_rows};
use crate::win_procs::{gpu_uses, parse_processes};

const ENGINE_PATH: &str = r"\GPU Engine(*)\Utilization Percentage";
/// `Dedicated Usage` can report more than the card holds.
const MEMORY_PATH: &str = r"\GPU Process Memory(*)\Local Usage";
const NVIDIA_VENDOR: u32 = 0x10DE;
const INFO_LENGTH_MISMATCH: i32 = 0xC000_0004_u32 as i32;
const PDH_MORE_DATA: u32 = 0x8000_07D2;

/// Every running process; needs no rights.
fn snapshot() -> Option<Vec<Proc>> {
    // `u64` keeps the buffer aligned for the entries inside.
    let mut buffer = vec![0u64; 64 * 1024];
    // Bounded, because processes may keep appearing between the calls.
    for _ in 0..4 {
        let size = u32::try_from(buffer.len() * 8).ok()?;
        let mut needed = 0;
        // SAFETY: the size passed matches the buffer.
        let status = unsafe {
            NtQuerySystemInformation(
                SystemProcessInformation,
                buffer.as_mut_ptr().cast(),
                size,
                &mut needed,
            )
        };
        if status == INFO_LENGTH_MISMATCH {
            buffer.resize(needed as usize / 8 + 8 * 1024, 0);
            continue;
        }
        if status < 0 {
            return None;
        }
        // SAFETY: the bytes of the same live allocation.
        let bytes =
            unsafe { std::slice::from_raw_parts(buffer.as_ptr().cast::<u8>(), buffer.len() * 8) };
        return Some(parse_processes(bytes, bytes.as_ptr() as usize));
    }
    None
}

/// The two GPU counters in one query.
struct Counters {
    query: PDH_HQUERY,
    engines: Option<PDH_HCOUNTER>,
    memory: Option<PDH_HCOUNTER>,
}

impl Counters {
    fn open() -> Option<Self> {
        // SAFETY: the out pointer is valid.
        let query = unsafe {
            let mut query: PDH_HQUERY = std::mem::zeroed();
            (PdhOpenQueryW(ptr::null(), 0, &mut query) == 0).then_some(query)?
        };
        let add = |path: &str| {
            let path = super::wide(path);
            // SAFETY: `path` is NUL-terminated, the query is open.
            unsafe {
                let mut counter: PDH_HCOUNTER = std::mem::zeroed();
                (PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter) == 0)
                    .then_some(counter)
            }
        };
        Some(Self {
            query,
            engines: add(ENGINE_PATH),
            memory: add(MEMORY_PATH),
        })
    }

    fn collect(&self) -> bool {
        // SAFETY: the query stays open as long as `self`.
        unsafe { PdhCollectQueryData(self.query) == 0 }
    }
}

impl Drop for Counters {
    fn drop(&mut self) {
        // SAFETY: the query is open and not used again.
        unsafe { PdhCloseQuery(self.query) };
    }
}

/// Instance names and values of a wildcard counter.
fn values(counter: PDH_HCOUNTER) -> Option<Vec<(String, f64)>> {
    // Instances may appear between asking for the size and reading, so try again.
    (0..3).find_map(|_| read_values(counter))
}

fn read_values(counter: PDH_HCOUNTER) -> Option<Vec<(String, f64)>> {
    let (mut size, mut count) = (0, 0);
    // SAFETY: a null buffer of size 0 only asks for the size.
    let status = unsafe {
        PdhGetFormattedCounterArrayW(
            counter,
            PDH_FMT_DOUBLE,
            &mut size,
            &mut count,
            ptr::null_mut(),
        )
    };
    if status != PDH_MORE_DATA {
        // Success with nothing to return means no process has this counter.
        return (status == 0).then(Vec::new);
    }
    let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
    let items = buffer.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
    // SAFETY: the buffer is aligned and at least `size` bytes long.
    let status = unsafe {
        PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, items)
    };
    if status != 0 {
        return None;
    }
    // SAFETY: the call filled `count` items, whose names point into `buffer`.
    let items = unsafe { std::slice::from_raw_parts(items, count as usize) };
    let values = items
        .iter()
        // 0 and 1 are "valid data" and "new data".
        .filter(|item| item.FmtValue.CStatus <= 1)
        .map(|item| {
            // SAFETY: the name is NUL-terminated; the value was asked as a double.
            unsafe {
                let length = (0..).take_while(|&i| *item.szName.add(i) != 0).count();
                let name = std::slice::from_raw_parts(item.szName, length);
                (
                    String::from_utf16_lossy(name),
                    item.FmtValue.Anonymous.doubleValue,
                )
            }
        })
        .collect();
    Some(values)
}

/// `DXGI_ADAPTER_DESC`.
#[repr(C)]
struct AdapterDesc {
    description: [u16; 128],
    vendor: u32,
    device: u32,
    subsystem: u32,
    revision: u32,
    dedicated_video_memory: usize,
    dedicated_system_memory: usize,
    shared_system_memory: usize,
    luid_low: u32,
    luid_high: i32,
}

#[link(name = "dxgi")]
unsafe extern "system" {
    fn CreateDXGIFactory(iid: *const GUID, factory: *mut *mut c_void) -> i32;
}

/// Reads entry `index` of a COM object's method table.
///
/// # Safety
/// `object` must be a live COM object with at least `index + 1` methods.
unsafe fn method(object: *mut c_void, index: usize) -> *const c_void {
    unsafe { *(*object.cast::<*const *const c_void>()).add(index) }
}

/// Vendor and LUID of every display adapter.
fn adapters() -> Vec<(u32, u64)> {
    type Release = unsafe extern "system" fn(*mut c_void) -> u32;
    type EnumAdapters = unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32;
    type GetDesc = unsafe extern "system" fn(*mut c_void, *mut AdapterDesc) -> i32;
    // IID_IDXGIFactory
    const FACTORY: GUID = GUID::from_u128(0x7b7166ec_21c7_44ae_b21a_c9ae321ae369);

    let mut found = Vec::new();
    let mut factory = ptr::null_mut();
    // SAFETY: the indices are those of `IUnknown::Release` (2), `IDXGIFactory::EnumAdapters`
    // (7) and `IDXGIAdapter::GetDesc` (8); every object obtained is released once.
    unsafe {
        if CreateDXGIFactory(&FACTORY, &mut factory) < 0 {
            return found;
        }
        let enumerate: EnumAdapters = std::mem::transmute(method(factory, 7));
        for index in 0.. {
            let mut adapter = ptr::null_mut();
            if enumerate(factory, index, &mut adapter) < 0 {
                break;
            }
            let describe: GetDesc = std::mem::transmute(method(adapter, 8));
            let mut desc: AdapterDesc = std::mem::zeroed();
            if describe(adapter, &mut desc) >= 0 {
                let luid = (u64::from(desc.luid_high as u32) << 32) | u64::from(desc.luid_low);
                found.push((desc.vendor, luid));
            }
            let release: Release = std::mem::transmute(method(adapter, 2));
            release(adapter);
        }
        let release: Release = std::mem::transmute(method(factory, 2));
        release(factory);
    }
    found
}

/// Keeps the previous CPU times and the GPU counters between samples.
pub struct ProcessSampler {
    tracker: Tracker,
    /// Adapters whose processes belong on the GPU list.
    luids: Vec<u64>,
    counters: Option<Counters>,
}

impl ProcessSampler {
    pub fn new() -> Self {
        let luids: Vec<u64> = adapters()
            .into_iter()
            .filter(|&(vendor, _)| vendor == NVIDIA_VENDOR)
            .map(|(_, luid)| luid)
            .collect();
        Self {
            tracker: Tracker::default(),
            counters: (!luids.is_empty()).then(Counters::open).flatten(),
            luids,
        }
    }

    pub fn sample(&mut self, _gpu: &Gpu) -> Lists {
        let processes = snapshot();
        let cpu = processes
            .as_deref()
            .zip(super::cpu::read_times())
            .map(|(processes, times)| self.tracker.cpu_rows(processes, times.total()));
        let gpu = self
            .counters
            .as_ref()
            .filter(|counters| counters.collect())
            .and_then(|counters| {
                let engines = counters.engines.and_then(values);
                let memory = counters.memory.and_then(values);
                gpu_uses(engines.as_deref(), memory.as_deref(), &self.luids)
            })
            .map(|uses| gpu_rows(&uses, processes.as_deref().unwrap_or_default()));
        Lists { cpu, gpu }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_names_this_process() {
        let processes = snapshot().expect("process list");
        let own = processes
            .iter()
            .find(|p| p.pid == std::process::id())
            .expect("this process");
        assert!(own.name.starts_with("cgmonitor"), "{:?}", own.name);
        assert!(own.memory > 0 && own.start > 0);
    }

    #[test]
    fn enumerates_display_adapters() {
        // Windows always has at least the basic render adapter.
        assert!(!adapters().is_empty());
    }
}
