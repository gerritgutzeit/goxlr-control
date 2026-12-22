#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod actions;
mod audio;
mod config;
mod device;
mod engine;
mod ipc;
mod tray;
use crate::{
    audio::{Audio, strval},
    config::{Store, active},
    device::{Frame, Mini},
    engine::Engine,
    ipc::Command,
};
use anyhow::{Result, ensure};
use serde_json::{Value as V, json};
use std::time::Duration;
use tokio::sync::mpsc;
use windows::Win32::System::{Com::*, RemoteDesktop::ProcessIdToSessionId};

struct Studio {
    store: Store,
    c: V,
    rev: u64,
    engine: Engine,
    audio: Audio,
    sim: bool,
    discord: [bool; 2],
    error: String,
    status: String,
    lights: Option<[u32; 10]>,
    serial: String,
    preview: Option<(usize, u32, std::time::Instant)>,
    history: std::collections::VecDeque<String>,
    last_event: (String, String, u64),
    started: std::time::Instant,
    frames: u64,
    updating: bool,
    available: Option<String>,
    update_message: String,
    movements: [u64; 4],
    presses: [u64; 6],
    releases: [u64; 6],
}
impl Studio {
    fn connect(&mut self) -> Result<Mini> {
        let mut d = Mini::open()?;
        let selected = strval(&self.c["settings"]["selectedDeviceSerial"]);
        ensure!(
            selected.is_empty() || selected == d.serial,
            "Andere Mini angeschlossen"
        );
        self.input(d.read()?)?;
        self.serial = d.serial.clone();
        self.status = "Verbunden".into();
        self.lights = None;
        Ok(d)
    }
    fn profile(&self) -> &V {
        &self.c["profiles"][active(&self.c)]
    }
    fn refresh(&mut self) {
        let p = &self.c["profiles"][active(&self.c)];
        self.audio = Audio::enumerate(&self.c["settings"], p).unwrap_or_default();
        self.engine.refresh(
            p,
            &self.audio,
            self.c["settings"]["lightingMode"] == "peakProxy",
        );
    }
    fn commit(&mut self, mut next: V) -> Result<()> {
        config::validate(&mut next)?;
        let old = self.c["settings"]["startWithWindows"] == true;
        let new = next["settings"]["startWithWindows"] == true;
        if !self.sim && old != new {
            tray::startup(new)?
        }
        if let Err(e) = self.store.save(&next) {
            if !self.sim && old != new {
                let _ = tray::startup(old);
            }
            return Err(e);
        }
        // Cosmetic edits must not reset takeover or swallow a pending release.
        let mut old_profile = self.profile().clone();
        let mut new_profile = next["profiles"][active(&next)].clone();
        for profile in [&mut old_profile, &mut new_profile] {
            for i in 0..4 {
                profile["faders"][i]["accentColour"] = V::Null;
                profile["faders"][i]["label"] = V::Null;
            }
        }
        let reset = old_profile != new_profile
            || [
                "controllerPaused",
                "selectedPlaybackDeviceId",
                "followDefaultPlayback",
            ]
            .iter()
            .any(|k| self.c["settings"][*k] != next["settings"][*k]);
        self.preview = None;
        self.c = next;
        self.rev += 1;
        self.error.clear();
        self.lights = None;
        if !reset {
            return Ok(());
        }
        let frame = self.engine.frame;
        self.engine = Engine::default();
        self.refresh();
        if let Some(f) = frame {
            self.input(f)?
        }
        Ok(())
    }
    fn record_status(&mut self) {
        if self.last_event.0 == self.status
            && self.last_event.1 == self.error
            && self.last_event.2 == self.rev
        {
            return;
        }
        self.last_event = (self.status.clone(), self.error.clone(), self.rev);
        if self.history.len() >= 200 {
            self.history.pop_front();
        }
        self.history.push_back(format!(
            "+{}s | r{} | {} | {}",
            self.started.elapsed().as_secs(),
            self.rev,
            self.status,
            self.error
        ));
    }
    fn input(&mut self, f: Frame) -> Result<()> {
        if self.c["settings"]["controllerPaused"] == true {
            return Ok(());
        }
        let p = &self.c["profiles"][active(&self.c)];
        if self.sim {
            self.engine.frame = Some(f);
            self.engine.sample(p, false);
            return Ok(());
        }
        for action in self.engine.input(f, p) {
            if action["type"] == "switchProfile" {
                let mut c = self.c.clone();
                c["settings"]["activeProfileId"] = action["parameters"]["profileId"].clone();
                ensure!(
                    c["profiles"][active(&c)]["id"] == c["settings"]["activeProfileId"],
                    "Profil nicht gefunden"
                );
                return self.commit(c);
            }
            if let Err(e) =
                actions::perform(&action, &self.c["settings"], &self.audio, &mut self.discord)
            {
                self.error = e.to_string()
            }
        }
        Ok(())
    }
    fn start_update(&mut self, tx: &ipc::Tx, install: bool) {
        self.updating = true;
        self.update_message = if install {
            "Update wird geladen …"
        } else {
            "Suche nach Updates …"
        }
        .into();
        let tx = tx.clone();
        let approved = if install {
            self.available.clone()
        } else {
            None
        };
        std::thread::spawn(move || {
            let result = update(approved).map_err(|e| e.to_string());
            let _ = tx.blocking_send(Command::UpdateFinished(result));
        });
    }
    fn request(&mut self, r: V, tx: &ipc::Tx) -> Result<V> {
        ensure!(r["version"] == 1, "Protokollversion stimmt nicht überein");
        let op = strval(&r["op"]);
        match op {
            "preview" => {
                let index = r["index"].as_u64().unwrap_or(4);
                let rgb = r["rgb"].as_u64().unwrap_or(u64::MAX);
                ensure!(
                    index < 4 && rgb <= 0xffffff && r["revision"] == self.rev,
                    "Vorschau ungültig"
                );
                self.preview = Some((index as usize, rgb as u32, std::time::Instant::now()));
            }
            "save" => {
                ensure!(
                    r["revision"] == self.rev,
                    "Profil inzwischen geändert. Bitte neu laden."
                );
                self.commit(r["config"].clone())?
            }
            "sync" => self.discord = serde_json::from_value(r["discord"].clone())?,
            "checkUpdate" | "update" if !self.sim => {
                ensure!(!self.updating, "Updateprüfung läuft bereits");
                let install = op == "update";
                ensure!(
                    !install || self.available.is_some(),
                    "Zuerst nach Updates suchen"
                );
                self.start_update(tx, install);
            }
            "frame" if self.sim => self.input(Frame {
                faders: serde_json::from_value(r["faders"].clone())?,
                pressed: serde_json::from_value(r["pressed"].clone())?,
            })?,
            "get" | "status" | "diagnostics" => (),
            "refresh" => self.refresh(),
            _ => anyhow::bail!("Unbekannter Befehl"),
        }
        let mut response = json!({"version":1,"revision":self.rev,"status":self.status,"serial":self.serial,"message":self.error,"discord":self.discord,"faders":self.engine.frame.map(|f|f.faders),"pressed":self.engine.frame.map(|f|f.pressed),"direction":self.engine.pickup.map(|p|p.direction),"levels":self.engine.target});
        response["availableUpdate"] = json!(self.available);
        response["updating"] = json!(self.updating);
        response["updateMessage"] = json!(self.update_message);
        if matches!(op, "get" | "save" | "refresh") {
            response["config"] = self.c.clone();
            response["audio"] = self.audio.list()
        }
        if op == "diagnostics" {
            response["history"] = json!(self.history);
            response["frames"] = json!(self.frames);
            response["movements"] = json!(self.movements);
            response["presses"] = json!(self.presses);
            response["releases"] = json!(self.releases);
            response["uptimeSeconds"] = json!(self.started.elapsed().as_secs());
            response.as_object_mut().unwrap().remove("serial");
        }
        Ok(response)
    }
}
fn update(approved: Option<String>) -> Result<Option<String>> {
    use velopack::{UpdateCheck, UpdateManager, sources::GithubSource};
    let m = UpdateManager::new(
        GithubSource::new(
            "https://github.com/gerritgutzeit/goxlr-control",
            None,
            false,
        ),
        None,
        None,
    )?;
    if let UpdateCheck::UpdateAvailable(u) = m.check_for_updates()? {
        let version = u.TargetFullRelease.Version.clone();
        if approved.as_ref() == Some(&version) {
            m.download_updates(&u, None)?;
            m.apply_updates_and_restart(&u.TargetFullRelease)?
        }
        return Ok(Some(version));
    }
    Ok(None)
}
async fn changed(device: &mut Option<Mini>) -> Result<Frame> {
    let Some(d) = device else {
        return std::future::pending().await;
    };
    tokio::select! {
    _=d.unplug.recv()=>anyhow::bail!("Gerät getrennt"),
    event=d.events.recv()=>{ensure!(event.is_some(),"USB-Verbindung beendet");d.read()}
    }
}
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    velopack::VelopackApp::build().run();
    let flag = |name: &str| std::env::args().any(|a| a == name);
    if flag("--monitor") {
        return device::monitor().await;
    }
    if flag("--probe") {
        return device::probe();
    }
    if flag("--check-targets") {
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? }
        let store =
            Store(std::path::PathBuf::from(std::env::var("APPDATA")?).join("GoXlrControlStudio"));
        let c = store.read_only()?;
        let p = &c["profiles"][active(&c)];
        let audio = Audio::enumerate(&c["settings"], p)?;
        let devices = audio.list();
        for (index, id) in devices["devices"].as_array().unwrap().iter().enumerate() {
            let mut other = p.clone();
            other["followDefaultPlayback"] = json!(false);
            other["playbackDeviceId"] = id.clone();
            if let Ok(endpoint) = Audio::enumerate(&c["settings"], &other) {
                println!(
                    "Output {}: A sessions {}",
                    index,
                    endpoint.resolve(&p["faders"][0]["target"]).len()
                );
            }
        }
        for b in p["faders"].as_array().unwrap() {
            let levels = audio.resolve(&b["target"]);
            println!(
                "{}: {} targets, levels {:?}",
                b["faderId"],
                levels.len(),
                levels.iter().map(|l| l.volume().ok()).collect::<Vec<_>>()
            );
        }
        return Ok(());
    }
    if flag("--verify-migration") {
        let store =
            Store(std::path::PathBuf::from(std::env::var("APPDATA")?).join("GoXlrControlStudio"));
        let c = store.read_only()?;
        println!(
            "Validated {} profiles, {} faders, {} buttons",
            c["profiles"].as_array().unwrap().len(),
            c["profiles"][active(&c)]["faders"]
                .as_array()
                .unwrap()
                .len(),
            c["profiles"][active(&c)]["buttons"]
                .as_array()
                .unwrap()
                .len()
        );
        return Ok(());
    }
    if flag("--probe-led") {
        let store =
            Store(std::path::PathBuf::from(std::env::var("APPDATA")?).join("GoXlrControlStudio"));
        let c = store.read_only()?;
        let p = &c["profiles"][active(&c)];
        let colours: [u32; 10] = std::array::from_fn(|i| {
            if i < 8 {
                u32::from_str_radix(
                    strval(&p["faders"][i % 4]["accentColour"]).trim_start_matches('#'),
                    16,
                )
                .unwrap_or_default()
            } else {
                0x466389
            }
        });
        let mut d = Mini::open()?;
        println!("Vorher: {:?}", d.read()?);
        let mut pattern = colours;
        pattern[..4].copy_from_slice(&[0x288aff, 0xff861f, 0x288aff, 0xff861f]);
        let test = d.light(pattern, true, true);
        if test.is_ok() {
            std::thread::sleep(Duration::from_secs(3));
        }
        d.light(colours, false, true)?;
        test?;
        println!(
            "LED-Test und Profilfarben übertragen. Nachher: {:?}",
            d.read()?
        );
        return Ok(());
    }
    let sim = flag("--simulate");
    let mut session = 0;
    unsafe {
        ProcessIdToSessionId(std::process::id(), &mut session)?;
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?
    }
    let pipe = match ipc::create(session, sim) {
        Ok(s) => s,
        Err(e)
            if !flag("--headless")
                && matches!(
                    e.downcast_ref::<std::io::Error>()
                        .and_then(|e| e.raw_os_error()),
                    Some(5 | 231)
                ) =>
        {
            return tray::open(sim);
        }
        Err(e) => return Err(e),
    };
    let root = if sim {
        std::env::temp_dir().join("GoXlrControlStudio-simulation")
    } else {
        std::path::PathBuf::from(std::env::var("APPDATA")?).join("GoXlrControlStudio")
    };
    let store = Store(root);
    let c = match store.load() {
        Ok(state) => state,
        Err(e) => {
            if !flag("--headless") {
                use windows::{
                    Win32::UI::WindowsAndMessaging::*,
                    core::{HSTRING, w},
                };
                let message = HSTRING::from(format!(
                    "Konfiguration konnte nicht geladen werden. Die Originaldaten bleiben erhalten.\n{}\n{e:#}",
                    store.0.display()
                ));
                unsafe {
                    MessageBoxW(
                        None,
                        &message,
                        w!("GoXLR Control Studio"),
                        MB_OK | MB_ICONERROR,
                    );
                }
            }
            return Err(e);
        }
    };
    let dry_run = sim || c["settings"]["useSimulatedHardware"] == true;
    let (tx, mut rx) = mpsc::channel(32);
    tokio::spawn(ipc::serve(pipe, tx.clone()));
    let mut s = Studio {
        store,
        c,
        rev: 1,
        engine: Engine::default(),
        audio: Audio::default(),
        sim: dry_run,
        discord: [false; 2],
        error: String::new(),
        status: if dry_run {
            "Simulation"
        } else {
            "Verbinde …"
        }
        .into(),
        lights: None,
        serial: String::new(),
        preview: None,
        history: Default::default(),
        last_event: Default::default(),
        started: std::time::Instant::now(),
        frames: 0,
        updating: false,
        available: None,
        update_message: String::new(),
        movements: [0; 4],
        presses: [0; 6],
        releases: [0; 6],
    };
    if !flag("--headless") {
        tray::start(tx.clone());
        if !dry_run {
            s.start_update(&tx, false);
        }
        if !flag("--tray") || s.c["settings"]["startMinimized"] != true {
            tray::open(sim)?
        }
    }
    let mut device = None;
    let mut slow = tokio::time::interval(Duration::from_secs(2));
    let mut fast = tokio::time::interval(Duration::from_millis(50));
    slow.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    fast.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        let peak = s.c["settings"]["lightingMode"] == "peakProxy";
        tokio::select! {
            _ = slow.tick() => {
                if device.as_mut().is_some_and(|d| !d.usb.is_connected()) {
                    device = None;
                    s.engine = Engine::default();
                    s.serial.clear();
                }
                s.refresh();
                if !dry_run && device.is_none() {
                    match s.connect() {
                        Ok(d) => device = Some(d),
                        Err(e) => s.status = e.to_string(),
                    }
                }
            }
            _ = fast.tick(), if peak && device.is_some() => {
                let p = &s.c["profiles"][active(&s.c)];
                s.engine.sample(p, true);
            }
            event = changed(&mut device) => match event {
                Ok(f) => {
                    s.frames += 1;
                    if let Some(last) = s.engine.frame {
                        for i in 0..4 {
                            s.movements[i] += u64::from(last.faders[i] != f.faders[i]);
                        }
                        for i in 0..6 {
                            s.presses[i] += u64::from(!last.pressed[i] && f.pressed[i]);
                            s.releases[i] += u64::from(last.pressed[i] && !f.pressed[i]);
                        }
                    }
                    if let Err(e) = s.input(f) { s.error = e.to_string() }
                },
                Err(e) => {
                    s.status = e.to_string();
                    device = None;
                    s.serial.clear();
                    s.engine = Engine::default();
                }
            },
            Some(cmd) = rx.recv() => match cmd {
                Command::Exit => break,
                Command::UpdateFinished(result) => {
                    s.updating=false;
                    match result {
                        Ok(version) => {
                            s.update_message=version.as_ref().map(|v|format!("Version {v} verfügbar")).unwrap_or_else(||"Auf dem neuesten Stand".into());
                            s.available=version;
                        }
                        Err(e)=> s.update_message=format!("Update fehlgeschlagen: {e}"),
                    }
                },
                Command::Open => if let Err(e) = tray::open(sim) { s.error = e.to_string() },
                Command::Pause => {
                    let mut c = s.c.clone();
                    c["settings"]["controllerPaused"] = json!(c["settings"]["controllerPaused"] != true);
                    if let Err(e) = s.commit(c) { s.error = e.to_string() }
                },
                Command::Request(r, reply) => {
                    let response = s.request(r, &tx).unwrap_or_else(|e| json!({"error": e.to_string()}));
                    let _ = reply.send(response);
                }
            }
        }
        s.record_status();
        if let Some(d) = device.as_mut()
            && s.c["settings"]["lightingMode"] != "off"
        {
            let mut colours = s.engine.colours(s.profile(), &s.c["settings"], s.discord);
            if let Some((index, colour, at)) = s.preview {
                if at.elapsed() >= Duration::from_secs(2) {
                    s.preview = None;
                } else if !s.engine.muted[index] && s.c["settings"]["controllerPaused"] != true {
                    colours[index] = colour;
                }
            }
            if s.lights != Some(colours) {
                match d.light(
                    colours,
                    s.lights.is_none(),
                    s.c["settings"]["exclusiveLightingControl"] != false,
                ) {
                    Ok(()) => s.lights = Some(colours),
                    Err(e) => s.error = e.to_string(),
                }
            }
        }
    }
    Ok(())
}
