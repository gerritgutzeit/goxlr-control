use crate::audio::{Audio, strval};
use anyhow::{Result, bail, ensure};
use serde_json::{Value as V, json};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

fn code(k: &str) -> Result<u16> {
    let s = k.trim().to_ascii_uppercase();
    Ok(match s.as_str() {
        "CTRL" | "CONTROL" => 17,
        "SHIFT" => 16,
        "ALT" | "MENU" => 18,
        "WIN" | "LWIN" | "SUPER" => 91,
        "RWIN" => 92,
        "LCTRL" | "LCONTROL" => 162,
        "RCTRL" | "RCONTROL" => 163,
        "LSHIFT" => 160,
        "RSHIFT" => 161,
        "LALT" | "LMENU" => 164,
        "RALT" | "RMENU" | "ALTGR" => 165,
        "SPACE" => 32,
        "TAB" => 9,
        "ESC" | "ESCAPE" => 27,
        "ENTER" | "RETURN" => 13,
        "BACK" | "BACKSPACE" | "BKSP" => 8,
        "INSERT" | "INS" => 45,
        "DELETE" | "DEL" => 46,
        "HOME" => 36,
        "END" => 35,
        "PGUP" | "PAGEUP" => 33,
        "PGDN" | "PAGEDOWN" => 34,
        "LEFT" => 37,
        "UP" => 38,
        "RIGHT" => 39,
        "DOWN" => 40,
        _ if s.len() == 1 && s.as_bytes()[0].is_ascii_alphanumeric() => s.as_bytes()[0] as u16,
        _ if s.starts_with('F') => {
            let n = s[1..].parse::<u16>()?;
            ensure!((1..=24).contains(&n), "F-Taste ungültig");
            111 + n
        }
        _ => bail!("Unbekannte Taste: {k}"),
    })
}
fn send(keys: &[u16]) -> Result<()> {
    let mut inputs = Vec::new();
    for (key, up) in keys
        .iter()
        .map(|k| (k, false))
        .chain(keys.iter().rev().map(|k| (k, true)))
    {
        let mut flags = KEYBD_EVENT_FLAGS(0);
        if up {
            flags |= KEYEVENTF_KEYUP
        }
        if matches!(*key,33..=40|45|46|91|92|163|165|176..=179) {
            flags |= KEYEVENTF_EXTENDEDKEY
        }
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(*key),
                    dwFlags: flags,
                    ..Default::default()
                },
            },
        });
    }
    ensure!(
        unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) } == inputs.len() as u32,
        "Tastenkürzel blockiert"
    );
    Ok(())
}
pub fn perform(a: &V, settings: &V, audio: &Audio, discord: &mut [bool; 2]) -> Result<()> {
    let p = &a["parameters"];
    let kind = strval(&a["type"]);
    match kind {
        "" | "none" => Ok(()),
        "toggleMasterMute" => audio.toggle(&json!({"kind":"masterVolume"})),
        "toggleEndpointMute" => {
            audio.toggle(&json!({"kind":"endpointVolume","deviceId":p["deviceId"]}))
        }
        "toggleApplicationMute" => audio.toggle(
            &json!({"kind":"application","application":{"kind":p["kind"],"value":p["identity"]}}),
        ),
        "sendShortcut" | "discordMute" | "discordDeafen" => {
            let chord = match kind {
                "discordMute" => &settings["discordMuteChord"],
                "discordDeafen" => &settings["discordDeafenChord"],
                _ => &p["chord"],
            };
            send(
                &strval(chord)
                    .split('+')
                    .map(code)
                    .collect::<Result<Vec<_>>>()?,
            )?;
            if kind.starts_with("discord") {
                let i = usize::from(kind == "discordDeafen");
                discord[i] = !discord[i]
            }
            Ok(())
        }
        "mediaPlayPause" => send(&[179]),
        "mediaPrevious" => send(&[177]),
        "mediaNext" => send(&[176]),
        "launchApplication" => {
            let path = std::path::Path::new(strval(&p["path"]));
            ensure!(
                path.is_absolute()
                    && path
                        .extension()
                        .is_some_and(|s| s.eq_ignore_ascii_case("exe")),
                "Vollständiger EXE-Pfad erforderlich"
            );
            std::process::Command::new(path).spawn()?;
            Ok(())
        }
        _ => bail!("Unbekannte Aktion {kind}"),
    }
}
