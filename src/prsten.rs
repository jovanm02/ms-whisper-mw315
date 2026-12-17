//! Prsten akcija: providan prozor oko kursora sa 8 akcija.
//!
//! Radi na niti za ulaz (ista nit kao hook-ovi), pa hook direktno javlja pomeranje i klikove.
//! - Drzi dugme, pomeri mis ka akciji, pusti: akcija se izvrsi.
//! - Kratak klik na dugme: prsten ostaje otvoren, klikni akciju (ili sredinu / Esc za zatvaranje).

use crate::akcije::{self, Akcija, Vrsta};
use crate::ulaz;
use fontdue::{Font, FontSettings};
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tiny_skia::{Color, FillRule, IntSize, Paint, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, BI_RGB, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, MONITOR_DEFAULTTONEAREST, MonitorFromPoint, SelectObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

pub const BROJ: usize = 8;

// Mere pri 100 % (skaliraju se po DPI monitora)
const SIRINA: f32 = 640.0;
const VISINA: f32 = 440.0;
const POLUPRECNIK: f32 = 86.0;
const KRUG: f32 = 25.0;
const SREDINA: f32 = 15.0;
/// Do ovolike udaljenosti od sredine (posle kruga akcije) jos se racuna izbor.
const DOMET: f32 = 260.0;
/// Krace drzanje dugmeta od ovoga = prsten ostaje otvoren za klik.
const KRATAK_KLIK: Duration = Duration::from_millis(350);

const WM_IZVRSI: u32 = WM_APP + 21;
const TAJMER_ZATVORI: usize = 7;

const AKCENT: [u8; 4] = [0x00, 0xD1, 0xBE, 0xFF];
const BELA: [u8; 4] = [0xF4, 0xF4, 0xF4, 0xFF];
const CRNA: [u8; 4] = [0x08, 0x08, 0x0A, 0xFF];

struct Fontovi {
    tekst: Font,
    ikone: Option<Font>,
}

struct Stanje {
    hwnd: HWND,
    otvoren: bool,
    centar: POINT,
    skala: f32,
    izabran: Option<usize>,
    lepljiv: bool,
    otvoren_u: Instant,
    guta_gore: bool,
    fontovi: Fontovi,
    /// Ikonice programa po (putanja, velicina).
    ikone_programa: HashMap<(String, u32), Option<Pixmap>>,
}

thread_local! {
    static S: RefCell<Option<Stanje>> = const { RefCell::new(None) };
}

/// Radi sa stanjem; ako je zauzeto (ponovni ulazak iz hook-a) ne radi nista.
fn sa<T>(podrazumevano: T, f: impl FnOnce(&mut Stanje) -> T) -> T {
    S.with(|c| match c.try_borrow_mut() {
        Ok(mut s) => match s.as_mut() {
            Some(s) => f(s),
            None => podrazumevano,
        },
        Err(_) => podrazumevano,
    })
}

fn napravi() {
    let postoji = S.with(|c| c.try_borrow().map(|s| s.is_some()).unwrap_or(true));
    if postoji {
        return;
    }
    let tekst = Font::from_bytes(include_bytes!("../assets/fonts/Figtree-Bold.ttf") as &[u8], FontSettings::default()).expect("Figtree");
    let ikone = ["SegoeIcons.ttf", "segmdl2.ttf"]
        .iter()
        .filter_map(|f| std::fs::read(format!("C:\\Windows\\Fonts\\{f}")).ok())
        .find_map(|b| Font::from_bytes(b, FontSettings::default()).ok());
    let hwnd = unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let klasa = WNDCLASSW { lpfnWndProc: Some(prozor), hInstance: hinst.into(), lpszClassName: w!("MW315Prsten"), ..Default::default() };
        RegisterClassW(&klasa);
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
            w!("MW315Prsten"),
            w!("MW-315 prsten"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(hinst.into()),
            None,
        )
        .unwrap_or_default()
    };
    S.with(|c| {
        if let Ok(mut s) = c.try_borrow_mut() {
            *s = Some(Stanje {
                hwnd,
                otvoren: false,
                centar: POINT::default(),
                skala: 1.0,
                izabran: None,
                lepljiv: false,
                otvoren_u: Instant::now(),
                guta_gore: false,
                fontovi: Fontovi { tekst, ikone },
                ikone_programa: HashMap::new(),
            });
        }
    });
}

pub fn otvoren() -> bool {
    sa(false, |s| s.otvoren)
}

/// Pritisnuto dugme sa akcijom "Prsten akcija". Ako je prsten vec otvoren, zatvara ga.
pub fn otvori() {
    napravi();
    let mut pt = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut pt);
    }
    sa((), |s| {
        if s.otvoren {
            sakrij(s);
            return;
        }
        s.skala = dpi(pt) / 96.0;
        s.centar = pt;
        s.izabran = None;
        s.lepljiv = false;
        s.guta_gore = false;
        s.otvoren_u = Instant::now();
        s.otvoren = true;
        nacrtaj(s);
        unsafe {
            let _ = ShowWindow(s.hwnd, SW_SHOWNOACTIVATE);
            SetTimer(Some(s.hwnd), TAJMER_ZATVORI, 20_000, None);
        }
    });
}

/// Pusteno dugme koje je otvorilo prsten.
pub fn pusti() {
    sa((), |s| {
        if !s.otvoren || s.lepljiv {
            return;
        }
        if let Some(i) = s.izabran {
            izaberi(s, i);
        } else if s.otvoren_u.elapsed() < KRATAK_KLIK {
            s.lepljiv = true;
        } else {
            sakrij(s);
        }
    });
}

/// Mis se pomerio dok je prsten otvoren.
pub fn pomeri(pt: POINT) {
    sa((), |s| {
        if !s.otvoren {
            return;
        }
        let novi = sektor(s, pt);
        if novi != s.izabran {
            s.izabran = novi;
            nacrtaj(s);
        }
    });
}

/// Klik dok je prsten otvoren. Vraca true ako klik treba progutati.
pub fn klik(pt: POINT, levi: bool) -> bool {
    sa(false, |s| {
        if !s.otvoren {
            return false;
        }
        s.guta_gore = true;
        match (levi, sektor(s, pt)) {
            (true, Some(i)) => izaberi(s, i),
            _ => sakrij(s),
        }
        true
    })
}

/// Da li treba progutati pustanje dugmeta ciji je pritisak progutan.
pub fn guta_gore() -> bool {
    sa(false, |s| std::mem::take(&mut s.guta_gore))
}

/// Samo za probu izgleda (MW315_TEST_PRSTEN).
pub fn proba_izbor(i: Option<usize>) {
    sa((), |s| {
        s.izabran = i.filter(|i| *i < BROJ);
        s.lepljiv = true;
        nacrtaj(s);
    });
}

pub fn zatvori() {
    sa((), sakrij);
}

fn sakrij(s: &mut Stanje) {
    s.otvoren = false;
    s.izabran = None;
    unsafe {
        let _ = KillTimer(Some(s.hwnd), TAJMER_ZATVORI);
        let _ = ShowWindow(s.hwnd, SW_HIDE);
    }
}

fn izaberi(s: &mut Stanje, i: usize) {
    sakrij(s);
    // Akcija se salje posle izlaska iz hook-a (SendInput iz hook-a je nezgodan).
    unsafe {
        let _ = PostMessageW(Some(s.hwnd), WM_IZVRSI, WPARAM(i), LPARAM(0));
    }
}

fn akcije_prstena() -> Vec<Akcija> {
    ulaz::d().prsten.read().map(|v| v.clone()).unwrap_or_default()
}

fn prazno(a: Option<&Akcija>) -> bool {
    a.is_none_or(|a| matches!(a.vrsta, Vrsta::Iskljuceno | Vrsta::Podrazumevano | Vrsta::Prsten | Vrsta::Precizno))
}

fn sektor(s: &Stanje, pt: POINT) -> Option<usize> {
    let dx = (pt.x - s.centar.x) as f32 / s.skala;
    let dy = (pt.y - s.centar.y) as f32 / s.skala;
    let dist = (dx * dx + dy * dy).sqrt();
    if dist < SREDINA + 6.0 || dist > DOMET {
        return None;
    }
    // 0 = gore, raste u smeru kazaljke
    let ugao = dx.atan2(-dy).rem_euclid(std::f32::consts::TAU);
    let i = (ugao / (std::f32::consts::TAU / BROJ as f32)).round() as usize % BROJ;
    let akcije = akcije_prstena();
    if prazno(akcije.get(i)) { None } else { Some(i) }
}

fn dpi(pt: POINT) -> f32 {
    unsafe {
        let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let (mut x, mut y) = (96u32, 96u32);
        if GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut x, &mut y).is_ok() { x as f32 } else { 96.0 }
    }
}

unsafe extern "system" fn prozor(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_IZVRSI => {
                if let Some(a) = akcije_prstena().get(wparam.0) {
                    ulaz::izvrsi_jednom(a);
                }
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == TAJMER_ZATVORI => {
                zatvori();
                LRESULT(0)
            }
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

// ------------------------------------------------------------------ crtanje

fn boja(c: [u8; 4]) -> Color {
    Color::from_rgba8(c[0], c[1], c[2], c[3])
}

fn krug(p: &mut Pixmap, x: f32, y: f32, r: f32, ispuna: [u8; 4], ivica: Option<([u8; 4], f32)>) {
    let Some(put) = PathBuilder::from_circle(x, y, r) else { return };
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.set_color(boja(ispuna));
    p.fill_path(&put, &paint, FillRule::Winding, Transform::identity(), None);
    if let Some((c, w)) = ivica {
        paint.set_color(boja(c));
        p.stroke_path(&put, &paint, &Stroke { width: w, ..Default::default() }, Transform::identity(), None);
    }
}

fn pravougaonik(p: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, ispuna: [u8; 4], ivica: Option<([u8; 4], f32)>) {
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.quad_to(x + w, y, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.quad_to(x + w, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.quad_to(x, y + h, x, y + h - r);
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.close();
    let Some(put) = pb.finish() else { return };
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.set_color(boja(ispuna));
    p.fill_path(&put, &paint, FillRule::Winding, Transform::identity(), None);
    if let Some((c, sw)) = ivica {
        paint.set_color(boja(c));
        p.stroke_path(&put, &paint, &Stroke { width: sw, ..Default::default() }, Transform::identity(), None);
    }
}

/// Upisuje masku pokrivenosti glifa (premultiplied RGBA).
fn glif(p: &mut Pixmap, cov: &[u8], w: usize, h: usize, x0: i32, y0: i32, c: [u8; 4]) {
    let (pw, ph) = (p.width() as i32, p.height() as i32);
    let data = p.data_mut();
    for gy in 0..h as i32 {
        for gx in 0..w as i32 {
            let (x, y) = (x0 + gx, y0 + gy);
            if x < 0 || y < 0 || x >= pw || y >= ph {
                continue;
            }
            let a = cov[(gy as usize) * w + gx as usize] as u32 * c[3] as u32 / 255;
            if a == 0 {
                continue;
            }
            let i = ((y * pw + x) * 4) as usize;
            for k in 0..3 {
                let src = c[k] as u32 * a / 255;
                data[i + k] = (src + data[i + k] as u32 * (255 - a) / 255) as u8;
            }
            data[i + 3] = (a + data[i + 3] as u32 * (255 - a) / 255) as u8;
        }
    }
}

fn sirina_teksta(f: &Font, t: &str, px: f32) -> f32 {
    t.chars().map(|c| f.metrics(c, px).advance_width).sum()
}

fn tekst(p: &mut Pixmap, f: &Font, t: &str, px: f32, x: f32, osnovna: f32, c: [u8; 4]) {
    let mut olovka = x;
    for ch in t.chars() {
        let (m, cov) = f.rasterize(ch, px);
        let gx = (olovka + m.xmin as f32).round() as i32;
        let gy = (osnovna - m.height as f32 - m.ymin as f32).round() as i32;
        glif(p, &cov, m.width, m.height, gx, gy, c);
        olovka += m.advance_width;
    }
}

/// Glif centriran na tacki (za ikonice).
fn znak(p: &mut Pixmap, f: &Font, ch: char, px: f32, cx: f32, cy: f32, c: [u8; 4]) {
    let (m, cov) = f.rasterize(ch, px);
    let gx = (cx - m.width as f32 / 2.0).round() as i32;
    let gy = (cy - m.height as f32 / 2.0).round() as i32;
    glif(p, &cov, m.width, m.height, gx, gy, c);
}

fn nacrtaj(s: &mut Stanje) {
    let k = s.skala;
    let vel_ikone = (30.0 * k).round() as u32;
    for a in akcije_prstena() {
        if let Vrsta::Program(put) = &a.vrsta {
            s.ikone_programa.entry((put.clone(), vel_ikone)).or_insert_with(|| {
                let (w, h, rgba) = crate::programi::ikona(put, vel_ikone)?;
                Pixmap::from_vec(rgba, IntSize::from_wh(w, h)?)
            });
        }
    }
    let s: &Stanje = s;
    let (w, h) = ((SIRINA * k).ceil() as u32, (VISINA * k).ceil() as u32);
    let Some(mut p) = Pixmap::new(w, h) else { return };
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    let akcije = akcije_prstena();
    let f = &s.fontovi;

    // blaga senka iza prstena da se vidi i na svetloj pozadini
    for (r, a) in [(POLUPRECNIK + KRUG + 16.0, 22u8), (POLUPRECNIK + KRUG + 9.0, 28), (POLUPRECNIK + KRUG + 3.0, 34)] {
        krug(&mut p, cx, cy, r * k, [0, 0, 0, a], None);
    }

    for i in 0..BROJ {
        let ugao = i as f32 * std::f32::consts::TAU / BROJ as f32;
        let (sn, cs) = ugao.sin_cos();
        let (x, y) = (cx + sn * POLUPRECNIK * k, cy - cs * POLUPRECNIK * k);
        let a = akcije.get(i);
        if prazno(a) {
            krug(&mut p, x, y, 6.0 * k, [0x3A, 0x3A, 0x40, 0xE0], None);
            continue;
        }
        let a = a.unwrap();
        let izabran = s.izabran == Some(i);
        let (ispuna, ikona_boja) = if izabran { (AKCENT, CRNA) } else { ([0x14, 0x14, 0x17, 0xF5], BELA) };
        krug(&mut p, x, y, (if izabran { KRUG + 3.0 } else { KRUG }) * k, ispuna, Some(([0x34, 0x34, 0x3A, 0xFF], 1.0 * k)));
        let slika = match &a.vrsta {
            Vrsta::Program(put) => s.ikone_programa.get(&(put.clone(), vel_ikone)).and_then(|o| o.as_ref()),
            _ => None,
        };
        if let Some(pm) = slika {
            // ikonica programa, smanjena na velicinu kruga ako je Windows dao vecu
            let cilj = 30.0 * k;
            let sk = (cilj / pm.width().max(pm.height()) as f32).min(1.0);
            let (iw, ih) = (pm.width() as f32 * sk, pm.height() as f32 * sk);
            let t = Transform::from_scale(sk, sk).post_translate(x - iw / 2.0, y - ih / 2.0);
            p.draw_pixmap(0, 0, pm.as_ref(), &PixmapPaint { quality: tiny_skia::FilterQuality::Bicubic, ..Default::default() }, t, None);
        } else {
        match &f.ikone {
            Some(fi) => znak(&mut p, fi, akcije::ikona(a), 19.0 * k, x, y, ikona_boja),
            None => {
                let prvo = akcije::kratak_naziv(&a.naziv).chars().next().unwrap_or('?');
                znak(&mut p, &f.tekst, prvo, 18.0 * k, x, y, ikona_boja)
            }
        }
        }

        // natpis
        let natpis = akcije::kratak_naziv(&a.naziv);
        let px = 14.0 * k;
        let tw = sirina_teksta(&f.tekst, natpis, px);
        let (bw, bh) = (tw + 20.0 * k, 30.0 * k);
        let (ax, ay) = (cx + sn * (POLUPRECNIK + KRUG + 12.0) * k, cy - cs * (POLUPRECNIK + KRUG + 12.0) * k);
        let bx = if sn > 0.35 { ax } else if sn < -0.35 { ax - bw } else { ax - bw / 2.0 };
        let by = if sn.abs() > 0.35 { ay - bh / 2.0 } else if cs > 0.0 { ay - bh } else { ay };
        let ivica = if izabran { (AKCENT, 1.5 * k) } else { ([0x34, 0x34, 0x3A, 0xFF], 1.0 * k) };
        pravougaonik(&mut p, bx, by, bw, bh, 4.0 * k, [0x0C, 0x0C, 0x0E, 0xF5], Some(ivica));
        let lm = f.tekst.horizontal_line_metrics(px);
        let osnovna = match lm {
            Some(m) => by + bh / 2.0 + (m.ascent + m.descent) / 2.0,
            None => by + bh * 0.7,
        };
        tekst(&mut p, &f.tekst, natpis, px, bx + 10.0 * k, osnovna, BELA);
    }

    // sredina: zatvori
    krug(&mut p, cx, cy, SREDINA * k, [0x3A, 0x3A, 0x40, 0xF5], None);
    match &f.ikone {
        Some(fi) => znak(&mut p, fi, '\u{E711}', 9.0 * k, cx, cy, [0xC8, 0xC8, 0xCC, 0xFF]),
        None => znak(&mut p, &f.tekst, '×', 14.0 * k, cx, cy, [0xC8, 0xC8, 0xCC, 0xFF]),
    }

    prikazi(s, &p);
}

/// Salje sliku slojevitom prozoru (premultiplied BGRA), centriranu na kursor.
fn prikazi(s: &Stanje, p: &Pixmap) {
    let (w, h) = (p.width() as i32, p.height() as i32);
    unsafe {
        let dc = CreateCompatibleDC(None);
        let bmi = BITMAPINFO {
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
        let mut bitovi: *mut std::ffi::c_void = std::ptr::null_mut();
        let Ok(bmp) = CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bitovi, None, 0) else {
            let _ = DeleteDC(dc);
            return;
        };
        let cilj = std::slice::from_raw_parts_mut(bitovi as *mut u8, (w * h * 4) as usize);
        for (d, s) in cilj.chunks_exact_mut(4).zip(p.data().chunks_exact(4)) {
            d[0] = s[2];
            d[1] = s[1];
            d[2] = s[0];
            d[3] = s[3];
        }
        let staro = SelectObject(dc, bmp.into());
        let poz = POINT { x: s.centar.x - w / 2, y: s.centar.y - h / 2 };
        let vel = SIZE { cx: w, cy: h };
        let izvor = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        let _ = UpdateLayeredWindow(s.hwnd, None, Some(&poz), Some(&vel), Some(dc), Some(&izvor), COLORREF(0), Some(&blend), ULW_ALPHA);
        let _ = SetWindowPos(s.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        SelectObject(dc, staro);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(dc);
    }
}
