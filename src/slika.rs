//! Slika misa: uklanja belu pozadinu (popunjavanje od ivica) i isece sliku oko misa.

use eframe::egui::ColorImage;
use std::collections::VecDeque;

const SLIKA: &[u8] = include_bytes!("../assets/mis.jpg");

pub struct SlikaMisa {
    pub slika: ColorImage,
    /// Gornji levi ugao isecka u koordinatama originalne slike.
    pub pomeraj: [f32; 2],
}

/// Pikseli "skoro beli" koji su spojeni sa ivicom slike postaju providni.
pub fn ucitaj() -> SlikaMisa {
    let img = image::load_from_memory(SLIKA).expect("slika misa").to_rgba8();
    let (w, h) = (img.width() as usize, img.height() as usize);
    let mut px = img.into_raw();

    let svetlina = |px: &[u8], i: usize| px[i * 4].min(px[i * 4 + 1]).min(px[i * 4 + 2]);
    const PRAG: u8 = 215;

    // Popunjavanje od ivica
    let mut pozadina = vec![false; w * h];
    let mut red = VecDeque::new();
    for x in 0..w {
        red.push_back(x);
        red.push_back((h - 1) * w + x);
    }
    for y in 0..h {
        red.push_back(y * w);
        red.push_back(y * w + w - 1);
    }
    while let Some(i) = red.pop_front() {
        if pozadina[i] || svetlina(&px, i) < PRAG {
            continue;
        }
        pozadina[i] = true;
        let (x, y) = (i % w, i / w);
        if x > 0 { red.push_back(i - 1); }
        if x + 1 < w { red.push_back(i + 1); }
        if y > 0 { red.push_back(i - w); }
        if y + 1 < h { red.push_back(i + w); }
    }

    // Providnost + mekana ivica, i granice misa
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for i in 0..w * h {
        let (x, y) = (i % w, i / w);
        if pozadina[i] {
            px[i * 4 + 3] = 0;
            continue;
        }
        let uz_ivicu = (x > 0 && pozadina[i - 1]) || (x + 1 < w && pozadina[i + 1]) || (y > 0 && pozadina[i - w]) || (y + 1 < h && pozadina[i + w]);
        if uz_ivicu {
            let s = svetlina(&px, i) as f32;
            px[i * 4 + 3] = (255.0 * (1.0 - ((s - 120.0) / 120.0).clamp(0.0, 0.8))) as u8;
        }
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    }

    // Iseci (uz malu marginu)
    let m = 8;
    let (x0, y0) = (x0.saturating_sub(m), y0.saturating_sub(m));
    let (x1, y1) = ((x1 + m).min(w - 1), (y1 + m).min(h - 1));
    let (cw, ch) = (x1 - x0 + 1, y1 - y0 + 1);
    let mut isecak = Vec::with_capacity(cw * ch * 4);
    for y in y0..=y1 {
        let poc = (y * w + x0) * 4;
        isecak.extend_from_slice(&px[poc..poc + cw * 4]);
    }
    SlikaMisa {
        slika: ColorImage::from_rgba_unmultiplied([cw, ch], &isecak),
        pomeraj: [x0 as f32, y0 as f32],
    }
}
