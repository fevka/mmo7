//! Kucuk Windows yardimcilari: tek kopya kilidi, acilista baslatma, simge.

use std::ptr::null_mut;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::Threading::*;

pub const DRIVER_MUTEX: &str = "Local\\MMO7Driver";
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "MMO7";

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Surucu yonetici olarak calisirken olusturdugu kilit ve paylasilan bellek, normal yetkili ayar penceresince
/// de acilabilsin: oturumdaki kullaniciya tam erisim ve orta butunluk etiketi. Cevrilemezse varsayilan (null).
pub fn shared_security() -> SECURITY_ATTRIBUTES {
    use windows_sys::Win32::Security::{Authorization::*, PSECURITY_DESCRIPTOR};
    let mut sd: PSECURITY_DESCRIPTOR = null_mut();
    let sddl = wide("D:(A;;GA;;;SY)(A;;GA;;;BA)(A;;GA;;;IU)S:(ML;;NW;;;ME)");
    let ok = unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.as_ptr(), SDDL_REVISION_1, &mut sd, null_mut()) } != 0;
    // shortcut: tanimlayici LocalFree edilmez; surec basina en fazla iki kez olusur
    SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: if ok { sd } else { null_mut() },
        bInheritHandle: 0,
    }
}

/// Surucu kilidini alir; baska bir surucu zaten calisiyorsa None. Kilit surec bitince birakilir.
pub fn take_driver_lock() -> Option<HANDLE> {
    unsafe {
        let sa = shared_security();
        let h = CreateMutexW(&sa, 0, wide(DRIVER_MUTEX).as_ptr());
        if h.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
            if !h.is_null() {
                CloseHandle(h);
            }
            return None;
        }
        Some(h)
    }
}

pub fn driver_running() -> bool {
    unsafe {
        let h = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, wide(DRIVER_MUTEX).as_ptr());
        if h.is_null() {
            return false;
        }
        CloseHandle(h);
        true
    }
}

pub fn guid(s: &str) -> Option<windows_sys::core::GUID> {
    let hex: String = s.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    if hex.len() != 32 {
        return None;
    }
    u128::from_str_radix(&hex, 16).ok().map(windows_sys::core::GUID::from_u128)
}

/// Ayni exe'yi yonetici olarak (UAC sorusuyla) calistirir ve bitmesini bekler; cikis kodunu doner.
pub fn run_elevated(arg: &str) -> Result<u32, String> {
    use windows_sys::Win32::UI::Shell::*;
    let (file, verb, params) = (wide(&exe()), wide("runas"), wide(arg));
    unsafe {
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS;
        info.lpVerb = verb.as_ptr();
        info.lpFile = file.as_ptr();
        info.lpParameters = params.as_ptr();
        info.nShow = 0; // SW_HIDE
        if ShellExecuteExW(&mut info) == 0 {
            return Err(match GetLastError() {
                ERROR_CANCELLED => "yonetici izni verilmedi".into(),
                e => format!("baslatilamadi ({e})"),
            });
        }
        WaitForSingleObject(info.hProcess, INFINITE);
        let mut code = 1u32;
        GetExitCodeProcess(info.hProcess, &mut code);
        CloseHandle(info.hProcess);
        Ok(code)
    }
}

/// Dosyayi varsayilan uygulamasiyla acar (yardim sayfasi -> tarayici). explorer.exe uzerinden: program yonetici
/// olarak calissa da tarayici normal yetkiyle acilir.
pub fn open(path: &std::path::Path) {
    if let Err(e) = std::process::Command::new(format!(r"{}\explorer.exe", system_root())).arg(path).spawn() {
        crate::driver::log(&format!("acilamadi: {e}"));
    }
}

fn exe() -> String {
    std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default()
}

/// Ayni exe'yi verilen argumanla yeni surec olarak baslatir.
pub fn spawn_self(arg: Option<&str>) {
    let mut c = std::process::Command::new(exe());
    if let Some(a) = arg {
        c.arg(a);
    }
    if let Err(e) = c.spawn() {
        crate::driver::log(&format!("baslatilamadi: {e}"));
    }
}

fn run_key(access: u32) -> Option<HKEY> {
    let mut k: HKEY = null_mut();
    let ok = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, wide(RUN_KEY).as_ptr(), 0, access, &mut k) } == 0;
    ok.then_some(k)
}

/// Eski surumlerin Run kaydi: programi yonetici olarak baslatamadigi icin gorevle degistirildi.
fn remove_run_value() {
    if let Some(k) = run_key(KEY_SET_VALUE) {
        unsafe {
            RegDeleteValueW(k, wide(RUN_VALUE).as_ptr());
            RegCloseKey(k);
        }
    }
}

fn system_root() -> String {
    std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into())
}

fn schtasks(args: &[&str]) -> bool {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    // tam yol: yalin ad once exe'nin klasorune bakar, oraya birakilan bir schtasks.exe yonetici olarak calisirdi
    std::process::Command::new(format!(r"{}\System32\schtasks.exe", system_root())).args(args).creation_flags(CREATE_NO_WINDOW).output().map(|o| o.status.success()).unwrap_or(false)
}

pub fn autostart_enabled() -> bool {
    schtasks(&["/Query", "/TN", RUN_VALUE])
}

/// Acilista baslatma bir Gorev Zamanlayici gorevidir; olusturmak yonetici ister, bunu yonetici olarak ayni exe yapar.
pub fn set_autostart(on: bool) -> Result<(), String> {
    remove_run_value();
    if on == autostart_enabled() {
        return Ok(());
    }
    // kullanici adi burada okunur: UAC'ye baska bir yonetici hesabi girilirse gorev yine bu kullaniciya kurulsun
    let user = format!("{}\\{}", std::env::var("USERDOMAIN").unwrap_or_default(), std::env::var("USERNAME").unwrap_or_default());
    let arg = if on { format!("--baslangic-ac \"{user}\"") } else { "--baslangic-kapat".into() };
    match run_elevated(&arg)? {
        0 => Ok(()),
        c => Err(format!("baslangic gorevi ayarlanamadi ({c})")),
    }
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Yonetici olarak calisir. Gorev, kullanici oturum acinca programi en yuksek yetkiyle baslatir:
/// yonetici olarak acilmis pencerelere de tus/tik gonderebilsin diye (UIPI).
pub fn write_autostart_task(user: Option<&str>) -> Result<(), String> {
    let Some(user) = user else {
        return if schtasks(&["/Delete", "/TN", RUN_VALUE, "/F"]) { Ok(()) } else { Err("gorev silinemedi".into()) };
    };
    let user = xml_escape(user);
    // Priority 4 = normal; varsayilan 7 (dusuk) fare olaylarini geciktirebilir. ExecutionTimeLimit PT0S = sinirsiz (varsayilan 72 saat).
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{user}</UserId></LogonTrigger></Triggers>
  <Principals><Principal id="Author"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>4</Priority>
  </Settings>
  <Actions Context="Author"><Exec><Command>{}</Command></Exec></Actions>
</Task>"#,
        xml_escape(&exe())
    );
    // Windows\Temp + tahmin edilemez ad + create_new: normal yetkili bir surec dosyayi araya girip degistiremesin
    let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let path = std::path::PathBuf::from(format!(r"{}\Temp\mmo7_task_{}_{nonce}.xml", system_root(), std::process::id()));
    let bytes: Vec<u8> = std::iter::once(0xFEFFu16).chain(xml.encode_utf16()).flat_map(u16::to_le_bytes).collect();
    {
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(|e| e.to_string())?;
        f.write_all(&bytes).map_err(|e| e.to_string())?;
    }
    let ok = schtasks(&["/Create", "/TN", RUN_VALUE, "/XML", &path.display().to_string(), "/F"]);
    let _ = std::fs::remove_file(&path);
    if ok { Ok(()) } else { Err("gorev olusturulamadi".into()) }
}

pub const LOGO_64: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/logo_64.png"));
pub const LOGO_256: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/logo_256.png"));

/// Pencere ve tepsi simgesi: uygulama logosu (build.rs'in kuculttugu 64x64 PNG).
pub fn icon_rgba() -> (Vec<u8>, u32, u32) {
    let img = image::load_from_memory(LOGO_64).expect("gomulu logo bozuk").to_rgba8();
    let (w, h) = img.dimensions();
    (img.into_raw(), w, h)
}
