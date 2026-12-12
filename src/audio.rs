//! Endpoint IDs are opaque. A toggle never falls back to another device,
//! even when the Windows communications default changes during a game.
use serde::Serialize;
use serde_json::{json, Value};

pub enum Action<'a> {
    Mic,
    Output,
    Volume(f32),
    Select(&'a str),
}

#[derive(Serialize)]
struct Input {
    id: String,
    name: String,
}

const MISSING: &str = "Microfone ausente. Escolha uma entrada disponível.";
const UNAVAILABLE: &str = "Áudio do Windows indisponível.";

fn selected<'a>(inputs: &'a [Input], id: &str) -> Result<&'a Input, String> {
    inputs
        .iter()
        .find(|input| !id.is_empty() && input.id == id)
        .ok_or_else(|| MISSING.into())
}

pub fn snapshot() -> Value {
    #[cfg(windows)]
    if let Ok(state) = platform::snapshot() {
        return state;
    }
    json!({
        "volume":null, "muted":null, "outputName":"",
        "micMuted":null, "micName":UNAVAILABLE, "micId":"", "inputs":[]
    })
}

#[cfg(windows)]
pub use platform::run;

#[cfg(not(windows))]
pub fn run(_: Action<'_>) -> Result<(), String> {
    Err(UNAVAILABLE.into())
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::fs;
    use std::ptr::null;
    use windows::core::{Result as WinResult, PCWSTR};
    use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{
        eCapture, eCommunications, eMultimedia, eRender, IMMDevice, IMMDeviceEnumerator,
        MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize,
        StructuredStorage::PropVariantToBSTR, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ,
    };

    // The blocking pool may reuse threads. Balance each successful COM init
    // on the same thread after dropping all COM interfaces.
    struct Apartment;

    impl Apartment {
        fn enter() -> WinResult<Self> {
            unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
            Ok(Self)
        }
    }

    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { CoUninitialize() }
        }
    }

    fn devices() -> WinResult<IMMDeviceEnumerator> {
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
    }

    fn device_id(device: &IMMDevice) -> Option<String> {
        unsafe {
            let raw = device.GetId().ok()?;
            let id = raw.to_string().ok();
            CoTaskMemFree(Some(raw.0.cast()));
            id.filter(|id| !id.is_empty())
        }
    }

    fn name(device: &IMMDevice) -> WinResult<String> {
        unsafe {
            let store = device.OpenPropertyStore(STGM_READ)?;
            let value = store.GetValue(&PKEY_Device_FriendlyName)?;
            Ok(PropVariantToBSTR(&value)?.to_string())
        }
    }

    fn inputs(devices: &IMMDeviceEnumerator) -> WinResult<Vec<Input>> {
        let collection = unsafe { devices.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)? };
        let mut list = Vec::new();
        let count = unsafe { collection.GetCount()? };
        for i in 0..count {
            let Ok(device) = (unsafe { collection.Item(i) }) else {
                continue;
            };
            if let Some(id) = device_id(&device) {
                let name = name(&device).unwrap_or_else(|_| format!("Entrada {}", i + 1));
                list.push(Input { id, name });
            }
        }
        Ok(list)
    }

    fn volume(device: &IMMDevice) -> WinResult<IAudioEndpointVolume> {
        unsafe { device.Activate(CLSCTX_ALL, None) }
    }

    fn microphone(devices: &IMMDeviceEnumerator, input: &Input) -> WinResult<IAudioEndpointVolume> {
        let wide: Vec<_> = input.id.encode_utf16().chain(Some(0)).collect();
        let device = unsafe { devices.GetDevice(PCWSTR(wide.as_ptr()))? };
        volume(&device)
    }

    fn output(devices: &IMMDeviceEnumerator) -> WinResult<IMMDevice> {
        unsafe { devices.GetDefaultAudioEndpoint(eRender, eMultimedia) }
    }

    fn preference() -> std::io::Result<String> {
        let raw = fs::read(crate::data_dir().join("input.json"))?;
        serde_json::from_slice(&raw)
            .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidData, err))
    }

    fn pin(id: &str) -> Result<(), String> {
        let path = crate::data_dir().join("input.json");
        let temp = path.with_extension("tmp");
        let data = serde_json::to_vec(id).map_err(|_| MISSING)?;
        fs::write(&temp, data)
            .and_then(|_| fs::rename(&temp, path))
            .map_err(|_| "Não foi possível guardar a entrada escolhida no PC.".into())
    }

    fn initial_id(devices: &IMMDeviceEnumerator, list: &[Input]) -> Option<String> {
        match preference() {
            Ok(id) => return Some(id),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return None,
        }
        // Only bootstrap a missing preference during a state read. A stale
        // or corrupt preference cannot trigger a replacement automatically.
        let default = unsafe { devices.GetDefaultAudioEndpoint(eCapture, eCommunications) }.ok()?;
        let id = device_id(&default)?;
        selected(list, &id).ok()?;
        pin(&id).ok()?;
        Some(id)
    }

    pub(super) fn snapshot() -> WinResult<Value> {
        let _apartment = Apartment::enter()?;
        let devices = devices()?;
        let list = inputs(&devices).unwrap_or_default();
        let id = initial_id(&devices, &list).unwrap_or_default();
        let input = selected(&list, &id).ok();
        let mic = input.and_then(|i| microphone(&devices, i).ok());
        let sink = output(&devices).ok();
        let speaker = sink.as_ref().and_then(|dev| volume(dev).ok());
        let muted = |v: &IAudioEndpointVolume| unsafe { v.GetMute().ok().map(|b| b.as_bool()) };
        let percent = speaker
            .as_ref()
            .and_then(|v| unsafe { v.GetMasterVolumeLevelScalar().ok() })
            .map(|level| (level * 100.0).round() as u8);
        Ok(json!({
            "volume":percent,
            "muted":speaker.as_ref().and_then(muted),
            "outputName":sink.as_ref().and_then(|dev| name(dev).ok()).unwrap_or_default(),
            "micName":input.map(|i| i.name.as_str()).unwrap_or("Selecione um microfone"),
            "micMuted":mic.as_ref().and_then(muted),
            "micId":id, "inputs":list
        }))
    }

    fn toggle(endpoint: &IAudioEndpointVolume) -> WinResult<bool> {
        unsafe {
            let desired = !endpoint.GetMute()?.as_bool();
            endpoint.SetMute(desired, null())?;
            Ok(endpoint.GetMute()?.as_bool() == desired)
        }
    }

    pub fn run(action: Action<'_>) -> Result<(), String> {
        let _apartment = Apartment::enter().map_err(|_| UNAVAILABLE)?;
        let devices = devices().map_err(|_| UNAVAILABLE)?;
        let confirmed = match action {
            Action::Select(id) => {
                let list = inputs(&devices).map_err(|_| MISSING)?;
                let input = selected(&list, id)?;
                let endpoint = microphone(&devices, input).map_err(|_| MISSING)?;
                let _ = unsafe { endpoint.GetMute() }.map_err(|_| UNAVAILABLE)?;
                return pin(&input.id);
            }
            Action::Mic => {
                let id = preference().map_err(|_| MISSING)?;
                let list = inputs(&devices).map_err(|_| MISSING)?;
                let endpoint = microphone(&devices, selected(&list, &id)?).map_err(|_| MISSING)?;
                toggle(&endpoint)
            }
            Action::Output => {
                let endpoint = output(&devices)
                    .and_then(|dev| volume(&dev))
                    .map_err(|_| UNAVAILABLE)?;
                toggle(&endpoint)
            }
            Action::Volume(amount) => {
                if !(0.0..=1.0).contains(&amount) {
                    return Err("Volume inválido.".into());
                }
                let endpoint = output(&devices)
                    .and_then(|dev| volume(&dev))
                    .map_err(|_| UNAVAILABLE)?;
                unsafe {
                    endpoint
                        .SetMasterVolumeLevelScalar(amount, null())
                        .and_then(|_| endpoint.GetMasterVolumeLevelScalar())
                        .map(|actual| actual.is_finite())
                }
            }
        }
        .map_err(|_| UNAVAILABLE)?;
        if confirmed {
            Ok(())
        } else {
            Err("O Windows não confirmou a alteração.".into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removing_a_never_redirects_to_b_even_if_names_match() {
        let devices = [Input {
            id: "B".into(),
            name: "Headset".into(),
        }];
        let mut operations = vec![];
        let result = selected(&devices, "A").map(|input| operations.push(input.id.clone()));
        assert_eq!(result.unwrap_err(), MISSING);
        assert!(operations.is_empty());
        assert_eq!(selected(&devices, "B").unwrap().id, "B");
    }

    #[test]
    fn no_default_on_absent_or_corrupt_preference_during_toggle() {
        assert!(selected(&[], "").is_err());
        assert!(selected(&[], "A").is_err());
    }
}
