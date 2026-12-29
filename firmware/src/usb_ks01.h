#ifndef USB_KS01_H
#define USB_KS01_H

#include "audio_clock_dma.h"
#include "flexio2_audio.h"
#include "hid_protocol.h"
#include <stdbool.h>

void usb_ks01_init(
    ks01_device_state_t *dev,
    flexio2_audio_state_t *audio,
    audio_dma_engine_t *dma,
    bool recovery_mode
);
void usb_ks01_task(void);
void usb_ks01_force_sample_rate(uint32_t new_fs);
bool usb_ks01_send_media_key(uint16_t usage);

#endif
