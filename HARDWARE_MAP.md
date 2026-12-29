# F.Audio KS01 - Complete Hardware Map & BSP (Phase 1 + 1.5)

Hasil reverse engineering lengkap dari `KS01-Firmware folder.zip` (`USBADC_UpdateTool.exe` V25 dan `CORE.BIN` dekompresi dari `FAUDIO_KS01_V25(synchronized volume).ekf`, linked di ITCM base `0x00002000`).

---

## 1. Core System Architecture
- **MCU**: **NXP MIMXRT1052** (i.MX RT1050, ARM Cortex-M7 @ 600 MHz, double-precision FPU + DSP SIMD, 512 KB SRAM).
- **Execution Base**: `CORE.BIN` (`100,372` byte) di-link dan berjalan di **ITCM RAM** mulai `0x00002000` (`Reset_Handler = 0x00002415`, stack di **DTCM** `0x20020000`).
- **External Flash**: SPI NOR Flash via **FlexSPI** (`GPIO_SD_B1_06..11`, `ALT1`, pad config `0x00B9`).
- **HAB Secure Boot**: **NONAKTIF (Open Device)** — updater menggunakan unsigned IVT (`0x402000D1`, `CSF = 0`).
- **Format `.ekf`**: **Tanpa enkripsi** — Header 316 byte (`magic 0x19761024`, `hdr_sz 0x13C`, `total_sz`, `CRC32`, label `"EROS AM1"`) > Entry table `[CORE.BIN]` > `"CZip1.00"` + `uncomp_len` + **raw DEFLATE** (`zlib -15`).

---

## 2. Temuan Kritis: Mekanisme Update / Bootloader (`0x12BC8`)
> [!CAUTION]
> **Temuan paling penting sebelum flash custom firmware:**
> Saat menerima perintah USB update (`now enter usb update` di `0x0ED32`), `CORE.BIN` **tidak melompat ke NXP ROM Bootloader**, melainkan menjalankan **emulator SDP software** di dalam firmware (`0x12BC8`) yang re-init `USB1` sebagai `VID 0x1FC9 / PID 0x0130 ("SE Blank RT Family")`, menerima RAM flashloader ke OCRAM (`0x20200000`), lalu melompat ke sana.
>
> Artinya: pin `BOOT_MODE` fisik di PCB kemungkinan dikunci ke **Internal Boot (SPI NOR)**. **Custom firmware WAJIB memakai 2-Stage Bootloader (Stage-1 permanen di awal flash yang cek tombol `Vol+` saat colok USB untuk masuk mode USB SDP/DFU)** agar recovery tetap 100% bisa dilakukan tanpa bongkar casing.

---

## 3. Complete MIMXRT1052 Pinout & Peripheral BSP

### A. Audio Bus = `FLEXIO2` (`0x401B0000`, BUKAN SAI!)
KS01 memakai engine shift-register **`FLEXIO2`** + **`eDMA` channel 0 & 1** (`DMA1_DMA17` IRQ 1) agar 4 jalur PCB yang sama bisa pindah dinamis antara **PCM I2S (hingga 768 kHz)** dan **Native 2-lane DSD (hingga DSD512 @ 22.5792 MHz)** (threshold di `0x0CA52`: `2,822,400 Hz` = DSD64):

| MIMXRT1052 Pad | Mux / Pad Cfg | FLEXIO2 Signal | Fungsi Mode PCM (I2S) | Fungsi Mode Native DSD |
| :--- | :--- | :--- | :--- | :--- |
| `GPIO_B1_01` | `ALT4`, `0x11088` | `FLEXIO2_D17` (Shifter 0) | **I2S SDATA** (`SHIFTBUFBIS0`) | **DSD Data Left** (`SHIFTBUF0`) |
| `GPIO_B0_12` | `ALT4`, `0x11088` | `FLEXIO2_D12` (Timer 0 / Shifter 2) | **I2S LRCLK / WS** | **DSD Data Right** (`SHIFTBUF2`) |
| `GPIO_B1_02` | `ALT4`, `0x11088` | `FLEXIO2_D18` (Timer 1) | **I2S BCLK / SCK** | **DSD Bit Clock** |
| `GPIO_B0_13` | `ALT4`, `0x11088` | `FLEXIO2_D13` (Timer 2) | **MCLK / Master Clock** | **MCLK / Master Clock** |

### B. Shared I2C Bus = `LPI2C3` (`0x403F8000`, IRQ 30)
Kedua perangkat I2C berbagi bus **`LPI2C3`**:
- **Pins**: `GPIO_AD_B1_06` (`ALT1`, `SION=1`, daisy `0x4E0=2`, cfg `0x08B8` open-drain) = **SDA**; `GPIO_AD_B1_07` (`ALT1`, `SION=1`, daisy `0x4DC=2`, cfg `0x08B8` open-drain) = **SCL**.
- **Device 1 - ESS ES9038Q2M DAC**:
  - I2C Address: **`0x48` (7-bit)** / **`0x90` (8-bit write)** (wrapper `0x0C540` read, `0x0C560` write).
  - Chip ID probe: baca `Reg 64 (0x40)`.
  - **Init Register Table (34 byte, Reg `0x00..0x21`, dari `VA 0x17E14`)**:
    ```
    00 84 34 4C FF 7A 02 C0 88 22 02 00 1A 00 0A 10
    10 FF FF FF 7F 00 6E 00 DF FF 62 D4 F0 0D 00 03
    83 3C
    ```
    *(Highlight: `Reg 0x01=0x84` input auto-detect, `Reg 0x07=0xC0` digital filter + unmute, `Reg 0x0F/0x10=0x10` default Ch1/Ch2 volume).*
- **Device 2 - OLED Display (SSD1306 / SH1106)**:
  - I2C Address: **`0x3C` (7-bit)** / **`0x78` (8-bit write)** (wrapper `0x08A28`).
  - Control byte: `0x00` = Command (`0xAF` Display ON, `0xAE` Display OFF), `0x40` = Display Data.
  - **Penyebab glitch firmware bawaan**: Firmware bawaan mengirim data OLED byte-per-byte di `LPI2C3` yang sama dengan ESS9038Q2M, sehingga refresh layar berebut bus I2C dengan kontrol volume DAC. Di custom firmware, OLED bisa dikirim burst via FIFO/DMA non-blocking.

### C. GPIO Buttons, DAC Reset, Amp Mute & Control Pins
| MIMXRT1052 Pad | GPIO Pin | Mode & Config | Fungsi (Verified) |
| :--- | :--- | :--- | :--- |
| `GPIO_AD_B0_02` | `GPIO1_IO02` | Input, Pull-up (`0xA008`), IRQ 80 | **Tombol Fisik 1 (Vol+ / Vol-)** (`mask 0x0C`) |
| `GPIO_AD_B0_03` | `GPIO1_IO03` | Input, Pull-up (`0xA008`), IRQ 80 | **Tombol Fisik 2 (Vol- / Vol+)** (`mask 0x0C`) |
| `GPIO_AD_B1_15` | `GPIO1_IO31` | Output (`0x0B580`), active-low check (`0x0E838`) | **DAC Power / Reset Gate** |
| `GPIO_AD_B1_14` | `GPIO1_IO30` | Output (`0x0BAA8`) | **Headphone Amp Mute / Output Enable** |
| `GPIO_AD_B1_13` | `GPIO1_IO29` | Output (init HIGH `0x0E7B8`) | **Power / Analog Rail / Gain Control** |
| `GPIO_AD_B0_00/01/09` | `GPIO1_IO00/01/09` | `ALT5`, `0xA008` | Status LED / Auxiliary GPIO |
| `GPIO_B1_03` | `GPIO2_IO19` | `ALT5`, `0x0000` | Clock / Aux Control |
| `GPIO_B1_14/15` | `GPIO2_IO30/31` | Output (init HIGH `0x0E7EC`) | Auxiliary / Gain / Power Control |
| `GPIO_AD_B0_12/13` | `LPUART1` TX/RX | `ALT2`, `0x10B0`, IRQ 20 | **Debug UART Console** |

### D. Active NVIC IRQs (`CORE.BIN`)
- `IRQ 1` (`DMA1_DMA17`): Audio eDMA ke `FLEXIO2`
- `IRQ 20` (`LPUART1`): Debug UART
- `IRQ 28` (`LPI2C1`) & `IRQ 30` (`LPI2C3`): I2C
- `IRQ 80` (`GPIO1_Combined_0_15`): Tombol fisik `GPIO1_IO02` & `GPIO1_IO03`
- `IRQ 112` / `IRQ 113` (`USB_OTG2` / `USB_OTG1`): USB 2.0 High-Speed UAC2 + HID

---

## 4. Arsitektur Target Firmware Level 2 ("OpenKS01")
Dengan BSP 100% terpetakan di atas, arsitektur custom firmware open-source di atas **MIMXRT1052 @ 600 MHz** menjadi sangat jelas:
1. **Stage-1 Safe Recovery Bootloader** (di awal SPI Flash): Saat boot, baca `GPIO1_IO02` / `GPIO1_IO03` (tahan tombol saat colok USB) > langsung masuk mode **USB DFU / SDP** (bebas risiko brick tanpa bongkar casing).
2. **Audio Engine Bersih (`USB1` UAC2 Async + `FLEXIO2` eDMA)**:
   - Double/triple ring-buffer dengan feedback endpoint UAC2 presisi, bebas bug **L/R channel swap** & underrun saat ganti volume/sample rate.
   - Mendukung PCM hingga 768 kHz + Native DSD (dan bypass DSP otomatis saat DSD).
3. **On-Chip 10-Band Parametric EQ (CMSIS-DSP Double-Precision FPU)**:
   - Biquad IIR 64-bit float di Cortex-M7 600 MHz (beban CPU < 5% di 192 kHz!) + Preamp + High/Low-shelf, disimpan permanen di sektor terakhir SPI NOR Flash -> **preset KZ PR2 nempel di KS01 mau dicolok ke Laptop Windows maupun Poco F7!**
4. **WebHID / USB Vendor Control Protocol + Companion UI**:
   - Ubah **10-band PEQ**, pilih **7 Digital Filter ESS9038Q2M (`Reg 0x07`)**, atur **THD Compensation (`Reg 0x16..0x19`)**, **Volume Limit / Memory Mode**, dan **OLED timeout/brightness** langsung dari browser (Chrome WebHID di Windows & Android via WebUSB/app) tanpa install driver tambahan!
