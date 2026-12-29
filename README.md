<p align="center">
  <img src="assets/openks01_logo_512.png" width="112" alt="OpenKS01 Logo" />
</p>

# OpenKS01

Open-source bare-metal firmware, desktop control app, Android companion, and `.ekf` tooling for the **F.Audio KS01** USB DAC/Amp (`NXP MIMXRT1052` 600 MHz ARM Cortex-M7 + `ESS ES9038Q2M` + `ESS ES9603Q` + `SSD1306` 128x32 OLED + `P25Q21H` 256 KB SPI NOR).

## Components

- **`firmware/`** - Bare-metal C11 firmware (**v45**) for MIMXRT1052 + host unit test suite:
  - Full UAC2 PCM `44.1 kHz - 768 kHz / 32-bit` + DoP DSD64/128/256 with EMA-filtered async feedback PLL (`<= +-976 PPM`) and clean pre-buffer priming.
  - 10-band Parametric EQ (Peak, LowShelf, HighShelf, LowPass, HighPass, Bypass) with hybrid `f64` (<= 600 Hz @ >= 88.2 kHz) / native Cortex-M7 `f32` fast path, seamless parallel smoothstep crossfade on slot switch, 4-cycle C1 soft limiter, Auto-Headroom, L/R Balance, and Crossfeed.
  - `ES9038Q2M` full control: 7 digital filters, DPLL bandwidth, THD C2/C3 compensation, Anti-Standby, perceptual volume ramp, Synced OS / Independent HW volume modes, and direct `CMD_SET_HW_VOLUME` (`0x0D`).
  - `SSD1306` 128x32 OLED: 6 display modes (`Dashboard`, `Stereo VU`, `16-Band Spectrum`, `PEQ Curve`, `Oscilloscope`, `Minimal`), Now Playing marquee (`0x0C`), live on-die `MIMXRT1052 TEMPMON` temperature readout, flip 180, brightness, timeout, and boot version splash.
  - 8-gesture physical button engine (Right/Left Single/Double/Long + Both Short/Long) with standard 1-byte bitfield Consumer HID media keys.
  - CRC32-sealed 4-slot SPI NOR Flash config + built-in NXP SDP recovery bootloader + 3-strike SNVS crash guard.
- **`app/`** - Native Windows desktop app in Rust (`eframe`/`egui` + `hidapi` + Win32 WASAPI/SMTC):
  - Live 10-band interactive EQ graph + rotary knobs, Equalizer APO & Wavelet export, preset files, DAC & AVSG safety controls, OLED preview & button mapper, and built-in `.ekf` firmware flasher.
- **`android/`** - Lightweight native Kotlin Android Companion (`minSdk 26`, `targetSdk 35`):
  - Claims only Vendor Control HID Interface #2 so Poweramp, Apple Music, HiBy, and Spotify keep exclusive USB Audio ownership.
  - Background `Ks01Service` foreground controller (live rate/temp/volume notification with quick `Vol -` / `Vol +` / `Preset` / `Mute` actions) + `MediaBridgeService` Now Playing to OLED sync.
  - True 2-way sync (`GET_STATUS` + 10x `GET_PEQ_BAND`), industrial obsidian/amber UI with drag/pinch EQ graph, scrub/type parameter cells, live-state monochrome OLED previews, and 3-column button matrix.
- **`tools/`** - `ekf-tool` (Rust `.ekf` inspector/packer/unpacker) and `recover_ks01.py` (NXP SDP recovery utility).
- **`HARDWARE_MAP.md`** & **`SAFETY.md`** - Hardware pinout, register map, and recovery guarantees.

## Build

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
gradle assembleDebug --no-daemon
```

## Disclaimer
Flashing custom firmware carries hardware risk. Read [SAFETY.md](SAFETY.md) before flashing; OpenKS01 preserves NXP SDP recovery (`1FC9:0130`) via the left (`Vol-`) button on plug-in.
