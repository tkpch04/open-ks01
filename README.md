<p align="center">
  <img src="assets/openks01_logo_512.png" width="112" alt="OpenKS01 Logo" />
</p>

# OpenKS01

Open-source bare-metal firmware, Windows desktop control app, Android companion, WebHID panel, and `.ekf` tooling for the F.Audio KS01 USB DAC/Amp (NXP MIMXRT1052CVL5B ARM Cortex-M7 @ 528 MHz + ESS ES9038Q2M + ESS ES9603Q + SSD1306 128x32 OLED + P25Q21H 256 KB SPI NOR).

<p align="center">
  <a href="https://t.me/+m1FEYT45oIA4Zjg1"><b>Join the OpenAudio Community on Telegram</b></a>
</p>

## Releases

Download prebuilt binaries from [GitHub Releases](https://github.com/tkpch04/open-ks01/releases):
- `open_ks01_vXX.ekf` - Bare-metal firmware (latest version, currently `v68`)
- `open-ks01-app.exe` - Native Windows desktop control app + `.ekf` firmware flasher (works from stock KS01 and OpenKS01)
- `open-ks01-companion.apk` - Signed release Android companion + USB OTG `.ekf` firmware flasher (`minSdk 26`, `targetSdk 35`, Android 8.0 - 15/16)
- `ekf-tool.exe` - CLI `.ekf` inspector, unpacker, and packer

## Quick Install (From Stock KS01)

No disassembly and no separate stock updater tool needed:
1. Download `open-ks01-app.exe` (or `open-ks01-companion.apk` on Android) and `open_ks01_vXX.ekf` from Releases.
2. Plug your F.Audio KS01 over USB-C and launch the app.
3. On Windows: open **Firmware & USB**, browse for `open_ks01_vXX.ekf`, click **Verify**, and click **Flash Firmware**. On Android: open **Buttons > App > Flash Firmware (.ekf)** and select `open_ks01_vXX.ekf`. `open-ks01-app.exe` automatically switches the KS01 (stock or OpenKS01) into bootloader mode, flashes and verifies every 4 KB sector, and reboots into OpenKS01.

### Android Install Note (Play Protect)

`open-ks01-companion.apk` is signed with a release key and minified with R8 (`debuggable=false`). Because it declares `BIND_NOTIFICATION_LISTENER_SERVICE` to mirror Now Playing metadata onto the KS01 OLED, Android 14/15 devices with Google Play Protect Enhanced Fraud Protection may still block direct sideloading from a File Manager. Install via ADB over USB instead:

```bash
adb install -r open-ks01-companion.apk
```

## Components

- `firmware/` - Bare-metal C11 firmware (`v68`, overclocked to **528 MHz** from stock 396 MHz, `VDD_SOC 1.250 V`, AHB 528 MHz, IPG 132 MHz) for `MIMXRT1052CVL5B` + host unit test suite:
  - Full UAC2 PCM 16 / 24 / 32-bit (44.1 kHz - 768 kHz) + DoP DSD64/128/256 + Native DSD (verified up to DSD256 on Android UAPP/HiBy; Tidal Exclusive Mode verified on Windows) with DMA pre-buffer priming, rounded UAC2 volume sync, and idle 768 kHz probe OLED hold.
  - **Console-class DSP Suite**:
    - **16-band Parametric EQ** (Peak, LowShelf, HighShelf, LowPass, HighPass, Bypass; Stereo / L / R / Mid / Side per band) with hybrid `f64` / native Cortex-M7 `f32` fast path, single-band parallel crossfade, Auto-Headroom, L/R Balance, Stereo Width (M/S), and ISO 226 Loudness.
    - **Spatial & Phase Toolkit**: continuous BS2B Crossfeed (`Feed 0..100%` + `Cutoff 300..1200 Hz`), sub-bass Mono-Maker (`40..250 Hz`), per-channel Polarity Invert (`0 / 180 deg`), and Micro L/R Delay (`0.0..2.0 ms`, 0.1 ms step).
    - **Dynamics Engine**: stereo-linked **Soft-Knee Compressor** (`Threshold`, `Ratio 1:1..inf:1`, `Attack`, `Release`, `Knee`, `Makeup`), **Brickwall Limiter** ceiling (`-6.0..0.0 dBFS`), asymptotic Soft Clip, and live Gain Reduction (`GR`) telemetry.
    - **Analog Color (VCM) & Dynamic EQ**: Tube (DC-blocked even 2nd-order warmth) & Tape (odd-order soft saturation) with Drive/Mix, plus a dynamic De-Esser / Sibilance Tamer (`100..16000 Hz`, Threshold, Max Cut, Q) with live Dyn GR meter.
    - **Live Stereo Correlation** (`-1.00 .. +1.00`) packed zero-overhead in `HID_CMD_GET_LIVE_METERS`.
  - ES9038Q2M full control: 7 digital filters, DPLL bandwidth, Sample-Rate Auto-Profile, THD C2/C3 compensation, Anti-Standby, perceptual `x^3` logarithmic IEM volume curve (`60 * log10(x)`), I2C retry on volume glide / rate / mode switch, Synced OS / Independent HW volume modes, and direct `CMD_SET_HW_VOLUME (0x0D)`.
  - SSD1306 128x32 OLED: 9 display modes (Dashboard, Stereo VU, 16-Band Spectrum, PEQ Curve, Oscilloscope, Minimal, Custom Animated Art up to 15 frames + Screensaver, Guitar-Pedal Signal Path, and Full-Pixel Customizable Widgets with auto-synced clock), non-blocking NOR flash writes, volume/mute-scaled meters, on-device 2-button menu, Now Playing marquee (`0x0C`), live `TEMPMON` temperature readout, flip 180, brightness, timeout, and dynamic boot splash.
  - 8-gesture physical button engine with 2-press 3-second OLED confirmation whenever toggling PEQ or cycling presets would raise output by `>= 1.5 dB`.
  - Live `DWT->CYCCNT` DSP load telemetry (`GET_EXT_STATUS[32..45]`), pre-DSP device peak meters & sliced dual-band 48-band DTCM FFT RTA (`CMD_GET_LIVE_METERS 0x11`, 10.7 Hz/bin bass + 512-pt mid/high, ~2 us slices for 0 underruns even in WASAPI Exclusive mode), CRC32-sealed 8-slot SPI NOR Flash config, built-in NXP SDP recovery bootloader, and 3-strike SNVS crash guard.
- `app/` - Native Windows desktop app in Rust (`eframe`/`egui` + `hidapi` + Win32 WASAPI/SMTC):
  - **Parametric EQ tab**: interactive 16-band EQ graph + rotary knobs (3 / 5 / 7 / 10 / 16 bands), real-time 60 FPS RTA behind the curve (`Input spectrum (before KS01 DSP)` + `Predicted` trace) that automatically switches to threaded 60 Hz device-side 48-band RTA during WASAPI Exclusive / ASIO playback, Squiglink / AutoEQ APO import & paste, APO / Wavelet export, and preset files.
  - **Signal Path tab**: studio-rack view of `Input > DSP > Output` with inline bypass switches, console detail editor, live `DSP load` / `Temp` / `Underruns` telemetry, and an optional Diagnostics toggle.
  - Loudness-jump confirmations (`>= 1.5 dB`) on PEQ Off, Preamp double-click/typed raise, slot switch, preset load, and APO import; 4 themes (including Paper Light) with automatic WCAG 4.5:1 readable text contrast; native Win32 file picker; direct `.ekf` flasher with `vX > vY` Verify readout; and zero-API-limit GitHub updater.
- `android/` - Native Kotlin Android Companion (`minSdk 26`, `targetSdk 35`):
  - Claims only Vendor Control HID Interface #2 so Poweramp, Apple Music, HiBy, and Spotify keep exclusive USB Audio ownership.
  - Background `Ks01Service` foreground controller + `MediaBridgeService` Now Playing to OLED sync (`Show Title` toggle + manual `Sync Now`).
  - True 2-way sync, 16-band EQ graph (3 / 5 / 7 / 10 / 16 bands), loudness-jump confirmations (`>= 1.5 dB`) on PEQ Off, typed Preamp raise, slot switch, and APO import, live-state monochrome OLED previews, 8-gesture button presets, and in-app APK updater.
- `web/` - Lightweight WebHID control panel (`web/index.html`).
- `tools/` - `ekf-tool` (Rust `.ekf` inspector/packer/unpacker with `--fw-ver` tagging) and `recover_ks01.py` (NXP SDP recovery utility).

## Known Limits

- **768 kHz PCM**: 16-band DSP at 768 kHz can exceed the MCU budget and crackle (both apps display a warning; reduce active bands or use DSP bypass at 768 kHz).
- **Slot switching at 384 kHz**: full-chain 2x crossfade during preset switches with many active bands at 384 kHz can briefly crackle.
- **RTA spectrum source**: the desktop spectrum analyzer uses Windows WASAPI loopback and shows the input spectrum before KS01 DSP. In WASAPI Exclusive / ASIO mode, it switches to the device-side 48-band RTA.

## Repository Layout

```text
open-ks01/
├── firmware/               # MIMXRT1052 C11 bare-metal firmware + host tests
│   ├── src/                # Modular drivers (audio_clock_dma, es9038q2m, peq_dsp, oled_ssd1306, usb_ks01, ...)
│   ├── tests/              # Host unit tests (PEQ, single-band fade, DMA, Flash CRC32, HID protocol)
│   └── third_party/        # TinyUSB submodule
├── app/                    # Windows Rust desktop app (egui)
│   └── src/                # app, audio_win, ekf, flasher, hid, media_win, peq, rta, theme, updater, ui/{controls, eq_tab, eq_graph, signal_path_tab, signal_path_visuals, signal_path_editor, hardware_tab, oled_tab, firmware_tab, knobs, modals}
├── android/                # Native Kotlin Android companion
│   └── app/src/main/java/org/openks01/companion/
│                           # MainActivity, EqTab, DacOledTab, ButtonsTab, EqCurveView, OledPreviewTile, UiKit, Updater, Ks01Service, Ks01UsbHid, MediaBridgeService
├── web/                    # WebHID control panel (index.html)
├── tools/
│   ├── ekf-tool/           # Rust .ekf CLI
│   └── recover_ks01.py     # NXP SDP recovery script
├── assets/                 # Project icon & branding
├── THIRD_PARTY_NOTICES.md  # Third-party library licenses
└── LICENSE                 # GNU GPL v3.0 (GPL-3.0-or-later)
```

## Build from Source

### Firmware (ARM GCC + CMake/Ninja)
```bash
git submodule update --init
cd firmware
cmake -S . -B build-arm -G Ninja -DCMAKE_TOOLCHAIN_FILE=cmake/arm-none-eabi.cmake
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

## Safety & Recovery

- **Hardware Watchdog (`WDOG1`)**: 4.0 s timeout in normal mode (disabled in recovery/flashing), with a 0.5 s pre-timeout interrupt that mutes the amp and resets the DAC to avoid pops. Kicked only while both the main loop and audio DMA ISR are active.
- **Thermal Protection**: Junction-temperature guard (`TEMPMON`, 3 s debounce): warns at 78 C (clears <= 73 C) and smoothly ramps ES9038Q2M + amp to mute at 85 C (clears <= 78 C). Invalid sensor readings warn without false-muting.
- **Button Recovery**: Hold the physical button **closest to the USB-C port** while plugging in USB-C to enter NXP SDP bootloader (`1FC9:0130`). (On the KS01 casing, the button near the 3.5 mm jack is `-` and the button near USB-C is `+`; recovery is wired to the USB-C-side button.)
- **3-Strike Crash Guard**: 3 consecutive faults or watchdog resets within 10 s of boot automatically drop into USB SDP recovery via `SRC_GPR4`.
- **Emergency Hardware Recovery**: Short SPI NOR Pin 4 (`GND`) to Pin 2 (`DO`) while plugging in USB-C and boot a firmware image via `python tools/recover_ks01.py <firmware.ekf>`.

Flashing custom firmware carries hardware risk; use at your own discretion.

## License

Licensed under the [GNU General Public License v3.0 or later (GPL-3.0-or-later)](LICENSE).

Any redistributed derivative works (modified firmware or companion apps) must be distributed under `GPL-3.0-or-later`, with source code available and copyright notices preserved. The `OpenKS01` name and logo are not licensed for commercial redistribution or impersonation. Third-party notices are listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
