# OpenKS01 - Safety & Recovery Architecture

## Built-In Firmware Safety Guards
1. **Stage-1 Hardware Button Recovery (`safety_boot.c`)**:
   - At boot (before initializing DAC, FLEXIO2, or audio), firmware samples `GPIO1_IO02` (`GPIO_AD_B0_02`, active-low pull-up). Holding the button on power-on immediately diverts to USB Recovery Mode.
2. **Automatic Boot-Loop Protection (`SNVS LPGPR 0x400A8068`)**:
   - `Fault_Recovery_Handler` (HardFault / MemManage / BusFault / UsageFault) increments a persistent SNVS counter and resets cleanly.
   - After **3 consecutive crashes** before reaching healthy operation, the next boot automatically forces USB Recovery Mode.
3. **CRC32-Sealed Flash Config + Safe Fallback (`flash_config.c`)**:
   - Persistent user config uses magic `OKS1`, schema version, and IEEE CRC32. Corrupted flash data automatically reverts to safe defaults (25% startup volume, 80% max cap, amp muted during DAC init).
4. **Pop-Free Hardware Sequencing (`main.c`, `es9038q2m.c`, `flexio2_audio.c`)**:
   - Headphone amp (`GPIO1_IO30`) stays muted during DAC reset, I2C init, and clock transitions.
   - `FLEXIO2` disables eDMA triggers and asserts `SWRST` on rate change to eliminate half-frame FIFO shifts (fixes stock L/R channel swap).

## Pre-Flash Bring-Up Notice
- `dist\open_ks01.bin` (`36,120` B) and `dist\open_ks01.ekf` (`26,936` B) now include the complete cross-compiled **MIMXRT1052** stack: `TinyUSB 0.17.0` (`dcd_ci_hs` High-Speed UAC2 Async + OpenKS01 Vendor HID `0xFF00` + Media HID `0x000C`), **Audio PLL4 + circular eDMA Channel 1 -> FLEXIO2**, **10-band FPU PEQ**, **ES9038Q2M**, **SSD1306 OLED**, **3-strike SNVS crash recovery**, and **NXP SDP (`1FC9:0130`) USB recovery handler** (`ERROR_STATUS`, `READ/WRITE_REGISTER`, `WRITE_FILE`, `JUMP_ADDRESS` with IVT check).
- Even though all modules pass host unit tests and cross-compile cleanly, **this image has not yet been live-tested on physical KS01 silicon**. First-ever bring-up on bare-metal hardware can still hit clock/register quirks (e.g., PLL lock, FLEXIO2 divider ratios, or USB enumeration timing). Keep an official V25 `.ekf` backup and only flash once you are comfortable with hardware recovery (`BOOT_MODE` / SPI Flash CS pin access) if bring-up needs a fix.
- **Safe to use immediately today (0% risk)**:
  - `dist\open-ks01-app.exe` (Live Windows WASAPI monitor, Active Volume Safety Guard for stock KS01, 10-band KZ PR2 PEQ editor + Equalizer APO & Wavelet export, USB HID inspector).
  - `dist\ekf-tool.exe` (Inspect, unpack, and verify official `.ekf` packages).
