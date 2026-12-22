//! Nit za ulaz: low-level hook-ovi (premapiranje), Raw Input (merenje DPI, dijagnostika).
//!
//! Sve radi u jednoj posebnoj niti sa sopstvenom petljom poruka, da interfejs nikad
//! ne usporava mis i tastaturu.

use crate::akcije::{self, Akcija, Dugme, Vrsta, VK_D, VK_LWIN};
use crate::podesavanja;
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::Instant;
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Input::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

/// Oznaka u dwExtraInfo za ulaz koji salje sam program (da ga hook-ovi preskoce).
const POTPIS: usize = 0x4D57_3135;
/// Dugme ispod palca salje Win+D. Ako D stigne u roku PRAG ms posle Win, to je mis.
/// Mis salje Win i D sa razmakom 15-31 ms (izmereno; sat Windows-a kuca na ~15,6 ms),
/// covek sa tastature znatno sporije. 80 ms ostavlja dovoljno rezerve.
const PRAG_MS: u32 = 80;

/// Stanje koje dele nit za ulaz i interfejs.
pub struct Deljeno {
    pub akcije: RwLock<HashMap<Dugme, Akcija>>,
    pub pauza: AtomicBool,
    pub brzina: AtomicU32,
    pub precizna_brzina: AtomicU32,
    /// Poslednje pritisnuto dugme (za osvetljavanje na slici).
    pub poslednje: Mutex<Option<(Dugme, Instant)>>,
    /// Poslednji signali sa misa (dijagnostika).
    pub signali: Mutex<VecDeque<String>>,
    pub meri: AtomicBool,
    pub meri_x: AtomicI64,
    pub meri_y: AtomicI64,
    /// -2 jos nije procitano, -1 mis ne odgovara, inace procenat.
    pub baterija: AtomicI32,
    pub ctx: OnceLock<eframe::egui::Context>,
    /// 8 akcija prstena (smer kazaljke od vrha).
    pub prsten: RwLock<Vec<Akcija>>,
}

impl Deljeno {
    pub fn novo(akcije: HashMap<Dugme, Akcija>, brzina: u32, precizna: u32, prsten: Vec<Akcija>) -> Arc<Self> {
        Arc::new(Self {
            akcije: RwLock::new(akcije),
            pauza: AtomicBool::new(false),
            brzina: AtomicU32::new(brzina),
            precizna_brzina: AtomicU32::new(precizna),
            poslednje: Mutex::new(None),
            signali: Mutex::new(VecDeque::new()),
            meri: AtomicBool::new(false),
            meri_x: AtomicI64::new(0),
            meri_y: AtomicI64::new(0),
            baterija: AtomicI32::new(-2),
            ctx: OnceLock::new(),
            prsten: RwLock::new(prsten),
        })
    }

    fn osvezi_ui(&self) {
        if let Some(c) = self.ctx.get() {
            c.request_repaint();
        }
    }

    fn pritisnuto(&self, d: Dugme) {
        *self.poslednje.lock().unwrap() = Some((d, Instant::now()));
        self.osvezi_ui();
    }

    fn signal(&self, s: String) {
        let mut q = self.signali.lock().unwrap();
        q.push_front(s);
        q.truncate(6);
        drop(q);
        self.osvezi_ui();
    }

    fn akcija(&self, d: Dugme) -> Option<Akcija> {
        self.akcije.read().unwrap().get(&d).cloned()
    }
}

static DELJENO: OnceLock<Arc<Deljeno>> = OnceLock::new();

pub(crate) fn d() -> &'static Deljeno {
    DELJENO.get().expect("deljeno stanje")
}

#[derive(Default)]
struct Stanje {
    kb_hook: Option<HHOOK>,
    ms_hook: Option<HHOOK>,
    /// Akcije koje su u toku (pritisnuto, jos nije pusteno).
    u_toku: HashMap<Dugme, Akcija>,
    ceka_win: bool,
    win_vreme: u32,
    tajmer: usize,
    palac_aktivan: bool,
    precizno_brojac: u32,
    imena_uredjaja: HashMap<isize, bool>,
}

thread_local! {
    static STANJE: RefCell<Stanje> = RefCell::new(Stanje::default());
}

/// Pokrece nit za ulaz.
pub fn pokreni(deljeno: Arc<Deljeno>) {
    let _ = DELJENO.set(deljeno);
    std::thread::Builder::new()
        .name("mw315-ulaz".into())
        .spawn(|| unsafe { petlja() })
        .expect("nit za ulaz");
}

unsafe fn petlja() {
    unsafe {
        crate::programi::com(); // za ikonice programa u prstenu
        let hinst = GetModuleHandleW(None).unwrap_or_default();

        // Nevidljiv prozor samo za poruke (Raw Input).
        let klasa = WNDCLASSW { lpfnWndProc: Some(wnd_proc), hInstance: hinst.into(), lpszClassName: w!("MW315Ulaz"), ..Default::default() };
        RegisterClassW(&klasa);
        let hwnd = CreateWindowExW(Default::default(), w!("MW315Ulaz"), w!(""), Default::default(), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(hinst.into()), None)
            .unwrap_or_default();
        prijavi_raw(hwnd);
        // eframe/winit pri pravljenju prozora (i pri fokusu) preuzme Raw Input prijavu,
        // a Windows dozvoljava samo jedan prozor po programu. Zato je obnavljamo.
        let _ = SetTimer(Some(hwnd), TAJMER_RAW, 1000, None);

        let kb = SetWindowsHookExW(WH_KEYBOARD_LL, Some(kb_hook), Some(hinst.into()), 0).ok();
        let ms = SetWindowsHookExW(WH_MOUSE_LL, Some(ms_hook), Some(hinst.into()), 0).ok();
        STANJE.with_borrow_mut(|s| {
            s.kb_hook = kb;
            s.ms_hook = ms;
        });

        // Proba izgleda prstena bez pravog dugmeta: MW315_TEST_PRSTEN=<polje 0-7>
        // (otvara se posle 3 s, na mestu gde je tada kursor)
        if std::env::var("MW315_TEST_PRSTEN").is_ok() {
            let _ = SetTimer(Some(hwnd), TAJMER_TEST, 3000, None);
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.message == WM_TIMER && msg.hwnd.is_invalid() {
                win_istekao();
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

// ------------------------------------------------------------------ slanje ulaza

fn posalji_tastere(t: &[u16], dole: bool) {
    let mut ulaz = Vec::with_capacity(t.len());
    for i in 0..t.len() {
        let vk = if dole { t[i] } else { t[t.len() - 1 - i] };
        let mut fl = if dole { KEYBD_EVENT_FLAGS(0) } else { KEYEVENTF_KEYUP };
        if akcije::prosiren(vk) {
            fl |= KEYEVENTF_EXTENDEDKEY;
        }
        let scan = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) } as u16;
        ulaz.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: scan, dwFlags: fl, time: 0, dwExtraInfo: POTPIS } },
        });
    }
    unsafe { SendInput(&ulaz, std::mem::size_of::<INPUT>() as i32) };
}

fn posalji_mis(dugme: u8, dole: bool) {
    let (fl, data) = match (dugme, dole) {
        (1, true) => (MOUSEEVENTF_LEFTDOWN, 0),
        (1, false) => (MOUSEEVENTF_LEFTUP, 0),
        (2, true) => (MOUSEEVENTF_RIGHTDOWN, 0),
        (2, false) => (MOUSEEVENTF_RIGHTUP, 0),
        (3, true) => (MOUSEEVENTF_MIDDLEDOWN, 0),
        (3, false) => (MOUSEEVENTF_MIDDLEUP, 0),
        (4, true) => (MOUSEEVENTF_XDOWN, 1),
        (4, false) => (MOUSEEVENTF_XUP, 1),
        (_, true) => (MOUSEEVENTF_XDOWN, 2),
        (_, false) => (MOUSEEVENTF_XUP, 2),
    };
    let ulaz = [INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: data, dwFlags: fl, time: 0, dwExtraInfo: POTPIS } },
    }];
    unsafe { SendInput(&ulaz, std::mem::size_of::<INPUT>() as i32) };
}

/// Taster bez dodeljene funkcije (VK 0xE8): daje programu pravo da novi prozor stavi u prvi plan.
pub(crate) fn prazan_taster() {
    posalji_tastere(&[0xE8], true);
    posalji_tastere(&[0xE8], false);
}

/// Izvrsava akciju jednom (pritisak pa pustanje), npr. izabranu iz prstena.
pub(crate) fn izvrsi_jednom(a: &Akcija) {
    match &a.vrsta {
        Vrsta::Mis(b) => {
            posalji_mis(*b, true);
            posalji_mis(*b, false);
        }
        Vrsta::Tasteri(t) => {
            posalji_tastere(t, true);
            posalji_tastere(t, false);
        }
        Vrsta::Program(p) => crate::programi::pokreni(p.clone()),
        _ => {}
    }
}

/// Izvrsava akciju dugmeta (pritisak ili pustanje).
fn izvrsi(s: &mut Stanje, dugme: Dugme, dole: bool) {
    let a = if dole {
        let Some(a) = d().akcija(dugme) else { return };
        s.u_toku.insert(dugme, a.clone());
        a
    } else {
        let Some(a) = s.u_toku.remove(&dugme) else { return };
        a
    };
    match &a.vrsta {
        Vrsta::Iskljuceno => {}
        Vrsta::Podrazumevano => {
            if dugme == Dugme::Palac {
                posalji_tastere(&[VK_LWIN, VK_D], dole);
            }
        }
        Vrsta::Mis(b) => posalji_mis(*b, dole),
        Vrsta::Tasteri(t) => posalji_tastere(t, dole),
        Vrsta::Program(p) => {
            if dole {
                crate::programi::pokreni(p.clone());
            }
        }
        Vrsta::Prsten => {
            if dole {
                crate::prsten::otvori();
            } else {
                crate::prsten::pusti();
            }
        }
        Vrsta::Precizno => {
            if dole {
                s.precizno_brojac += 1;
                if s.precizno_brojac == 1 {
                    podesavanja::postavi_brzinu(d().precizna_brzina.load(Relaxed), false);
                }
            } else if s.precizno_brojac > 0 {
                s.precizno_brojac -= 1;
                if s.precizno_brojac == 0 {
                    podesavanja::postavi_brzinu(d().brzina.load(Relaxed), false);
                }
            }
        }
    }
}

fn je_podrazumevano(dugme: Dugme) -> bool {
    d().akcija(dugme).is_none_or(|a| a.vrsta == Vrsta::Podrazumevano)
}

// ------------------------------------------------------------------ hook misa

unsafe extern "system" fn ms_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        if code >= 0 {
            let m = &*(lparam.0 as *const MSLLHOOKSTRUCT);
            if m.flags & LLMHF_INJECTED == 0 {
                match wparam.0 as u32 {
                    WM_MOUSEMOVE => crate::prsten::pomeri(m.pt),
                    WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
                        if crate::prsten::klik(m.pt, wparam.0 as u32 == WM_LBUTTONDOWN) {
                            return LRESULT(1);
                        }
                    }
                    WM_LBUTTONUP | WM_RBUTTONUP => {
                        if crate::prsten::guta_gore() {
                            return LRESULT(1);
                        }
                    }
                    _ => {}
                }
                let x = (m.mouseData >> 16) as u16;
                let tocak = (m.mouseData >> 16) as u16 as i16;
                let dj = d();
                match wparam.0 as u32 {
                    WM_LBUTTONDOWN => dj.signal("Dugme: levi klik".into()),
                    WM_RBUTTONDOWN => dj.signal("Dugme: desni klik".into()),
                    WM_MBUTTONDOWN => dj.signal("Dugme: klik točkićem".into()),
                    WM_XBUTTONDOWN => dj.signal(format!("Dugme: {}", if x == 1 { "bočno nazad" } else { "bočno napred" })),
                    WM_MOUSEWHEEL => dj.signal(format!("Točkić {}", if tocak > 0 { "↑ gore" } else { "↓ dole" })),
                    WM_MOUSEHWHEEL => {
                        dj.pritisnuto(Dugme::BocniTockic);
                        dj.signal(format!("Bočni točkić {}", if tocak > 0 { "→ desno" } else { "← levo" }));
                    }
                    _ => {}
                }
                let (dugme, dole) = match wparam.0 as u32 {
                    WM_RBUTTONDOWN => (Some(Dugme::Desno), true),
                    WM_RBUTTONUP => (Some(Dugme::Desno), false),
                    WM_MBUTTONDOWN => (Some(Dugme::Srednje), true),
                    WM_MBUTTONUP => (Some(Dugme::Srednje), false),
                    WM_XBUTTONDOWN => (Some(if x == 1 { Dugme::Nazad } else { Dugme::Napred }), true),
                    WM_XBUTTONUP => (Some(if x == 1 { Dugme::Nazad } else { Dugme::Napred }), false),
                    _ => (None, false),
                };
                if let Some(dugme) = dugme {
                    if dole {
                        d().pritisnuto(dugme);
                    }
                    let blokiraj = sa_stanjem(false, |s| {
                        let aktivno = !d().pauza.load(Relaxed) && !je_podrazumevano(dugme);
                        if (dole && aktivno) || (!dole && s.u_toku.contains_key(&dugme)) {
                            izvrsi(s, dugme, dole);
                            true
                        } else {
                            false
                        }
                    });
                    if blokiraj {
                        return LRESULT(1);
                    }
                }
            }
        }
        // Bez diranja STANJA: SendInput iz hook-a ponovo ulazi u hook na istoj niti.
        CallNextHookEx(None, code, wparam, lparam)
    }
}

// ------------------------------------------------------------------ hook tastature

unsafe extern "system" fn kb_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        if code >= 0 {
            let k = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
            // MW315_PROBA_TASTERI (samo debug build): simulirani tasteri se racunaju kao pravi, za testiranje.
            let pravi = (k.flags.0 & LLKHF_INJECTED.0) == 0
                || (cfg!(debug_assertions) && std::env::var_os("MW315_PROBA_TASTERI").is_some());
            if pravi && k.vkCode == 0x1B && crate::prsten::otvoren() {
                // Esc zatvara prsten
                if wparam.0 as u32 == WM_KEYDOWN {
                    crate::prsten::zatvori();
                }
                return LRESULT(1);
            }
            if pravi && obradi_taster(k, wparam.0 as u32) {
                return LRESULT(1);
            }
        }
        CallNextHookEx(None, code, wparam, lparam)
    }
}

/// Radi sa stanjem ako nije zauzeto. Ako hook bude pozvan ponovo dok je stanje zauzeto
/// (npr. Windows ga pozove usred SendInput-a), dogadjaj se samo propusti umesto pada.
fn sa_stanjem<T>(podrazumevano: T, f: impl FnOnce(&mut Stanje) -> T) -> T {
    STANJE.with(|c| match c.try_borrow_mut() {
        Ok(mut s) => f(&mut s),
        Err(_) => podrazumevano,
    })
}

/// Vraca true ako taster treba progutati.
fn obradi_taster(k: &KBDLLHOOKSTRUCT, poruka: u32) -> bool {
    let dole = poruka == WM_KEYDOWN || poruka == WM_SYSKEYDOWN;
    let vk = k.vkCode as u16;
    let (win, dd) = (vk == VK_LWIN, vk == VK_D);
    sa_stanjem(false, |s| {
        // Palac je u toku: gutamo D i Win dok se ne puste.
        if s.palac_aktivan {
            if dd && !dole {
                izvrsi(s, Dugme::Palac, false);
                return true;
            }
            if win && !dole {
                s.palac_aktivan = false;
                if s.u_toku.contains_key(&Dugme::Palac) {
                    izvrsi(s, Dugme::Palac, false);
                }
                return true;
            }
            if win || dd {
                return true;
            }
        }

        if s.ceka_win {
            ugasi_tajmer(s);
            let razmak = k.time.wrapping_sub(s.win_vreme);
            if dd && dole && razmak <= PRAG_MS {
                s.palac_aktivan = true;
                d().pritisnuto(Dugme::Palac);
                d().signal("Dugme: ispod palca".into());
                izvrsi(s, Dugme::Palac, true);
                return true;
            }
            // Nije mis: vrati zadrzani Win pa ponovo posalji ovaj taster (redosled ostaje tacan).
            posalji_tastere(&[VK_LWIN], true);
            posalji_tastere(&[vk], dole);
            return true;
        }

        if win && dole && !d().pauza.load(Relaxed) && !je_podrazumevano(Dugme::Palac) {
            s.ceka_win = true;
            s.win_vreme = k.time;
            s.tajmer = unsafe { SetTimer(None, 0, PRAG_MS + 20, None) };
            return true;
        }
        false
    })
}

fn ugasi_tajmer(s: &mut Stanje) {
    s.ceka_win = false;
    if s.tajmer != 0 {
        let _ = unsafe { KillTimer(None, s.tajmer) };
        s.tajmer = 0;
    }
}

fn win_istekao() {
    STANJE.with_borrow_mut(|s| {
        if !s.ceka_win {
            ugasi_tajmer(s);
            return;
        }
        ugasi_tajmer(s);
        posalji_tastere(&[VK_LWIN], true); // obican Win sa tastature
    });
}

// ------------------------------------------------------------------ Raw Input

const TAJMER_RAW: usize = 0x4D57;
const TAJMER_TEST: usize = 0x4D58;

fn prijavi_raw(hwnd: HWND) {
    let rid = [RAWINPUTDEVICE { usUsagePage: 1, usUsage: 2, dwFlags: RIDEV_INPUTSINK, hwndTarget: hwnd }];
    // Tastatura NE SME da bude prijavljena (winit je prijavi pri pokretanju): dok je nas prozor aktivan,
    // Windows tada ne zove WH_KEYBOARD_LL hook ovog procesa, pa bi dugme ispod palca (Win+D) proslo mimo nas.
    let bez_tastature = [RAWINPUTDEVICE { usUsagePage: 1, usUsage: 6, dwFlags: RIDEV_REMOVE, hwndTarget: HWND::default() }];
    unsafe {
        // Prijavi ponovo samo ako je neko drugi preuzeo mis.
        let mut n: u32 = 0;
        let vel = std::mem::size_of::<RAWINPUTDEVICE>() as u32;
        GetRegisteredRawInputDevices(None, &mut n, vel);
        let mut lista = vec![RAWINPUTDEVICE::default(); n as usize];
        if n > 0 {
            GetRegisteredRawInputDevices(Some(lista.as_mut_ptr()), &mut n, vel);
        }
        let nase = |u: u16| lista.iter().any(|r| r.usUsagePage == 1 && r.usUsage == u && r.hwndTarget == hwnd && r.dwFlags.0 & RIDEV_INPUTSINK.0 != 0);
        if !nase(2) {
            let _ = RegisterRawInputDevices(&rid, vel);
        }
        if lista.iter().any(|r| r.usUsagePage == 1 && r.usUsage == 6) {
            let _ = RegisterRawInputDevices(&bez_tastature, vel);
        }
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        if msg == WM_INPUT {
            obradi_raw(HRAWINPUT(lparam.0 as _));
        } else if msg == WM_TIMER && wparam.0 == TAJMER_TEST {
            let _ = KillTimer(Some(hwnd), TAJMER_TEST);
            crate::prsten::otvori();
            let polje = std::env::var("MW315_TEST_PRSTEN").ok().and_then(|v| v.trim().parse().ok());
            crate::prsten::proba_izbor(polje);
            return LRESULT(0);
        } else if msg == WM_TIMER && wparam.0 == TAJMER_RAW {
            prijavi_raw(hwnd);
            return LRESULT(0);
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}

fn je_mw315(uredjaj: HANDLE) -> bool {
    if uredjaj.is_invalid() || uredjaj.0.is_null() {
        return false;
    }
    let kljuc = uredjaj.0 as isize;
    if let Some(r) = STANJE.with_borrow(|s| s.imena_uredjaja.get(&kljuc).copied()) {
        return r;
    }
    let mut vel: u32 = 0;
    unsafe {
        GetRawInputDeviceInfoW(Some(uredjaj), RIDI_DEVICENAME, None, &mut vel);
        let mut buf = vec![0u16; vel as usize + 1];
        GetRawInputDeviceInfoW(Some(uredjaj), RIDI_DEVICENAME, Some(buf.as_mut_ptr() as _), &mut vel);
        let ime = String::from_utf16_lossy(&buf).to_ascii_uppercase();
        let r = ime.contains("VID_276D&PID_1902");
        STANJE.with_borrow_mut(|s| s.imena_uredjaja.insert(kljuc, r));
        r
    }
}

fn obradi_raw(h: HRAWINPUT) {
    let hdr = std::mem::size_of::<RAWINPUTHEADER>() as u32;
    let mut vel: u32 = 0;
    unsafe {
        GetRawInputData(h, RID_INPUT, None, &mut vel, hdr);
        if vel == 0 {
            return;
        }
        let mut buf = vec![0u8; vel as usize];
        if GetRawInputData(h, RID_INPUT, Some(buf.as_mut_ptr() as _), &mut vel, hdr) != vel {
            return;
        }
        let zaglavlje = std::ptr::read_unaligned(buf.as_ptr() as *const RAWINPUTHEADER);
        if !je_mw315(zaglavlje.hDevice) {
            return;
        }
        let p = &buf[hdr as usize..];
        let u16_na = |o: usize| u16::from_le_bytes([p[o], p[o + 1]]);
        let i32_na = |o: usize| i32::from_le_bytes([p[o], p[o + 1], p[o + 2], p[o + 3]]);

        if zaglavlje.dwType == RIM_TYPEMOUSE.0 {
            let flags = u16_na(0);
            let deljeno = d();
            if deljeno.meri.load(Relaxed) && flags & 1 == 0 {
                deljeno.meri_x.fetch_add(i32_na(12) as i64, Relaxed);
                deljeno.meri_y.fetch_add(i32_na(16) as i64, Relaxed);
            }
        }
    }
}
