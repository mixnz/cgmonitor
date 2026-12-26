//! Decoding of the Windows process data, kept here so it is testable anywhere.

use std::collections::HashMap;

use crate::procs::{GpuUse, Proc};

// Offsets in the 64-bit `SYSTEM_PROCESS_INFORMATION`.
const NEXT_ENTRY: usize = 0;
const PRIVATE_WORKING_SET: usize = 8;
const CREATE_TIME: usize = 32;
const USER_TIME: usize = 40;
const KERNEL_TIME: usize = 48;
const NAME_LENGTH: usize = 56;
const NAME_POINTER: usize = 64;
const PROCESS_ID: usize = 80;
/// Bytes of an entry that are read.
const ENTRY_SIZE: usize = 88;

fn bytes<const N: usize>(buffer: &[u8], offset: usize) -> Option<[u8; N]> {
    buffer.get(offset..offset.checked_add(N)?)?.try_into().ok()
}

fn long(entry: &[u8], offset: usize) -> u64 {
    bytes(entry, offset).map_or(0, u64::from_le_bytes)
}

/// Walks the list from `NtQuerySystemInformation`; `base` is the address of `buffer`,
/// which the name pointers refer to.
pub fn parse_processes(buffer: &[u8], base: usize) -> Vec<Proc> {
    let mut processes = Vec::new();
    let mut offset = 0;
    while let Some(entry) = buffer.get(offset..).filter(|e| e.len() >= ENTRY_SIZE) {
        let pid = long(entry, PROCESS_ID) as u32;
        // PID 0 is the idle time of the processors.
        if pid != 0 {
            processes.push(Proc {
                pid,
                start: long(entry, CREATE_TIME),
                name: name(buffer, base, entry).unwrap_or_else(|| "?".to_string()),
                time: long(entry, USER_TIME).saturating_add(long(entry, KERNEL_TIME)),
                memory: long(entry, PRIVATE_WORKING_SET),
            });
        }
        match bytes(entry, NEXT_ENTRY).map(u32::from_le_bytes) {
            Some(next) if next > 0 => offset += next as usize,
            _ => break,
        }
    }
    processes
}

fn name(buffer: &[u8], base: usize, entry: &[u8]) -> Option<String> {
    let length = usize::from(u16::from_le_bytes(bytes(entry, NAME_LENGTH)?));
    let start = (long(entry, NAME_POINTER) as usize).checked_sub(base)?;
    let units: Vec<u16> = buffer
        .get(start..start.checked_add(length)?)?
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect();
    let name = String::from_utf16_lossy(&units);
    let name = name.strip_suffix(".exe").unwrap_or(&name);
    (!name.is_empty()).then(|| name.to_string())
}

/// The parts of a GPU counter instance such as
/// `pid_1_luid_0x00000000_0x0000A001_phys_0_eng_0_engtype_3D`.
struct Instance<'a> {
    pid: u32,
    luid: u64,
    engine: &'a str,
}

fn parse_instance(name: &str) -> Option<Instance<'_>> {
    let (pid, rest) = name.strip_prefix("pid_")?.split_once("_luid_0x")?;
    let (high, rest) = rest.split_once("_0x")?;
    let (low, rest) = rest.split_once('_')?;
    let high = u32::from_str_radix(high, 16).ok()?;
    let low = u32::from_str_radix(low, 16).ok()?;
    Some(Instance {
        pid: pid.parse().ok()?,
        luid: (u64::from(high) << 32) | u64::from(low),
        engine: rest.split_once("engtype_").map_or("", |(_, engine)| engine),
    })
}

/// The counters that belong to one of the adapters in `luids`.
fn ours<'a>(values: Option<&'a [(String, f64)]>, luids: &[u64]) -> Vec<(Instance<'a>, f64)> {
    values
        .unwrap_or_default()
        .iter()
        .filter_map(|(name, value)| Some((parse_instance(name)?, *value)))
        .filter(|(instance, _)| luids.contains(&instance.luid))
        .collect()
}

/// GPU use per process on the adapters in `luids`, from the two counter lists.
/// Usage is summed per engine type and the busiest type counts, as Task Manager does.
pub fn gpu_uses(
    engines: Option<&[(String, f64)]>,
    memory: Option<&[(String, f64)]>,
    luids: &[u64],
) -> Option<Vec<GpuUse>> {
    if engines.is_none() && memory.is_none() {
        return None;
    }
    let mut per_engine: HashMap<(u32, &str), f64> = HashMap::new();
    for (instance, value) in ours(engines, luids) {
        *per_engine
            .entry((instance.pid, instance.engine))
            .or_default() += value;
    }
    let mut usage: HashMap<u32, f64> = HashMap::new();
    for ((pid, _), value) in per_engine {
        let busiest = usage.entry(pid).or_default();
        *busiest = busiest.max(value);
    }
    let mut used: HashMap<u32, f64> = HashMap::new();
    for (instance, value) in ours(memory, luids) {
        *used.entry(instance.pid).or_default() += value;
    }
    let mut pids: Vec<u32> = usage.keys().chain(used.keys()).copied().collect();
    pids.sort_unstable();
    pids.dedup();
    let uses = pids.into_iter().filter_map(|pid| {
        let percent = usage.get(&pid).copied().unwrap_or(0.0).min(100.0);
        let size = used.get(&pid).copied().unwrap_or(0.0);
        // Most processes have counters that never leave zero.
        (percent > 0.0 || size > 0.0).then(|| GpuUse {
            pid,
            usage: engines.map(|_| percent as f32),
            memory: memory.map(|_| size as u64),
        })
    });
    Some(uses.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: usize = 0x1000;

    /// Appends one entry followed by its name, as Windows lays them out.
    fn push(buffer: &mut Vec<u8>, pid: u64, name: &str, last: bool) {
        let start = buffer.len();
        let units: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let size = (ENTRY_SIZE + units.len()).next_multiple_of(8);
        buffer.resize(start + size, 0);
        let mut put = |offset: usize, value: &[u8]| {
            buffer[start + offset..start + offset + value.len()].copy_from_slice(value);
        };
        put(
            NEXT_ENTRY,
            &(if last { 0 } else { size as u32 }).to_le_bytes(),
        );
        put(PRIVATE_WORKING_SET, &4096u64.to_le_bytes());
        put(CREATE_TIME, &77u64.to_le_bytes());
        put(USER_TIME, &200u64.to_le_bytes());
        put(KERNEL_TIME, &100u64.to_le_bytes());
        put(NAME_LENGTH, &(units.len() as u16).to_le_bytes());
        put(
            NAME_POINTER,
            &((BASE + start + ENTRY_SIZE) as u64).to_le_bytes(),
        );
        put(PROCESS_ID, &pid.to_le_bytes());
        put(ENTRY_SIZE, &units);
    }

    #[test]
    fn reads_every_entry_but_idle() {
        let mut buffer = Vec::new();
        push(&mut buffer, 0, "", false);
        push(&mut buffer, 4, "System", false);
        push(&mut buffer, 42, "python.exe", true);
        let processes = parse_processes(&buffer, BASE);
        assert_eq!(processes.len(), 2);
        assert_eq!(processes[0].name, "System");
        assert_eq!(
            processes[1],
            Proc {
                pid: 42,
                start: 77,
                name: "python".to_string(),
                time: 300,
                memory: 4096,
            }
        );
    }

    #[test]
    fn broken_buffers_do_not_panic() {
        let mut buffer = Vec::new();
        push(&mut buffer, 4, "System", false);
        // The next entry is missing and the name lies outside.
        assert_eq!(parse_processes(&buffer, BASE).len(), 1);
        assert_eq!(parse_processes(&buffer, BASE * 2)[0].name, "?");
        assert_eq!(parse_processes(&buffer[..40], BASE), []);
    }

    fn counters(values: &[(&str, f64)]) -> Vec<(String, f64)> {
        values
            .iter()
            .map(|&(name, value)| (name.to_string(), value))
            .collect()
    }

    const NVIDIA: u64 = 0xa001;

    #[test]
    fn takes_the_busiest_engine_type_and_sums_memory() {
        let engines = counters(&[
            (
                "pid_1_luid_0x00000000_0x0000A001_phys_0_eng_0_engtype_3D",
                10.0,
            ),
            (
                "pid_1_luid_0x00000000_0x0000A001_phys_0_eng_1_engtype_Copy",
                20.0,
            ),
            (
                "pid_1_luid_0x00000000_0x0000A001_phys_0_eng_2_engtype_Copy",
                15.0,
            ),
            // Another adapter.
            (
                "pid_1_luid_0x00000000_0x0000B002_phys_0_eng_0_engtype_3D",
                90.0,
            ),
            (
                "pid_2_luid_0x00000000_0x0000A001_phys_0_eng_0_engtype_3D",
                0.0,
            ),
        ]);
        let memory = counters(&[
            ("pid_1_luid_0x00000000_0x0000a001_phys_0", 100.0),
            ("pid_1_luid_0x00000000_0x0000a001_phys_1", 50.0),
            ("pid_2_luid_0x00000000_0x0000a001_phys_0", 0.0),
            ("pid_3_luid_0x00000000_0x0000b002_phys_0", 900.0),
            ("garbage", 1.0),
        ]);
        assert_eq!(
            gpu_uses(Some(&engines), Some(&memory), &[NVIDIA]),
            Some(vec![GpuUse {
                pid: 1,
                usage: Some(35.0),
                memory: Some(150),
            }])
        );
    }

    #[test]
    fn a_missing_counter_list_empties_only_its_column() {
        let memory = counters(&[("pid_1_luid_0x00000000_0x0000a001_phys_0", 8.0)]);
        assert_eq!(
            gpu_uses(None, Some(&memory), &[NVIDIA]),
            Some(vec![GpuUse {
                pid: 1,
                usage: None,
                memory: Some(8),
            }])
        );
        assert_eq!(gpu_uses(None, None, &[NVIDIA]), None);
    }
}
