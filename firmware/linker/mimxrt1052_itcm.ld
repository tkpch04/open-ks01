MEMORY
{
    ITCM  (rx)  : ORIGIN = 0x00002000, LENGTH = 120K
    DTCM  (rwx) : ORIGIN = 0x20000000, LENGTH = 128K
    OCRAM (rwx) : ORIGIN = 0x20200000, LENGTH = 256K
}

_estack = ORIGIN(DTCM) + LENGTH(DTCM);

SECTIONS
{
    .isr_vector :
    {
        . = ALIGN(4);
        KEEP(*(.isr_vector))
        . = ALIGN(4);
    } > ITCM

    /* Official USBADC_UpdateTool.exe writes 16 bytes at CORE.BIN offset 0x0800 (VA 0x00002800) */
    .ks01_key_slot 0x00002800 :
    {
        KEEP(*(.ks01_key_slot))
    } > ITCM

    .text 0x00002810 :
    {
        . = ALIGN(4);
        *(.text*)
        KEEP(*(.init))
        KEEP(*(.fini))
        *(.rodata*)
        *(.ARM.exidx*)
        . = ALIGN(4);
    } > ITCM

    /* Bootloader-active USB/SDP state in OCRAM so DTCM (0x20000000) is 100% free during SDP upload */
    _eocram_load = LOADADDR(.ocram_data);
    .ocram_data :
    {
        . = ALIGN(32);
        _socram_data = .;
        *usbd.c.obj(.data*)
        *usbd_control.c.obj(.data*)
        *dcd_ci_hs.c.obj(.data*)
        *hid_device.c.obj(.data*)
        *usb_descriptors.c.obj(.data*)
        *sdp_recovery.c.obj(.data*)
        *(.ocram_data*)
        . = ALIGN(4);
        _eocram_data = .;
    } > OCRAM AT> ITCM

    .ocram_bss (NOLOAD) :
    {
        . = ALIGN(32);
        _socram_bss = .;
        *usbd.c.obj(.bss* COMMON)
        *usbd_control.c.obj(.bss* COMMON)
        *dcd_ci_hs.c.obj(.bss* COMMON)
        *hid_device.c.obj(.bss* COMMON)
        *usb_descriptors.c.obj(.bss* COMMON)
        *sdp_recovery.c.obj(.bss* COMMON)
        *(.ocram_bss*)
        . = ALIGN(4);
        _eocram_bss = .;
    } > OCRAM

    /* Normal audio/DSP runtime + stack in 0-wait-state DTCM (identical to stock V25 & v16!) */
    _etext = LOADADDR(.data);
    .data :
    {
        . = ALIGN(4);
        _sdata = .;
        *(.data*)
        . = ALIGN(4);
        _edata = .;
    } > DTCM AT> ITCM

    .bss (NOLOAD) :
    {
        . = ALIGN(32);
        _sbss = .;
        *(.dtcm_bss*)
        *(.bss*)
        *(COMMON)
        . = ALIGN(4);
        _ebss = .;
        PROVIDE(end = .);
    } > DTCM
}
