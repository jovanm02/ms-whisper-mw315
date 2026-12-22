//! Baterija preko Bluetooth-a.
//!
//! Kad je mis povezan preko Bluetooth-a, Windows sam cita standardni Bluetooth servis za bateriju
//! i cuva procenat kao svojstvo uredjaja (isti broj koji pokazuje Settings → Bluetooth).
//! Program samo cita to svojstvo; misu se nista ne salje.
//!
//! Preko 2.4G prijemnika tacna baterija nije dostupna (prijemnik vraca zastarelu vrednost),
//! pa se tada baterija ne prikazuje.

use crate::ulaz::Deljeno;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    DIGCF_ALLCLASSES, DIGCF_PRESENT, SP_DEVINFO_DATA, SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo, SetupDiGetClassDevsW,
    SetupDiGetDevicePropertyW,
};
use windows::Win32::Devices::Properties::DEVPROPTYPE;
use windows::Win32::Foundation::DEVPROPKEY;
use windows::core::{GUID, PCWSTR};

/// DEVPKEY_Bluetooth_Battery: procenat baterije Bluetooth uredjaja (bajt 0..100).
const BATERIJA: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x104EA319_6EE2_4701_BD47_8DDBF425BBE5), pid: 2 };
/// DEVPKEY_NAME: ime uredjaja.
const IME: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0xB725F130_47EF_101A_A5F1_02608C9EEBAC), pid: 10 };
/// Da li je Bluetooth uredjaj trenutno povezan (bool); uparen a nepovezan uredjaj zadrzava staru bateriju.
const POVEZAN: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x83DA6326_97A6_4088_9453_A1923F573B29), pid: 15 };

/// Delovi imena po kojima se prepoznaje mis medju Bluetooth uredjajima.
const IMENA: [&str; 4] = ["mw-315", "mw315", "whisper", "mouse"];

/// Procenat 0..100 ako je mis povezan preko Bluetooth-a i Windows zna bateriju.
pub fn procitaj() -> Option<u8> {
    unsafe {
        let skup = SetupDiGetClassDevsW(None, PCWSTR::null(), None, DIGCF_ALLCLASSES | DIGCF_PRESENT).ok()?;
        let mut nadjeno = None;
        let mut i = 0;
        loop {
            let mut info = SP_DEVINFO_DATA { cbSize: size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
            if SetupDiEnumDeviceInfo(skup, i, &mut info).is_err() {
                break;
            }
            i += 1;
            let mut tip = DEVPROPTYPE::default();
            let mut b = [0u8; 1];
            if SetupDiGetDevicePropertyW(skup, &info, &BATERIJA, &mut tip, Some(&mut b), None, 0).is_err() || b[0] > 100 {
                continue;
            }
            let mut buf = [0u8; 512];
            let ime = if SetupDiGetDevicePropertyW(skup, &info, &IME, &mut tip, Some(&mut buf), None, 0).is_ok() {
                let w: Vec<u16> = buf.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
                String::from_utf16_lossy(&w).to_lowercase()
            } else {
                String::new()
            };
            if !IMENA.iter().any(|d| ime.contains(d)) {
                continue;
            }
            let mut p = [0u8; 1];
            if SetupDiGetDevicePropertyW(skup, &info, &POVEZAN, &mut tip, Some(&mut p), None, 0).is_ok() && p[0] == 0 {
                continue; // uparen, ali trenutno nije povezan
            }
            nadjeno = Some(b[0]);
            break;
        }
        let _ = SetupDiDestroyDeviceInfoList(skup);
        nadjeno
    }
}

/// Pozadinska nit: cita bateriju odmah, pa na svakih 30 s (ili kad se zatrazi).
/// U `deljeno.baterija` upisuje procenat, ili -1 kad mis nije povezan preko Bluetooth-a.
pub fn pokreni(deljeno: Arc<Deljeno>) -> std::sync::mpsc::Sender<()> {
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    std::thread::Builder::new()
        .name("mw315-baterija".into())
        .spawn(move || loop {
            let b = procitaj().map(|b| b as i32).unwrap_or(-1);
            deljeno.baterija.store(b, Relaxed);
            if let Some(c) = deljeno.ctx.get() {
                c.request_repaint();
            }
            if let Err(std::sync::mpsc::RecvTimeoutError::Disconnected) = rx.recv_timeout(Duration::from_secs(30)) {
                break;
            }
        })
        .expect("nit za bateriju");
    tx
}
