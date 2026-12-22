use crate::{
    audio::{Audio, Level, strval},
    device::Frame,
};
use serde_json::Value as V;
use std::time::{Duration, Instant};
#[derive(Default, Clone, Copy)]
pub struct Pickup {
    pub engaged: bool,
    pub direction: i8,
    last: Option<f64>,
}
impl Pickup {
    fn update(&mut self, raw: u8, target: Option<f64>, binding: &V, moved: bool) -> Option<f32> {
        let Some(target) = target else {
            *self = Self::default();
            return None;
        };
        let invert = binding["invert"] == true;
        let x = raw as f64 / 255.;
        let x = if invert { 1. - x } else { x };
        let x = match strval(&binding["curve"]).to_lowercase().as_str() {
            "log" | "logarithmic" => x * x,
            "s-curve" | "scurve" => x * x * (3. - 2. * x),
            _ => x,
        };
        let min = binding["min"].as_f64().unwrap_or_default();
        let max = binding["max"].as_f64().unwrap_or(1.);
        let value = min + x * (max - min);
        let delta = target - value;
        let prev = self.last.replace(value);
        let crossed = moved && prev.is_some_and(|p| (target - p) * delta <= 0.);
        let near = delta.abs() <= binding["deadZone"].as_f64().unwrap_or(0.02);
        if binding["syncMode"] == "absolute" || near || crossed {
            self.engaged = true
        }
        if !self.engaged && (target < min || target > max) {
            self.direction = 0;
            return None;
        }
        self.direction = if self.engaged {
            0
        } else if (delta > 0.) ^ invert {
            1
        } else {
            -1
        };
        (moved && self.engaged).then_some(value as f32)
    }
}
#[derive(Default)]
pub struct Engine {
    pub frame: Option<Frame>,
    pub pickup: [Pickup; 4],
    pub levels: [Vec<Level>; 4],
    pub target: [Option<f64>; 4],
    pub muted: [bool; 4],
    pub peaks: [f32; 4],
    started: [Option<Instant>; 6],
    endpoint: String,
}
impl Engine {
    pub fn refresh(&mut self, p: &V, a: &Audio, peak: bool) {
        if self.endpoint != a.current {
            self.pickup = Default::default();
            self.endpoint = a.current.clone()
        }
        for i in 0..4 {
            let b = &p["faders"][i];
            let list = a.resolve(&b["target"]);
            if list.len() != self.levels[i].len() {
                self.pickup[i] = Pickup::default()
            }
            self.levels[i] = list;
        }
        self.sample(p, peak);
    }
    pub fn sample(&mut self, p: &V, peak: bool) {
        for (i, levels) in self.levels.iter().enumerate() {
            let previous = self.target[i];
            self.target[i] = levels
                .iter()
                .filter_map(|v| v.volume().ok())
                .reduce(f32::max)
                .map(f64::from);
            let tolerance = p["faders"][i]["deadZone"]
                .as_f64()
                .unwrap_or(0.02)
                .max(0.005);
            if previous
                .zip(self.target[i])
                .is_some_and(|(a, b)| (a - b).abs() > tolerance)
            {
                self.pickup[i] = Pickup::default();
            }
            self.muted[i] = levels.iter().any(|l| l.muted().unwrap_or(false));
            if peak {
                self.peaks[i] = levels.iter().map(Level::peak).fold(0., f32::max)
            }
            if let Some(frame) = self.frame {
                self.pickup[i].update(frame.faders[i], self.target[i], &p["faders"][i], false);
            }
        }
    }
    pub fn input(&mut self, frame: Frame, p: &V) -> Vec<V> {
        let previous = self.frame.replace(frame);
        for i in 0..4 {
            let moved = previous.is_some_and(|old| old.faders[i] != frame.faders[i]);
            if let Some(v) =
                self.pickup[i].update(frame.faders[i], self.target[i], &p["faders"][i], moved)
            {
                for l in &self.levels[i] {
                    if l.set(v).is_err() {
                        self.pickup[i] = Pickup::default();
                        self.target[i] = None;
                        break;
                    }
                    self.target[i] = Some(v.into());
                }
            }
        }
        let mut actions = vec![];
        if let Some(old) = previous {
            for i in 0..6 {
                if frame.pressed[i] == old.pressed[i] {
                    continue;
                }
                let b = &p["buttons"][i];
                if frame.pressed[i] {
                    self.started[i] = Some(Instant::now());
                    actions.push(b["onPress"].clone())
                } else if let Some(t) = self.started[i].take() {
                    if t.elapsed() >= Duration::from_millis(500) {
                        actions.push(b["onLongPress"].clone())
                    }
                    actions.push(b["onRelease"].clone())
                }
            }
        }
        actions
    }
    pub fn colours(&self, p: &V, settings: &V, discord: [bool; 2]) -> [u32; 10] {
        std::array::from_fn(|i| {
            if settings["controllerPaused"] == true {
                return 0x1a2740;
            }
            if i >= 4 {
                let state = match strval(&p["buttons"][i - 4]["onPress"]["type"]) {
                    "discordMute" => Some(discord[0] || discord[1]),
                    "discordDeafen" => Some(discord[1]),
                    _ => None,
                };
                if let Some(on) = state {
                    return if on { 0xe85d4c } else { 0x2ec4b6 };
                }
                if i >= 8 {
                    return if self.frame.is_some_and(|f| f.pressed[i - 4]) {
                        0xffffff
                    } else {
                        0x466389
                    };
                }
            }
            let n = i % 4;
            let b = &p["faders"][n];
            if self.muted[n] {
                return 0xe85d4c;
            }
            if self.target[n].is_none() {
                return 0x343b46;
            }
            if i < 4 {
                match self.pickup[n].direction {
                    1 => return 0x288aff,
                    -1 => return 0xff861f,
                    _ => (),
                }
                if settings["lightingMode"] == "peakProxy" {
                    let accent =
                        u32::from_str_radix(strval(&b["accentColour"]).trim_start_matches('#'), 16)
                            .unwrap_or(0x2ec4b6);
                    // Preserve the volume bar in silence. Quantize brightness to avoid
                    // issuing USB writes on every small change to the peak level.
                    let level = self.peaks[n].clamp(0., 1.).powf(0.6);
                    if level > 0.96 {
                        return 0xff4229;
                    }
                    if level > 0.85 {
                        return 0xffbc28;
                    }
                    let scale = 8 + (level * 10.).round() as u32;
                    return [0, 8, 16].iter().fold(0u32, |rgb, &shift| {
                        rgb | ((((accent >> shift) & 255) * scale / 16) << shift)
                    });
                }
            }
            u32::from_str_radix(strval(&b["accentColour"]).trim_start_matches('#'), 16)
                .unwrap_or_default()
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn crossing() {
        let mut x = Pickup::default();
        let b = json!({});
        assert_eq!(x.update(204, Some(0.2), &b, false), None);
        assert_eq!(x.direction, -1);
        assert!(x.update(66, Some(0.2), &b, true).is_none());
        assert!(x.update(35, Some(0.2), &b, true).is_some());
        assert_eq!(x.direction, 0)
    }
    #[test]
    fn inverted() {
        let mut x = Pickup::default();
        x.update(0, Some(0.2), &json!({"invert":true}), false);
        assert_eq!(x.direction, 1)
    }
    #[test]
    fn missing() {
        let mut x = Pickup::default();
        assert_eq!(
            x.update(0, None, &json!({"syncMode":"absolute"}), true),
            None
        )
    }
    #[test]
    fn warning_priority_and_discord() {
        let c = crate::config::defaults();
        let p = &c["profiles"][0];
        let mut engine = Engine::default();
        engine.target[0] = Some(0.9);
        engine.pickup[0].direction = 1;
        let colours = engine.colours(p, &json!({"lightingMode":"peakProxy"}), [false, true]);
        assert_eq!(colours[0], 0x288aff);
        assert_eq!(colours[9], 0xe85d4c);
        engine.muted[0] = true;
        assert_eq!(engine.colours(p, &c["settings"], [false; 2])[0], 0xe85d4c);
        assert_eq!(
            engine.colours(p, &json!({"controllerPaused":true}), [false; 2])[0],
            0x1a2740
        );
    }
    #[test]
    fn held_at_attach() {
        let mut e = Engine::default();
        let c = crate::config::defaults();
        let p = &c["profiles"][0];
        let mut f = Frame::default();
        f.pressed[0] = true;
        assert!(e.input(f, p).is_empty());
        f.pressed[0] = false;
        assert!(e.input(f, p).is_empty());
        for _ in 0..1000 {
            f.pressed[0] = true;
            assert_eq!(e.input(f, p).len(), 1);
            assert!(e.input(f, p).is_empty());
            f.pressed[0] = false;
            e.input(f, p);
        }
    }
}
