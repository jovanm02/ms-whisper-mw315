//! Dugmici misa i akcije koje im se mogu dodeliti.

use serde::{Deserialize, Serialize};

/// Dugmici koje program prepoznaje.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Dugme {
    Desno,
    Srednje,
    Nazad,
    Napred,
    Palac,
    Dpi,
    BocniTockic,
}

impl Dugme {
    /// Dugmici kojima korisnik moze da promeni akciju.
    pub const PODESIVI: [Dugme; 5] = [Dugme::Desno, Dugme::Srednje, Dugme::Nazad, Dugme::Napred, Dugme::Palac];

    pub fn naziv(self) -> &'static str {
        match self {
            Dugme::Desno => "Desni klik",
            Dugme::Srednje => "Klik točkićem",
            Dugme::Nazad => "Bočno nazad",
            Dugme::Napred => "Bočno napred",
            Dugme::Palac => "Dugme ispod palca",
            Dugme::Dpi => "DPI dugme",
            Dugme::BocniTockic => "Bočni točkić",
        }
    }

    pub fn podesivo(self) -> bool {
        Dugme::PODESIVI.contains(&self)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Vrsta {
    Podrazumevano,
    Iskljuceno,
    /// 1 levo, 2 desno, 3 srednje, 4 nazad, 5 napred
    Mis(u8),
    /// Virtuelni kodovi tastera, pritiskaju se redom i pustaju obrnuto.
    Tasteri(Vec<u16>),
    Precizno,
    /// Otvara prsten akcija oko kursora.
    Prsten,
    /// Pokrece program (putanja do .exe ili precice .lnk).
    Program(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Akcija {
    pub naziv: String,
    pub vrsta: Vrsta,
}

pub const PODRAZUMEVANO: &str = "Podrazumevano";
pub const PRSTEN: &str = "Prsten akcija";
pub const PRAZNO: &str = "Isključeno";

/// Pocetni raspored prstena, u smeru kazaljke od vrha.
pub const PRSTEN_POCETNI: [&str; 8] = [
    "Pusti/Pauziraj",
    "Kopiraj (Ctrl+C)",
    "Nalepi (Ctrl+V)",
    "Zaključaj računar (Win+L)",
    "Prikaži radnu površinu (Win+D)",
    "Snimak ekrana (Win+Shift+S)",
    "Emoji (Win+.)",
    "Otvori Explorer (Win+E)",
];

pub const PREFIKS_PROGRAMA: &str = "Program: ";

/// Naziv akcije za program: "Program: Ime | putanja".
pub fn naziv_programa(ime: &str, putanja: &str) -> String {
    format!("{PREFIKS_PROGRAMA}{ime} | {putanja}")
}

/// (ime, putanja) iz naziva akcije za program.
pub fn rastavi_program(naziv: &str) -> Option<(&str, &str)> {
    naziv.strip_prefix(PREFIKS_PROGRAMA)?.split_once(" | ")
}

/// Naziv za prikaz (program: "Otvori Ime").
pub fn prikaz(naziv: &str) -> String {
    match rastavi_program(naziv) {
        Some((ime, _)) => format!("Otvori {ime}"),
        None => naziv.to_string(),
    }
}

/// Kratak naziv za prsten: bez precice u zagradi.
pub fn kratak_naziv(naziv: &str) -> &str {
    if let Some((ime, _)) = rastavi_program(naziv) {
        return ime;
    }
    match naziv.find(" (") {
        Some(i) if naziv.ends_with(')') => &naziv[..i],
        _ => naziv,
    }
}

/// Ikonica akcije: znak iz Windows fonta "Segoe MDL2 Assets" / "Segoe Fluent Icons".
pub fn ikona(a: &Akcija) -> char {
    let c = match a.naziv.as_str() {
        "Pusti/Pauziraj" => 0xE768,
        "Sledeća pesma" => 0xE893,
        "Prethodna pesma" => 0xE892,
        "Jačina +" => 0xE995,
        "Jačina -" => 0xE993,
        "Utišaj" => 0xE74F,
        "Kopiraj (Ctrl+C)" => 0xE8C8,
        "Nalepi (Ctrl+V)" => 0xE77F,
        "Iseci (Ctrl+X)" => 0xE8C6,
        "Poništi (Ctrl+Z)" => 0xE7A7,
        "Ponovi (Ctrl+Y)" => 0xE7A6,
        "Izaberi sve (Ctrl+A)" => 0xE8B3,
        "Prikaži radnu površinu (Win+D)" => 0xE7F4,
        "Pregled prozora (Win+Tab)" => 0xE7C4,
        "Promeni prozor (Alt+Tab)" => 0xE8AB,
        "Zatvori prozor (Alt+F4)" => 0xE8BB,
        "Snimak ekrana (Win+Shift+S)" => 0xE722,
        "Zaključaj računar (Win+L)" => 0xE72E,
        "Otvori Explorer (Win+E)" => 0xE838,
        "Emoji (Win+.)" => 0xE76E,
        "Pretraga (Win+S)" => 0xE721,
        "Windows podešavanja (Win+I)" => 0xE713,
        "Sledeći tab (Ctrl+Tab)" => 0xE72A,
        "Prethodni tab (Ctrl+Shift+Tab)" => 0xE72B,
        "Zatvori tab (Ctrl+W)" => 0xE711,
        "Ponovo otvori tab (Ctrl+Shift+T)" => 0xE7A7,
        "Osveži (F5)" => 0xE72C,
        "Enter" => 0xE751,
        "Escape" => 0xE711,
        _ => match a.vrsta {
            Vrsta::Mis(_) => 0xE962,
            Vrsta::Program(_) => 0xE8FC,
            Vrsta::Iskljuceno | Vrsta::Podrazumevano => 0xE710,
            _ => 0xE765,
        },
    };
    char::from_u32(c).unwrap_or('?')
}

// Virtuelni kodovi
pub const VK_CTRL: u16 = 0x11;
pub const VK_SHIFT: u16 = 0x10;
pub const VK_ALT: u16 = 0x12;
pub const VK_LWIN: u16 = 0x5B;
pub const VK_D: u16 = 0x44;
const VK_TAB: u16 = 0x09;

fn t(naziv: &str, k: &[u16]) -> Akcija {
    Akcija { naziv: naziv.into(), vrsta: Vrsta::Tasteri(k.to_vec()) }
}
fn m(naziv: &str, d: u8) -> Akcija {
    Akcija { naziv: naziv.into(), vrsta: Vrsta::Mis(d) }
}
fn k(c: char) -> u16 {
    c as u16
}

/// Sve ponudjene akcije, po kategorijama.
pub fn katalog() -> Vec<(&'static str, Vec<Akcija>)> {
    vec![
        ("Osnovno", vec![
            Akcija { naziv: PODRAZUMEVANO.into(), vrsta: Vrsta::Podrazumevano },
            Akcija { naziv: "Isključeno".into(), vrsta: Vrsta::Iskljuceno },
            Akcija { naziv: "Precizni režim (dok se drži)".into(), vrsta: Vrsta::Precizno },
            Akcija { naziv: PRSTEN.into(), vrsta: Vrsta::Prsten },
        ]),
        ("Miš", vec![
            m("Levi klik", 1), m("Desni klik", 2), m("Srednji klik", 3),
            m("Nazad (dugme 4)", 4), m("Napred (dugme 5)", 5),
        ]),
        ("Uređivanje", vec![
            t("Kopiraj (Ctrl+C)", &[VK_CTRL, k('C')]),
            t("Nalepi (Ctrl+V)", &[VK_CTRL, k('V')]),
            t("Iseci (Ctrl+X)", &[VK_CTRL, k('X')]),
            t("Poništi (Ctrl+Z)", &[VK_CTRL, k('Z')]),
            t("Ponovi (Ctrl+Y)", &[VK_CTRL, k('Y')]),
            t("Izaberi sve (Ctrl+A)", &[VK_CTRL, k('A')]),
        ]),
        ("Multimedija", vec![
            t("Pusti/Pauziraj", &[0xB3]),
            t("Sledeća pesma", &[0xB0]),
            t("Prethodna pesma", &[0xB1]),
            t("Jačina +", &[0xAF]),
            t("Jačina -", &[0xAE]),
            t("Utišaj", &[0xAD]),
        ]),
        ("Windows", vec![
            t("Prikaži radnu površinu (Win+D)", &[VK_LWIN, VK_D]),
            t("Pregled prozora (Win+Tab)", &[VK_LWIN, VK_TAB]),
            t("Promeni prozor (Alt+Tab)", &[VK_ALT, VK_TAB]),
            t("Zatvori prozor (Alt+F4)", &[VK_ALT, 0x73]),
            t("Snimak ekrana (Win+Shift+S)", &[VK_LWIN, VK_SHIFT, k('S')]),
            t("Zaključaj računar (Win+L)", &[VK_LWIN, k('L')]),
            t("Otvori Explorer (Win+E)", &[VK_LWIN, k('E')]),
            t("Emoji (Win+.)", &[VK_LWIN, 0xBE]),
            t("Pretraga (Win+S)", &[VK_LWIN, k('S')]),
            t("Windows podešavanja (Win+I)", &[VK_LWIN, k('I')]),
        ]),
        ("Navigacija", vec![
            t("Sledeći tab (Ctrl+Tab)", &[VK_CTRL, VK_TAB]),
            t("Prethodni tab (Ctrl+Shift+Tab)", &[VK_CTRL, VK_SHIFT, VK_TAB]),
            t("Zatvori tab (Ctrl+W)", &[VK_CTRL, k('W')]),
            t("Ponovo otvori tab (Ctrl+Shift+T)", &[VK_CTRL, VK_SHIFT, k('T')]),
            t("Osveži (F5)", &[0x74]),
            t("Enter", &[0x0D]),
            t("Escape", &[0x1B]),
        ]),
    ]
}

/// Akcija po nazivu iz kataloga, ili proizvoljna precica tipa "Ctrl+Shift+T".
pub fn nadji(tekst: &str) -> Option<Akcija> {
    let tekst = tekst.trim();
    if tekst.is_empty() {
        return Some(Akcija { naziv: PODRAZUMEVANO.into(), vrsta: Vrsta::Podrazumevano });
    }
    if let Some((_, putanja)) = rastavi_program(tekst) {
        return Some(Akcija { naziv: tekst.into(), vrsta: Vrsta::Program(putanja.trim().to_string()) });
    }
    for (_, lista) in katalog() {
        if let Some(a) = lista.into_iter().find(|a| a.naziv.eq_ignore_ascii_case(tekst)) {
            return Some(a);
        }
    }
    let mut kodovi = Vec::new();
    for deo in tekst.split('+') {
        let d = deo.trim();
        if d.is_empty() {
            continue;
        }
        kodovi.push(vk_po_imenu(d)?);
    }
    if kodovi.is_empty() {
        return None;
    }
    Some(Akcija { naziv: tekst.into(), vrsta: Vrsta::Tasteri(kodovi) })
}

fn vk_po_imenu(ime: &str) -> Option<u16> {
    let u = ime.to_ascii_lowercase();
    let vk = match u.as_str() {
        "ctrl" | "control" => VK_CTRL,
        "shift" => VK_SHIFT,
        "alt" => VK_ALT,
        "win" | "windows" => VK_LWIN,
        "tab" => 0x09,
        "enter" | "return" => 0x0D,
        "esc" | "escape" => 0x1B,
        "space" | "razmak" => 0x20,
        "backspace" => 0x08,
        "del" | "delete" => 0x2E,
        "ins" | "insert" => 0x2D,
        "home" => 0x24,
        "end" => 0x23,
        "pageup" | "pgup" => 0x21,
        "pagedown" | "pgdn" => 0x22,
        "left" | "levo" => 0x25,
        "up" | "gore" => 0x26,
        "right" | "desno" => 0x27,
        "down" | "dole" => 0x28,
        "printscreen" | "prtsc" => 0x2C,
        _ => {
            let c: Vec<char> = u.chars().collect();
            if c.len() == 1 && (c[0].is_ascii_alphanumeric()) {
                c[0].to_ascii_uppercase() as u16
            } else if c.len() >= 2 && c[0] == 'f' {
                let n: u16 = u[1..].parse().ok()?;
                if (1..=24).contains(&n) { 0x6F + n } else { return None }
            } else {
                return None;
            }
        }
    };
    Some(vk)
}

/// Tasteri koje Windows tretira kao "prosirene" (vazno za SendInput).
pub fn prosiren(vk: u16) -> bool {
    matches!(vk, 0x5B | 0x5C | 0x5D | 0x2D | 0x2E | 0x24 | 0x23 | 0x21 | 0x22 | 0x25..=0x28 | 0x2C | 0xAD..=0xB3)
}
