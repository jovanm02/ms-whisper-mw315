//! Cuvanje podesavanja (mw315.json pored programa) i Windows podesavanja misa.

use crate::akcije::{self, Dugme};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use windows::Win32::UI::WindowsAndMessaging::{
    SystemParametersInfoW, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_GETMOUSE, SPI_GETMOUSESPEED,
    SPI_GETWHEELSCROLLCHARS, SPI_GETWHEELSCROLLLINES, SPI_SETMOUSE, SPI_SETWHEELSCROLLCHARS, SPI_SETMOUSESPEED, SPI_SETWHEELSCROLLLINES,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

/// DPI nivoi izmereni lenjirom na MW-315. Mis ih ne javlja racunaru.
pub const DPI_NIVOI: [u32; 5] = [1000, 1600, 2400, 3200, 5000];

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Podesavanja {
    pub dugmici: HashMap<Dugme, String>,
    pub brzina: u32,
    pub precizna_brzina: u32,
    pub skrol: u32,
    /// Kolona po pomeraju bocnog tockica; uvek se cita iz Windows-a.
    #[serde(skip)]
    pub skrol_horiz: u32,
    pub ubrzanje: bool,
    pub autostart: bool,
    /// 8 akcija prstena, u smeru kazaljke od vrha.
    pub prsten: Vec<String>,
}

impl Default for Podesavanja {
    fn default() -> Self {
        let mut dugmici = HashMap::new();
        for d in Dugme::PODESIVI {
            dugmici.insert(d, akcije::PODRAZUMEVANO.to_string());
        }
        let (brzina, skrol, ubrzanje) = trenutno_windows();
        Self { dugmici, brzina, precizna_brzina: 3, skrol, skrol_horiz: horizontalni_skrol(), ubrzanje, autostart: false, prsten: akcije::PRSTEN_POCETNI.iter().map(|s| s.to_string()).collect() }
    }
}

fn putanja() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    exe.with_file_name("mw315.json")
}

impl Podesavanja {
    pub fn ucitaj() -> Self {
        let mut p: Podesavanja = std::fs::read_to_string(putanja())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        for d in Dugme::PODESIVI {
            p.dugmici.entry(d).or_insert_with(|| akcije::PODRAZUMEVANO.to_string());
        }
        p.prsten.resize(8, akcije::PRAZNO.to_string());
        p.autostart = autostart_ukljucen();
        p.skrol_horiz = horizontalni_skrol();
        p
    }

    pub fn sacuvaj(&self) {
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(putanja(), s);
        }
    }
}

const TRAJNO: SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS = SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(SPIF_UPDATEINIFILE.0 | SPIF_SENDCHANGE.0);

/// (brzina pokazivaca, redova skrola, ubrzanje)
pub fn trenutno_windows() -> (u32, u32, bool) {
    unsafe {
        let mut brzina: u32 = 10;
        let mut skrol: u32 = 3;
        let mut m = [0i32; 3];
        let _ = SystemParametersInfoW(SPI_GETMOUSESPEED, 0, Some(&mut brzina as *mut _ as _), Default::default());
        let _ = SystemParametersInfoW(SPI_GETWHEELSCROLLLINES, 0, Some(&mut skrol as *mut _ as _), Default::default());
        let _ = SystemParametersInfoW(SPI_GETMOUSE, 0, Some(m.as_mut_ptr() as _), Default::default());
        (brzina, skrol, m[2] != 0)
    }
}

/// Brzina pokazivaca 1..20. `trajno` = upisi i u Windows podesavanja.
pub fn postavi_brzinu(brzina: u32, trajno: bool) {
    let b = brzina.clamp(1, 20) as usize;
    unsafe {
        let _ = SystemParametersInfoW(SPI_SETMOUSESPEED, 0, Some(b as _), if trajno { TRAJNO } else { Default::default() });
    }
}

/// Koliko kolona (znakova) pomera jedan korak bocnog tockica.
pub fn horizontalni_skrol() -> u32 {
    let mut n: u32 = 3;
    unsafe {
        let _ = SystemParametersInfoW(SPI_GETWHEELSCROLLCHARS, 0, Some(&mut n as *mut _ as _), Default::default());
    }
    n
}

pub fn postavi_horizontalni_skrol(kolona: u32) {
    unsafe {
        let _ = SystemParametersInfoW(SPI_SETWHEELSCROLLCHARS, kolona.clamp(1, 100), None, TRAJNO);
    }
}

pub fn postavi_skrol(redova: u32) {
    unsafe {
        let _ = SystemParametersInfoW(SPI_SETWHEELSCROLLLINES, redova.clamp(1, 100), None, TRAJNO);
    }
}

pub fn postavi_ubrzanje(da: bool) {
    unsafe {
        let mut m = [0i32; 3];
        let _ = SystemParametersInfoW(SPI_GETMOUSE, 0, Some(m.as_mut_ptr() as _), Default::default());
        if da {
            if m[0] == 0 && m[1] == 0 {
                m = [6, 10, 1];
            }
            m[2] = 1;
        } else {
            m[2] = 0;
        }
        let _ = SystemParametersInfoW(SPI_SETMOUSE, 0, Some(m.as_mut_ptr() as _), TRAJNO);
    }
}

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

pub fn autostart_ukljucen() -> bool {
    let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    hkcu.open_subkey(RUN).and_then(|k| k.get_value::<String, _>("MW315")).is_ok()
}

/// Ako je autostart ukljucen sa neke druge lokacije (npr. pre instalacije), upisuje trenutni exe.
pub fn osvezi_autostart() {
    let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let Ok(k) = hkcu.open_subkey(RUN) else { return };
    let Ok(stara) = k.get_value::<String, _>("MW315") else { return };
    let exe = std::env::current_exe().unwrap_or_default();
    if !stara.to_lowercase().contains(&exe.display().to_string().to_lowercase()) {
        postavi_autostart(true);
    }
}

pub fn postavi_autostart(da: bool) {
    let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    if let Ok((k, _)) = hkcu.create_subkey(RUN) {
        if da {
            let exe = std::env::current_exe().unwrap_or_default();
            let _ = k.set_value("MW315", &format!("\"{}\" --tray", exe.display()));
        } else {
            let _ = k.delete_value("MW315");
        }
    }
}
