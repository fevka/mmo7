//! Otomatik kurulum: Windows'un kendi (Microsoft imzali) winusb.inf "WinUsb Device" surucusunu MMO 7'ye kurar.
//! Zadig gerekmez, sertifika eklenmez, bir sey indirilmez. Yonetici izni ister.

use crate::sys::wide;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::*;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::Registry::*;

/// usb.rs bu GUID ile acar (Zadig'in yazdigiyla ayni olmak zorunda degil; registry'den okunur).
pub const INTERFACE_GUID: &str = "{24DABCA5-417D-4B5F-AA7D-7D4B27A52A5A}";
pub const MMO7_ID: &str = r"USB\VID_0738&PID_1713";

struct DevList(HDEVINFO);

impl Drop for DevList {
    fn drop(&mut self) {
        unsafe { SetupDiDestroyDeviceInfoList(self.0) };
    }
}

fn instance_id(set: HDEVINFO, dev: &SP_DEVINFO_DATA) -> String {
    instance_id_checked(set, dev).unwrap_or_default()
}

/// Aygit kimligi; okunamazsa Err (kaldirmada o aygit sessizce atlanmasin).
fn instance_id_checked(set: HDEVINFO, dev: &SP_DEVINFO_DATA) -> Result<String, String> {
    let mut buf = [0u16; 512];
    let mut n = 0u32;
    if unsafe { SetupDiGetDeviceInstanceIdW(set, dev, buf.as_mut_ptr(), buf.len() as u32, &mut n) } == 0 {
        return Err(format!("aygit kimligi okunamadi ({})", unsafe { GetLastError() }));
    }
    Ok(String::from_utf16_lossy(&buf[..buf.iter().position(|&c| c == 0).unwrap_or(0)]))
}

/// Bagli aygitlar arasinda kimligi `prefix` ile baslayani bulur.
fn find(prefix: &str) -> Result<(DevList, SP_DEVINFO_DATA), String> {
    unsafe {
        let set = SetupDiGetClassDevsW(null(), null(), null_mut(), DIGCF_PRESENT | DIGCF_ALLCLASSES);
        if set == INVALID_HANDLE_VALUE as HDEVINFO {
            return Err(format!("aygit listesi alinamadi ({})", GetLastError()));
        }
        let list = DevList(set);
        let want = prefix.to_uppercase();
        for i in 0.. {
            let mut dev: SP_DEVINFO_DATA = std::mem::zeroed();
            dev.cbSize = std::mem::size_of::<SP_DEVINFO_DATA>() as u32;
            if SetupDiEnumDeviceInfo(set, i, &mut dev) == 0 {
                break;
            }
            if instance_id(set, &dev).to_uppercase().starts_with(&want) {
                return Ok((list, dev));
            }
        }
        Err("MMO 7 bulunamadi (takili mi?)".into())
    }
}

/// winusb.inf icindeki [WINUSB] bolumunu (WinUsb Device) secili surucu yapar.
fn select_winusb(set: HDEVINFO, dev: &mut SP_DEVINFO_DATA) -> Result<SP_DRVINFO_DATA_V2_W, String> {
    unsafe {
        let mut ip: SP_DEVINSTALL_PARAMS_W = std::mem::zeroed();
        ip.cbSize = std::mem::size_of::<SP_DEVINSTALL_PARAMS_W>() as u32;
        if SetupDiGetDeviceInstallParamsW(set, dev, &mut ip) == 0 {
            return Err(format!("kurulum parametreleri okunamadi ({})", GetLastError()));
        }
        let inf = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into()) + r"\INF\winusb.inf";
        let w = wide(&inf);
        ip.DriverPath[..w.len()].copy_from_slice(&w);
        ip.Flags |= DI_ENUMSINGLEINF;
        ip.FlagsEx |= DI_FLAGSEX_ALLOWEXCLUDEDDRVS;
        if SetupDiSetDeviceInstallParamsW(set, dev, &ip) == 0 {
            return Err(format!("kurulum parametreleri yazilamadi ({})", GetLastError()));
        }
        if SetupDiBuildDriverInfoList(set, dev, SPDIT_CLASSDRIVER) == 0 {
            return Err(format!("surucu listesi kurulamadi ({})", GetLastError()));
        }
        for i in 0.. {
            let mut drv: SP_DRVINFO_DATA_V2_W = std::mem::zeroed();
            drv.cbSize = std::mem::size_of::<SP_DRVINFO_DATA_V2_W>() as u32;
            if SetupDiEnumDriverInfoW(set, dev, SPDIT_CLASSDRIVER, i, &mut drv) == 0 {
                break;
            }
            // ayrinti: bolum adi WINUSB olan (aciklama dile gore degisebilir, bolum adi degismez)
            let mut buf = vec![0u8; 8192];
            let detail = buf.as_mut_ptr() as *mut SP_DRVINFO_DETAIL_DATA_W;
            (*detail).cbSize = std::mem::size_of::<SP_DRVINFO_DETAIL_DATA_W>() as u32;
            let mut need = 0u32;
            if SetupDiGetDriverInfoDetailW(set, dev, &drv, detail, buf.len() as u32, &mut need) == 0 && GetLastError() != ERROR_INSUFFICIENT_BUFFER {
                continue;
            }
            let sec = &(*detail).SectionName;
            let section = String::from_utf16_lossy(&sec[..sec.iter().position(|&c| c == 0).unwrap_or(0)]);
            if section.eq_ignore_ascii_case("WINUSB") {
                return Ok(drv);
            }
        }
        Err("winusb.inf icinde WinUsb Device surucusu bulunamadi".into())
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    /// Fare takili degil
    Missing,
    /// Fare takili ama WinUSB'de degil (eski Mad Catz ya da Windows'un fare surucusu)
    NeedsSetup,
    /// Fare WinUSB'de, program kullanabilir
    Ready,
}

fn service(set: HDEVINFO, dev: &SP_DEVINFO_DATA) -> String {
    service_checked(set, dev).unwrap_or_default()
}

/// Aygitin surucu servisi. Surucusu olmayan aygitta "" (ozellik yok); baska hata Err.
fn service_checked(set: HDEVINFO, dev: &SP_DEVINFO_DATA) -> Result<String, String> {
    let mut buf = [0u16; 128];
    let ok = unsafe { SetupDiGetDeviceRegistryPropertyW(set, dev, SPDRP_SERVICE, null_mut(), buf.as_mut_ptr() as *mut u8, (buf.len() * 2) as u32, null_mut()) };
    if ok != 0 {
        return Ok(String::from_utf16_lossy(&buf[..buf.iter().position(|&c| c == 0).unwrap_or(0)]));
    }
    match unsafe { GetLastError() } {
        ERROR_INVALID_DATA => Ok(String::new()),
        e => Err(format!("surucu servisi okunamadi ({e})")),
    }
}

pub fn state() -> State {
    match find(MMO7_ID) {
        Err(_) => State::Missing,
        Ok((list, dev)) if service(list.0, &dev).eq_ignore_ascii_case("WinUSB") => State::Ready,
        Ok(_) => State::NeedsSetup,
    }
}

const USBDEVICE_CLASS: &str = "{88BAE032-5A81-49f0-BC3D-A4FF138216D6}";

/// MMO 7'ye WinUSB kurar. Yonetici olarak calismali.
pub fn install() -> Result<(), String> {
    let (list, mut dev) = find(MMO7_ID)?;
    // 0) WinUSB "USBDevice" sinifinda; fare HID sinifindaysa once sinifini degistir,
    //    yoksa Windows bu sinifin surucusunu listelemez (salt okuma denemesinde goruldu)
    let old = dev.ClassGuid;
    let u = crate::sys::guid(USBDEVICE_CLASS).expect("sabit GUID");
    let changed = (old.data1, old.data2, old.data3, old.data4) != (u.data1, u.data2, u.data3, u.data4);
    let set_class = |dev: &mut SP_DEVINFO_DATA, g: &windows_sys::core::GUID| unsafe {
        let s = wide(&format!(
            "{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{}}}",
            g.data1, g.data2, g.data3, g.data4[0], g.data4[1],
            g.data4[2..].iter().map(|b| format!("{b:02X}")).collect::<String>()
        ));
        SetupDiSetDeviceRegistryPropertyW(list.0, dev, SPDRP_CLASSGUID, s.as_ptr() as *const u8, (s.len() * 2) as u32) != 0
    };
    if changed && !set_class(&mut dev, &u) {
        return Err(format!("aygit sinifi degistirilemedi ({})", unsafe { GetLastError() }));
    }
    let r = install_winusb(list.0, &mut dev);
    // basarisizsa aygit eski surucusuyle yeni sinifta kalmasin
    if r.is_err() && changed && !set_class(&mut dev, &old) {
        crate::driver::log("kurulum geri alinamadi: aygit sinifi eski haline donmedi");
    }
    r
}

/// WinUSB'yi kaldirir: aygit kaydi silinir ve Windows'a yeniden taratilir. winusb.inf fareye kimlikle
/// eslesmedigi icin (yalniz elle secilince kurulur) Windows fareye kendi fare surucusunu (ya da surucu
/// deposunda varsa eski Mad Catz surucusunu) kurar. Yonetici olarak calismali.
pub fn uninstall() -> Result<(), String> {
    // takili olmayan kayitlar da: fare cikarilmisken ya da baska bir USB girisinde de WinUSB'ye baglanmis
    // olabilir. Kalirsa fare o girise takilinca program olmadan olu kalir.
    let (list, nodes) = unsafe {
        let set = SetupDiGetClassDevsW(null(), null(), null_mut(), DIGCF_ALLCLASSES);
        if set == INVALID_HANDLE_VALUE as HDEVINFO {
            return Err(format!("aygit listesi alinamadi ({})", GetLastError()));
        }
        let list = DevList(set);
        let want = MMO7_ID.to_uppercase();
        let mut nodes = vec![];
        for i in 0.. {
            let mut dev: SP_DEVINFO_DATA = std::mem::zeroed();
            dev.cbSize = std::mem::size_of::<SP_DEVINFO_DATA>() as u32;
            if SetupDiEnumDeviceInfo(set, i, &mut dev) == 0 {
                match GetLastError() {
                    ERROR_NO_MORE_ITEMS => break,
                    e => return Err(format!("aygit listesi okunamadi ({e})")),
                }
            }
            if instance_id_checked(set, &dev)?.to_uppercase().starts_with(&want) && service_checked(set, &dev)?.eq_ignore_ascii_case("WinUSB") {
                nodes.push(dev);
            }
        }
        (list, nodes)
    };
    if nodes.is_empty() {
        return Ok(()); // WinUSB'ye bagli MMO 7 kaydi yok
    }
    // calisan surucu fareyi birakmali: acik tutulursa Windows kaldirmayi yarim birakir (fare cikarilip
    // takilana kadar yeniden bulunamaz). Surucu 250 ms'de bir bakar.
    if crate::sys::set_driver_pause(true) {
        std::thread::sleep(std::time::Duration::from_millis(1200));
    }
    let r = remove_and_rescan(list, &nodes);
    crate::sys::set_driver_pause(false);
    r
}

fn remove_and_rescan(list: DevList, nodes: &[SP_DEVINFO_DATA]) -> Result<(), String> {
    unsafe {
        let (mut hubs, mut any_present, mut reboot_any) = (vec![], false, false);
        for dev in nodes {
            // takili olan: kayit silinince farenin takili oldugu USB hub'i yeniden taranir
            let (mut status, mut problem) = (0u32, 0u32);
            let present = CM_Get_DevNode_Status(&mut status, &mut problem, dev.DevInst, 0) == CR_SUCCESS;
            let mut hub = 0u32;
            if present && CM_Get_Parent(&mut hub, dev.DevInst, 0) == CR_SUCCESS {
                hubs.push(hub);
            }
            any_present |= present;
            let mut reboot = 0;
            // takili olmayan kayit icin Aygit Yoneticisi'nin "kaldir"i (DIF_REMOVE) yedek yol
            if DiUninstallDevice(null_mut(), list.0, dev, 0, &mut reboot) == 0 && (present || SetupDiCallClassInstaller(DIF_REMOVE, list.0, dev) == 0) {
                let e = GetLastError();
                return Err(format!("aygit kaldirilamadi ({e}){}", if present { "" } else { " (takili olmayan kayit)" }));
            }
            reboot_any |= reboot != 0;
        }
        crate::driver::log(&format!("WinUSB kaldirildi: {} kayit ({})", nodes.len(), if any_present { "fare takili" } else { "fare takili degil" }));
        if reboot_any {
            crate::driver::log("WinUSB kaldirma yarim kaldi: fare hala acik (baska bir program tutuyor olabilir)");
        }
        drop(list);
        if !any_present {
            return Ok(()); // fare takilinca Windows kendi fare surucusunu kurar
        }
        // donanim degisikliklerini tara: fare yeniden bulunur ve uygun surucu kurulur. Yalniz kokten taramak
        // fareyi geri getirmedi (denendi: aygit fare cikarilip takilana kadar kayboldu); once hub taranir.
        let flags = CM_REENUMERATE_SYNCHRONOUS | CM_REENUMERATE_RETRY_INSTALLATION;
        for hub in hubs {
            CM_Reenumerate_DevNode(hub, flags);
        }
        let mut root = 0u32;
        if CM_Locate_DevNodeW(&mut root, null(), CM_LOCATE_DEVNODE_NORMAL) == CR_SUCCESS {
            CM_Reenumerate_DevNode(root, flags);
        }
        // fare geri geldi mi (birkac saniye bekle)
        let back = (0..10).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(500));
            find(MMO7_ID).is_ok()
        });
        if !back {
            crate::driver::log("WinUSB kaldirildi ama fare yeniden bulunamadi: fareyi cikarip tak");
        }
        if reboot_any {
            crate::driver::log("WinUSB kaldirildi; Windows yeniden baslatma istiyor");
        }
    }
    Ok(())
}

fn install_winusb(set: HDEVINFO, dev: &mut SP_DEVINFO_DATA) -> Result<(), String> {
    unsafe {
        // 1) programin cihazi bulacagi arayuz GUID'i (WinUSB cihaz baslarken bunu okur)
        let key = SetupDiOpenDevRegKey(set, dev, DICS_FLAG_GLOBAL, 0, DIREG_DEV, KEY_SET_VALUE);
        if key == INVALID_HANDLE_VALUE as HKEY {
            return Err(format!("cihaz kayit anahtari acilamadi ({}) - yonetici izni gerekli", GetLastError()));
        }
        let mut v = wide(INTERFACE_GUID);
        v.push(0); // REG_MULTI_SZ: cift sifirla biter
        let r = RegSetValueExW(key, wide("DeviceInterfaceGUIDs").as_ptr(), 0, REG_MULTI_SZ, v.as_ptr() as *const u8, (v.len() * 2) as u32);
        RegCloseKey(key);
        if r != 0 {
            return Err(format!("arayuz GUID'i yazilamadi ({r})"));
        }

        // 2) Windows'un kendi WinUSB surucusunu kur
        let drv = select_winusb(set, dev)?;
        let mut reboot = 0;
        if DiInstallDevice(null_mut(), set, dev, &drv, 0, &mut reboot) == 0 {
            return Err(format!("surucu kurulamadi ({})", GetLastError()));
        }
        if reboot != 0 {
            crate::driver::log("kurulum tamam; Windows yeniden baslatma istiyor");
        }
    }
    Ok(())
}
