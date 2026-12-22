//! Ikonica pored sata: krug u boji baterije sa procentom, meni Otvori / Izlaz.

use eframe::egui;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, SetForegroundWindow, ShowWindow, SW_HIDE, SW_RESTORE, SW_SHOW};
use windows::core::w;

pub const NASLOV_PROZORA: &str = "MW-315";
static IZLAZ: AtomicBool = AtomicBool::new(false);

pub fn izlaz_zatrazen() -> bool {
    IZLAZ.load(Relaxed)
}

pub struct Tray {
    ikona: Option<TrayIcon>,
}

/// Sakriva glavni prozor (ostaje samo ikonica pored sata).
/// winit pamti vidljivost i preskace `Visible(false)` ako misli da je prozor vec skriven, a to se desi
/// kad je program krenuo sa --tray pa ga je prikazala druga kopija (Start meni). Zato se sakriva i direktno.
pub fn sakrij_prozor(ctx: &egui::Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
    unsafe {
        if let Ok(h) = FindWindowW(w!("Window Class"), w!("MW-315")) {
            let _ = ShowWindow(h, SW_HIDE);
        }
    }
}

/// Pokretanje sa --tray: eframe uvek prikaze prozor posle prvog kadra, pa se taj prvi kadar
/// "prekrije" (DWM cloak) da ne bljesne, a u drugom kadru se prozor stvarno sakrije.
pub fn prekrij_prozor(da: bool) {
    use windows::Win32::Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute};
    let v = i32::from(da);
    unsafe {
        if let Ok(h) = FindWindowW(w!("Window Class"), w!("MW-315")) {
            let _ = DwmSetWindowAttribute(h, DWMWA_CLOAK, &v as *const i32 as *const _, size_of::<i32>() as u32);
        }
    }
}

/// Prikazuje (i vraca u prvi plan) glavni prozor.
pub fn prikazi_prozor(ctx: &egui::Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    ctx.request_repaint();
    unsafe {
        if let Ok(h) = FindWindowW(w!("Window Class"), w!("MW-315")) {
            let _ = ShowWindow(h, SW_SHOW);
            let _ = ShowWindow(h, SW_RESTORE);
            let _ = SetForegroundWindow(h);
        }
    }
}

impl Tray {
    pub fn novi(ctx: egui::Context) -> Self {
        let otvori = MenuItem::new("Otvori MW-315", true, None);
        let izlaz = MenuItem::new("Izlaz", true, None);
        let meni = Menu::new();
        let _ = meni.append(&otvori);
        let _ = meni.append(&izlaz);
        let (id_otvori, id_izlaz) = (otvori.id().clone(), izlaz.id().clone());

        let c = ctx.clone();
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
            if e.id == id_otvori {
                prikazi_prozor(&c);
            } else if e.id == id_izlaz {
                IZLAZ.store(true, Relaxed);
                c.send_viewport_cmd(egui::ViewportCommand::Close);
                c.request_repaint();
            }
        })));
        let c = ctx.clone();
        TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
            let otvori = matches!(e, TrayIconEvent::DoubleClick { button: MouseButton::Left, .. })
                || matches!(e, TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. });
            if otvori {
                prikazi_prozor(&c);
            }
        }));

        let ikona = TrayIconBuilder::new()
            .with_icon(nacrtaj(-2))
            .with_tooltip("MW-315")
            .with_menu(Box::new(meni))
            .with_menu_on_left_click(false)
            .build()
            .ok();
        Self { ikona }
    }

    pub fn baterija(&self, b: i32) {
        let Some(i) = &self.ikona else { return };
        let _ = i.set_icon(Some(nacrtaj(b)));
        let opis = match b {
            b if b < 0 => "MW-315".to_string(),
            b if b < 15 => format!("MW-315 · baterija {b} %, napuni miš!"),
            b => format!("MW-315 · baterija {b} %"),
        };
        let _ = i.set_tooltip(Some(opis));
    }
}

/// Cifre 3x5 piksela.
const CIFRE: [[u8; 5]; 10] = [
    [0b111, 0b101, 0b101, 0b101, 0b111],
    [0b010, 0b110, 0b010, 0b010, 0b111],
    [0b111, 0b001, 0b111, 0b100, 0b111],
    [0b111, 0b001, 0b111, 0b001, 0b111],
    [0b101, 0b101, 0b111, 0b001, 0b001],
    [0b111, 0b100, 0b111, 0b001, 0b111],
    [0b111, 0b100, 0b111, 0b101, 0b111],
    [0b111, 0b001, 0b010, 0b010, 0b010],
    [0b111, 0b101, 0b111, 0b101, 0b111],
    [0b111, 0b101, 0b111, 0b001, 0b111],
];

fn nacrtaj(b: i32) -> Icon {
    const N: usize = 32;
    let boja: [u8; 3] = match b {
        b if b < 0 => [0x80, 0x80, 0x88],
        b if b < 15 => [0xE5, 0x48, 0x48],
        b if b < 30 => [0xF0, 0xA0, 0x30],
        _ => [0x00, 0xB8, 0xA8],
    };
    let mut px = vec![0u8; N * N * 4];
    // krug sa mekom ivicom
    for y in 0..N {
        for x in 0..N {
            let (dx, dy) = (x as f32 - 15.5, y as f32 - 15.5);
            let a = (16.0 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
            let i = (y * N + x) * 4;
            px[i..i + 4].copy_from_slice(&[boja[0], boja[1], boja[2], (a * 255.0) as u8]);
        }
    }
    let tekst = if b < 0 { "M".to_string() } else { b.min(99).to_string() };
    let skala = 3;
    let sirina = tekst.len() * 3 * skala + (tekst.len() - 1) * skala;
    let (x0, y0) = ((N - sirina) / 2, (N - 5 * skala) / 2);
    for (k, c) in tekst.chars().enumerate() {
        let glif: [u8; 5] = match c.to_digit(10) {
            Some(d) => CIFRE[d as usize],
            None => [0b101, 0b111, 0b111, 0b101, 0b101], // "M"
        };
        for (red, bitovi) in glif.iter().enumerate() {
            for kol in 0..3 {
                if bitovi & (0b100 >> kol) != 0 {
                    for sy in 0..skala {
                        for sx in 0..skala {
                            let x = x0 + k * 4 * skala + kol * skala + sx;
                            let y = y0 + red * skala + sy;
                            let i = (y * N + x) * 4;
                            px[i..i + 4].copy_from_slice(&[255, 255, 255, 255]);
                        }
                    }
                }
            }
        }
    }
    Icon::from_rgba(px, N as u32, N as u32).expect("ikonica")
}
