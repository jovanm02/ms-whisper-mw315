//! Baterija: komanda za status HS6209 prijemnika.
//! Zahtev `B5 01 00 00 00 00 00 00` na kanal FFB5, odgovor `B5 01 01 <procenat> ...`
//! (provereno na MW-315).

use crate::ulaz::Deljeno;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};

const VID: u16 = 0x276D;
const PID: u16 = 0x1902;
const ZAHTEV: [u8; 8] = [0xB5, 0x01, 0, 0, 0, 0, 0, 0];

/// Procenat 1..100, ili None ako mis ne odgovara.
pub fn procitaj() -> Option<u8> {
    let api = hidapi::HidApi::new().ok()?;
    let info = api
        .device_list()
        .find(|d| d.vendor_id() == VID && d.product_id() == PID && d.usage_page() == 0xFFB5)?;
    let dev = api.open_path(info.path()).ok()?;
    for _ in 0..3 {
        dev.write(&ZAHTEV).ok()?;
        let kraj = Instant::now() + Duration::from_millis(800);
        while Instant::now() < kraj {
            let mut buf = [0u8; 8];
            let n = dev.read_timeout(&mut buf, 200).ok()?;
            if n >= 4 && buf[0] == 0xB5 && buf[1] == 0x01 {
                let nivo = buf[3] & 0x7F;
                if (1..=100).contains(&nivo) {
                    return Some(nivo);
                }
            }
        }
    }
    None
}

/// Pozadinska nit: cita bateriju odmah, pa na svaka 2 minuta (ili kad se zatrazi).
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
            match rx.recv_timeout(Duration::from_secs(120)) {
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                _ => {}
            }
        })
        .expect("nit za bateriju");
    tx
}
