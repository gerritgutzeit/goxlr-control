use anyhow::{Context, Result, ensure};
use serde_json::{Value as V, json};
use std::{
    fs,
    io::Write,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
};
use windows::{Win32::Storage::FileSystem::*, core::PCWSTR};

pub fn defaults() -> V {
    serde_json::from_str(include_str!("../../contracts/default.json")).unwrap()
}
pub fn active(c: &V) -> usize {
    c["profiles"]
        .as_array()
        .and_then(|a| {
            a.iter()
                .position(|p| p["id"] == c["settings"]["activeProfileId"])
        })
        .unwrap_or(0)
}
fn schema(v: &mut V) -> Result<()> {
    ensure!(
        v.is_object()
            && v.get("schemaVersion")
                .is_none_or(|x| matches!(x.as_u64(), Some(1..=3))),
        "Unbekanntes Profilformat"
    );
    v["schemaVersion"] = json!(3);
    Ok(())
}
pub fn validate(c: &mut V) -> Result<()> {
    let d = defaults();
    let s = &mut c["settings"];
    schema(s)?;
    for (k, v) in d["settings"].as_object().unwrap() {
        if s[k].is_null() {
            s[k] = v.clone()
        }
    }
    let mut ids = std::collections::HashSet::new();
    let profiles = c["profiles"].as_array_mut().context("Profile fehlen")?;
    ensure!(!profiles.is_empty(), "Mindestens ein Profil erforderlich");
    for p in profiles.iter_mut() {
        schema(p)?;
        let id = p["id"].as_str().context("Profil-ID fehlt")?;
        ensure!(
            !id.is_empty() && ids.insert(id.to_owned()),
            "Profil-ID ungültig"
        );
        ensure!(
            p["name"].as_str().is_some_and(|s| !s.trim().is_empty()),
            "Profilname fehlt"
        );
        for (key, field) in [("faders", "faderId"), ("buttons", "buttonId")] {
            let base = &d["profiles"][0][key];
            if p[key].is_null() || p[key] == json!([]) {
                p[key] = base.clone()
            }
            let a = p[key].as_array_mut().context("Ungültige Belegung")?;
            a.sort_by_key(|v| {
                base.as_array()
                    .unwrap()
                    .iter()
                    .position(|b| b[field] == v[field])
            });
            ensure!(
                a.len() == base.as_array().unwrap().len(),
                "Unvollständige Belegung"
            );
            for (i, v) in a.iter_mut().enumerate() {
                ensure!(
                    v[field] == base[i][field],
                    "Unbekannte oder doppelte Belegung"
                );
                if key == "faders" {
                    for k in [
                        "min",
                        "max",
                        "curve",
                        "deadZone",
                        "syncMode",
                        "accentColour",
                    ] {
                        if v[k].is_null() {
                            v[k] = base[i][k].clone()
                        }
                    }
                    let col = v["accentColour"]
                        .as_str()
                        .unwrap_or("")
                        .trim_start_matches('#');
                    if col.len() != 6 || u32::from_str_radix(col, 16).is_err() {
                        v["accentColour"] = base[i]["accentColour"].clone()
                    }
                    let n = |k: &str| v[k].as_f64().unwrap_or(-1.);
                    ensure!(
                        n("min") >= 0.
                            && n("min") <= n("max")
                            && n("max") <= 1.
                            && (0.0..=1.0).contains(&n("deadZone")),
                        "Ungültiger Faderbereich"
                    );
                    ensure!(
                        matches!(v["syncMode"].as_str(), Some("softTakeover" | "absolute")),
                        "Unbekannter Modus"
                    );
                    ensure!(
                        matches!(
                            v["target"]["kind"].as_str(),
                            Some(
                                "none"
                                    | "masterVolume"
                                    | "application"
                                    | "endpointVolume"
                                    | "discordPlayback"
                                    | "applicationGroup"
                            )
                        ),
                        "Unbekanntes Ziel"
                    );
                }
            }
        }
    }
    if !ids.contains(c["settings"]["activeProfileId"].as_str().unwrap_or("")) {
        c["settings"]["activeProfileId"] = c["profiles"][0]["id"].clone()
    }
    Ok(())
}
pub struct Store(pub PathBuf);
fn read(path: &Path) -> Result<V> {
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}
impl Store {
    pub fn load(&self) -> Result<V> {
        let c = self.read_only()?;
        if !self.0.join("v4/state.json").exists() {
            self.save(&c)?
        }
        Ok(c)
    }
    pub fn read_only(&self) -> Result<V> {
        let path = self.0.join("v4/state.json");
        if path.exists() {
            let mut c = read(&path)?;
            validate(&mut c)?;
            return Ok(c);
        }
        let mut c = defaults();
        let old = self.0.join("settings.json");
        if old.exists() {
            c["settings"] = read(&old)?
        }
        let dir = self.0.join("profiles");
        if dir.is_dir() {
            let mut a = vec![];
            for file in fs::read_dir(dir)? {
                let path = file?.path();
                if path.extension().is_some_and(|s| s == "json") {
                    a.push(read(&path)?)
                }
            }
            if !a.is_empty() {
                c["profiles"] = V::Array(a)
            }
        }
        validate(&mut c)?;
        Ok(c)
    }
    pub fn save(&self, c: &V) -> Result<()> {
        let dir = self.0.join("v4");
        fs::create_dir_all(&dir)?;
        let tmp = dir.join("state.tmp");
        let mut file = fs::File::create(&tmp)?;
        file.write_all(&serde_json::to_vec_pretty(c)?)?;
        file.sync_all()?;
        drop(file);
        let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
        let from = wide(&tmp);
        let to = wide(&dir.join("state.json"));
        unsafe {
            MoveFileExW(
                PCWSTR(from.as_ptr()),
                PCWSTR(to.as_ptr()),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )?
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retains_modes() {
        let mut c = defaults();
        c["profiles"][0]["schemaVersion"] = json!(1);
        c["profiles"][0]["faders"][1]["syncMode"] = json!("absolute");
        validate(&mut c).unwrap();
        assert_eq!(c["profiles"][0]["faders"][0]["syncMode"], "softTakeover");
        assert_eq!(c["profiles"][0]["faders"][1]["syncMode"], "absolute")
    }
    #[test]
    fn rejects_future() {
        let mut c = defaults();
        c["profiles"][0]["schemaVersion"] = json!(9);
        assert!(validate(&mut c).is_err())
    }
    #[test]
    fn rejects_duplicates() {
        let mut c = defaults();
        c["profiles"][0]["faders"][1]["faderId"] = json!("A");
        assert!(validate(&mut c).is_err())
    }
}
