//! The speakers and microphones of this PC, and which ones are in use.

use crate::audio::Device;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::{
    DEVICE_STATE_ACTIVE, ERole, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eCapture,
    eCommunications, eConsole, eMultimedia, eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, STGM_READ,
    StructuredStorage::PropVariantToStringAlloc,
};
use windows::core::{
    GUID, HRESULT, HSTRING, IUnknown, IUnknown_Vtbl, PCWSTR, PWSTR, Result, interface,
};

/// Such as "HD 600" or just "Microphone".
const OWN_NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
    pid: 2,
};
/// Such as "Logitech Webcam C925e".
const HARDWARE_NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xb3f8fa53_0004_438e_9003_51a46e139bfc),
    pid: 6,
};

/// Windows has no public way to change the default device. This is what its own settings use.
const POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

/// Only the last method is used, but the others have to be there to keep its place.
#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    fn get_mix_format(&self) -> HRESULT;
    fn get_device_format(&self) -> HRESULT;
    fn reset_device_format(&self) -> HRESULT;
    fn set_device_format(&self) -> HRESULT;
    fn get_processing_period(&self) -> HRESULT;
    fn set_processing_period(&self) -> HRESULT;
    fn get_share_mode(&self) -> HRESULT;
    fn set_share_mode(&self) -> HRESULT;
    fn get_property_value(&self) -> HRESULT;
    fn set_property_value(&self) -> HRESULT;
    fn set_default_endpoint(&self, id: PCWSTR, role: ERole) -> HRESULT;
}

#[derive(Clone, Debug, PartialEq)]
pub struct AudioDevice {
    pub id: String,
    pub name: String,
    pub kind: Device,
    pub in_use: bool,
}

pub fn devices() -> Result<Vec<AudioDevice>> {
    let mut found = Vec::new();
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        for (kind, flow) in [(Device::Speakers, eRender), (Device::Microphone, eCapture)] {
            // There is none in use while nothing is connected.
            let current = devices.GetDefaultAudioEndpoint(flow, eConsole);
            let current = current.and_then(|device| id(&device)).unwrap_or_default();
            let list = devices.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
            for i in 0..list.GetCount()? {
                let device = list.Item(i)?;
                let id = id(&device)?;
                found.push(AudioDevice {
                    name: name(&device)?,
                    in_use: id == current,
                    id,
                    kind,
                });
            }
        }
    }
    Ok(found)
}

/// Use this device for everything, calls included.
pub fn use_device(id: &str) -> Result<()> {
    let id = HSTRING::from(id);
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let config: IPolicyConfig = CoCreateInstance(&POLICY_CONFIG, None, CLSCTX_ALL)?;
        for role in [eConsole, eMultimedia, eCommunications] {
            config
                .set_default_endpoint(PCWSTR(id.as_ptr()), role)
                .ok()?;
        }
    }
    Ok(())
}

unsafe fn id(device: &IMMDevice) -> Result<String> {
    unsafe { take_text(device.GetId()?) }
}

unsafe fn name(device: &IMMDevice) -> Result<String> {
    unsafe {
        let properties = device.OpenPropertyStore(STGM_READ)?;
        let read = |key| take_text(PropVariantToStringAlloc(&properties.GetValue(key)?)?);
        Ok(short_name(&read(&OWN_NAME)?, &read(&HARDWARE_NAME)?))
    }
}

unsafe fn take_text(text: PWSTR) -> Result<String> {
    unsafe {
        let result = String::from_utf16_lossy(text.as_wide());
        CoTaskMemFree(Some(text.0.cast()));
        Ok(result)
    }
}

/// Many devices are only called "Microphone" or "Speakers", so those get the hardware's name.
fn short_name(own: &str, hardware: &str) -> String {
    const GENERIC: [&str; 7] = [
        "speakers",
        "speaker",
        "headphones",
        "headset",
        "headset earphone",
        "microphone",
        "headset microphone",
    ];
    if !GENERIC.contains(&own.to_lowercase().as_str()) || hardware.is_empty() {
        return own.into();
    }
    // Windows numbers devices that were plugged into another port, such as "2- USB Audio".
    match hardware.split_once("- ") {
        Some((number, name)) if number.parse::<u32>().is_ok() => name.into(),
        _ => hardware.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_tell_devices_apart() {
        assert_eq!(short_name("HD 600", "FiiO K5 Pro"), "HD 600");
        assert_eq!(
            short_name("Microphone", "Logitech Webcam C925e"),
            "Logitech Webcam C925e"
        );
        assert_eq!(short_name("Speakers", "2- USB Audio"), "USB Audio");
        assert_eq!(short_name("Speakers", ""), "Speakers");
    }
}
