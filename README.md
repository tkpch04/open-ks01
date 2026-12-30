<p align="center">
  <img src="assets/openks01_logo_512.png" width="112" alt="OpenKS01 Logo" />
</p>

# OpenKS01

Open-source bare-metal firmware, Windows desktop control app, Android companion, and `.ekf` tooling for the **F.Audio KS01** USB DAC/Amp (`NXP MIMXRT1052` 600 MHz ARM Cortex-M7 + `ESS ES9038Q2M` + `ESS ES9603Q` + `SSD1306` 128x32 OLED + `P25Q21H` 256 KB SPI NOR).

## Releases

Download prebuilt binaries from [GitHub Releases](https://github.com/tkpch04/open-ks01/releases):

- `open_ks01.ekf` - Bare-metal firmware (**v46**)
- `open-ks01-app.exe` - Native Windows desktop control app + `.ekf` firmware flasher (works from stock KS01 and OpenKS01)
- `open-ks01-companion.apk` - Signed release Android companion (`minSdk 26`, `targetSdk 35`)
- `ekf-tool.exe` - CLI `.ekf` inspector, unpacker, and packer

### Quick Install (From Stock KS01)

No disassembly and no separate stock updater tool needed:

1. Download `open-ks01-app.exe` and `open_ks01.ekf` from Releases.
2. Plug your F.Audio KS01 into Windows over USB-C and launch `open-ks01-app.exe`.
3. Open the **Firmware & USB** tab, browse for `open_ks01.ekf`, and click **Flash Firmware**.
   `open-ks01-app.exe` automatically switches the KS01 (stock or OpenKS01) into bootloader mode, flashes and verifies every 4 KB sector, and reboots into OpenKS01.

### Android Install Note (Play Protect)

`open-ks01-companion.apk` is signed with a release key and minified with R8 (`debuggable=false`). Because it declares `BIND_NOTIFICATION_LISTENER_SERVICE` to mirror Now Playing metadata onto the KS01 OLED, Android 14/15 devices with Google Play Protect Enhanced Fraud Protection may still block direct sideloading from a File Manager. Install via ADB over USB instead:

```powershell
adb install -r open-ks01-companion.apk
```

## Components

- **`firmware/`** - Bare-metal C11 firmware (**v46**) for MIMXRT1052 + host unit test suite:
  - Full UAC2 PCM `44.1 kHz - 768 kHz / 32-bit` + DoP DSD64/128/256 with EMA-filtered async feedback PLL (`<= +-976 PPM`) and DMA pre-buffer priming.
  - 10-band Parametric EQ (Peak, LowShelf, HighShelf, LowPass, HighPass, Bypass) with hybrid `f64` (`<= 600 Hz @ >= 88.2 kHz`) / native Cortex-M7 `f32` fast path, smoothstep crossfade on slot switch, 4-cycle C1 soft limiter, Auto-Headroom, L/R Balance, and Crossfeed.
  - `ES9038Q2M` full control: 7 digital filters, DPLL bandwidth, THD C2/C3 compensation, Anti-Standby, perceptual volume ramp, Synced OS / Independent HW volume modes, and direct `CMD_SET_HW_VOLUME` (`0x0D`).
  - `SSD1306` 128x32 OLED: 6 display modes (`Dashboard`, `Stereo VU`, `16-Band Spectrum`, `PEQ Curve`, `Oscilloscope`, `Minimal`), Now Playing marquee (`0x0C`), live on-die `MIMXRT1052 TEMPMON` temperature readout, flip 180, brightness, timeout, and boot version splash.
  - 8-gesture physical button engine (Right/Left Single/Double/Long + Both Short/Long) with standard 1-byte bitfield Consumer HID media keys.
  - CRC32-sealed 4-slot SPI NOR Flash config + built-in NXP SDP recovery bootloader + 3-strike SNVS crash guard.
- **`app/`** - Native Windows desktop app in Rust (`eframe`/`egui` + `hidapi` + Win32 WASAPI/SMTC):
  - Live interactive PEQ graph + rotary knobs with configurable 3 / 5 / 7 / 10 active bands, Squiglink / AutoEQ Equalizer APO import & paste, APO / Wavelet export, preset files, DAC & AVSG safety controls, live-state OLED preview & button mapper, direct `.ekf` firmware flasher (stock KS01 and OpenKS01), first-launch quick guide, and zero-API-limit GitHub auto-updater (app self-update + firmware download/flash).
- **`android/`** - Lightweight native Kotlin Android Companion (`minSdk 26`, `targetSdk 35`):
  - Claims only Vendor Control HID Interface #2 so Poweramp, Apple Music, HiBy, and Spotify keep exclusive USB Audio ownership.
  - Background `Ks01Service` foreground controller (live rate/temp/volume notification with quick `Vol -` / `Vol +` / `Preset` / `Mute` actions) + `MediaBridgeService` Now Playing to OLED sync (`Show Title` toggle + manual `Sync Now`).
  - True 2-way sync (`GET_STATUS` + 10x `GET_PEQ_BAND`), industrial obsidian/amber UI with drag/pinch EQ graph, configurable 3 / 5 / 7 / 10 active bands, Squiglink / AutoEQ paste import, scrub/type parameter cells, live-state monochrome OLED previews, 3-column button matrix, first-launch quick guide, and zero-API-limit in-app APK updater.
- **`tools/`** - `ekf-tool` (Rust `.ekf` inspector/packer/unpacker) and `recover_ks01.py` (NXP SDP recovery utility).

## Repository Layout

```text
open-ks01/
├── firmware/           # MIMXRT1052 C11 bare-metal firmware + host tests
│   ├── src/            # Modular drivers (audio_clock_dma, es9038q2m, peq_dsp, oled_ssd1306, usb_ks01, ...)
│   ├── tests/          # Host unit tests (PEQ, DMA ring/priming, Flash CRC32, HID protocol)
│   └── third_party/    # TinyUSB submodule
├── app/                # Windows Rust desktop app (egui)
│   └── src/            # app, audio_win, ekf, flasher, hid, media_win, peq, theme, updater, ui/{eq_tab, eq_graph, hardware_tab, oled_tab, firmware_tab, knobs, modals}
├── android/            # Native Kotlin Android companion
│   └── app/src/main/java/org/openks01/companion/
│                       # MainActivity, EqTab, DacOledTab, ButtonsTab, EqCurveView, OledPreviewTile, UiKit, Updater, Ks01Service, Ks01UsbHid, MediaBridgeService
├── tools/
│   ├── ekf-tool/       # Rust .ekf CLI
│   └── recover_ks01.py # NXP SDP recovery script
├── assets/             # Project icon & branding
└── LICENSE             # MIT License
```

## Build from Source

### Firmware (ARM GCC + CMake/Ninja)
```powershell
cd firmware
cmake --build build-arm
```

### Windows Desktop App (Rust)
```powershell
cd app
cargo build --release
```

### Android Companion (JDK 17 + Android SDK 35 + Gradle 8.10)
```powershell
cd android
gradle assembleRelease --no-daemon
```
Configure a local PKCS12 keystore via `android/signing.properties` (gitignored) or `OPENKS01_KEYSTORE`/`OPENKS01_KS_PASS`/`OPENKS01_KEY_PASS` env vars for release signing, or run `gradle assembleDebug --no-daemon` for local debug builds.

## Safety, Recovery & License
- **Button Recovery**: Hold the left (`Vol-`) button while plugging in USB-C to enter NXP SDP bootloader (`1FC9:0130`).
- **3-Strike Crash Guard**: 3 consecutive faults before healthy boot automatically drop into USB SDP recovery via `SNVS LPGPR`.
- **Emergency Hardware Recovery**: Short SPI NOR Pin 4 (`GND`) to Pin 2 (`DO`) while plugging in USB-C and boot a firmware image via `python tools/recover_ks01.py <firmware.ekf>`.

Flashing custom firmware carries hardware risk; use at your own discretion. Licensed under the [MIT License](LICENSE).
