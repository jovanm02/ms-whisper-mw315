//! Programi: spisak iz Start menija, pokretanje i ikonice.

use std::path::{Path, PathBuf};
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{
    BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDIBits, GetObjectW,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree};
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, IShellItemImageFactory, KF_FLAG_DEFAULT, SHCreateItemFromParsingName,
    SHGetKnownFolderItem, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow, SW_SHOWNORMAL};
use windows::core::{HSTRING, w};

/// Programi iz Start menija (ime, putanja), sortirani po imenu.
/// Glavni izvor je "AppsFolder" (isti spisak kao Start meni, ukljucuje i Store/MSIX programe
/// poput Claude-a i Dia-e); ako on ne uspe, skupljaju se .lnk precice.
pub fn spisak() -> Vec<(String, String)> {
    let mut lista = apps_folder().unwrap_or_default();
    if lista.is_empty() {
        lista = precice();
    }
    let preskoci = ["uninstall", "deinstal", "readme", "read me", "help", "website", "documentation", "license", "release notes", "manual", "reset preferences"];
    lista.retain(|(ime, _): &(String, String)| {
        let m = ime.to_lowercase();
        !preskoci.iter().any(|p| m.contains(p))
    });
    lista.sort_by_key(|(ime, _)| ime.to_lowercase());
    lista.dedup_by(|a, b| a.0.eq_ignore_ascii_case(&b.0));
    lista
}

fn apps_folder() -> Option<Vec<(String, String)>> {
    unsafe {
        let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None).ok()?;
        let en: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems).ok()?;
        let mut lista = Vec::new();
        loop {
            let mut stavke: [Option<IShellItem>; 1] = [None];
            let mut n = 0u32;
            if en.Next(&mut stavke, Some(&mut n)).is_err() || n == 0 {
                break;
            }
            let Some(it) = stavke[0].take() else { break };
            let ime = it.GetDisplayName(SIGDN_NORMALDISPLAY).ok().map(|p| {
                let s = p.to_string().unwrap_or_default();
                CoTaskMemFree(Some(p.0 as _));
                s
            });
            let id = it.GetDisplayName(SIGDN_PARENTRELATIVEPARSING).ok().map(|p| {
                let s = p.to_string().unwrap_or_default();
                CoTaskMemFree(Some(p.0 as _));
                s
            });
            if let (Some(ime), Some(id)) = (ime, id) {
                if !ime.is_empty() && !id.is_empty() {
                    lista.push((ime, format!("shell:AppsFolder\\{id}")));
                }
            }
        }
        Some(lista)
    }
}

fn precice() -> Vec<(String, String)> {
    let mut koreni = Vec::new();
    if let Ok(p) = std::env::var("ProgramData") {
        koreni.push(PathBuf::from(p).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    if let Ok(p) = std::env::var("APPDATA") {
        koreni.push(PathBuf::from(p).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    let mut lista = Vec::new();
    for k in koreni {
        skupi(&k, 0, &mut lista);
    }
    lista
}

fn skupi(dir: &Path, dubina: u32, lista: &mut Vec<(String, String)>) {
    let Ok(ulazi) = std::fs::read_dir(dir) else { return };
    for u in ulazi.flatten() {
        let p = u.path();
        if p.is_dir() {
            if dubina < 4 {
                skupi(&p, dubina + 1, lista);
            }
        } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
            if let Some(ime) = p.file_stem().and_then(|s| s.to_str()) {
                lista.push((ime.to_string(), p.to_string_lossy().into_owned()));
            }
        }
    }
}

/// Pokrece program u posebnoj niti (ne sme da koci hook).
pub fn pokreni(putanja: String) {
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        // Windows pusta novi prozor u prvi plan samo ako je pokretac "dobio poslednji unos";
        // prazan taster + dozvola resavaju da se program ne otvori iza drugih prozora.
        crate::ulaz::prazan_taster();
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        let radni = Path::new(&putanja).parent().filter(|p| p.is_dir()).map(|p| HSTRING::from(p.as_os_str())).unwrap_or_default();
        ShellExecuteW(None, w!("open"), &HSTRING::from(putanja.as_str()), None, &radni, SW_SHOWNORMAL);
    });
}

/// Ikonica fajla (RGBA, premultiplied) velicine oko `vel` piksela. Nit mora imati COM.
pub fn ikona(putanja: &str, vel: u32) -> Option<(u32, u32, Vec<u8>)> {
    unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(putanja), None).ok()?;
        let bmp = f.GetImage(SIZE { cx: vel as i32, cy: vel as i32 }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK).ok()?;
        let mut bm = BITMAP::default();
        GetObjectW(bmp.into(), std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as _));
        let (w, h) = (bm.bmWidth, bm.bmHeight.abs());
        if w <= 0 || h <= 0 {
            let _ = DeleteObject(bmp.into());
            return None;
        }
        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut buf = vec![0u8; (w * h * 4) as usize];
        let dc = CreateCompatibleDC(None);
        let n = GetDIBits(dc, bmp, 0, h as u32, Some(buf.as_mut_ptr() as _), &mut bmi, DIB_RGB_COLORS);
        let _ = DeleteDC(dc);
        let _ = DeleteObject(bmp.into());
        if n == 0 {
            return None;
        }
        let ima_alfu = buf.chunks_exact(4).any(|p| p[3] != 0);
        for p in buf.chunks_exact_mut(4) {
            p.swap(0, 2);
            if !ima_alfu {
                p[3] = 255;
            }
        }
        Some((w as u32, h as u32, buf))
    }
}

/// COM za nit koja vadi ikonice.
pub fn com() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
}
