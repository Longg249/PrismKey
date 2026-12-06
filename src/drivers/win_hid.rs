use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use windows::core::PCWSTR;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW,
    SetupDiGetDeviceInterfaceDetailW, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT,
    SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W,
};
use windows::Win32::Devices::HumanInterfaceDevice::{
    HidD_FreePreparsedData, HidD_GetAttributes, HidD_GetFeature, HidD_GetHidGuid,
    HidD_GetManufacturerString, HidD_GetPreparsedData, HidD_GetProductString,
    HidD_GetSerialNumberString, HidD_SetFeature, HidD_SetOutputReport, HidP_GetCaps,
    HIDD_ATTRIBUTES, HIDP_CAPS, PHIDP_PREPARSED_DATA,
};
use windows::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, WriteFile, FILE_FLAGS_AND_ATTRIBUTES, FILE_GENERIC_READ, FILE_GENERIC_WRITE,
    FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};

#[derive(Debug, Clone)]
pub struct HidDeviceInfo {
    pub path: String,
    pub vendor_id: u16,
    pub product_id: u16,
    pub version_number: u16,
    pub usage_page: u16,
    pub output_report_len: u16,
    pub feature_report_len: u16,
    pub manufacturer: String,
    pub product: String,
    pub serial: String,
}

pub struct HidHandle(HANDLE);

unsafe impl Send for HidHandle {}

impl HidHandle {
    pub fn open_rw(path: &str) -> Option<Self> {
        let wide: Vec<u16> = OsStr::new(path).encode_wide().chain(Some(0)).collect();
        let h = unsafe {
            CreateFileW(
                PCWSTR(wide.as_ptr()),
                (FILE_GENERIC_READ | FILE_GENERIC_WRITE).0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAGS_AND_ATTRIBUTES(0),
                HANDLE::default(),
            )
        }
        .ok()?;
        if h.is_invalid() || h == INVALID_HANDLE_VALUE {
            return None;
        }
        Some(Self(h))
    }

    pub fn set_feature(&self, data: &[u8]) -> bool {
        unsafe { HidD_SetFeature(self.0, data.as_ptr() as *const _, data.len() as u32) }.as_bool()
    }

    pub fn get_feature(&self, buf: &mut [u8]) -> bool {
        unsafe { HidD_GetFeature(self.0, buf.as_mut_ptr() as *mut _, buf.len() as u32) }.as_bool()
    }

    pub fn write_output(&self, data: &[u8]) -> bool {
        let mut written = 0u32;
        let ok = unsafe { WriteFile(self.0, Some(data), Some(&mut written), None) }.is_ok();
        if ok {
            return true;
        }
        unsafe { HidD_SetOutputReport(self.0, data.as_ptr() as *const _, data.len() as u32) }
            .as_bool()
    }
}

impl Drop for HidHandle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

fn utf16_to_string(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len]).trim().to_string()
}

pub fn enumerate_hid(vendor_ids: &[u16]) -> Vec<HidDeviceInfo> {
    let mut results = Vec::new();
    let guid = unsafe { HidD_GetHidGuid() };
    let hdev = unsafe {
        SetupDiGetClassDevsW(
            Some(&guid),
            PCWSTR::null(),
            None,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        )
    };
    let Ok(hdev) = hdev else {
        return results;
    };

    let vid_tags: Vec<String> = vendor_ids.iter().map(|v| format!("vid_{v:04x}")).collect();
    let mut idx = 0u32;
    loop {
        let mut did = SP_DEVICE_INTERFACE_DATA {
            cbSize: std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
            ..Default::default()
        };
        if unsafe { SetupDiEnumDeviceInterfaces(hdev, None, &guid, idx, &mut did) }.is_err() {
            break;
        }
        idx += 1;

        let mut req_size = 0u32;
        let _ = unsafe {
            SetupDiGetDeviceInterfaceDetailW(hdev, &did, None, 0, Some(&mut req_size), None)
        };
        if req_size == 0 {
            continue;
        }

        let mut buf = vec![0u8; req_size as usize];
        let detail_ptr = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
        unsafe {
            (*detail_ptr).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            if SetupDiGetDeviceInterfaceDetailW(
                hdev,
                &did,
                Some(detail_ptr),
                req_size,
                None,
                None,
            )
            .is_err()
            {
                continue;
            }
        }

        let path_ptr = unsafe { std::ptr::addr_of!((*detail_ptr).DevicePath) as *const u16 };
        let max_u16 = (req_size as usize).saturating_sub(4) / 2;
        let path_slice = unsafe { std::slice::from_raw_parts(path_ptr, max_u16) };
        let path = utf16_to_string(path_slice);
        let low = path.to_lowercase();
        if !vid_tags.is_empty() && !vid_tags.iter().any(|t| low.contains(t)) {
            continue;
        }

        let wide: Vec<u16> = OsStr::new(&path).encode_wide().chain(Some(0)).collect();
        let Ok(h) = (unsafe {
            CreateFileW(
                PCWSTR(wide.as_ptr()),
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAGS_AND_ATTRIBUTES(0),
                HANDLE::default(),
            )
        }) else {
            continue;
        };
        if h.is_invalid() || h == INVALID_HANDLE_VALUE {
            continue;
        }

        let mut attr = HIDD_ATTRIBUTES {
            Size: std::mem::size_of::<HIDD_ATTRIBUTES>() as u32,
            ..Default::default()
        };
        let has_attr = unsafe { HidD_GetAttributes(h, &mut attr) }.as_bool();
        if !has_attr || (!vendor_ids.is_empty() && !vendor_ids.contains(&attr.VendorID)) {
            unsafe {
                let _ = CloseHandle(h);
            }
            continue;
        }

        let mut pp = PHIDP_PREPARSED_DATA::default();
        let mut caps = HIDP_CAPS::default();
        if unsafe { HidD_GetPreparsedData(h, &mut pp) }.as_bool() {
            let _ = unsafe { HidP_GetCaps(pp, &mut caps) };
            let _ = unsafe { HidD_FreePreparsedData(pp) };
        }

        let mut mbuf = [0u16; 128];
        let mut pbuf = [0u16; 128];
        let mut sbuf = [0u16; 128];
        let has_serial = unsafe {
            let _ = HidD_GetManufacturerString(h, mbuf.as_mut_ptr() as *mut _, 256);
            let _ = HidD_GetProductString(h, pbuf.as_mut_ptr() as *mut _, 256);
            let ok = HidD_GetSerialNumberString(h, sbuf.as_mut_ptr() as *mut _, 256).as_bool();
            let _ = CloseHandle(h);
            ok
        };

        results.push(HidDeviceInfo {
            path,
            vendor_id: attr.VendorID,
            product_id: attr.ProductID,
            version_number: attr.VersionNumber,
            usage_page: caps.UsagePage,
            output_report_len: caps.OutputReportByteLength,
            feature_report_len: caps.FeatureReportByteLength,
            manufacturer: utf16_to_string(&mbuf),
            product: utf16_to_string(&pbuf),
            serial: if has_serial { utf16_to_string(&sbuf) } else { String::new() },
        });
    }

    unsafe {
        let _ = SetupDiDestroyDeviceInfoList(hdev);
    }
    results
}
