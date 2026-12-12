//! MMO 7'yi WinUSB uzerinden okur (surucuyu programin otomatik kurulumu ya da Zadig WinUSB yapar).

use std::ffi::c_void;
use std::ptr::{null, null_mut};
use windows_sys::core::GUID;
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::*;
use windows_sys::Win32::Devices::Usb::*;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::Registry::*;

pub const VID: u16 = 0x0738;
pub const PID: u16 = 0x1713;

use crate::sys::{guid as parse_guid, wide};

/// Kurulumun (installer.rs ya da Zadig) cihaza yazdigi arayuz GUID'leri (HKLM\...\Enum\USB\VID_0738&PID_1713\*\Device Parameters).
fn interface_guids() -> Vec<GUID> {
    let mut out = vec![];
    let base = wide(&format!(r"SYSTEM\CurrentControlSet\Enum\USB\VID_{VID:04X}&PID_{PID:04X}"));
    unsafe {
        let mut root: HKEY = null_mut();
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, base.as_ptr(), 0, KEY_READ, &mut root) != 0 {
            return out;
        }
        for i in 0.. {
            let mut name = [0u16; 256];
            let mut len = name.len() as u32;
            if RegEnumKeyExW(root, i, name.as_mut_ptr(), &mut len, null(), null_mut(), null_mut(), null_mut()) != 0 {
                break;
            }
            let sub = String::from_utf16_lossy(&name[..len as usize]) + r"\Device Parameters";
            let mut k: HKEY = null_mut();
            if RegOpenKeyExW(root, wide(&sub).as_ptr(), 0, KEY_READ, &mut k) != 0 {
                continue;
            }
            for value in ["DeviceInterfaceGUIDs", "DeviceInterfaceGUID"] {
                let mut buf = [0u16; 1024];
                let mut size = (buf.len() * 2) as u32;
                let v = wide(value);
                if RegQueryValueExW(k, v.as_ptr(), null(), null_mut(), buf.as_mut_ptr() as *mut u8, &mut size) == 0 {
                    let text = String::from_utf16_lossy(&buf[..size as usize / 2]);
                    out.extend(text.split('\0').filter_map(parse_guid));
                }
            }
            RegCloseKey(k);
        }
        RegCloseKey(root);
    }
    out
}

fn device_path() -> Result<Vec<u16>, String> {
    let needle = format!("vid_{VID:04x}&pid_{PID:04x}");
    for g in interface_guids() {
        unsafe {
            let mut n = 0u32;
            if CM_Get_Device_Interface_List_SizeW(&mut n, &g, null(), CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS || n <= 1 {
                continue;
            }
            let mut buf = vec![0u16; n as usize];
            if CM_Get_Device_Interface_ListW(&g, null(), buf.as_mut_ptr(), n, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
                continue;
            }
            for p in buf.split(|&c| c == 0).filter(|p| !p.is_empty()) {
                if String::from_utf16_lossy(p).to_lowercase().contains(&needle) {
                    let mut v = p.to_vec();
                    v.push(0);
                    return Ok(v);
                }
            }
        }
    }
    Err("MMO 7 bulunamadi (takili mi, surucusu WinUSB mi?)".into())
}

pub struct Mmo7 {
    file: HANDLE,
    h: WINUSB_INTERFACE_HANDLE,
    pipe: u8,
    size: u32,
    buf: Vec<u8>, // rapor tamponu: her okumada yeniden ayrilmasin
}

// Tutamaclar yalnizca surucu is parcaciginda kullanilir.
unsafe impl Send for Mmo7 {}

pub enum Read<'a> {
    Report(&'a [u8]),
    Timeout,
}

impl Mmo7 {
    pub fn open() -> Result<Mmo7, String> {
        let path = device_path()?;
        unsafe {
            let file = CreateFileW(
                path.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null(),
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED, // WinUSB bunu ister
                null_mut(),
            );
            if file == INVALID_HANDLE_VALUE {
                return Err(format!("MMO 7 acilamadi, baska bir program kullaniyor olabilir (hata {})", GetLastError()));
            }
            let mut h: WINUSB_INTERFACE_HANDLE = null_mut();
            if WinUsb_Initialize(file, &mut h) == 0 {
                let e = GetLastError();
                CloseHandle(file);
                return Err(format!("WinUsb_Initialize basarisiz (hata {e})"));
            }
            let mut me = Mmo7 { file, h, pipe: 0, size: 0, buf: vec![] };
            let mut desc: USB_INTERFACE_DESCRIPTOR = std::mem::zeroed();
            WinUsb_QueryInterfaceSettings(h, 0, &mut desc);
            for i in 0..desc.bNumEndpoints {
                let mut p: WINUSB_PIPE_INFORMATION = std::mem::zeroed();
                if WinUsb_QueryPipe(h, 0, i, &mut p) != 0 && p.PipeType == UsbdPipeTypeInterrupt && p.PipeId & 0x80 != 0 {
                    me.pipe = p.PipeId;
                    me.size = p.MaximumPacketSize as u32;
                    crate::driver::log(&format!("fare rapor araligi (bInterval): {} ms", p.Interval));
                    break;
                }
            }
            if me.pipe == 0 {
                return Err("farede okunacak interrupt IN ucu yok".into());
            }
            // Okuma 250 ms'de donsun: kapatma ve ayar yenileme beklemesin
            let timeout: u32 = 250;
            WinUsb_SetPipePolicy(h, me.pipe, PIPE_TRANSFER_TIMEOUT, 4, &timeout as *const u32 as *const c_void);
            // yazmac okumasi (DPI) okuma dongusunde yapilir: fare cevap vermezse imlec uzun donmasin
            let ctl: u32 = 100;
            WinUsb_SetPipePolicy(h, 0, PIPE_TRANSFER_TIMEOUT, 4, &ctl as *const u32 as *const c_void);
            Ok(me)
        }
    }

    /// Farenin bir yazmacini okur: vendor IN istegi (bmRequestType 0xC0, bRequest 0x90, wIndex = yazmac),
    /// 2 bayt buyuk-endian. Orijinal Mad Catz surucusunden (CModule_DPI_EE_Impl::Ioctl_GetCurrent) cikarildi.
    pub fn read_reg(&mut self, reg: u16) -> Result<u16, String> {
        let mut buf = [0u8; 2];
        let mut n = 0u32;
        let setup = WINUSB_SETUP_PACKET { RequestType: 0xC0, Request: 0x90, Value: 0, Index: reg, Length: 2 };
        let ok = unsafe { WinUsb_ControlTransfer(self.h, setup, buf.as_mut_ptr(), 2, &mut n, null()) };
        // fare 1 bayt donebiliyor; orijinal surucu de kisa cevaba izin verir (USBD_SHORT_TRANSFER_OK)
        // ve sifirlanmis 2 baytlik tamponu ayni sekilde yorumlar
        if ok == 0 || n == 0 {
            let e = unsafe { GetLastError() };
            return Err(format!("yazmac {reg:#x} okunamadi (basari={ok}, {n} bayt {buf:02x?}, hata {e})"));
        }
        Ok(u16::from_be_bytes(buf))
    }

    /// Farenin bir yazmacina yazar: vendor OUT istegi (bmRequestType 0x40, bRequest 0x91, wValue = deger,
    /// wIndex = yazmac). Orijinal Mad Catz surucusunden (CModule_DPI_EE_Impl::Ioctl_SetCurrent) cikarildi.
    pub fn write_reg(&mut self, reg: u16, value: u16) -> Result<(), String> {
        let mut n = 0u32;
        let setup = WINUSB_SETUP_PACKET { RequestType: 0x40, Request: 0x91, Value: value, Index: reg, Length: 0 };
        if unsafe { WinUsb_ControlTransfer(self.h, setup, null_mut(), 0, &mut n, null()) } == 0 {
            return Err(format!("yazmac {reg:#x} yazilamadi (hata {})", unsafe { GetLastError() }));
        }
        Ok(())
    }

    pub fn read(&mut self) -> Result<Read<'_>, String> {
        self.buf.resize(self.size as usize, 0);
        let mut n = 0u32;
        unsafe {
            if WinUsb_ReadPipe(self.h, self.pipe, self.buf.as_mut_ptr(), self.size, &mut n, null()) != 0 {
                return Ok(Read::Report(&self.buf[..(n as usize).min(self.buf.len())]));
            }
            match GetLastError() {
                ERROR_SEM_TIMEOUT => Ok(Read::Timeout),
                e => Err(format!("okuma hatasi {e} (fare cikarildi mi?)")),
            }
        }
    }
}

impl Drop for Mmo7 {
    fn drop(&mut self) {
        unsafe {
            WinUsb_Free(self.h);
            CloseHandle(self.file);
        }
    }
}

/// Farenin 8 baytlik raporu: 22 tus + 2 dolgu biti, X/Y int16, teker int8 (rapor tanimindan).
#[derive(Debug, PartialEq)]
pub struct Report {
    pub buttons: u32,
    pub dx: i32,
    pub dy: i32,
    pub wheel: i32,
}

pub fn parse(r: &[u8]) -> Option<Report> {
    if r.len() < 8 {
        return None;
    }
    Some(Report {
        buttons: u32::from_le_bytes([r[0], r[1], r[2], 0]) & 0x3F_FFFF,
        dx: i16::from_le_bytes([r[3], r[4]]) as i32,
        dy: i16::from_le_bytes([r[5], r[6]]) as i32,
        wheel: r[7] as i8 as i32,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_reports() {
        assert_eq!(parse(&[0x00, 0x80, 0, 0, 0, 1, 0, 0]), Some(Report { buttons: 1 << 15, dx: 0, dy: 1, wheel: 0 }));
        assert_eq!(parse(&[1, 0, 0, 0xFF, 0xFF, 0xFE, 0x7F, 0xFF]), Some(Report { buttons: 1, dx: -1, dy: 32766, wheel: -1 }));
        assert_eq!(parse(&[0; 4]), None);
    }

    #[test]
    fn guid_parse() {
        let g = parse_guid("{378de44c-56ef-11d1-bc8c-00a0c91405dd}").unwrap();
        assert_eq!(g.data1, 0x378de44c);
        assert_eq!(g.data4, [0xbc, 0x8c, 0x00, 0xa0, 0xc9, 0x14, 0x05, 0xdd]);
    }
}
