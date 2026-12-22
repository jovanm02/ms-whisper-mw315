//! Interfejs: tamna tema, slika misa sa oznakama, panel sa akcijama.

use crate::akcije::{self, Dugme, Vrsta};
use crate::podesavanja::{self, Podesavanja, DPI_NIVOI};
use crate::slika;
use crate::tray;
use crate::ulaz::Deljeno;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontFamily, FontId, Frame, Margin, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::Sender;
use std::time::Duration;

// Boje
const POZADINA: Color32 = Color32::from_rgb(0x1C, 0x1C, 0x1F);
const PANEL: Color32 = Color32::from_rgb(0x10, 0x10, 0x12);
const KARTICA: Color32 = Color32::from_rgb(0x28, 0x28, 0x2C);
const KARTICA_SVETLA: Color32 = Color32::from_rgb(0x33, 0x33, 0x38);
const AKCENT: Color32 = Color32::from_rgb(0x00, 0xD1, 0xBE);
const AKCENT_TAMNI: Color32 = Color32::from_rgb(0x00, 0x5E, 0x56);
const TEKST: Color32 = Color32::from_rgb(0xF2, 0xF2, 0xF2);
const SIVI: Color32 = Color32::from_rgb(0xA0, 0xA0, 0xA8);
const ZELENA: Color32 = Color32::from_rgb(0x5B, 0xD6, 0x5B);
const NARANDZASTA: Color32 = Color32::from_rgb(0xF0, 0xA0, 0x30);
const CRVENA: Color32 = Color32::from_rgb(0xE5, 0x48, 0x48);

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Dugmici,
    Prsten,
    Pokazivac,
    Podesavanja,
}

#[derive(Clone, Copy)]
enum Strana {
    Levo,
    Desno,
}

/// (dugme, tacka na originalnoj slici, strana oznake, visina oznake kao deo visine slike)
const OZNAKE: [(Dugme, [f32; 2], Strana, f32); 7] = [
    (Dugme::Desno, [800.0, 688.0], Strana::Desno, 0.00),
    (Dugme::Srednje, [815.0, 772.0], Strana::Desno, 0.15),
    (Dugme::Dpi, [912.0, 930.0], Strana::Desno, 0.31),
    (Dugme::BocniTockic, [792.0, 1062.0], Strana::Desno, 0.47),
    (Dugme::Palac, [497.0, 1105.0], Strana::Levo, 0.76),
    (Dugme::Napred, [690.0, 1062.0], Strana::Levo, 0.36),
    (Dugme::Nazad, [742.0, 1178.0], Strana::Levo, 0.56),
];

pub struct Aplikacija {
    deljeno: Arc<Deljeno>,
    pod: Podesavanja,
    tab: Tab,
    izabrano: Dugme,
    izabran_slot: usize,
    tekstura: egui::TextureHandle,
    pomeraj: [f32; 2],
    svoja_precica: String,
    greska_precice: Option<String>,
    baterija_tx: Sender<()>,
    tray: tray::Tray,
    prikazana_baterija: i32,
    /// 2 = prvi kadar, 1 = drugi kadar, 0 = gotovo (ili obicno pokretanje)
    sakrij_na_startu: u8,
    meri_cm: f32,
    programi: Option<Vec<(String, String)>>,
    pretraga_programa: String,
    teksture_programa: std::collections::HashMap<String, Option<egui::TextureHandle>>,
    merenja: Vec<(f64, usize)>,
}

impl Aplikacija {
    pub fn nova(cc: &eframe::CreationContext<'_>, deljeno: Arc<Deljeno>, pod: Podesavanja, baterija_tx: Sender<()>, sakriven: bool) -> Self {
        let ctx = &cc.egui_ctx;
        postavi_temu(ctx);
        crate::programi::com();
        let _ = deljeno.ctx.set(ctx.clone());
        let s = slika::ucitaj();
        let tekstura = ctx.load_texture("mis", s.slika, egui::TextureOptions::LINEAR);
        let tray = tray::Tray::novi(ctx.clone());
        Self {
            deljeno,
            pod,
            tab: Tab::Dugmici,
            izabrano: Dugme::Palac,
            izabran_slot: 0,
            tekstura,
            pomeraj: s.pomeraj,
            svoja_precica: String::new(),
            greska_precice: None,
            baterija_tx,
            tray,
            prikazana_baterija: -3,
            sakrij_na_startu: if sakriven { 2 } else { 0 },
            meri_cm: 10.0,
            programi: None,
            pretraga_programa: String::new(),
            teksture_programa: Default::default(),
            merenja: Vec::new(),
        }
    }

    fn akcija_dugmeta(&self, d: Dugme) -> String {
        self.pod.dugmici.get(&d).cloned().unwrap_or_else(|| akcije::PODRAZUMEVANO.into())
    }

    fn postavi_akciju(&mut self, d: Dugme, tekst: &str) -> bool {
        let Some(a) = akcije::nadji(tekst) else { return false };
        self.pod.dugmici.insert(d, a.naziv.clone());
        self.deljeno.akcije.write().unwrap().insert(d, a);
        self.pod.sacuvaj();
        true
    }

    fn sacuvaj_pokazivac(&self) {
        self.deljeno.brzina.store(self.pod.brzina, Relaxed);
        self.deljeno.precizna_brzina.store(self.pod.precizna_brzina, Relaxed);
        self.pod.sacuvaj();
    }

    // ---------------------------------------------------------------- vrh

    fn vrh(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            ui.add_space(24.0);
            ui.label(egui::RichText::new("MW-315").font(bold(22.0)).color(TEKST));
            ui.label(egui::RichText::new("MS Whisper").size(13.0).color(SIVI));
            ui.add_space(60.0);
            for (t, ime) in [(Tab::Dugmici, "Dugmići"), (Tab::Prsten, "Prsten akcija"), (Tab::Pokazivac, "Pokazivač i DPI"), (Tab::Podesavanja, "Podešavanja")] {
                if tab_dugme(ui, ime, self.tab == t) {
                    self.tab = t;
                }
                ui.add_space(18.0);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(24.0);
                let mut pauza = self.deljeno.pauza.load(Relaxed);
                if prekidac(ui, &mut pauza, "Pauzirano").changed() {
                    self.deljeno.pauza.store(pauza, Relaxed);
                }
            });
        });
    }

    // ---------------------------------------------------------------- dugmici

    fn panel_akcija(&mut self, ui: &mut egui::Ui) {
        ui.add_space(18.0);
        ui.label(egui::RichText::new("Akcije").font(bold(24.0)).color(TEKST));
        ui.add_space(4.0);
        ui.label(egui::RichText::new(self.izabrano.naziv()).size(15.0).color(AKCENT));
        ui.add_space(12.0);

        if !self.izabrano.podesivo() {
            let tekst = match self.izabrano {
                Dugme::Dpi => "DPI dugme menja nivo u samom mišu i ne javlja ga računaru, pa ga program ne može premapirati.\n\nLampica trepne onoliko puta koji je nivo uključen. Tabela nivoa je na kartici „Pokazivač i DPI“.",
                _ => "",
            };
            if self.izabrano == Dugme::BocniTockic {
                self.panel_bocnog_tockica(ui);
                return;
            }
            ui.label(egui::RichText::new(tekst).size(14.0).color(SIVI));
            if self.izabrano == Dugme::Dpi && ui.button("Otvori DPI nivoe").clicked() {
                self.tab = Tab::Pokazivac;
            }
            return;
        }

        let trenutna = self.akcija_dugmeta(self.izabrano);
        if let Some(n) = self.lista_akcija(ui, &trenutna, false) {
            self.postavi_akciju(self.izabrano, &n);
        }
    }

    /// Spisak akcija po kategorijama + svoja precica. Vraca izabranu akciju.
    fn lista_akcija(&mut self, ui: &mut egui::Ui, trenutna: &str, za_prsten: bool) -> Option<String> {
        let mut nova: Option<String> = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(ui.available_width() - 8.0);
            for (kategorija, lista) in akcije::katalog() {
                egui::CollapsingHeader::new(egui::RichText::new(kategorija.to_uppercase()).font(bold(13.0)).color(TEKST))
                    .default_open(true)
                    .show(ui, |ui| {
                        for a in lista {
                            if za_prsten && matches!(a.vrsta, Vrsta::Podrazumevano | Vrsta::Precizno | Vrsta::Prsten) {
                                continue;
                            }
                            let ime = if za_prsten && a.vrsta == Vrsta::Iskljuceno { "Prazno polje" } else { a.naziv.as_str() };
                            if red_akcije(ui, ime, a.naziv == trenutna) {
                                nova = Some(a.naziv.clone());
                            }
                        }
                    });
                ui.add_space(4.0);
            }

            ui.add_space(8.0);
            ui.label(egui::RichText::new("PROGRAMI").font(bold(13.0)).color(TEKST));
            ui.add_space(4.0);
            let trenutni_program = akcije::rastavi_program(trenutna).map(|(_, p)| p.to_string());
            if let Some((ime, _)) = akcije::rastavi_program(trenutna) {
                red_akcije(ui, &format!("Otvori {ime}"), true);
            }
            ui.add(
                egui::TextEdit::singleline(&mut self.pretraga_programa)
                    .hint_text("Pretraži programe, npr. Photoshop")
                    .desired_width(ui.available_width()),
            );
            let upit = self.pretraga_programa.trim().to_lowercase();
            if !upit.is_empty() {
                let lista = self.programi.get_or_insert_with(crate::programi::spisak);
                let mut n = 0;
                for (ime, put) in lista.iter() {
                    if !ime.to_lowercase().contains(&upit) {
                        continue;
                    }
                    if red_akcije(ui, &format!("Otvori {ime}"), trenutni_program.as_deref() == Some(put.as_str())) {
                        nova = Some(akcije::naziv_programa(ime, put));
                    }
                    n += 1;
                    if n >= 12 {
                        break;
                    }
                }
                if n == 0 {
                    ui.label(egui::RichText::new("Nema programa sa tim imenom u Start meniju.").color(SIVI));
                }
            }
            ui.add_space(4.0);
            if ui.button("Izaberi program sa diska…").clicked() {
                if let Some(f) = rfd::FileDialog::new().add_filter("Programi", &["exe", "lnk"]).pick_file() {
                    let ime = f.file_stem().and_then(|s| s.to_str()).unwrap_or("program").to_string();
                    nova = Some(akcije::naziv_programa(&ime, &f.to_string_lossy()));
                }
            }

            ui.add_space(12.0);
            ui.label(egui::RichText::new("SVOJA PREČICA").font(bold(13.0)).color(TEKST));
            ui.add_space(4.0);
            let je_svoja = trenutni_program.is_none() && akcije::katalog().iter().all(|(_, l)| l.iter().all(|a| a.naziv != trenutna));
            if je_svoja {
                red_akcije(ui, trenutna, true);
            }
            ui.horizontal(|ui| {
                let polje = egui::TextEdit::singleline(&mut self.svoja_precica)
                    .hint_text("npr. Ctrl+Shift+T")
                    .desired_width(ui.available_width() - 90.0);
                let r = ui.add(polje);
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.button("Postavi").clicked() || enter {
                    if akcije::nadji(&self.svoja_precica).is_some() && !self.svoja_precica.trim().is_empty() {
                        nova = Some(self.svoja_precica.trim().to_string());
                        self.greska_precice = None;
                    } else {
                        self.greska_precice = Some("Ne razumem prečicu. Primer: Ctrl+Shift+T".into());
                    }
                }
            });
            if let Some(g) = &self.greska_precice {
                ui.label(egui::RichText::new(g).color(CRVENA));
            }
            ui.add_space(20.0);
        });
        nova
    }

    // ---------------------------------------------------------------- prsten

    fn postavi_slot(&mut self, i: usize, naziv: &str) {
        let Some(a) = akcije::nadji(naziv) else { return };
        self.pod.prsten[i] = a.naziv.clone();
        if let Ok(mut v) = self.deljeno.prsten.write() {
            v[i] = a;
        }
        self.pod.sacuvaj();
    }

    fn tekstura_programa(&mut self, ctx: &egui::Context, putanja: &str) -> Option<egui::TextureHandle> {
        self.teksture_programa
            .entry(putanja.to_string())
            .or_insert_with(|| {
                let (w, h, rgba) = crate::programi::ikona(putanja, 64)?;
                let slika = egui::ColorImage::from_rgba_premultiplied([w as usize, h as usize], &rgba);
                Some(ctx.load_texture(format!("program:{putanja}"), slika, egui::TextureOptions::LINEAR))
            })
            .clone()
    }

    fn dugmici_sa_prstenom(&self) -> Vec<Dugme> {
        Dugme::PODESIVI.into_iter().filter(|d| self.akcija_dugmeta(*d) == akcije::PRSTEN).collect()
    }

    fn panel_prstena(&mut self, ui: &mut egui::Ui) {
        ui.add_space(18.0);
        ui.label(egui::RichText::new("Akcije").font(bold(24.0)).color(TEKST));
        ui.add_space(4.0);
        ui.label(egui::RichText::new(format!("Polje {} prstena", self.izabran_slot + 1)).size(15.0).color(AKCENT));
        ui.add_space(12.0);
        let trenutna = self.pod.prsten[self.izabran_slot].clone();
        if let Some(n) = self.lista_akcija(ui, &trenutna, true) {
            self.postavi_slot(self.izabran_slot, &n);
        }
    }

    fn prsten(&mut self, ui: &mut egui::Ui) {
        let ceo = ui.available_rect_before_wrap();
        let painter = ui.painter_at(ceo);

        // uputstvo gore
        let dugmici = self.dugmici_sa_prstenom();
        let gore = ceo.min + Vec2::new(32.0, 26.0);
        painter.text(gore, Align2::LEFT_TOP, "Prsten akcija", bold(22.0), TEKST);
        let opis = if dugmici.is_empty() {
            "Prsten još nije dodeljen nijednom dugmetu.".to_string()
        } else {
            format!("Otvara ga: {}", dugmici.iter().map(|d| d.naziv()).collect::<Vec<_>>().join(", "))
        };
        painter.text(gore + Vec2::new(0.0, 34.0), Align2::LEFT_TOP, opis, FontId::proportional(14.0), if dugmici.is_empty() { NARANDZASTA } else { AKCENT });
        painter.text(
            gore + Vec2::new(0.0, 56.0),
            Align2::LEFT_TOP,
            "Drži dugme, pomeri miš ka akciji i pusti. Ili kratko klikni dugme pa klikni akciju (Esc ili sredina zatvara).",
            light(13.5),
            SIVI,
        );
        if dugmici.is_empty() {
            let r = Rect::from_min_size(gore + Vec2::new(0.0, 84.0), Vec2::new(260.0, 34.0));
            let odg = ui.interact(r, ui.scope_id().with("dodeli-palac"), Sense::click());
            painter.rect_filled(r, CornerRadius::same(6), if odg.hovered() { AKCENT } else { AKCENT_TAMNI });
            painter.text(r.center(), Align2::CENTER_CENTER, "Dodeli dugmetu ispod palca", bold(14.0), if odg.hovered() { Color32::BLACK } else { TEKST });
            if odg.clicked() {
                self.postavi_akciju(Dugme::Palac, akcije::PRSTEN);
            }
        }

        // pregled prstena
        let c = ceo.center() + Vec2::new(0.0, 50.0);
        let (rad, krug, sredina) = (130.0, 34.0, 20.0);
        for (r, a) in [(rad + krug + 18.0, 30u8), (rad + krug + 8.0, 40)] {
            painter.circle_filled(c, r, Color32::from_black_alpha(a));
        }
        for i in 0..crate::prsten::BROJ {
            let ugao = i as f32 * std::f32::consts::TAU / crate::prsten::BROJ as f32;
            let (sn, cs) = ugao.sin_cos();
            let p = c + Vec2::new(sn, -cs) * rad;
            let a = akcije::nadji(&self.pod.prsten[i]).unwrap_or_else(|| akcije::nadji(akcije::PRAZNO).unwrap());
            let prazan = a.vrsta == Vrsta::Iskljuceno;
            let izabran = self.izabran_slot == i;
            let odg = ui.interact(Rect::from_center_size(p, Vec2::splat(krug * 2.0)), ui.scope_id().with(("slot", i)), Sense::click());
            let fill = if izabran { AKCENT } else if odg.hovered() { KARTICA_SVETLA } else { Color32::from_rgb(0x14, 0x14, 0x17) };
            painter.circle(p, krug, fill, Stroke::new(1.0, if izabran { AKCENT } else { Color32::from_rgb(0x3A, 0x3A, 0x40) }));
            let boja_ikone = if izabran { Color32::BLACK } else if prazan { SIVI } else { TEKST };
            let tekstura = match &a.vrsta {
                Vrsta::Program(put) => self.tekstura_programa(ui.ctx(), put),
                _ => None,
            };
            if let Some(t) = tekstura {
                painter.image(t.id(), Rect::from_center_size(p, Vec2::splat(38.0)), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            } else {
                let ikona = if prazan { '\u{E710}' } else { akcije::ikona(&a) };
                painter.text(p, Align2::CENTER_CENTER, ikona, FontId::new(22.0, FontFamily::Name("ikone".into())), boja_ikone);
            }

            let natpis = if prazan { "Prazno".to_string() } else { akcije::kratak_naziv(&a.naziv).to_string() };
            let galija = painter.layout_no_wrap(natpis, bold(14.0), if prazan { SIVI } else { TEKST });
            let (bw, bh) = (galija.size().x + 22.0, 32.0);
            let anchor = c + Vec2::new(sn, -cs) * (rad + krug + 14.0);
            let bx = if sn > 0.35 { anchor.x } else if sn < -0.35 { anchor.x - bw } else { anchor.x - bw / 2.0 };
            let by = if sn.abs() > 0.35 { anchor.y - bh / 2.0 } else if cs > 0.0 { anchor.y - bh } else { anchor.y };
            let okvir = Rect::from_min_size(Pos2::new(bx, by), Vec2::new(bw, bh));
            let odg2 = ui.interact(okvir, ui.scope_id().with(("natpis", i)), Sense::click());
            painter.rect(okvir, CornerRadius::same(4), Color32::from_rgb(0x0C, 0x0C, 0x0E), Stroke::new(if izabran { 1.5 } else { 1.0 }, if izabran { AKCENT } else { Color32::from_rgb(0x34, 0x34, 0x3A) }), StrokeKind::Inside);
            painter.galley(okvir.left_center() + Vec2::new(11.0, -galija.size().y / 2.0), galija, TEKST);
            if odg.clicked() || odg2.clicked() {
                self.izabran_slot = i;
                self.svoja_precica.clear();
                self.greska_precice = None;
            }
            if odg.hovered() || odg2.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
        }
        painter.circle_filled(c, sredina, Color32::from_rgb(0x3A, 0x3A, 0x40));
        painter.text(c, Align2::CENTER_CENTER, '\u{E711}', FontId::new(11.0, FontFamily::Name("ikone".into())), Color32::from_gray(200));
    }

    fn panel_bocnog_tockica(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new("Bočni točkić pomera sadržaj levo i desno (široke tabele, vremenske linije u programima za video, dugačke stranice).").size(14.0).color(SIVI));
        ui.add_space(16.0);
        ui.label(egui::RichText::new("KOLONA PO KORAKU").font(bold(13.0)).color(TEKST));
        ui.add_space(6.0);
        ui.spacing_mut().slider_width = ui.available_width() - 70.0;
        if ui.add(egui::Slider::new(&mut self.pod.skrol_horiz, 1..=20)).changed() {
            podesavanja::postavi_horizontalni_skrol(self.pod.skrol_horiz);
        }
        ui.add_space(6.0);
        ui.label(egui::RichText::new("Windows podrazumevano: 3. Važi za programe koji poštuju Windows podešavanje (Explorer, Excel, Word, većina pregledača).").size(12.5).color(SIVI));
        ui.add_space(16.0);
        let poslednji = self.deljeno.poslednje.lock().unwrap().filter(|(d, t)| *d == Dugme::BocniTockic && t.elapsed() < Duration::from_secs(2)).is_some();
        let (tekst, boja) = if poslednji { ("Točkić radi ✓", AKCENT) } else { ("Okreni bočni točkić da proveriš", SIVI) };
        ui.label(egui::RichText::new(tekst).font(bold(15.0)).color(boja));
        ui.ctx().request_repaint_after(Duration::from_millis(250));
    }

    fn slika_misa(&mut self, ui: &mut egui::Ui) {
        let ceo = ui.available_rect_before_wrap();
        let donja_traka = 56.0;
        let prostor = Rect::from_min_max(ceo.min, Pos2::new(ceo.max.x, ceo.max.y - donja_traka));
        let [tw, th] = self.tekstura.resolution().map(|v| v as f32);
        let visina = (prostor.height() * 0.88).min((prostor.width() - 560.0).max(200.0) * th / tw);
        let sirina = visina * tw / th;
        let r = Rect::from_center_size(prostor.center() + Vec2::new(0.0, 6.0), Vec2::new(sirina, visina));
        let skala = visina / th;
        let painter = ui.painter_at(ceo);
        painter.image(self.tekstura.id(), r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);

        let poslednje = *self.deljeno.poslednje.lock().unwrap();
        let mut animacija = false;
        let (sir_ozn, vis_ozn) = (220.0, 58.0);
        for (dugme, tacka, strana, deo) in OZNAKE {
            let p = r.min + Vec2::new((tacka[0] - self.pomeraj[0]) * skala, (tacka[1] - self.pomeraj[1]) * skala);
            let y = r.top() + deo * r.height();
            let okvir = match strana {
                Strana::Desno => Rect::from_min_size(Pos2::new(r.right() + 60.0, y), Vec2::new(sir_ozn, vis_ozn)),
                Strana::Levo => Rect::from_min_size(Pos2::new(r.left() - 60.0 - sir_ozn, y), Vec2::new(sir_ozn, vis_ozn)),
            };
            let sidro = match strana {
                Strana::Desno => okvir.left_center(),
                Strana::Levo => okvir.right_center(),
            };
            let izabran = self.izabrano == dugme;
            let sjaj = poslednje
                .filter(|(d, t)| *d == dugme && t.elapsed() < Duration::from_millis(1500))
                .map(|(_, t)| 1.0 - t.elapsed().as_secs_f32() / 1.5)
                .unwrap_or(0.0);
            if sjaj > 0.0 {
                animacija = true;
            }

            let boja_linije = if izabran || sjaj > 0.0 { AKCENT } else { Color32::from_gray(150) };
            painter.line_segment([sidro, p], Stroke::new(1.2, boja_linije));
            let ispuna = if izabran { AKCENT } else { Color32::from_black_alpha(90) };
            painter.circle_filled(p, 9.0, ispuna);
            painter.circle_stroke(p, 9.0, Stroke::new(1.8, if izabran { AKCENT } else { Color32::WHITE }));
            if sjaj > 0.0 {
                painter.circle_stroke(p, 9.0 + 10.0 * (1.0 - sjaj), Stroke::new(2.0, AKCENT.gamma_multiply(sjaj)));
            }

            let id = ui.scope_id().with(("oznaka", dugme as u8));
            let odg = ui.interact(okvir, id, Sense::click()).union(ui.interact(Rect::from_center_size(p, Vec2::splat(26.0)), id.with("t"), Sense::click()));
            let hover = odg.hovered();
            let fill = if izabran { AKCENT } else if hover { KARTICA_SVETLA } else { KARTICA };
            let fill = if sjaj > 0.0 && !izabran { lerp_boja(fill, AKCENT_TAMNI, sjaj) } else { fill };
            painter.rect_filled(okvir, CornerRadius::same(6), fill);
            let (naslov, podnaslov) = match dugme {
                Dugme::Dpi => ("DPI nivoi".to_string(), "1000-5000 · DPI dugme".to_string()),
                Dugme::BocniTockic => (format!("Horizontalni skrol · {}", self.pod.skrol_horiz), "Bočni točkić".to_string()),
                _ => (akcije::prikaz(&self.akcija_dugmeta(dugme)), dugme.naziv().to_string()),
            };
            let (c1, c2) = if izabran { (Color32::BLACK, Color32::from_rgb(0x0A, 0x3A, 0x36)) } else { (TEKST, SIVI) };
            let naslov = skrati(&naslov, 24);
            painter.text(okvir.left_top() + Vec2::new(14.0, 10.0), Align2::LEFT_TOP, naslov, bold(15.0), c1);
            painter.text(okvir.left_top() + Vec2::new(14.0, 33.0), Align2::LEFT_TOP, podnaslov, FontId::proportional(12.5), c2);
            if odg.clicked() {
                self.izabrano = dugme;
                self.svoja_precica.clear();
                self.greska_precice = None;
            }
            if hover {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
        }
        if animacija {
            ui.ctx().request_repaint_after(Duration::from_millis(16));
        }

        // Donja traka: baterija levo, poslednji signal desno
        let traka = Rect::from_min_max(Pos2::new(ceo.min.x + 24.0, ceo.max.y - donja_traka), Pos2::new(ceo.max.x - 24.0, ceo.max.y - 12.0));
        self.znacka_baterije(ui, traka.left_center());
        let signal = self.deljeno.signali.lock().unwrap().front().cloned().unwrap_or_else(|| "pritisni dugme na mišu".into());
        painter.text(traka.right_center(), Align2::RIGHT_CENTER, format!("Poslednji signal: {signal}"), FontId::proportional(13.0), SIVI);
    }

    fn znacka_baterije(&self, ui: &mut egui::Ui, levo_sredina: Pos2) {
        let b = self.deljeno.baterija.load(Relaxed);
        if b < 0 {
            return; // baterija se zna samo preko Bluetooth-a
        }
        let (tekst, boja) = (format!("{b}%"), boja_baterije(b));
        let painter = ui.painter();
        let galija = painter.layout_no_wrap(tekst, bold(17.0), boja);
        let sir = galija.size().x + 64.0;
        let okvir = Rect::from_min_size(levo_sredina - Vec2::new(0.0, 22.0), Vec2::new(sir, 44.0));
        painter.rect_filled(okvir, CornerRadius::same(4), PANEL);
        painter.galley(okvir.left_center() + Vec2::new(14.0, -galija.size().y / 2.0), galija.clone(), boja);
        // ikonica baterije
        let x = okvir.left() + 14.0 + galija.size().x + 12.0;
        let telo = Rect::from_min_size(Pos2::new(x, okvir.center().y - 7.0), Vec2::new(22.0, 14.0));
        painter.rect_stroke(telo, CornerRadius::same(2), Stroke::new(1.6, boja), StrokeKind::Inside);
        painter.rect_filled(Rect::from_min_size(Pos2::new(telo.right(), telo.center().y - 3.0), Vec2::new(2.5, 6.0)), CornerRadius::ZERO, boja);
        if b > 0 {
            let w = (telo.width() - 5.0) * (b as f32 / 100.0);
            painter.rect_filled(Rect::from_min_size(telo.min + Vec2::splat(2.5), Vec2::new(w, telo.height() - 5.0)), CornerRadius::same(1), boja);
        }
        let odg = ui.interact(okvir, ui.scope_id().with("baterija"), Sense::click()).on_hover_text("Baterija preko Bluetooth-a. Klikni da ponovo očitaš.");
        if odg.clicked() {
            let _ = self.baterija_tx.send(());
        }
    }

    // ---------------------------------------------------------------- pokazivac

    fn pokazivac(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let sirina = 760.0_f32.min(ui.available_width() - 48.0);
            let leva = (ui.available_width() - sirina) / 2.0;
            ui.add_space(24.0);
            ui.horizontal(|ui| {
                ui.add_space(leva);
                ui.vertical(|ui| {
                    ui.set_width(sirina);
                    self.kartica_brzine(ui);
                    ui.add_space(16.0);
                    self.kartica_dpi(ui);
                    ui.add_space(16.0);
                    self.kartica_merenja(ui);
                    ui.add_space(24.0);
                });
            });
        });
    }

    fn kartica_brzine(&mut self, ui: &mut egui::Ui) {
        kartica(ui, "Pokazivač i točkić", |ui| {
            let mut promena = false;
            red_podesavanja(ui, "Brzina pokazivača", "10 je neutralno: Windows ništa ne ubrzava ni usporava", |ui| {
                if ui.add(egui::Slider::new(&mut self.pod.brzina, 1..=20)).changed() {
                    podesavanja::postavi_brzinu(self.pod.brzina, true);
                    promena = true;
                }
            });
            red_podesavanja(ui, "Ubrzanje pokazivača", "„Poboljšaj preciznost pokazivača“: brži pokret ide dalje", |ui| {
                if prekidac(ui, &mut self.pod.ubrzanje, "").changed() {
                    podesavanja::postavi_ubrzanje(self.pod.ubrzanje);
                    promena = true;
                }
            });
            red_podesavanja(ui, "Precizni režim", "Brzina dok držiš dugme sa akcijom „Precizni režim“", |ui| {
                promena |= ui.add(egui::Slider::new(&mut self.pod.precizna_brzina, 1..=20)).changed();
            });
            red_podesavanja(ui, "Skrol", "Redova po jednom pomeraju točkića", |ui| {
                if ui.add(egui::Slider::new(&mut self.pod.skrol, 1..=20)).changed() {
                    podesavanja::postavi_skrol(self.pod.skrol);
                    promena = true;
                }
            });
            red_podesavanja(ui, "Bočni skrol", "Kolona po pomeraju bočnog točkića", |ui| {
                if ui.add(egui::Slider::new(&mut self.pod.skrol_horiz, 1..=20)).changed() {
                    podesavanja::postavi_horizontalni_skrol(self.pod.skrol_horiz);
                }
            });
            if promena {
                self.sacuvaj_pokazivac();
            }
        });
    }

    fn kartica_dpi(&mut self, ui: &mut egui::Ui) {
        kartica(ui, "DPI nivoi", |ui| {
            ui.label(egui::RichText::new("DPI menja dugme iza točkića. Miš nivo ne javlja računaru, ali lampica trepne onoliko puta koji je nivo uključen.").color(SIVI));
            ui.add_space(12.0);
            let sir = (ui.available_width() - 4.0 * 10.0) / 5.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                for (i, dpi) in DPI_NIVOI.iter().enumerate() {
                    let (r, _) = ui.allocate_exact_size(Vec2::new(sir, 92.0), Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(r, CornerRadius::same(8), KARTICA_SVETLA);
                    p.text(r.center_top() + Vec2::new(0.0, 12.0), Align2::CENTER_TOP, format!("Nivo {}", i + 1), FontId::proportional(13.0), SIVI);
                    p.text(r.center_top() + Vec2::new(0.0, 32.0), Align2::CENTER_TOP, format!("{dpi}"), bold(22.0), TEKST);
                    let n = i + 1;
                    let pocetak = r.center().x - (n as f32 - 1.0) * 7.0;
                    for k in 0..n {
                        p.circle_filled(Pos2::new(pocetak + k as f32 * 14.0, r.bottom() - 14.0), 4.0, AKCENT);
                    }
                }
            });
        });
    }

    fn kartica_merenja(&mut self, ui: &mut egui::Ui) {
        kartica(ui, "Izmeri DPI lenjirom", |ui| {
            ui.label(egui::RichText::new("Stavi lenjir na sto i poravnaj ivicu miša sa nulom. Pritisni i DRŽI levi klik u polju ispod, pomeri miš pravo duž lenjira tačno za zadatu dužinu, pa pusti. Broje se sirovi koraci senzora, pa brzina i ubrzanje ne utiču.").color(SIVI));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.label("Dužina:");
                ui.add(egui::DragValue::new(&mut self.meri_cm).range(2.0..=50.0).speed(0.5).suffix(" cm"));
            });
            ui.add_space(10.0);
            let (r, odg) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 110.0), Sense::drag());
            let meri = self.deljeno.meri.load(Relaxed);
            ui.painter().rect_filled(r, CornerRadius::same(8), if meri { AKCENT_TAMNI } else { KARTICA_SVETLA });
            let natpis = if meri { format!("Merim… pomeri miš {} cm pa pusti klik", self.meri_cm) } else { "Ovde pritisni i drži levi klik".into() };
            ui.painter().text(r.center(), Align2::CENTER_CENTER, natpis, FontId::proportional(16.0), TEKST);
            if odg.drag_started() {
                self.deljeno.meri_x.store(0, Relaxed);
                self.deljeno.meri_y.store(0, Relaxed);
                self.deljeno.meri.store(true, Relaxed);
            }
            if odg.drag_stopped() {
                self.deljeno.meri.store(false, Relaxed);
                let (x, y) = (self.deljeno.meri_x.load(Relaxed) as f64, self.deljeno.meri_y.load(Relaxed) as f64);
                let koraci = (x * x + y * y).sqrt();
                if koraci > 20.0 {
                    let dpi = koraci / (self.meri_cm as f64 / 2.54);
                    let nivo = najblizi_nivo(dpi);
                    self.merenja.insert(0, (dpi, nivo));
                    self.merenja.truncate(8);
                }
            }
            if meri {
                ui.ctx().request_repaint_after(Duration::from_millis(50));
            }
            ui.add_space(10.0);
            if let Some((dpi, nivo)) = self.merenja.first() {
                ui.label(egui::RichText::new(format!("≈ {} DPI  →  nivo {} ({})", (dpi / 100.0).round() * 100.0, nivo, DPI_NIVOI[nivo - 1])).font(bold(22.0)).color(AKCENT));
                for (dpi, nivo) in self.merenja.iter().skip(1) {
                    ui.label(egui::RichText::new(format!("{dpi:.0} DPI → nivo {nivo}")).color(SIVI));
                }
            }
        });
    }

    // ---------------------------------------------------------------- podesavanja

    fn podesavanja(&mut self, ui: &mut egui::Ui) {
        ui.add_space(24.0);
        let sirina = 760.0_f32.min(ui.available_width() - 48.0);
        let leva = (ui.available_width() - sirina) / 2.0;
        ui.horizontal(|ui| {
            ui.add_space(leva);
            ui.vertical(|ui| {
                ui.set_width(sirina);
                kartica(ui, "Program", |ui| {
                    red_podesavanja(ui, "Pokreni sa Windows-om", "Program se pokreće sakriven, kao ikonica pored sata", |ui| {
                        if prekidac(ui, &mut self.pod.autostart, "").changed() {
                            podesavanja::postavi_autostart(self.pod.autostart);
                        }
                    });
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("Zatvaranjem prozora program ostaje da radi pored sata. Potpuno se gasi desnim klikom na ikonicu → Izlaz.").color(SIVI));
                });
                ui.add_space(16.0);
                kartica(ui, "O mišu", |ui| {
                    let b = self.deljeno.baterija.load(Relaxed);
                    let bat = if b >= 0 { format!("{b} %") } else { "vidi se samo preko Bluetooth-a".into() };
                    for (k, v) in [
                        ("Model", "MS Whisper MW-315".to_string()),
                        ("Prijemnik", "HS6209, USB 276D:1902".to_string()),
                        ("DPI nivoi", "1000 · 1600 · 2400 · 3200 · 5000".to_string()),
                        ("Baterija", bat),
                        ("Podešavanja", "mw315.json pored programa".to_string()),
                    ] {
                        ui.horizontal(|ui| {
                            ui.add_sized([140.0, 22.0], egui::Label::new(egui::RichText::new(k).color(SIVI)));
                            ui.label(egui::RichText::new(v).color(TEKST));
                        });
                    }
                });
            });
        });
    }
}

impl eframe::App for Aplikacija {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Pokretanje u pozadini (--tray), vidi tray::prekrij_prozor
        match self.sakrij_na_startu {
            2 => {
                tray::prekrij_prozor(true);
                self.sakrij_na_startu = 1;
                ctx.request_repaint();
            }
            1 => {
                tray::sakrij_prozor(ctx);
                tray::prekrij_prozor(false);
                self.sakrij_na_startu = 0;
            }
            _ => {}
        }
        // Zatvaranje prozora = sakrij u tray
        if ctx.input(|i| i.viewport().close_requested()) && !tray::izlaz_zatrazen() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            tray::sakrij_prozor(ctx);
        }
        let b = self.deljeno.baterija.load(Relaxed);
        if b != self.prikazana_baterija {
            self.prikazana_baterija = b;
            self.tray.baterija(b);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("vrh")
            .exact_size(64.0)
            .frame(Frame::NONE.fill(PANEL))
            .show(ui, |ui| self.vrh(ui));

        if self.tab == Tab::Prsten {
            egui::Panel::right("akcije-prstena")
                .exact_size(380.0)
                .resizable(false)
                .frame(Frame::NONE.fill(PANEL).inner_margin(Margin::symmetric(22, 0)))
                .show(ui, |ui| self.panel_prstena(ui));
        }
        if self.tab == Tab::Dugmici {
            egui::Panel::right("akcije")
                .exact_size(380.0)
                .resizable(false)
                .frame(Frame::NONE.fill(PANEL).inner_margin(Margin::symmetric(22, 0)))
                .show(ui, |ui| self.panel_akcija(ui));
        }

        egui::CentralPanel::default().frame(Frame::NONE.fill(POZADINA)).show(ui, |ui| match self.tab {
            Tab::Dugmici => self.slika_misa(ui),
            Tab::Prsten => self.prsten(ui),
            Tab::Pokazivac => self.pokazivac(ui),
            Tab::Podesavanja => self.podesavanja(ui),
        });
    }
}

// ---------------------------------------------------------------- pomocne

fn bold(vel: f32) -> FontId {
    FontId::new(vel, FontFamily::Name("bold".into()))
}

fn light(vel: f32) -> FontId {
    FontId::new(vel, FontFamily::Name("light".into()))
}

fn boja_baterije(b: i32) -> Color32 {
    if b < 15 { CRVENA } else if b < 30 { NARANDZASTA } else { ZELENA }
}

fn lerp_boja(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

fn skrati(s: &str, max: usize) -> String {
    if s.chars().count() <= max { s.to_string() } else { s.chars().take(max - 1).collect::<String>() + "…" }
}

fn najblizi_nivo(dpi: f64) -> usize {
    let mut naj = 0;
    let mut min = f64::MAX;
    for (i, v) in DPI_NIVOI.iter().enumerate() {
        let d = (dpi / *v as f64).ln().abs();
        if d < min {
            min = d;
            naj = i;
        }
    }
    naj + 1
}

fn tab_dugme(ui: &mut egui::Ui, tekst: &str, aktivan: bool) -> bool {
    let galija = ui.painter().layout_no_wrap(tekst.to_string(), bold(15.0), if aktivan { TEKST } else { SIVI });
    let (r, odg) = ui.allocate_exact_size(galija.size() + Vec2::new(8.0, 26.0), Sense::click());
    let boja = if aktivan || odg.hovered() { TEKST } else { SIVI };
    ui.painter().galley(r.left_top() + Vec2::new(4.0, 13.0), galija, boja);
    if aktivan {
        ui.painter().rect_filled(Rect::from_min_size(Pos2::new(r.left(), r.bottom() - 3.0), Vec2::new(r.width(), 3.0)), CornerRadius::same(1), AKCENT);
    }
    if odg.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    odg.clicked()
}

/// Red u panelu akcija u stilu radio dugmeta.
fn red_akcije(ui: &mut egui::Ui, tekst: &str, izabran: bool) -> bool {
    let (r, odg) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), Sense::click());
    let p = ui.painter();
    if izabran {
        p.rect_filled(r, CornerRadius::same(6), AKCENT);
    } else if odg.hovered() {
        p.rect_filled(r, CornerRadius::same(6), KARTICA);
    }
    let c = Pos2::new(r.left() + 20.0, r.center().y);
    if izabran {
        p.circle_filled(c, 9.0, Color32::BLACK);
        p.circle_filled(c, 3.5, AKCENT);
    } else {
        p.circle_filled(c, 9.0, Color32::from_gray(70));
    }
    p.text(Pos2::new(r.left() + 40.0, r.center().y), Align2::LEFT_CENTER, tekst, FontId::proportional(15.0), if izabran { Color32::BLACK } else { TEKST });
    if odg.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    odg.clicked()
}

/// Prekidac (toggle) u stilu iOS/Logitech.
fn prekidac(ui: &mut egui::Ui, vrednost: &mut bool, natpis: &str) -> egui::Response {
    let odg = ui
        .horizontal(|ui| {
            let (r, mut odg) = ui.allocate_exact_size(Vec2::new(42.0, 22.0), Sense::click());
            if odg.clicked() {
                *vrednost = !*vrednost;
                odg.mark_changed();
            }
            let t = ui.ctx().animate_bool_responsive(odg.id, *vrednost);
            let p = ui.painter();
            p.rect_filled(r, CornerRadius::same(11), lerp_boja(Color32::from_gray(80), AKCENT, t));
            let x = egui::lerp(r.left() + 11.0..=r.right() - 11.0, t);
            p.circle_filled(Pos2::new(x, r.center().y), 8.0, Color32::WHITE);
            if !natpis.is_empty() {
                ui.label(egui::RichText::new(natpis).color(SIVI));
            }
            odg
        })
        .inner;
    if odg.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    odg.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, *vrednost, natpis));
    odg
}

fn kartica(ui: &mut egui::Ui, naslov: &str, sadrzaj: impl FnOnce(&mut egui::Ui)) {
    Frame::NONE
        .fill(KARTICA)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(20))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(naslov).font(bold(18.0)).color(TEKST));
            ui.add_space(10.0);
            sadrzaj(ui);
        });
}

fn red_podesavanja(ui: &mut egui::Ui, naslov: &str, opis: &str, kontrola: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_width(300.0);
            ui.label(egui::RichText::new(naslov).size(15.0).color(TEKST));
            ui.label(egui::RichText::new(opis).font(light(13.0)).color(SIVI));
        });
        ui.add_space(12.0);
        kontrola(ui);
    });
    ui.add_space(10.0);
}

fn postavi_temu(ctx: &egui::Context) {
    // Figtree (SIL OFL 1.1, assets/fonts/OFL.txt) je ugradjen u program; Segoe UI i
    // egui-ovi fontovi ostaju kao rezerva za znakove koje Figtree nema (npr. ✓ ≈).
    let mut fontovi = egui::FontDefinitions::default();
    let ugradjeni: [(&str, &'static [u8]); 3] = [
        ("figtree-light", include_bytes!("../assets/fonts/Figtree-Light.ttf")),
        ("figtree", include_bytes!("../assets/fonts/Figtree-Regular.ttf")),
        ("figtree-bold", include_bytes!("../assets/fonts/Figtree-Bold.ttf")),
    ];
    for (ime, bajtovi) in ugradjeni {
        fontovi.font_data.insert(ime.into(), Arc::new(egui::FontData::from_static(bajtovi)));
    }
    let mut rezerva: Vec<String> = Vec::new();
    if let Ok(b) = std::fs::read("C:\\Windows\\Fonts\\segoeui.ttf") {
        fontovi.font_data.insert("segoe".into(), Arc::new(egui::FontData::from_owned(b)));
        rezerva.push("segoe".into());
    }
    rezerva.extend(fontovi.families[&FontFamily::Proportional].iter().cloned());
    let porodica = |prvi: &str| std::iter::once(prvi.to_string()).chain(rezerva.iter().cloned()).collect::<Vec<_>>();
    fontovi.families.insert(FontFamily::Proportional, porodica("figtree"));
    fontovi.families.insert(FontFamily::Name("bold".into()), porodica("figtree-bold"));
    fontovi.families.insert(FontFamily::Name("light".into()), porodica("figtree-light"));
    // Ikonice akcija iz Windows fonta (Win11: Segoe Fluent Icons, Win10: Segoe MDL2 Assets)
    let ikone = ["SegoeIcons.ttf", "segmdl2.ttf"].iter().find_map(|f| std::fs::read(format!("C:\\Windows\\Fonts\\{f}")).ok());
    if let Some(b) = ikone {
        fontovi.font_data.insert("ikone".into(), Arc::new(egui::FontData::from_owned(b)));
    }
    let mut ik: Vec<String> = if fontovi.font_data.contains_key("ikone") { vec!["ikone".to_string()] } else { Vec::new() };
    ik.extend(rezerva.iter().cloned());
    fontovi.families.insert(FontFamily::Name("ikone".into()), ik);
    ctx.set_fonts(fontovi);

    let mut v = egui::Visuals::dark();
    v.panel_fill = POZADINA;
    v.window_fill = KARTICA;
    v.extreme_bg_color = Color32::from_rgb(0x16, 0x16, 0x19);
    v.selection.bg_fill = AKCENT_TAMNI;
    v.selection.stroke = Stroke::new(1.0, AKCENT);
    v.hyperlink_color = AKCENT;
    v.widgets.inactive.bg_fill = KARTICA_SVETLA;
    v.widgets.inactive.weak_bg_fill = KARTICA_SVETLA;
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x3C, 0x3C, 0x42);
    v.widgets.active.bg_fill = AKCENT;
    v.slider_trailing_fill = true;
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.slider_width = 260.0;
        s.spacing.button_padding = Vec2::new(12.0, 6.0);
        for (_, f) in s.text_styles.iter_mut() {
            f.size += 1.5;
        }
    });
}
