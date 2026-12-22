//! MW-315: podesavanja za mis MS Whisper MW-315 (premapiranje dugmica, brzina,
//! baterija, merenje DPI). Radi na nivou Windows-a, nista ne upisuje u mis.

#![windows_subsystem = "windows"]

mod akcije;
mod baterija;
mod podesavanja;
mod prsten;
mod programi;
mod slika;
mod tray;
mod ui;
mod ulaz;

use eframe::egui;
use std::collections::HashMap;
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
use windows::Win32::System::Threading::CreateMutexW;
use windows::core::w;

/// Ikonica u naslovnoj traci prozora i na traci zadataka.
fn ikona_prozora() -> egui::IconData {
    let slika = image::load_from_memory(include_bytes!("../assets/ikona/ikona-256.png"))
        .map(|s| s.to_rgba8())
        .expect("ikonica");
    let (width, height) = slika.dimensions();
    egui::IconData { rgba: slika.into_raw(), width, height }
}

fn main() -> eframe::Result {
    // Samo jedna kopija programa: druga samo prikaze prozor prve.
    unsafe {
        let _mutex = CreateMutexW(None, true, w!("MW315_Podesavanja_Rust"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(h) = windows::Win32::UI::WindowsAndMessaging::FindWindowW(w!("Window Class"), w!("MW-315")) {
                let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindow(h, windows::Win32::UI::WindowsAndMessaging::SW_RESTORE);
                let _ = windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow(h);
            }
            return Ok(());
        }
        std::mem::forget(_mutex);
    }

    podesavanja::osvezi_autostart();
    let pod = podesavanja::Podesavanja::ucitaj();
    let mut mapa = HashMap::new();
    for (d, naziv) in &pod.dugmici {
        if let Some(a) = akcije::nadji(naziv) {
            mapa.insert(*d, a);
        }
    }
    let prsten = pod.prsten.iter().map(|n| akcije::nadji(n).unwrap_or_else(|| akcije::nadji(akcije::PRAZNO).unwrap())).collect();
    let deljeno = ulaz::Deljeno::novo(mapa, pod.brzina, pod.precizna_brzina, prsten);
    ulaz::pokreni(deljeno.clone());
    let baterija_tx = baterija::pokreni(deljeno.clone());

    let sakriven = std::env::args().any(|a| a == "--tray");
    let opcije = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(tray::NASLOV_PROZORA)
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([1100.0, 680.0])
            .with_visible(!sakriven)
            .with_icon(ikona_prozora()),
        ..Default::default()
    };
    eframe::run_native(
        tray::NASLOV_PROZORA,
        opcije,
        Box::new(move |cc| Ok(Box::new(ui::Aplikacija::nova(cc, deljeno, pod, baterija_tx, sakriven)))),
    )
}
