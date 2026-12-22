use anyhow::{Result, ensure};
use serde_json::{Value as V, json};
use std::ptr::null;
use windows::{
    Win32::{
        Foundation::CloseHandle,
        Media::Audio::{Endpoints::*, *},
        Storage::Packaging::Appx::GetApplicationUserModelId,
        System::{Com::*, Threading::*},
    },
    core::{HSTRING, Interface, PWSTR},
};
pub fn strval(v: &V) -> &str {
    v.as_str().unwrap_or_default()
}
fn string(p: PWSTR) -> String {
    unsafe {
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0.cast()));
        s
    }
}
// Audio sessions can belong to processes whose full image path is unavailable.
fn process_names() -> std::collections::HashMap<u32, String> {
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    let mut names = std::collections::HashMap::new();
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return names;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = Process32FirstW(snapshot, &mut entry).is_ok();
        while found {
            let end = entry
                .szExeFile
                .iter()
                .position(|v| *v == 0)
                .unwrap_or(entry.szExeFile.len());
            names.insert(
                entry.th32ProcessID,
                String::from_utf16_lossy(&entry.szExeFile[..end]),
            );
            found = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
    }
    names
}
fn identity(pid: u32) -> (String, String) {
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return Default::default();
        };
        let mut buf = [0u16; 2048];
        let mut len = buf.len() as u32;
        let path = if QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_FORMAT(0),
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok()
        {
            String::from_utf16_lossy(&buf[..len as usize])
        } else {
            String::new()
        };
        len = buf.len() as u32;
        let id =
            if GetApplicationUserModelId(handle, &mut len, Some(PWSTR(buf.as_mut_ptr()))).is_ok() {
                String::from_utf16_lossy(&buf[..len.saturating_sub(1) as usize])
            } else {
                String::new()
            };
        let _ = CloseHandle(handle);
        (path, id)
    }
}
struct Session {
    path: String,
    id: String,
    key: String,
    volume: ISimpleAudioVolume,
    meter: Option<IAudioMeterInformation>,
}
// Older profiles contain process names, and Discord embeds its version in its path.
fn executable_matches(path: &str, saved: &str) -> bool {
    fn name(path: &str) -> &str {
        let file = path.rsplit(['\\', '/']).next().unwrap_or_default();
        file.get(file.len().saturating_sub(4)..)
            .filter(|ext| ext.eq_ignore_ascii_case(".exe"))
            .map_or(file, |_| &file[..file.len() - 4])
    }
    !name(path).is_empty() && name(path).eq_ignore_ascii_case(name(saved))
}

#[test]
fn legacy_process_names() {
    assert!(executable_matches(
        r"C:\Apps\VirtualDesktop.Streamer.exe",
        "VirtualDesktop.Streamer"
    ));
    assert!(executable_matches(
        r"C:\Discord\app-2\Discord.exe",
        r"C:\Discord\app-1\discord.exe"
    ));
    assert!(!executable_matches("DiscordHelper.exe", "Discord.exe"));
    assert!(!executable_matches("", ""));
}
impl Session {
    fn matches(&self, a: &V) -> bool {
        let v = strval(&a["value"]);
        if v.is_empty() {
            return false;
        }
        match strval(&a["kind"]) {
            "sessionIdPrefix" => self.key.to_lowercase().starts_with(&v.to_lowercase()),
            "aumid" => self.id.eq_ignore_ascii_case(v),
            _ => executable_matches(&self.path, v),
        }
    }
}
#[derive(Clone)]
pub enum Level {
    Device(IAudioEndpointVolume, Option<IAudioMeterInformation>),
    App(ISimpleAudioVolume, Option<IAudioMeterInformation>),
}
impl Level {
    pub fn volume(&self) -> Result<f32> {
        unsafe {
            Ok(match self {
                Self::Device(d, _) => d.GetMasterVolumeLevelScalar()?,
                Self::App(a, _) => a.GetMasterVolume()?,
            })
        }
    }
    pub fn set(&self, v: f32) -> Result<()> {
        unsafe {
            match self {
                Self::Device(d, _) => d.SetMasterVolumeLevelScalar(v, null())?,
                Self::App(a, _) => a.SetMasterVolume(v, null())?,
            }
        }
        Ok(())
    }
    pub fn muted(&self) -> Result<bool> {
        unsafe {
            Ok(match self {
                Self::Device(d, _) => d.GetMute()?,
                Self::App(a, _) => a.GetMute()?,
            }
            .as_bool())
        }
    }
    pub fn mute(&self, m: bool) -> Result<()> {
        unsafe {
            match self {
                Self::Device(d, _) => d.SetMute(m, null())?,
                Self::App(a, _) => a.SetMute(m, null())?,
            }
        }
        Ok(())
    }
    pub fn peak(&self) -> f32 {
        let (Self::Device(_, meter) | Self::App(_, meter)) = self;
        meter
            .as_ref()
            .and_then(|m| unsafe { m.GetPeakValue().ok() })
            .unwrap_or_default()
    }
}
#[derive(Default)]
pub struct Audio {
    devices: Vec<(String, Level)>,
    sessions: Vec<Session>,
    pub current: String,
}
#[cfg(test)]
#[test]
#[ignore = "Requires a Windows playback device"]
fn isolated_audio_roundtrip() -> Result<()> {
    use crate::{device::Frame, engine::Engine};
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = e.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
        // A fresh session GUID isolates writes from all user sessions and master volume.
        let id = CoCreateGuid()?;
        let volume = manager.GetSimpleAudioVolume(Some(&id), 0)?;
        let level = Level::App(volume, None);
        let mut engine = Engine::default();
        engine.levels[0].push(level.clone());
        let c = crate::config::defaults();
        let p = &c["profiles"][0];
        level.set(0.2)?;
        engine.sample(p, false);
        let mut f = Frame {
            faders: [204, 0, 0, 0],
            ..Frame::default()
        };
        engine.input(f, p);
        assert_eq!(engine.pickup[0].direction, -1);
        assert_eq!(engine.colours(p, &c["settings"], [false; 2])[0], 0xff861f);
        f.faders[0] = 100;
        engine.input(f, p);
        assert!((level.volume()? - 0.2).abs() < 0.001);
        let mut times = Vec::new();
        for n in 0..1000 {
            f.faders[0] = (n % 256) as u8;
            let start = std::time::Instant::now();
            engine.input(f, p);
            let actual = level.volume()?;
            times.push(start.elapsed());
            assert!((actual - f32::from(f.faders[0]) / 255.).abs() < 0.001);
        }
        times.sort();
        println!(
            "Core Audio, 1000 frames, p50 {:?}, p95 {:?}, p99 {:?}",
            times[499], times[949], times[989]
        );
        level.mute(true)?;
        assert!(level.muted()?);
        level.mute(false)?;
    }
    Ok(())
}
impl Audio {
    pub fn enumerate(settings: &V, p: &V) -> Result<Self> {
        unsafe {
            let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = if p["followDefaultPlayback"] == false && p["playbackDeviceId"].is_string()
            {
                e.GetDevice(&HSTRING::from(strval(&p["playbackDeviceId"])))?
            } else if settings["followDefaultPlayback"] == false
                && settings["selectedPlaybackDeviceId"].is_string()
            {
                e.GetDevice(&HSTRING::from(strval(
                    &settings["selectedPlaybackDeviceId"],
                )))?
            } else {
                e.GetDefaultAudioEndpoint(eRender, eMultimedia)?
            };
            let mut audio = Self {
                current: string(device.GetId()?),
                ..Default::default()
            };
            let all = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
            for i in 0..all.GetCount()? {
                let Ok(d) = all.Item(i) else { continue };
                if let Ok(v) = d.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                    audio.devices.push((
                        string(d.GetId()?),
                        Level::Device(v, d.Activate(CLSCTX_ALL, None).ok()),
                    ))
                }
            }
            let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
            let sessions = manager.GetSessionEnumerator()?;
            let mut names = None;
            for i in 0..sessions.GetCount()? {
                let Ok(s) = sessions
                    .GetSession(i)
                    .and_then(|s| s.cast::<IAudioSessionControl2>())
                else {
                    continue;
                };
                if s.GetState().ok() == Some(AudioSessionStateExpired) {
                    continue;
                }
                let Ok(volume) = s.cast() else { continue };
                let pid = s.GetProcessId().unwrap_or_default();
                let (mut path, id) = identity(pid);
                if pid != 0 && path.is_empty() {
                    path = names
                        .get_or_insert_with(process_names)
                        .get(&pid)
                        .cloned()
                        .unwrap_or_default();
                }
                let key = s.GetSessionIdentifier().map(string).unwrap_or_default();
                audio.sessions.push(Session {
                    path,
                    id,
                    key,
                    volume,
                    meter: s.cast().ok(),
                })
            }
            Ok(audio)
        }
    }
    pub fn list(&self) -> V {
        json!({"apps":self.sessions.iter().filter(|s|!s.path.is_empty()).map(|s|&s.path).collect::<std::collections::BTreeSet<_>>(),"devices":self.devices.iter().map(|d|&d.0).collect::<Vec<_>>()})
    }
    pub fn resolve(&self, t: &V) -> Vec<Level> {
        match strval(&t["kind"]) {
            "masterVolume" | "endpointVolume" => {
                let id = if t["kind"] == "masterVolume" {
                    &self.current
                } else {
                    strval(&t["deviceId"])
                };
                self.devices
                    .iter()
                    .filter(|d| d.0 == id)
                    .map(|d| d.1.clone())
                    .collect()
            }
            "application" | "discordPlayback" | "applicationGroup" => self
                .sessions
                .iter()
                .filter(|s| {
                    if t["kind"] == "applicationGroup" {
                        t["applications"]
                            .as_array()
                            .is_some_and(|a| a.iter().any(|app| s.matches(app)))
                    } else {
                        s.matches(&t["application"])
                    }
                })
                .take(if t["aggregateSessions"] == false {
                    1
                } else {
                    usize::MAX
                })
                .map(|s| Level::App(s.volume.clone(), s.meter.clone()))
                .collect(),
            _ => vec![],
        }
    }
    pub fn toggle(&self, t: &V) -> Result<()> {
        let targets = self.resolve(t);
        ensure!(!targets.is_empty(), "Audioziel fehlt");
        let next = !targets[0].muted()?;
        for l in targets {
            l.mute(next)?
        }
        Ok(())
    }
}
