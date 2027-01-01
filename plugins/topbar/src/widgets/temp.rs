//! topbar: widgets: CPU and GPU temperature readers (100% offline, zero extra crates).
//! CPU priority: HWiNFO64 shared memory -> HWiNFO64 Gadget registry -> MSI Afterburner (`MAHMSharedMemory`) -> PDH ACPI Thermal Zone.
//! GPU priority: AMD ADL2 (`atiadlxx.dll`) -> NVIDIA NVML (`nvml.dll`) -> HWiNFO64 shared memory -> MSI Afterburner.
use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::{null, null_mut};
use std::sync::atomic::AtomicBool;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::wide;
use windows_sys::Win32::Foundation::{CloseHandle, FreeLibrary, HMODULE};
use windows_sys::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows_sys::Win32::System::Memory::{
    FILE_MAP_READ, GetProcessHeap, HEAP_ZERO_MEMORY, HeapAlloc, MEMORY_BASIC_INFORMATION,
    MapViewOfFile, OpenFileMappingW, UnmapViewOfFile, VirtualQuery,
};

const REFRESH_INTERVAL: Duration = Duration::from_secs(2);
const HWINFO_SIG: u32 = 0x5369_5748; // "HWiS"
const MAHM_SIG_BE: u32 = 0x4D41_484D; // 'MAHM'
const MAHM_SIG_LE: u32 = 0x4D48_414D; // "MAHM" bytes LE

fn valid_temp(val: f64) -> Option<i32> {
    (val.is_finite() && (10.0..=120.0).contains(&val)).then(|| val.round() as i32)
}

fn cached_temp(
    last: &'static Mutex<Option<i32>>,
    next_at: &'static Mutex<Option<Instant>>,
    busy: &'static AtomicBool,
    sample: impl Fn() -> Option<i32> + Send + 'static,
) -> Option<i32> {
    let now = Instant::now();
    let should_spawn = {
        let mut guard = next_at.lock().unwrap_or_else(|e| e.into_inner());
        match *guard {
            Some(at) if now < at => false,
            _ => {
                *guard = Some(now + REFRESH_INTERVAL);
                true
            }
        }
    };
    if should_spawn {
        crate::shared::spawn_one(busy, move || {
            let v = sample();
            *last.lock().unwrap_or_else(|e| e.into_inner()) = v;
        });
    }
    *last.lock().unwrap_or_else(|e| e.into_inner())
}

/// CPU temperature in °C, sampled off the bar's thread at most every 2 seconds.
pub(super) fn cpu_temp() -> Option<i32> {
    static LAST: Mutex<Option<i32>> = Mutex::new(None);
    static NEXT_AT: Mutex<Option<Instant>> = Mutex::new(None);
    static BUSY: AtomicBool = AtomicBool::new(false);
    cached_temp(&LAST, &NEXT_AT, &BUSY, || {
        read_hwinfo_shared_mem()
            .0
            .or_else(read_hwinfo_gadget_cpu_temp)
            .or_else(|| read_afterburner_shared_mem().0)
            .or_else(read_acpi_thermal_zone)
    })
}

/// GPU temperature in °C, sampled off the bar's thread at most every 2 seconds.
pub(super) fn gpu_temp() -> Option<i32> {
    static LAST: Mutex<Option<i32>> = Mutex::new(None);
    static NEXT_AT: Mutex<Option<Instant>> = Mutex::new(None);
    static BUSY: AtomicBool = AtomicBool::new(false);
    cached_temp(&LAST, &NEXT_AT, &BUSY, || {
        read_adl_gpu_temp()
            .or_else(read_nvml_gpu_temp)
            .or_else(|| read_hwinfo_shared_mem().1)
            .or_else(|| read_afterburner_shared_mem().1)
    })
}

// ---------- HWiNFO64 shared memory (`Global\HWiNFO_SENS_SM2`) ----------

fn cstr_lower(slice: &[u8]) -> String {
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..end]).to_ascii_lowercase()
}

/// Parses `(cpu_temp_c, gpu_temp_c)` from an HWiNFO64 shared memory snapshot.
fn parse_hwinfo_temps(bytes: &[u8]) -> (Option<i32>, Option<i32>) {
    if bytes.len() < 44 {
        return (None, None);
    }
    let u32_at = |off: usize| -> Option<u32> {
        Some(u32::from_le_bytes(bytes.get(off..off + 4)?.try_into().ok()?))
    };
    if u32_at(0) != Some(HWINFO_SIG) {
        return (None, None);
    }
    let (Some(reading_off), Some(reading_sz), Some(reading_cnt)) =
        (u32_at(32), u32_at(36), u32_at(40))
    else {
        return (None, None);
    };
    let (reading_off, reading_sz, reading_cnt) =
        (reading_off as usize, reading_sz as usize, reading_cnt as usize);
    if reading_sz < 292 || reading_cnt > 4096 {
        return (None, None);
    }
    let Some(total) = reading_sz.checked_mul(reading_cnt) else {
        return (None, None);
    };
    if reading_off.checked_add(total).is_none_or(|end| end > bytes.len()) {
        return (None, None);
    }

    let mut cpu_pref: Option<i32> = None;
    let mut cpu_fb: Option<i32> = None;
    let mut gpu_pref: Option<i32> = None;
    let mut gpu_fb: Option<i32> = None;

    for i in 0..reading_cnt {
        let base = reading_off + i * reading_sz;
        if u32_at(base) != Some(1) {
            continue;
        }
        let Some(val_bytes) = bytes.get(base + 284..base + 292) else {
            continue;
        };
        let Ok(arr) = val_bytes.try_into() else {
            continue;
        };
        let Some(temp) = valid_temp(f64::from_le_bytes(arr)) else {
            continue;
        };
        let label = cstr_lower(&bytes[base + 12..base + 140]);
        let user_label = cstr_lower(&bytes[base + 140..base + 268]);
        let has = |needle: &str| label.contains(needle) || user_label.contains(needle);

        if cpu_pref.is_none()
            && (has("tctl") || has("tdie") || has("cpu package") || has("core max"))
        {
            cpu_pref = Some(temp);
        } else if cpu_fb.is_none() && has("cpu") && !has("gpu") {
            cpu_fb = Some(temp);
        }

        if gpu_pref.is_none()
            && (has("gpu temperature")
                || has("gpu thermal")
                || has("gpu core")
                || has("gpu edge")
                || (has("gpu") && !has("memory") && !has("hotspot")))
        {
            gpu_pref = Some(temp);
        } else if gpu_fb.is_none() && has("gpu") {
            gpu_fb = Some(temp);
        }

        if cpu_pref.is_some() && gpu_pref.is_some() {
            break;
        }
    }

    (cpu_pref.or(cpu_fb), gpu_pref.or(gpu_fb))
}

fn read_hwinfo_shared_mem() -> (Option<i32>, Option<i32>) {
    unsafe {
        let name = wide(r"Global\HWiNFO_SENS_SM2");
        let h = OpenFileMappingW(FILE_MAP_READ, 0, name.as_ptr());
        if h.is_null() {
            return (None, None);
        }
        let view = MapViewOfFile(h, FILE_MAP_READ, 0, 0, 0);
        if view.Value.is_null() {
            CloseHandle(h);
            return (None, None);
        }
        let mut mbi: MEMORY_BASIC_INFORMATION = std::mem::zeroed();
        let ok = VirtualQuery(view.Value, &mut mbi, size_of::<MEMORY_BASIC_INFORMATION>()) != 0;
        let result = if ok && mbi.RegionSize >= 44 {
            let bytes = std::slice::from_raw_parts(view.Value as *const u8, mbi.RegionSize);
            parse_hwinfo_temps(bytes)
        } else {
            (None, None)
        };
        UnmapViewOfFile(view);
        CloseHandle(h);
        result
    }
}

// ---------- HWiNFO64 Gadget registry (`HKCU\Software\HWiNFO64\VSB`) ----------

fn parse_temp_str(raw: &str) -> Option<i32> {
    let cleaned = raw.trim().replace(',', ".");
    let num: String = cleaned
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    valid_temp(num.parse::<f64>().ok()?)
}

fn read_hwinfo_gadget_cpu_temp() -> Option<i32> {
    const KEY: &str = r"HKCU\Software\HWiNFO64\VSB";
    let mut missing = 0;
    let mut cpu_fb: Option<i32> = None;
    let mut any_temp: Option<i32> = None;
    for i in 0..64 {
        let Some(label) = winrust_common::reg::get_text(KEY, &format!("Label{i}")) else {
            missing += 1;
            if missing >= 4 {
                break;
            }
            continue;
        };
        missing = 0;
        let unit = winrust_common::reg::get_text(KEY, &format!("Unit{i}")).unwrap_or_default();
        if !unit.is_empty()
            && ((!unit.contains('C') && !unit.contains('c') && !unit.contains('°'))
                || unit.contains('%')
                || unit.contains('M')
                || unit.contains('W')
                || unit.contains('V'))
        {
            continue;
        }
        let raw = winrust_common::reg::get_text(KEY, &format!("ValueRaw{i}"))
            .or_else(|| winrust_common::reg::get_text(KEY, &format!("Value{i}")));
        let Some(temp) = raw.as_deref().and_then(parse_temp_str) else {
            continue;
        };
        let sensor =
            winrust_common::reg::get_text(KEY, &format!("Sensor{i}")).unwrap_or_default();
        let hay = format!("{} {}", label.to_ascii_lowercase(), sensor.to_ascii_lowercase());
        if hay.contains("tctl")
            || hay.contains("tdie")
            || hay.contains("cpu package")
            || hay.contains("cpu die")
            || hay.contains("core max")
            || hay.contains("ccd")
        {
            return Some(temp);
        }
        if hay.contains("cpu") && !hay.contains("gpu") && cpu_fb.is_none() {
            cpu_fb = Some(temp);
        }
        if any_temp.is_none() {
            any_temp = Some(temp);
        }
    }
    cpu_fb.or(any_temp)
}

// ---------- MSI Afterburner shared memory (`MAHMSharedMemory`) ----------

fn parse_afterburner_temps(bytes: &[u8]) -> (Option<i32>, Option<i32>) {
    if bytes.len() < 32 {
        return (None, None);
    }
    let u32_at = |off: usize| -> Option<u32> {
        Some(u32::from_le_bytes(bytes.get(off..off + 4)?.try_into().ok()?))
    };
    let sig = u32_at(0).unwrap_or(0);
    if sig != MAHM_SIG_BE && sig != MAHM_SIG_LE {
        return (None, None);
    }
    let (Some(hdr_sz), Some(num_entries), Some(entry_sz)) =
        (u32_at(8), u32_at(12), u32_at(16))
    else {
        return (None, None);
    };
    let (hdr_sz, num_entries, entry_sz) =
        (hdr_sz as usize, num_entries as usize, entry_sz as usize);
    if hdr_sz < 32 || entry_sz < 1304 || num_entries > 2048 {
        return (None, None);
    }
    let Some(total) = entry_sz.checked_mul(num_entries) else {
        return (None, None);
    };
    if hdr_sz.checked_add(total).is_none_or(|end| end > bytes.len()) {
        return (None, None);
    }

    let mut cpu_pref: Option<i32> = None;
    let mut cpu_fb: Option<i32> = None;
    let mut gpu_pref: Option<i32> = None;

    for i in 0..num_entries {
        let base = hdr_sz + i * entry_sz;
        let Some(val_bytes) = bytes.get(base + 1300..base + 1304) else {
            continue;
        };
        let Ok(arr) = val_bytes.try_into() else {
            continue;
        };
        let Some(temp) = valid_temp(f32::from_le_bytes(arr) as f64) else {
            continue;
        };
        let name = cstr_lower(&bytes[base..base + 260]);
        let loc_name = cstr_lower(&bytes[base + 520..base + 780]);
        let units = cstr_lower(&bytes[base + 260..base + 520]);
        if !units.is_empty() && !units.contains('c') && !units.contains('°') {
            continue;
        }
        let is_temp = name.contains("temp") || loc_name.contains("temp") || units.contains('°');
        if !is_temp {
            continue;
        }
        if cpu_pref.is_none() && (name == "cpu temperature" || name.contains("cpu package")) {
            cpu_pref = Some(temp);
        } else if cpu_fb.is_none() && name.contains("cpu") && !name.contains("gpu") {
            cpu_fb = Some(temp);
        }
        if gpu_pref.is_none() && (name == "gpu temperature" || name == "gpu1 temperature") {
            gpu_pref = Some(temp);
        }
    }
    (cpu_pref.or(cpu_fb), gpu_pref)
}

fn read_afterburner_shared_mem() -> (Option<i32>, Option<i32>) {
    unsafe {
        let name = wide("MAHMSharedMemory");
        let h = OpenFileMappingW(FILE_MAP_READ, 0, name.as_ptr());
        if h.is_null() {
            return (None, None);
        }
        let view = MapViewOfFile(h, FILE_MAP_READ, 0, 0, 0);
        if view.Value.is_null() {
            CloseHandle(h);
            return (None, None);
        }
        let mut mbi: MEMORY_BASIC_INFORMATION = std::mem::zeroed();
        let ok = VirtualQuery(view.Value, &mut mbi, size_of::<MEMORY_BASIC_INFORMATION>()) != 0;
        let result = if ok && mbi.RegionSize >= 32 {
            let bytes = std::slice::from_raw_parts(view.Value as *const u8, mbi.RegionSize);
            parse_afterburner_temps(bytes)
        } else {
            (None, None)
        };
        UnmapViewOfFile(view);
        CloseHandle(h);
        result
    }
}

// ---------- PDH ACPI Thermal Zone ----------

fn kelvin_to_celsius(k: f64) -> Option<i32> {
    if !k.is_finite() || k <= 0.0 {
        return None;
    }
    valid_temp(k - 273.15)
}

fn read_acpi_thermal_zone() -> Option<i32> {
    use windows_sys::Win32::System::Performance::*;
    static QUERY: OnceLock<Option<(usize, usize)>> = OnceLock::new();
    let &Some((query, counter)) = QUERY.get_or_init(|| unsafe {
        let (mut q, mut c) = (null_mut(), null_mut());
        let path = wide(r"\Thermal Zone Information(*)\Temperature");
        if PdhOpenQueryW(null(), 0, &mut q) != 0 {
            return None;
        }
        if PdhAddEnglishCounterW(q, path.as_ptr(), 0, &mut c) != 0 {
            PdhCloseQuery(q);
            return None;
        }
        Some((q as usize, c as usize))
    }) else {
        return None;
    };
    unsafe {
        if PdhCollectQueryData(query as _) != 0 {
            return None;
        }
        super::gpu::pdh_array(counter)
            .into_iter()
            .filter_map(|(_, k)| kelvin_to_celsius(k))
            .max()
    }
}

// ---------- AMD ADL2 (`atiadlxx.dll`) ----------

type AdlAlloc = extern "system" fn(i32) -> *mut c_void;
type AdlCreate = unsafe extern "C" fn(AdlAlloc, i32, *mut *mut c_void) -> i32;
type AdlDestroy = unsafe extern "C" fn(*mut c_void) -> i32;
type AdlCount = unsafe extern "C" fn(*mut c_void, *mut i32) -> i32;
type AdlActive = unsafe extern "C" fn(*mut c_void, i32, *mut i32) -> i32;
type AdlPmLog = unsafe extern "C" fn(*mut c_void, i32, *mut AdlPmLogDataOutput) -> i32;

#[repr(C)]
#[derive(Clone, Copy)]
struct AdlSingleSensorData {
    supported: i32,
    value: i32,
}

#[repr(C)]
struct AdlPmLogDataOutput {
    size: i32,
    sensors: [AdlSingleSensorData; 256],
}

extern "system" fn adl_malloc(size: i32) -> *mut c_void {
    if size <= 0 {
        return null_mut();
    }
    unsafe {
        let h = GetProcessHeap();
        if h.is_null() {
            return null_mut();
        }
        HeapAlloc(h, HEAP_ZERO_MEMORY, size as usize)
    }
}

struct Adl {
    module: HMODULE,
    ctx: *mut c_void,
    adapter: i32,
    destroy: AdlDestroy,
    pm_log: AdlPmLog,
}

unsafe impl Send for Adl {}

impl Adl {
    fn open() -> Option<Self> {
        unsafe {
            let dll = wide("atiadlxx.dll");
            let module = LoadLibraryExW(dll.as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
            if module.is_null() {
                return None;
            }
            let sym = |name: &core::ffi::CStr| GetProcAddress(module, name.as_ptr().cast());
            let (Some(create), Some(destroy), Some(count), Some(active), Some(pm_log)) = (
                sym(c"ADL2_Main_Control_Create"),
                sym(c"ADL2_Main_Control_Destroy"),
                sym(c"ADL2_Adapter_NumberOfAdapters_Get"),
                sym(c"ADL2_Adapter_Active_Get"),
                sym(c"ADL2_New_QueryPMLogData_Get"),
            ) else {
                FreeLibrary(module);
                return None;
            };
            let create: AdlCreate = std::mem::transmute(create);
            let destroy: AdlDestroy = std::mem::transmute(destroy);
            let count: AdlCount = std::mem::transmute(count);
            let active: AdlActive = std::mem::transmute(active);
            let pm_log: AdlPmLog = std::mem::transmute(pm_log);
            let mut ctx = null_mut();
            if create(adl_malloc, 1, &mut ctx) != 0 || ctx.is_null() {
                FreeLibrary(module);
                return None;
            }
            let mut n = 0i32;
            let _ = count(ctx, &mut n);
            let mut adapter = 0i32;
            for i in 0..n {
                let mut status = 0i32;
                if active(ctx, i, &mut status) == 0 && status != 0 {
                    adapter = i;
                    break;
                }
            }
            Some(Self { module, ctx, adapter, destroy, pm_log })
        }
    }

    fn read_temp(&self) -> Option<i32> {
        let mut data = AdlPmLogDataOutput {
            size: size_of::<AdlPmLogDataOutput>() as i32,
            sensors: [AdlSingleSensorData { supported: 0, value: 0 }; 256],
        };
        if unsafe { (self.pm_log)(self.ctx, self.adapter, &mut data) } != 0 {
            return None;
        }
        let sensor = |idx: usize| -> Option<i32> {
            let s = data.sensors[idx];
            (s.supported != 0).then(|| s.value).and_then(|v| valid_temp(v as f64))
        };
        // Sensor 8 = Edge temperature, Sensor 23 = Hotspot temperature
        sensor(8).or_else(|| sensor(23))
    }
}

impl Drop for Adl {
    fn drop(&mut self) {
        unsafe {
            let _ = (self.destroy)(self.ctx);
            FreeLibrary(self.module);
        }
    }
}

fn read_adl_gpu_temp() -> Option<i32> {
    static ADL: OnceLock<Mutex<Option<Adl>>> = OnceLock::new();
    let guard = ADL.get_or_init(|| Mutex::new(Adl::open())).lock().unwrap_or_else(|e| e.into_inner());
    guard.as_ref()?.read_temp()
}

// ---------- NVIDIA NVML (`nvml.dll`) ----------

type NvmlInit = unsafe extern "C" fn() -> i32;
type NvmlShutdown = unsafe extern "C" fn() -> i32;
type NvmlGetHandle = unsafe extern "C" fn(u32, *mut *mut c_void) -> i32;
type NvmlGetTemp = unsafe extern "C" fn(*mut c_void, i32, *mut u32) -> i32;

struct Nvml {
    module: HMODULE,
    device: *mut c_void,
    shutdown: NvmlShutdown,
    get_temp: NvmlGetTemp,
}

unsafe impl Send for Nvml {}

impl Nvml {
    fn open() -> Option<Self> {
        unsafe {
            let dll = wide("nvml.dll");
            let module = LoadLibraryExW(dll.as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
            if module.is_null() {
                return None;
            }
            let sym = |name: &core::ffi::CStr| GetProcAddress(module, name.as_ptr().cast());
            let (Some(init), Some(shutdown), Some(get_handle), Some(get_temp)) = (
                sym(c"nvmlInit_v2"),
                sym(c"nvmlShutdown"),
                sym(c"nvmlDeviceGetHandleByIndex_v2"),
                sym(c"nvmlDeviceGetTemperature"),
            ) else {
                FreeLibrary(module);
                return None;
            };
            let init: NvmlInit = std::mem::transmute(init);
            let shutdown: NvmlShutdown = std::mem::transmute(shutdown);
            let get_handle: NvmlGetHandle = std::mem::transmute(get_handle);
            let get_temp: NvmlGetTemp = std::mem::transmute(get_temp);
            if init() != 0 {
                FreeLibrary(module);
                return None;
            }
            let mut device = null_mut();
            if get_handle(0, &mut device) != 0 || device.is_null() {
                let _ = shutdown();
                FreeLibrary(module);
                return None;
            }
            Some(Self { module, device, shutdown, get_temp })
        }
    }

    fn read_temp(&self) -> Option<i32> {
        let mut temp = 0u32;
        if unsafe { (self.get_temp)(self.device, 0, &mut temp) } != 0 {
            return None;
        }
        valid_temp(temp as f64)
    }
}

impl Drop for Nvml {
    fn drop(&mut self) {
        unsafe {
            let _ = (self.shutdown)();
            FreeLibrary(self.module);
        }
    }
}

fn read_nvml_gpu_temp() -> Option<i32> {
    static NVML: OnceLock<Mutex<Option<Nvml>>> = OnceLock::new();
    let guard =
        NVML.get_or_init(|| Mutex::new(Nvml::open())).lock().unwrap_or_else(|e| e.into_inner());
    guard.as_ref()?.read_temp()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_reading(buf: &mut [u8], base: usize, kind: u32, label: &str, value: f64) {
        buf[base..base + 4].copy_from_slice(&kind.to_le_bytes());
        let lb = label.as_bytes();
        let n = lb.len().min(127);
        buf[base + 12..base + 12 + n].copy_from_slice(&lb[..n]);
        buf[base + 284..base + 292].copy_from_slice(&value.to_le_bytes());
    }

    #[test]
    fn parses_hwinfo_cpu_and_gpu_temps() {
        let header_len = 44;
        let rec_sz = 300;
        let mut buf = vec![0u8; header_len + rec_sz * 3];
        buf[0..4].copy_from_slice(&HWINFO_SIG.to_le_bytes());
        buf[32..36].copy_from_slice(&(header_len as u32).to_le_bytes());
        buf[36..40].copy_from_slice(&(rec_sz as u32).to_le_bytes());
        buf[40..44].copy_from_slice(&3u32.to_le_bytes());
        // Non-temp reading ignored
        write_reading(&mut buf, header_len, 2, "CPU Usage", 55.0);
        // Preferred CPU temp
        write_reading(&mut buf, header_len + rec_sz, 1, "CPU (Tctl/Tdie)", 52.6);
        // Preferred GPU temp
        write_reading(&mut buf, header_len + rec_sz * 2, 1, "GPU Temperature", 47.2);
        assert_eq!(parse_hwinfo_temps(&buf), (Some(53), Some(47)));

        // Wrong signature rejected
        buf[0] = 0;
        assert_eq!(parse_hwinfo_temps(&buf), (None, None));
    }

    #[test]
    fn parses_temp_strings_and_rejects_out_of_range() {
        assert_eq!(parse_temp_str("51.4"), Some(51));
        assert_eq!(parse_temp_str("48,7 °C"), Some(49));
        assert_eq!(parse_temp_str("5.0"), None);
        assert_eq!(parse_temp_str("150"), None);
        assert_eq!(parse_temp_str("bad"), None);
    }

    #[test]
    fn converts_kelvin_to_celsius_safely() {
        assert_eq!(kelvin_to_celsius(323.15), Some(50));
        assert_eq!(kelvin_to_celsius(0.0), None);
        assert_eq!(kelvin_to_celsius(f64::NAN), None);
        assert_eq!(kelvin_to_celsius(273.15), None); // 0°C filtered out
    }

    #[test]
    fn parses_afterburner_cpu_and_gpu_temps() {
        let hdr_sz = 32;
        let entry_sz = 1324;
        let mut buf = vec![0u8; hdr_sz + entry_sz * 2];
        buf[0..4].copy_from_slice(&MAHM_SIG_BE.to_le_bytes());
        buf[8..12].copy_from_slice(&(hdr_sz as u32).to_le_bytes());
        buf[12..16].copy_from_slice(&2u32.to_le_bytes());
        buf[16..20].copy_from_slice(&(entry_sz as u32).to_le_bytes());

        let write_entry = |buf: &mut [u8], idx: usize, name: &str, unit: &str, val: f32| {
            let base = hdr_sz + idx * entry_sz;
            buf[base..base + name.len()].copy_from_slice(name.as_bytes());
            buf[base + 260..base + 260 + unit.len()].copy_from_slice(unit.as_bytes());
            buf[base + 1300..base + 1304].copy_from_slice(&val.to_le_bytes());
        };
        write_entry(&mut buf, 0, "CPU temperature", "C", 54.4);
        write_entry(&mut buf, 1, "GPU temperature", "C", 49.6);
        assert_eq!(parse_afterburner_temps(&buf), (Some(54), Some(50)));
    }
}
