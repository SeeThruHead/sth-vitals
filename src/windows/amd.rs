use crate::reading::Reading;
use libloading::{Library, Symbol};
use std::arch::x86_64::__cpuid;
use std::ffi::{CString, c_void};
use std::path::Path;
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject};
use windows::core::w;

const PAWNIO_LIB: &str = r"C:\Program Files\PawnIO\PawnIOLib.dll";
const THM_TCON_CUR_TMP: u32 = 0x0005_9800;
const RANGE_SEL: u32 = 0x8_0000;
const TJ_SEL: u32 = 0x3_0000;

type Open = unsafe extern "system" fn(*mut *mut c_void) -> i32;
type Load = unsafe extern "system" fn(*mut c_void, *const u8, usize) -> i32;
type Execute = unsafe extern "system" fn(*mut c_void, *const i8, *const u64, usize, *mut u64, usize, *mut usize) -> i32;
type Close = unsafe extern "system" fn(*mut c_void) -> i32;

struct Ccds {
    base: u32,
    count: u32,
    valid_bit: Option<u32>,
}

pub struct AmdProbe {
    library: Library,
    handle: *mut c_void,
    pci_mutex: HANDLE,
    ccds: Ccds,
}

impl Drop for AmdProbe {
    fn drop(&mut self) {
        unsafe {
            if let Ok(close) = self.library.get::<Close>(b"pawnio_close\0") {
                close(self.handle);
            }
            let _ = CloseHandle(self.pci_mutex);
        }
    }
}

impl AmdProbe {
    pub fn open(module: &Path) -> Result<Self, String> {
        let (family, model) = cpu_family_model();
        if !matches!(family, 0x17 | 0x19 | 0x1A) {
            return Err(format!("not an AMD Zen CPU (family {family:#x})"));
        }
        let blob = std::fs::read(module).map_err(|e| format!("reading {}: {e}", module.display()))?;
        let library = unsafe { Library::new(PAWNIO_LIB) }.map_err(|e| format!("loading PawnIOLib: {e}"))?;
        let handle = unsafe {
            let open: Symbol<Open> = library.get(b"pawnio_open\0").map_err(|e| e.to_string())?;
            let load: Symbol<Load> = library.get(b"pawnio_load\0").map_err(|e| e.to_string())?;
            let mut handle: *mut c_void = std::ptr::null_mut();
            let opened = open(&mut handle);
            if opened < 0 {
                return Err(format!("pawnio_open failed: {opened:#x}"));
            }
            let loaded = load(handle, blob.as_ptr(), blob.len());
            if loaded < 0 {
                return Err(format!("pawnio_load failed: {loaded:#x}"));
            }
            handle
        };
        let pci_mutex = unsafe { CreateMutexW(None, false, w!("Global\\Access_PCI")) }.map_err(|e| e.to_string())?;
        Ok(Self { library, handle, pci_mutex, ccds: ccds_for(family, model) })
    }

    pub fn read(&self) -> Vec<Reading> {
        let Some(_guard) = PciGuard::take(self.pci_mutex) else { return Vec::new() };
        let tctl = self.read_smn(THM_TCON_CUR_TMP).map(tctl_celsius);
        let ccds = (0..self.ccds.count).filter_map(|i| {
            let raw = self.read_smn(self.ccds.base + i * 4)?;
            let present = self.ccds.valid_bit.map_or(raw & 0xFFF > 0, |bit| raw & bit != 0);
            let celsius = (f64::from(raw & 0xFFF) * 125.0 - 305_000.0) / 1000.0;
            (present && celsius < 125.0).then(|| {
                Reading::new("vitals.cpu.temperature", "Cel", celsius).label("sensor", format!("ccd{}", i + 1))
            })
        });
        tctl.map(|t| Reading::new("vitals.cpu.temperature", "Cel", t).label("sensor", "tctl"))
            .into_iter()
            .chain(ccds)
            .collect()
    }

    fn read_smn(&self, address: u32) -> Option<u32> {
        let execute: Symbol<Execute> = unsafe { self.library.get(b"pawnio_execute\0") }.ok()?;
        let name = CString::new("ioctl_read_smn").ok()?;
        let input = [u64::from(address)];
        let mut output = [0u64];
        let mut written = 0usize;
        let status =
            unsafe { execute(self.handle, name.as_ptr(), input.as_ptr(), 1, output.as_mut_ptr(), 1, &mut written) };
        (status >= 0).then_some(output[0] as u32)
    }
}

struct PciGuard(HANDLE);

impl PciGuard {
    fn take(mutex: HANDLE) -> Option<Self> {
        let waited = unsafe { WaitForSingleObject(mutex, 100) };
        (waited == WAIT_OBJECT_0 || waited == WAIT_ABANDONED).then_some(Self(mutex))
    }
}

impl Drop for PciGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = ReleaseMutex(self.0);
        }
    }
}

fn tctl_celsius(raw: u32) -> f64 {
    let offset = raw & RANGE_SEL != 0 || raw & TJ_SEL == TJ_SEL;
    let celsius = f64::from(raw >> 21) * 0.125;
    if offset { celsius - 49.0 } else { celsius }
}

fn ccds_for(family: u32, model: u32) -> Ccds {
    if family == 0x1A && model <= 0x2F {
        return Ccds { base: 0x0005_99F0, count: 16, valid_bit: Some(0x800) };
    }
    if matches!(model, 0x61 | 0x44) {
        return Ccds { base: 0x0005_9B08, count: 8, valid_bit: None };
    }
    Ccds { base: 0x0005_9954, count: 8, valid_bit: None }
}

fn cpu_family_model() -> (u32, u32) {
    let eax = __cpuid(1).eax;
    let base_family = (eax >> 8) & 0xF;
    let base_model = (eax >> 4) & 0xF;
    let family = if base_family == 0xF { base_family + ((eax >> 20) & 0xFF) } else { base_family };
    let model = if base_family == 0xF { base_model | (((eax >> 16) & 0xF) << 4) } else { base_model };
    (family, model)
}
