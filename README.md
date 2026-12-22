# MS Whisper MW-315: unofficial settings app

An open-source Windows app for the **MS Whisper MW-315** wireless mouse (MS Industrial), which ships without any vendor software.

Written in Rust, with a dark UI built on [egui](https://github.com/emilk/egui).

![MW-315 app: button settings](assets/screenshot.png)

![Action ring settings](assets/action-ring.png)

> [Srpski opis je ispod.](#srpski)

## Install

Download from [Releases](https://github.com/jovanm02/ms-whisper-mw315/releases/latest):

- **`MW315-Setup-x.y.z.exe`**: installer with a Start menu shortcut and an uninstaller. Installs for the current user, no administrator rights needed.
- **`MW315.exe`**: portable version. Keep it in a folder of your own, because it saves its settings next to itself.

The files are not digitally signed, so Windows SmartScreen may warn you on first run: **More info → Run anyway**.

## Features

- **Button remapping** for right click, wheel click, back, forward and the thumb button: mouse buttons, key combos (copy, paste, media keys, Win shortcuts…), your own shortcut such as `Ctrl+Shift+T`, or opening a program.
- **Action ring**: a radial menu with 8 actions that pops up around the cursor. Hold the button, move toward an action and release, or tap the button and click an action. Slots can hold shortcuts or programs (with their real icons).
- **Open programs** from a button or the ring. The picker lists everything from the Start menu, including Store/MSIX apps, or you can pick any `.exe`.
- **Precision mode**: slower pointer while a button is held.
- **Pointer speed, acceleration, scroll lines and horizontal scroll** (Windows settings, applied system-wide).
- **Side wheel** (horizontal scroll) detection and settings.
- **Battery level** in the window and as a tray icon with the percentage (orange below 30 %, red below 15 %), when the mouse is connected over Bluetooth.
- **DPI level reference** (1000 / 1600 / 2400 / 3200 / 5000) and a ruler-based DPI measurement. The mouse does not report its DPI level, but its LED blinks *N* times for level *N*.
- Starts with Windows (optional) and keeps running in the tray.

## How it works

Nothing is written to the mouse. The app works entirely at the Windows level:

- Low-level keyboard and mouse hooks remap buttons. The thumb button sends `Win+D` from the receiver, and the app tells it apart from a real keyboard by timing.
- Raw Input reads raw sensor counts for the DPI measurement.
- The battery level comes from Windows, which reads the standard Bluetooth Battery Service while the mouse is connected over Bluetooth. Over the 2.4 GHz receiver the mouse does not report an up-to-date level, so no battery is shown then. Nothing is ever sent to the mouse or the receiver.

Receiver: USB `276D:1902` (HS6209).

## Building

Requirements: Windows 10/11 and [Rust](https://rustup.rs) (stable).

**With Visual Studio Build Tools** (MSVC):

```
cargo build --release
```

The exe is built without the embedded icon; the app itself works the same.

**Without Visual Studio** (GNU, [llvm-mingw](https://github.com/mstorsjo/llvm-mingw/releases)):

```
rustup target add x86_64-pc-windows-gnullvm
copy .cargo\config.example.toml .cargo\config.toml   # then fix the llvm-mingw paths
cargo build --release
```

The program is written to `target\...\release\mw315-rs.exe`. Its settings are kept in `mw315.json` next to the exe.

**Installer** ([Inno Setup 6](https://jrsoftware.org/isinfo.php)), written to `dist\`:

```
ISCC.exe /DExe=<full path to mw315-rs.exe> installer\mw315.iss
```

## Credits

- Font: [Figtree](https://github.com/erikdkennedy/figtree), SIL Open Font License 1.1 (`assets/fonts/OFL.txt`).
- Icons in the action ring come from the Windows icon font (Segoe Fluent Icons / Segoe MDL2 Assets) installed with Windows; they are not bundled.

This is an independent community project. It is not affiliated with or endorsed by MS Industrial. Product names belong to their owners.

## License

[MIT](LICENSE)

---

## Srpski

Neoficijalni program otvorenog koda za bežični miš **MS Whisper MW-315**, koji dolazi bez ikakvog softvera.

**Instalacija:** sa stranice [Releases](https://github.com/jovanm02/ms-whisper-mw315/releases/latest) preuzmi `MW315-Setup-x.y.z.exe` (instaler sa Start menijem) ili `MW315.exe` (bez instalacije). Fajlovi nisu digitalno potpisani, pa Windows može da prikaže upozorenje: **More info → Run anyway**.

**Šta radi:**
- Premapiranje dugmića: desni klik, klik točkićem, nazad, napred i dugme ispod palca. Dugmetu možeš dodeliti klik, prečicu sa tastature, svoju prečicu ili otvaranje programa.
- **Prsten akcija**: krug sa 8 akcija oko kursora. Drži dugme, pomeri miš ka akciji i pusti, ili kratko klikni dugme pa klikni akciju. Polja mogu biti prečice ili programi.
- Otvaranje programa (Photoshop, Claude, pregledač…) iz spiska Start menija ili izborom `.exe` fajla.
- Precizni režim: sporiji pokazivač dok držiš dugme.
- Brzina pokazivača, ubrzanje i skrol, uključujući bočni točkić.
- Baterija u prozoru i kao ikonica pored sata (narandžasta ispod 30 %, crvena ispod 15 %), kad je miš povezan preko Bluetooth-a.
- Tabela DPI nivoa i merenje DPI-ja lenjirom.

Program ništa ne šalje mišu ni prijemniku: sve radi na nivou Windows-a. Bateriju čita od Windows-a, koji je dobija od miša preko Bluetooth-a.

Kompajliranje je opisano gore, u odeljku *Building*.
