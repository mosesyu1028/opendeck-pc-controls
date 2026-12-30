//! Volume of the default speakers and microphone, and of single apps.

use crate::process;
use serde::{Deserialize, Serialize};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    AudioSessionStateExpired, DEVICE_STATE_ACTIVE, IAudioSessionControl2, IAudioSessionManager2,
    IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator, eCapture, eConsole, eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::core::{Interface, Result};

const STEP: i32 = 2;

#[derive(Clone, Debug, PartialEq)]
pub struct AppVolume {
    pub app: String,
    pub path: String,
    pub volume: i32,
    pub muted: bool,
}

struct Session {
    app: String,
    path: String,
    control: ISimpleAudioVolume,
}

impl Session {
    fn read(&self) -> Result<AppVolume> {
        unsafe {
            Ok(AppVolume {
                app: self.app.clone(),
                path: self.path.clone(),
                volume: (self.control.GetMasterVolume()? * 100.0).round() as i32,
                muted: self.control.GetMute()?.as_bool(),
            })
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Device {
    Speakers,
    Microphone,
}

fn device(device: Device) -> Result<IAudioEndpointVolume> {
    let flow = match device {
        Device::Speakers => eRender,
        Device::Microphone => eCapture,
    };
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        devices
            .GetDefaultAudioEndpoint(flow, eConsole)?
            .Activate(CLSCTX_ALL, None)
    }
}

/// Volume, and whether it is muted.
pub fn device_volume(which: Device) -> Result<(i32, bool)> {
    let device = device(which)?;
    unsafe {
        let volume = (device.GetMasterVolumeLevelScalar()? * 100.0).round() as i32;
        Ok((volume, device.GetMute()?.as_bool()))
    }
}

pub fn change_device_volume(which: Device, ticks: i32) -> Result<()> {
    let device = device(which)?;
    unsafe {
        let volume = (device.GetMasterVolumeLevelScalar()? * 100.0).round() as i32;
        let volume = (volume + ticks * STEP).clamp(0, 100) as f32 / 100.0;
        device.SetMasterVolumeLevelScalar(volume, std::ptr::null())
    }
}

pub fn toggle_device_mute(which: Device) -> Result<()> {
    let device = device(which)?;
    unsafe {
        let muted = device.GetMute()?.as_bool();
        device.SetMute(!muted, std::ptr::null())
    }
}

/// An app can have several sessions, and they can be on different outputs.
fn sessions() -> Result<Vec<Session>> {
    let mut sessions = Vec::new();
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let outputs = devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        for i in 0..outputs.GetCount()? {
            // An output can be unplugged at any time, so skip those that fail.
            let Ok(manager) = outputs
                .Item(i)
                .and_then(|output| output.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None))
            else {
                continue;
            };
            let list = manager.GetSessionEnumerator()?;
            for j in 0..list.GetCount()? {
                let control: IAudioSessionControl2 = list.GetSession(j)?.cast()?;
                if control.GetState()? == AudioSessionStateExpired {
                    continue;
                }
                let Some(path) = control.GetProcessId().ok().and_then(process::path) else {
                    continue;
                };
                sessions.push(Session {
                    app: process::app_id(&path),
                    path,
                    control: control.cast()?,
                });
            }
        }
    }
    Ok(sessions)
}

/// Every app with a volume, once each.
pub fn apps() -> Result<Vec<AppVolume>> {
    let mut apps: Vec<AppVolume> = Vec::new();
    for session in sessions()? {
        let volume = session.read()?;
        if !apps.iter().any(|known| known.app == volume.app) {
            apps.push(volume);
        }
    }
    Ok(apps)
}

pub fn change_volume(app: &str, ticks: i32) -> Result<()> {
    let sessions = matching(app)?;
    if let Some(first) = sessions.first() {
        let volume = (first.read()?.volume + ticks * STEP).clamp(0, 100);
        for session in &sessions {
            unsafe {
                session
                    .control
                    .SetMasterVolume(volume as f32 / 100.0, std::ptr::null())?
            };
        }
    }
    Ok(())
}

pub fn toggle_mute(app: &str) -> Result<()> {
    let sessions = matching(app)?;
    if let Some(first) = sessions.first() {
        let muted = !first.read()?.muted;
        for session in &sessions {
            unsafe { session.control.SetMute(muted, std::ptr::null())? };
        }
    }
    Ok(())
}

fn matching(app: &str) -> Result<Vec<Session>> {
    let mut sessions = sessions()?;
    sessions.retain(|session| session.app == app);
    Ok(sessions)
}
