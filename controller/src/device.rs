use anyhow::{Context, Result, ensure};
use goxlr_usb::{
    buttonstate::Buttons::*,
    device::{self, base::FullGoXLRDevice},
};
use tokio::sync::mpsc::{Receiver, channel};
pub struct Mini {
    pub usb: Box<dyn FullGoXLRDevice>,
    pub events: Receiver<String>,
    pub unplug: Receiver<String>,
    pub modern: bool,
    pub serial: String,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Frame {
    pub faders: [u8; 4],
    pub pressed: [bool; 6],
}
fn check_conflicts() -> Result<()> {
    use windows::Win32::{Foundation::CloseHandle, System::Diagnostics::ToolHelp::*};
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)?;
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut exists = Process32FirstW(snapshot, &mut entry).is_ok();
        let mut conflict = None;
        while exists {
            let name = String::from_utf16_lossy(&entry.szExeFile)
                .trim_end_matches('\0')
                .to_lowercase();
            if entry.th32ProcessID != std::process::id()
                && matches!(
                    name.as_str(),
                    "goxlr app.exe"
                        | "goxlr beta app.exe"
                        | "goxlr-daemon.exe"
                        | "goxlrcontrolstudio.exe"
                )
            {
                conflict = Some(name);
                break;
            }
            exists = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
        if let Some(name) = conflict {
            anyhow::bail!("Gerät möglicherweise belegt. Zuerst {name} schließen.")
        }
        Ok(())
    }
}
impl Mini {
    pub fn open() -> Result<Self> {
        check_conflicts()?;
        let api = winreg::RegKey::predef(winreg::enums::HKEY_CLASSES_ROOT)
            .open_subkey(r"CLSID\{024D0372-641F-4B7B-8140-F4DFE458C982}\InprocServer32")
            .and_then(|k| k.get_value::<String, _>(""))
            .unwrap_or_default();
        ensure!(
            std::path::Path::new(&api).is_file()
                || std::path::Path::new(
                    "C:/Program Files/TC-HELICON/GoXLR_Audio_Driver/W10_x64/goxlr_audioapi_x64.dll"
                )
                .is_file(),
            "TC-Helicon Windows-Treiber fehlt"
        );
        let devices = std::panic::catch_unwind(device::find_devices)
            .map_err(|_| anyhow::anyhow!("GoXLR-Treiber konnte nicht geladen werden"))?;
        ensure!(
            devices.len() == 1,
            "Genau eine GoXLR Mini anschließen (gefunden: {})",
            devices.len()
        );
        let (tx, unplug) = channel(2);
        let (notify, events) = channel(32);
        let mut usb = device::from_device(
            devices.into_iter().next().context("Kein Gerät")?,
            tx,
            notify,
            false,
        )?;
        ensure!(
            usb.get_descriptor()?.product_id() == goxlr_usb::PID_GOXLR_MINI,
            "Kein Mini"
        );
        let serial = usb.get_serial_number()?.0;
        usb.set_unique_identifier(serial.clone());
        let v = usb.get_firmware_version()?.firmware;
        Ok(Self {
            usb,
            events,
            unplug,
            serial,
            modern: (v.0, v.1, v.2.unwrap_or(0)) >= (1, 1, 8),
        })
    }
    pub fn light(&mut self, colours: [u32; 10], init: bool, exclusive: bool) -> Result<()> {
        use goxlr_types::FaderName::*;
        use goxlr_usb::{
            animation::{AnimationMode, WaterFallDir},
            buttonstate::ButtonStates,
            colouring::ColourTargets as T,
        };
        if init {
            if self.modern && exclusive {
                self.usb
                    .set_animation_mode(false, AnimationMode::None, 0, 0, WaterFallDir::Off)?
            }
            for f in [A, B, C, D] {
                self.usb.set_fader_display_mode(f, false, false)?
            }
            self.usb.set_button_states([ButtonStates::Colour1; 24])?;
        }
        let mut map = [0u8; 520];
        for (index, (target, rgb)) in [
            T::FadeMeter1,
            T::FadeMeter2,
            T::FadeMeter3,
            T::FadeMeter4,
            T::Fader1Mute,
            T::Fader2Mute,
            T::Fader3Mute,
            T::Fader4Mute,
            T::Bleep,
            T::MicrophoneMute,
        ]
        .into_iter()
        .zip(colours)
        .enumerate()
        {
            for slot in 0..2 {
                let offset = target.position(slot, self.modern);
                let [b, g, r, _] = rgb.to_le_bytes();
                // The two fader slots are above/below the volume threshold.
                // Only button slots must stay identical in exclusive mode.
                let scale = if index < 4 {
                    if slot == 0 { 5 } else { 1 }
                } else if slot == 0 || exclusive {
                    1
                } else {
                    5
                };
                map[offset..offset + 4].copy_from_slice(&[b / scale, g / scale, r / scale, 255]);
            }
        }
        if self.modern {
            self.usb.set_button_colours_1_3_40(map)?
        } else {
            self.usb.set_button_colours(map[..328].try_into()?)?
        }
        Ok(())
    }
    pub fn read(&mut self) -> Result<Frame> {
        let s = self.usb.get_button_states()?;
        Ok(Frame {
            faders: s.volumes,
            pressed: [
                Fader1Mute,
                Fader2Mute,
                Fader3Mute,
                Fader4Mute,
                Bleep,
                MicrophoneMute,
            ]
            .map(|b| s.pressed.contains(b)),
        })
    }
}
pub async fn monitor() -> Result<()> {
    use std::io::Write;
    use tokio::time::{Duration, Instant, sleep_until};
    let mut d = Mini::open()?;
    let mut prev = d.read()?;
    let mut lo = prev.faders;
    let mut hi = lo;
    let mut down = [0u32; 6];
    let mut up = down;
    let mut changes = 0u32;
    let deadline = Instant::now() + Duration::from_secs(300);
    println!("READY {:?}", prev);
    std::io::stdout().flush()?;
    loop {
        tokio::select! {
        _=sleep_until(deadline)=>break,
        _=d.unplug.recv()=>anyhow::bail!("Gerät getrennt"),
        event=d.events.recv()=>{
        ensure!(event.is_some(),"USB-Stream beendet");
        let f=d.read()?;
        for i in 0..4{lo[i]=lo[i].min(f.faders[i]);hi[i]=hi[i].max(f.faders[i]);}
        for i in 0..6{if f.pressed[i]!=prev.pressed[i]{if f.pressed[i]{down[i]+=1}else{up[i]+=1}}}
        if f.faders!=prev.faders{changes+=1}
        prev=f;
        if (0..4).all(|i|hi[i]>lo[i])&&up.iter().all(|n|*n>0)&&down.iter().all(|n|*n>0){break}
        }
        }
    }
    println!(
        "Frames with movement: {changes}, min {lo:?}, max {hi:?}, pressed {down:?}, released {up:?}"
    );
    Ok(())
}
pub fn probe() -> Result<()> {
    let mut m = Mini::open()?;
    println!("GoXLR Mini: {:?}, modern LEDs: {}", m.read()?, m.modern);
    Ok(())
}
