//! Processor, memory, disks, network traffic. Read only while something shows them.
use std::time::Instant;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Ioctl::*;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::Performance::*;
use windows::Win32::System::ProcessStatus::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::IO::DeviceIoControl;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Disk {
    pub letter: char,
    pub label: String,
    pub free: u64,
    pub total: u64,
    /// How much of the time the drive it is on was at work, 0–1.
    pub busy: f32,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Stats {
    /// 0–1.
    pub cpu: f32,
    /// Processor package temperature in degrees Celsius, when the system exposes one.
    pub temp: Option<f32>,
    /// Processor package power in watts, when the system exposes one.
    pub power: Option<f32>,
    pub mem_used: u64,
    pub mem_total: u64,
    pub disks: Vec<Disk>,
    /// NVIDIA GPUs, when NVML is available.
    pub gpus: Vec<Gpu>,
    /// Bytes per second.
    pub down: f64,
    pub up: f64,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Gpu {
    pub name: String,
    /// 0–1.
    pub usage: f32,
    pub temp: Option<f32>,
    pub memory_used: u64,
    pub memory_total: u64,
    /// Watts.
    pub power: Option<f32>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Process {
    pub exe: String,
    pub cpu: f32,
    pub memory: u64,
}

#[derive(Default)]
pub struct Sampler {
    cpu: (u64, u64),
    net: Option<(u64, u64, Instant)>,
    /// Idle time and clock of each drive, by its number.
    drives: std::collections::HashMap<u32, (i64, i64)>,
    per_process: std::collections::HashMap<u32, u64>,
    process_total: u64,
    pdh: Option<Pdh>,
    pdh_started: bool,
    nvml: Option<Nvml>,
    nvml_started: bool,
}

#[repr(C)]
#[derive(Default)]
struct NvmlUtilization {
    gpu: u32,
    memory: u32,
}
#[repr(C)]
#[derive(Default)]
struct NvmlMemory {
    total: u64,
    free: u64,
    used: u64,
}

type NvmlSimple = unsafe extern "system" fn() -> i32;
type NvmlCount = unsafe extern "system" fn(*mut u32) -> i32;
type NvmlHandle = unsafe extern "system" fn(u32, *mut *mut std::ffi::c_void) -> i32;
type NvmlName = unsafe extern "system" fn(*mut std::ffi::c_void, *mut std::ffi::c_char, u32) -> i32;
type NvmlUtil = unsafe extern "system" fn(*mut std::ffi::c_void, *mut NvmlUtilization) -> i32;
type NvmlMem = unsafe extern "system" fn(*mut std::ffi::c_void, *mut NvmlMemory) -> i32;
type NvmlTemp = unsafe extern "system" fn(*mut std::ffi::c_void, u32, *mut u32) -> i32;
type NvmlPower = unsafe extern "system" fn(*mut std::ffi::c_void, *mut u32) -> i32;

/// Dynamically loaded NVML, so a machine without an NVIDIA driver simply has no GPU readings.
struct Nvml {
    lib: HMODULE,
    init: NvmlSimple,
    shutdown: NvmlSimple,
    count: NvmlCount,
    handle: NvmlHandle,
    name: NvmlName,
    util: NvmlUtil,
    mem: NvmlMem,
    temp: NvmlTemp,
    power: NvmlPower,
}
impl Drop for Nvml {
    fn drop(&mut self) {
        unsafe {
            let _ = (self.shutdown)();
            let _ = FreeLibrary(self.lib);
        }
    }
}
unsafe fn nvml_sym<T: Copy>(lib: HMODULE, name: &[u8]) -> Option<T> {
    let p = unsafe { GetProcAddress(lib, PCSTR(name.as_ptr())) }?;
    Some(unsafe { std::mem::transmute_copy::<_, T>(&p) })
}
impl Nvml {
    fn open() -> Option<Nvml> {
        let name = HSTRING::from("nvml.dll");
        let lib = unsafe { LoadLibraryW(PCWSTR(name.as_ptr())) }.ok()?;
        macro_rules! sym {
            ($name:literal, $ty:ty) => {
                match unsafe { nvml_sym::<$ty>(lib, concat!($name, "\0").as_bytes()) } {
                    Some(f) => f,
                    None => {
                        unsafe {
                            let _ = FreeLibrary(lib);
                        }
                        return None;
                    }
                }
            };
        }
        let init = sym!("nvmlInit_v2", NvmlSimple);
        let nvml = Nvml {
            lib,
            init,
            shutdown: sym!("nvmlShutdown", NvmlSimple),
            count: sym!("nvmlDeviceGetCount_v2", NvmlCount),
            handle: sym!("nvmlDeviceGetHandleByIndex_v2", NvmlHandle),
            name: sym!("nvmlDeviceGetName", NvmlName),
            util: sym!("nvmlDeviceGetUtilizationRates", NvmlUtil),
            mem: sym!("nvmlDeviceGetMemoryInfo", NvmlMem),
            temp: sym!("nvmlDeviceGetTemperature", NvmlTemp),
            power: sym!("nvmlDeviceGetPowerUsage", NvmlPower),
        };
        if unsafe { (nvml.init)() } != 0 {
            unsafe {
                let _ = FreeLibrary(nvml.lib);
            }
            std::mem::forget(nvml);
            return None;
        }
        Some(nvml)
    }
    fn read(&self) -> Vec<Gpu> {
        let mut count = 0u32;
        if unsafe { (self.count)(&mut count) } != 0 {
            return vec![];
        }
        let mut out = Vec::new();
        for i in 0..count {
            let mut handle = std::ptr::null_mut();
            if unsafe { (self.handle)(i, &mut handle) } != 0 || handle.is_null() {
                continue;
            }
            let mut buf = [0 as std::ffi::c_char; 96];
            let name = if unsafe { (self.name)(handle, buf.as_mut_ptr(), buf.len() as u32) } == 0 {
                let bytes: Vec<u8> = buf.iter().take_while(|&&c| c != 0).map(|&c| c as u8).collect();
                String::from_utf8_lossy(&bytes).trim().to_string()
            } else {
                String::from("NVIDIA GPU")
            };
            let mut util = NvmlUtilization::default();
            let usage = if unsafe { (self.util)(handle, &mut util) } == 0 { (util.gpu as f32 / 100.0).clamp(0.0, 1.0) } else { 0.0 };
            let mut mem = NvmlMemory::default();
            let (memory_used, memory_total) = if unsafe { (self.mem)(handle, &mut mem) } == 0 { (mem.used, mem.total) } else { (0, 0) };
            let mut temp = 0u32;
            let temp = (unsafe { (self.temp)(handle, 0, &mut temp) } == 0).then_some(temp as f32);
            let mut power = 0u32;
            let power = (unsafe { (self.power)(handle, &mut power) } == 0).then_some(power as f32 / 1000.0);
            out.push(Gpu { name, usage, temp, memory_used, memory_total, power });
        }
        out
    }
}

struct Pdh {
    query: PDH_HQUERY,
    temp: Option<PDH_HCOUNTER>,
    power: Option<PDH_HCOUNTER>,
}

impl Drop for Pdh {
    fn drop(&mut self) {
        unsafe {
            let _ = PdhCloseQuery(self.query);
        }
    }
}

fn pdh_add(query: PDH_HQUERY, path: &str) -> Option<PDH_HCOUNTER> {
    let wide = HSTRING::from(path);
    let mut counter = PDH_HCOUNTER::default();
    unsafe { (PdhAddEnglishCounterW(query, PCWSTR(wide.as_ptr()), 0, &mut counter) == 0).then_some(counter) }
}

impl Pdh {
    fn open() -> Option<Pdh> {
        let mut query = PDH_HQUERY::default();
        if unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut query) } != 0 {
            return None;
        }
        let temp = pdh_add(query, r"\Thermal Zone Information(*)\High Precision Temperature");
        let power = pdh_add(query, r"\Energy Meter(*)\Power");
        if temp.is_none() && power.is_none() {
            unsafe {
                let _ = PdhCloseQuery(query);
            }
            return None;
        }
        Some(Pdh { query, temp, power })
    }
    fn read(&self) -> (Option<f32>, Option<f32>) {
        if unsafe { PdhCollectQueryData(self.query) } != 0 {
            return (None, None);
        }
        let temp = self.temp.and_then(read_temp);
        let power = self.power.and_then(read_power);
        (temp, power)
    }
}

/// Every valid instance of a formatted counter as `(instance name, value)`.
fn pdh_items(counter: PDH_HCOUNTER) -> Vec<(String, f64)> {
    let (mut size, mut count) = (0u32, 0u32);
    let status = unsafe { PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, None) };
    if status != PDH_MORE_DATA && status != 0 || size == 0 {
        return vec![];
    }
    let mut buf = vec![0u64; (size as usize).div_ceil(8)];
    let status = unsafe { PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, Some(buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W)) };
    if status != 0 {
        return vec![];
    }
    let items = buf.as_ptr() as *const PDH_FMT_COUNTERVALUE_ITEM_W;
    let mut out = Vec::new();
    for i in 0..count as usize {
        let item = unsafe { *items.add(i) };
        let status = item.FmtValue.CStatus;
        if status != PDH_CSTATUS_VALID_DATA && status != PDH_CSTATUS_NEW_DATA {
            continue;
        }
        let name = if item.szName.0.is_null() { String::new() } else { unsafe { item.szName.to_string() }.unwrap_or_default() };
        let value = unsafe { item.FmtValue.Anonymous.doubleValue };
        if value.is_finite() {
            out.push((name, value));
        }
    }
    out
}

fn read_temp(counter: PDH_HCOUNTER) -> Option<f32> {
    // High Precision Temperature is in tenths of a kelvin.
    pdh_items(counter).into_iter().find_map(|(_, v)| {
        let c = (v / 10.0 - 273.15) as f32;
        ((-20.0..=150.0).contains(&c)).then_some(c)
    })
}

fn read_power(counter: PDH_HCOUNTER) -> Option<f32> {
    // Energy Meter's Power counter is in milliwatts; use the package, not DRAM or per-core subdomains.
    let items = pdh_items(counter);
    let pick = items
        .iter()
        .find(|(name, _)| {
            let n = name.to_ascii_lowercase();
            (n.contains("pkg") || n.contains("package")) && !n.contains("dram") && !n.contains("_pp")
        })
        .or_else(|| items.iter().find(|(name, _)| name.eq_ignore_ascii_case("_total")))
        .or_else(|| items.first())?;
    let watts = (pick.1 / 1000.0) as f32;
    (watts.is_finite() && (0.0..2000.0).contains(&watts)).then_some(watts)
}

fn ft(t: FILETIME) -> u64 {
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}
fn cpu_times() -> (u64, u64) {
    let (mut i, mut k, mut u) = Default::default();
    unsafe {
        let _ = GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u));
    }
    // Kernel time includes idle time.
    (ft(i), ft(k) + ft(u))
}

impl Sampler {
    pub fn sample(&mut self) -> Stats {
        let (idle, total) = cpu_times();
        let (di, dt) = (idle.saturating_sub(self.cpu.0), total.saturating_sub(self.cpu.1));
        let first = self.cpu.1 == 0;
        self.cpu = (idle, total);
        let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        unsafe {
            let _ = GlobalMemoryStatusEx(&mut m);
        }
        let (rx, tx) = traffic();
        let now = Instant::now();
        let (mut down, mut up) = (0.0, 0.0);
        if let Some((r0, t0, at)) = self.net {
            let s = (now - at).as_secs_f64().max(0.001);
            (down, up) = (rx.saturating_sub(r0) as f64 / s, tx.saturating_sub(t0) as f64 / s);
        }
        self.net = Some((rx, tx, now));
        let mut disks = disks();
        self.activity(&mut disks);
        if !self.pdh_started {
            self.pdh_started = true;
            self.pdh = Pdh::open();
        }
        let (temp, power) = self.pdh.as_ref().map_or((None, None), Pdh::read);
        if !self.nvml_started {
            self.nvml_started = true;
            self.nvml = Nvml::open();
        }
        let gpus = self.nvml.as_ref().map_or_else(Vec::new, Nvml::read);
        Stats { cpu: if first || dt == 0 { 0.0 } else { 1.0 - di as f32 / dt as f32 }, temp, power, mem_used: m.ullTotalPhys - m.ullAvailPhys, mem_total: m.ullTotalPhys, disks, gpus, down, up }
    }

    /// Partitions of one drive share its activity, as in Task Manager.
    fn activity(&mut self, disks: &mut [Disk]) {
        let mut seen = std::collections::HashMap::new();
        for d in disks {
            let Some(n) = drive(d.letter) else { continue };
            let Some(now) = seen.get(&n).copied().or_else(|| drive_times(n)) else { continue };
            seen.insert(n, now);
            d.busy = self.drives.get(&n).map_or(0.0, |was| busy(*was, now));
        }
        self.drives = seen;
    }

    /// The hungriest programs, processes of one program added together.
    pub fn top(&mut self, n: usize, by_memory: bool) -> Vec<Process> {
        let mut out: Vec<Process> = vec![];
        let mut seen = std::collections::HashMap::new();
        let (_, total) = cpu_times();
        let dt = total.saturating_sub(self.process_total).max(1);
        unsafe {
            let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
            let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            let mut more = Process32FirstW(s, &mut e).is_ok();
            while more {
                let pid = e.th32ProcessID;
                if let Some(p) = (pid > 4).then(|| OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()).flatten() {
                    let mut c = PROCESS_MEMORY_COUNTERS_EX::default();
                    let _ = GetProcessMemoryInfo(p, &mut c as *mut _ as _, size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32);
                    let (mut a, mut b, mut k, mut u) = Default::default();
                    let _ = GetProcessTimes(p, &mut a, &mut b, &mut k, &mut u);
                    let (mut buf, mut len) = ([0u16; 1024], 1024u32);
                    let exe = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).map(|_| String::from_utf16_lossy(&buf[..len as usize])).unwrap_or_default();
                    let _ = CloseHandle(p);
                    let used = ft(k) + ft(u);
                    let cpu = self.per_process.get(&pid).map_or(0.0, |old| used.saturating_sub(*old) as f32 / dt as f32);
                    seen.insert(pid, used);
                    if !exe.is_empty() {
                        match out.iter_mut().find(|o| o.exe == exe) {
                            Some(o) => {
                                o.cpu += cpu;
                                o.memory += c.PrivateUsage as u64;
                            }
                            None => out.push(Process { exe, cpu, memory: c.PrivateUsage as u64 }),
                        }
                    }
                }
                more = Process32NextW(s, &mut e).is_ok();
            }
            let _ = CloseHandle(s);
        }
        self.per_process = seen;
        self.process_total = total;
        if by_memory {
            out.sort_by_key(|p| std::cmp::Reverse(p.memory));
        } else {
            out.sort_by(|a, b| b.cpu.total_cmp(&a.cpu).then(b.memory.cmp(&a.memory)));
        }
        out.truncate(n);
        out
    }
}

fn traffic() -> (u64, u64) {
    unsafe {
        // Only the interface that leads to the internet; virtual ones would count twice.
        let mut i = 0u32;
        if GetBestInterface(u32::from_le_bytes([1, 1, 1, 1]), &mut i) != 0 {
            return (0, 0);
        }
        let mut row = MIB_IF_ROW2 { InterfaceIndex: i, ..Default::default() };
        if GetIfEntry2(&mut row).is_err() {
            return (0, 0);
        }
        (row.InOctets, row.OutOctets)
    }
}

/// The part of the time between two readings of (idle time, clock) that was not idle.
fn busy(was: (i64, i64), now: (i64, i64)) -> f32 {
    let (idle, time) = (now.0 - was.0, now.1 - was.1);
    if time <= 0 {
        return 0.0;
    }
    (1.0 - idle as f64 / time as f64).clamp(0.0, 1.0) as f32
}
/// Ask a drive something that needs no rights and does not wake it up.
fn ask<T: Default>(path: &str, code: u32) -> Option<T> {
    unsafe {
        let h = CreateFileW(&HSTRING::from(path), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, Default::default(), None).ok()?;
        let (mut out, mut n) = (T::default(), 0u32);
        let done = DeviceIoControl(h, code, None, 0, Some(&mut out as *mut T as _), size_of::<T>() as u32, Some(&mut n), None);
        let _ = CloseHandle(h);
        done.ok().map(|_| out)
    }
}
/// The number of the drive a letter is on. A volume over several drives has none.
fn drive(letter: char) -> Option<u32> {
    ask::<STORAGE_DEVICE_NUMBER>(&format!(r"\\.\{letter}:"), IOCTL_STORAGE_GET_DEVICE_NUMBER).map(|d| d.DeviceNumber)
}
fn drive_times(n: u32) -> Option<(i64, i64)> {
    ask::<DISK_PERFORMANCE>(&format!(r"\\.\PhysicalDrive{n}"), IOCTL_DISK_PERFORMANCE).map(|p| (p.IdleTime, p.QueryTime))
}

/// The letters of the disks that are built in, or behave like it.
pub(crate) fn fixed() -> Vec<char> {
    const FIXED: u32 = 3;
    let mask = unsafe { GetLogicalDrives() };
    let letters = (0..26u32).filter(|i| mask & (1 << i) != 0).map(|i| (b'A' + i as u8) as char);
    letters.filter(|l| unsafe { GetDriveTypeW(&HSTRING::from(format!("{l}:\\"))) == FIXED }).collect()
}
pub fn disks() -> Vec<Disk> {
    fixed()
        .into_iter()
        .filter_map(|letter| unsafe {
            let root = HSTRING::from(format!("{letter}:\\"));
            let (mut free, mut total) = (0u64, 0u64);
            GetDiskFreeSpaceExW(&root, Some(&mut free), Some(&mut total), None).ok()?;
            let mut b = [0u16; 64];
            let _ = GetVolumeInformationW(&root, Some(&mut b), None, None, None, None);
            (total > 0).then(|| Disk { letter, label: crate::util::text(&b), free, total, busy: 0.0 })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn activity_is_the_time_not_idle() {
        assert_eq!(busy((0, 0), (75, 100)), 0.25);
        assert_eq!(busy((50, 100), (50, 200)), 1.0);
        // The two clocks are not read at the very same moment.
        assert_eq!(busy((0, 0), (101, 100)), 0.0);
        assert_eq!(busy((10, 100), (10, 100)), 0.0);
        // After a drive was taken out and another has its number.
        assert_eq!(busy((500, 900), (1, 2)), 0.0);
    }
}
