use crate::reading::Reading;
use std::ffi::c_void;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::Ioctl::{
    IOCTL_STORAGE_QUERY_PROPERTY, PropertyStandardQuery, STORAGE_PROPERTY_ID, StorageDeviceProperty,
    StorageDeviceProtocolSpecificProperty,
};
use windows::core::HSTRING;

const MAX_DRIVES: u32 = 16;
const PROTOCOL_TYPE_NVME: u32 = 3;
const NVME_DATA_TYPE_LOG_PAGE: u32 = 2;
const SMART_LOG_PAGE: u32 = 0x02;
const QUERY_HEADER: usize = 8;
const PROTOCOL_DATA_SIZE: usize = 40;
const LOG_LENGTH: usize = 512;
const KELVIN: f64 = 273.15;

pub fn read() -> Vec<Reading> {
    (0..MAX_DRIVES).filter_map(Drive::open).flat_map(|drive| drive.readings()).collect()
}

struct Drive {
    handle: HANDLE,
}

impl Drop for Drive {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.handle);
        }
    }
}

fn put_u32(buffer: &mut [u8], offset: usize, value: u32) {
    buffer[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn u16_at(buffer: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([buffer[offset], buffer[offset + 1]])
}

fn u32_at(buffer: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([buffer[offset], buffer[offset + 1], buffer[offset + 2], buffer[offset + 3]])
}

fn kelvin_reading(kelvin: u16, sensor: String) -> Option<Reading> {
    (kelvin > 0)
        .then(|| Reading::new("vitals.disk.temperature", "Cel", f64::from(kelvin) - KELVIN).label("sensor", sensor))
}

impl Drive {
    fn open(index: u32) -> Option<Self> {
        let path = HSTRING::from(format!(r"\\.\PhysicalDrive{index}"));
        let handle = unsafe {
            CreateFileW(
                &path,
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAGS_AND_ATTRIBUTES(0),
                None,
            )
        }
        .ok()?;
        Some(Self { handle })
    }

    fn ioctl(&self, mut buffer: Vec<u8>, input_length: usize) -> Option<Vec<u8>> {
        let mut returned = 0u32;
        let length = buffer.len() as u32;
        let pointer = buffer.as_mut_ptr() as *mut c_void;
        unsafe {
            DeviceIoControl(
                self.handle,
                IOCTL_STORAGE_QUERY_PROPERTY,
                Some(pointer as *const c_void),
                input_length as u32,
                Some(pointer),
                length,
                Some(&mut returned),
                None,
            )
        }
        .ok()?;
        Some(buffer)
    }

    fn query_header(property: STORAGE_PROPERTY_ID, size: usize) -> Vec<u8> {
        let mut buffer = vec![0u8; size];
        put_u32(&mut buffer, 0, property.0 as u32);
        put_u32(&mut buffer, 4, PropertyStandardQuery.0 as u32);
        buffer
    }

    fn model(&self) -> Option<String> {
        let buffer = self.ioctl(Self::query_header(StorageDeviceProperty, 1024), 12)?;
        let offset = u32_at(&buffer, 16) as usize;
        if offset == 0 || offset >= buffer.len() {
            return None;
        }
        let end = buffer[offset..].iter().position(|b| *b == 0).map_or(buffer.len(), |p| offset + p);
        Some(String::from_utf8_lossy(&buffer[offset..end]).trim().to_string())
    }

    fn smart_log(&self) -> Option<Vec<u8>> {
        let size = QUERY_HEADER + PROTOCOL_DATA_SIZE + LOG_LENGTH;
        let mut request = Self::query_header(StorageDeviceProtocolSpecificProperty, size);
        put_u32(&mut request, QUERY_HEADER, PROTOCOL_TYPE_NVME);
        put_u32(&mut request, QUERY_HEADER + 4, NVME_DATA_TYPE_LOG_PAGE);
        put_u32(&mut request, QUERY_HEADER + 8, SMART_LOG_PAGE);
        put_u32(&mut request, QUERY_HEADER + 16, PROTOCOL_DATA_SIZE as u32);
        put_u32(&mut request, QUERY_HEADER + 20, LOG_LENGTH as u32);
        let response = self.ioctl(request, size)?;
        let data_offset = u32_at(&response, 8 + 16) as usize;
        let start = 8 + data_offset;
        (start + LOG_LENGTH <= response.len()).then(|| response[start..start + LOG_LENGTH].to_vec())
    }

    fn readings(&self) -> Vec<Reading> {
        let Some(log) = self.smart_log() else { return Vec::new() };
        let model = self.model().unwrap_or_else(|| "unknown".into());
        let composite = kelvin_reading(u16_at(&log, 1), "composite".into());
        let sensors = (0..8).filter_map(|i| kelvin_reading(u16_at(&log, 200 + i * 2), format!("sensor{}", i + 1)));
        let health = [
            Reading::new("vitals.disk.wear", "1", f64::from(log[5]) / 100.0),
            Reading::new("vitals.disk.critical_warning", "", f64::from(log[0])),
            Reading::new("vitals.disk.media_errors", "", f64::from(u32_at(&log, 160))),
            Reading::new("vitals.disk.warning_temperature_minutes", "min", f64::from(u32_at(&log, 192))),
            Reading::new("vitals.disk.critical_temperature_minutes", "min", f64::from(u32_at(&log, 196))),
        ];
        composite.into_iter().chain(sensors).chain(health).map(|r| r.label("disk", model.clone())).collect()
    }
}
