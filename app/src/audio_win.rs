// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
#[derive(Debug, Clone)]
pub struct AudioEndpointInfo {
    pub id: String,
    pub name: String,
    pub sample_rate_hz: u32,
    pub bits_per_sample: u16,
    pub channels: u16,
    pub volume_pct: f32,
    pub muted: bool,
    pub is_ks01: bool,
}

#[cfg(windows)]
mod imp {
    use super::AudioEndpointInfo;
    use windows::{
        Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName,
        Win32::Media::Audio::{
            eRender,
            Endpoints::{IAudioEndpointVolume, IAudioMeterInformation},
            IMMDeviceEnumerator, MMDeviceEnumerator, PKEY_AudioEngine_DeviceFormat,
            DEVICE_STATE_ACTIVE, WAVEFORMATEX,
        },
        Win32::System::Com::{
            CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_APARTMENTTHREADED, STGM_READ,
        },
    };

    fn is_ks01_name(name: &str) -> bool {
        let n = name.to_ascii_lowercase();
        n.contains("ks01")
            || n.contains("xmos")
            || n.contains("hifi dsd")
            || n.contains("faudio")
            || n.contains("usb dac")
            || n.contains("usb audio")
    }

    pub fn list_render_endpoints() -> Vec<AudioEndpointInfo> {
        let mut out = Vec::new();
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let Ok(enumerator) =
                CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
            else {
                return out;
            };
            let Ok(collection) = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) else {
                return out;
            };
            let count = collection.GetCount().unwrap_or(0);
            for i in 0..count {
                let Ok(dev) = collection.Item(i) else { continue };
                let id = dev
                    .GetId()
                    .ok()
                    .and_then(|p| p.to_string().ok())
                    .unwrap_or_default();

                let mut name = format!("Audio Output #{i}");
                let mut sample_rate_hz = 0u32;
                let mut bits_per_sample = 0u16;
                let mut channels = 0u16;

                if let Ok(store) = dev.OpenPropertyStore(STGM_READ) {
                    if let Ok(prop) = store.GetValue(&PKEY_Device_FriendlyName) {
                        let s = prop.to_string();
                        if !s.is_empty() {
                            name = s;
                        }
                    }
                    if let Ok(fmt_prop) = store.GetValue(&PKEY_AudioEngine_DeviceFormat) {
                        let blob = (*fmt_prop.as_raw()).Anonymous.Anonymous.Anonymous.blob;
                        if !blob.pBlobData.is_null()
                            && blob.cbSize as usize >= std::mem::size_of::<WAVEFORMATEX>()
                        {
                            let wfx = *(blob.pBlobData as *const WAVEFORMATEX);
                            sample_rate_hz = wfx.nSamplesPerSec;
                            bits_per_sample = wfx.wBitsPerSample;
                            channels = wfx.nChannels;
                        }
                    }
                }

                let (volume_pct, muted) = dev
                    .Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
                    .map(|vol| {
                        let v = vol.GetMasterVolumeLevelScalar().unwrap_or(0.0) * 100.0;
                        let m = vol.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                        (v, m)
                    })
                    .unwrap_or((0.0, false));

                out.push(AudioEndpointInfo {
                    id,
                    is_ks01: is_ks01_name(&name),
                    name,
                    sample_rate_hz,
                    bits_per_sample,
                    channels,
                    volume_pct,
                    muted,
                });
            }
        }
        out.sort_by_key(|e| !e.is_ks01);
        out
    }

    pub fn set_endpoint_volume(device_id: &str, pct: f32) -> Result<(), String> {
        let clamped = (pct / 100.0).clamp(0.0, 1.0);
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                    .map_err(|e| format!("CoCreateInstance failed: {e}"))?;
            let wide: Vec<u16> = device_id.encode_utf16().chain(std::iter::once(0)).collect();
            let dev = enumerator
                .GetDevice(windows::core::PCWSTR(wide.as_ptr()))
                .map_err(|e| format!("GetDevice failed: {e}"))?;
            let vol: IAudioEndpointVolume = dev
                .Activate(CLSCTX_ALL, None)
                .map_err(|e| format!("Activate IAudioEndpointVolume failed: {e}"))?;
            vol.SetMasterVolumeLevelScalar(clamped, std::ptr::null())
                .map_err(|e| format!("SetMasterVolumeLevelScalar failed: {e}"))?;
            Ok(())
        }
    }

    pub fn get_endpoint_peak_lr(device_id: &str) -> Option<(f32, f32)> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let wide: Vec<u16> = device_id.encode_utf16().chain(std::iter::once(0)).collect();
            let dev = enumerator
                .GetDevice(windows::core::PCWSTR(wide.as_ptr()))
                .ok()?;
            let meter: IAudioMeterInformation = dev.Activate(CLSCTX_ALL, None).ok()?;
            let ch_count = meter.GetMeteringChannelCount().unwrap_or(0) as usize;
            if ch_count >= 2 {
                let mut peaks = vec![0.0_f32; ch_count];
                if meter.GetChannelsPeakValues(&mut peaks).is_ok() {
                    return Some((peaks[0].clamp(0.0, 1.0), peaks[1].clamp(0.0, 1.0)));
                }
            }
            let pk = meter.GetPeakValue().ok()?.clamp(0.0, 1.0);
            Some((pk, pk))
        }
    }

    pub fn set_endpoint_mute(device_id: &str, muted: bool) -> Result<(), String> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                    .map_err(|e| format!("CoCreateInstance failed: {e}"))?;
            let wide: Vec<u16> = device_id.encode_utf16().chain(std::iter::once(0)).collect();
            let dev = enumerator
                .GetDevice(windows::core::PCWSTR(wide.as_ptr()))
                .map_err(|e| format!("GetDevice failed: {e}"))?;
            let vol: IAudioEndpointVolume = dev
                .Activate(CLSCTX_ALL, None)
                .map_err(|e| format!("Activate IAudioEndpointVolume failed: {e}"))?;
            vol.SetMute(muted, std::ptr::null())
                .map_err(|e| format!("SetMute failed: {e}"))?;
            Ok(())
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::AudioEndpointInfo;
    pub fn list_render_endpoints() -> Vec<AudioEndpointInfo> { Vec::new() }
    pub fn set_endpoint_volume(_id: &str, _pct: f32) -> Result<(), String> { Ok(()) }
    pub fn get_endpoint_peak_lr(_device_id: &str) -> Option<(f32, f32)> { None }
    pub fn set_endpoint_mute(_id: &str, _muted: bool) -> Result<(), String> { Ok(()) }
}

pub use imp::{get_endpoint_peak_lr, list_render_endpoints, set_endpoint_mute, set_endpoint_volume};
