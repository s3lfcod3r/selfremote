//! How large, how often and with how much data the picture is sent. The same limits as on Windows.
use std::time::{Duration, Instant};

use crate::bridge::ControlEvent;

const SHARP: u32 = 1;
const BALANCED: u32 = 2;
const SAVING: u32 = 3;
const MINIMAL: u32 = 4;
const CONGESTION_RISE: Duration = Duration::from_secs(1);
const CONGESTION_FALL: Duration = Duration::from_secs(8);
const MAX_CONGESTION: u32 = 3;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tier { Lan, #[default] Direct, Relay }

impl Tier {
    pub fn parse(mode: &str) -> Self {
        match mode {
            "lan" => Self::Lan,
            "wan_relay" => Self::Relay,
            _ => Self::Direct,
        }
    }
}

/// What the other side has chosen. 0 = no limit.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Choice { pub mode: u32, pub edge: u32, pub fps: u32, pub kbps: u32 }

/// What the way over the server can carry, measured by the core.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Budget { pub edge: u32, pub fps: u32, pub kbps: u32 }

impl Budget {
    pub fn from_event(e: &ControlEvent) -> Option<Self> {
        if e.max_long_edge == 0 || e.max_fps == 0 || e.max_bitrate_kbps == 0 {
            return None;
        }
        Some(Self { edge: e.max_long_edge.min(65_534), fps: e.max_fps.min(60), kbps: e.max_bitrate_kbps.min(9_500) })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Line { pub tier: Tier, pub rtt: u32, pub congestion: u32, pub choice: Choice, pub budget: Option<Budget> }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Picture { pub width: u32, pub height: u32, pub fps: u32, pub bitrate: u32 }

impl Line {
    pub fn picture(&self, width: u32, height: u32) -> Picture {
        // A budget belongs to the way over the server only.
        let budget = self.budget.filter(|_| self.tier == Tier::Relay);
        let (width, height) = self.size(width, height, budget);
        let mut fps = self.fps();
        let mut bitrate = self.bitrate(u64::from(width) * u64::from(height), fps);
        if let Some(budget) = budget {
            fps = fps.min(budget.fps).max(1);
            bitrate = bitrate.min(budget.kbps * 1000);
        }
        Picture { width, height, fps, bitrate }
    }

    fn size(&self, width: u32, height: u32, budget: Option<Budget>) -> (u32, u32) {
        let (rtt, congestion) = (self.rtt, self.congestion);
        let by_line = match self.tier {
            Tier::Lan => 3200,
            Tier::Direct if rtt >= 140 || congestion >= 2 => 1280,
            Tier::Direct if rtt >= 65 || congestion == 1 => 1600,
            Tier::Direct => 2560,
            Tier::Relay if rtt >= 260 || congestion >= 2 => 1280,
            Tier::Relay if rtt >= 160 || congestion == 1 => 1600,
            Tier::Relay => 1920,
        };
        let mut edge = match self.choice.mode {
            SHARP => by_line.max(if self.tier == Tier::Lan { 3200 } else { 2560 }),
            BALANCED => by_line.min(1920),
            SAVING => by_line.min(1280),
            MINIMAL => by_line.min(960),
            _ if congestion >= 2 => by_line.min(1280),
            _ if congestion == 1 => by_line.min(1600),
            _ => by_line,
        };
        if self.choice.edge > 0 {
            edge = edge.min(self.choice.edge.max(640));
        }
        if let Some(budget) = budget {
            edge = edge.min(budget.edge);
        }
        let scale = (f64::from(edge) / f64::from(width.max(height).max(1))).min(1.0);
        let fit = |side: u32| ((f64::from(side) * scale).round() as u32 & !1).max(64);
        (fit(width), fit(height))
    }

    fn fps(&self) -> u32 {
        let (rtt, congestion) = (self.rtt, self.congestion);
        let by_line = match self.tier {
            // 60 only while the line keeps up, otherwise fewer pictures instead of late ones.
            Tier::Lan => if congestion >= 1 { 30 } else { 60 },
            Tier::Direct => if rtt >= 95 || congestion >= 1 { 30 } else { 45 },
            Tier::Relay if rtt >= 250 || congestion >= 2 => 18,
            Tier::Relay if rtt >= 160 || congestion >= 1 => 22,
            Tier::Relay => if rtt >= 110 { 26 } else { 30 },
        };
        let fps = match self.choice.mode {
            SHARP => by_line,
            BALANCED => by_line.min(45),
            SAVING => by_line.min(30),
            MINIMAL => by_line.min(24),
            _ if congestion >= 2 => by_line.min(24),
            _ => by_line,
        };
        if self.choice.fps > 0 { fps.min(self.choice.fps.max(15)) } else { fps }
    }

    fn bitrate(&self, pixels: u64, fps: u32) -> u32 {
        let pixels = pixels as f64;
        let part = 0.25 + 0.75 * f64::from(fps.clamp(20, 60)) / 60.0;
        let is_lan = self.tier == Tier::Lan;
        let by_line: f64 = match self.tier {
            Tier::Lan => ((pixels * 4.2).clamp(6e6, 16e6) * part).max(4e6),
            Tier::Direct => ((pixels * 2.1).clamp(2.4e6, 6.5e6) * part).max(1.8e6),
            Tier::Relay => (pixels * 2.1).clamp(1.5e6, 9.5e6),
        };
        let mut bps = match self.choice.mode {
            SHARP => {
                let most = match self.tier { Tier::Lan => 16e6, Tier::Direct => 10e6, Tier::Relay => 9.5e6 };
                by_line.max(pixels * if is_lan { 4.2 } else { 2.3 } * part).min(most)
            }
            BALANCED => by_line.min((pixels * 1.85 * part).clamp(1.2e6, 3.6e6)),
            SAVING => by_line.min((pixels * 1.25 * part).clamp(750e3, 1.75e6)),
            MINIMAL => by_line.min((pixels * 0.9 * part).clamp(450e3, 920e3)),
            _ => by_line.min(match (self.tier, self.rtt) {
                (Tier::Relay, 260..) => 1.2e6,
                (Tier::Relay, 180..) => 2.5e6,
                (Tier::Relay, 120..) => 5e6,
                (Tier::Relay, _) => 9.5e6,
                (_, 160..) => 1.8e6,
                _ => f64::MAX,
            }),
        };
        bps *= [1.0, 0.78, 0.58, 0.42][self.congestion.min(MAX_CONGESTION) as usize];
        if self.choice.kbps > 0 {
            bps = bps.min(f64::from(self.choice.kbps) * 1000.0).max(350e3);
        }
        bps.max(if self.tier == Tier::Relay { 280e3 } else { 350e3 }) as u32
    }
}

/// Rises with every complaint of the line, at most once a second, and falls again by itself.
#[derive(Default)]
pub struct Congestion { level: u32, changed: Option<Instant> }

impl Congestion {
    pub fn hint(&mut self, now: Instant) {
        if self.level == 0 || self.changed.is_none_or(|at| now - at >= CONGESTION_RISE) {
            self.level = (self.level + 1).min(MAX_CONGESTION);
        }
        self.changed = Some(now);
    }

    pub fn level(&mut self, now: Instant) -> u32 {
        if self.level > 0 && self.changed.is_some_and(|at| now - at >= CONGESTION_FALL) {
            self.level -= 1;
            self.changed = Some(now);
        }
        self.level
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_speed_at_home() {
        let line = Line { tier: Tier::Lan, ..Default::default() };
        assert_eq!(line.picture(1920, 1080), Picture { width: 1920, height: 1080, fps: 60, bitrate: 8_709_120 });
        assert_eq!(line.picture(3840, 2160).width, 3200);
    }

    #[test]
    fn a_budget_only_counts_over_the_server() {
        let budget = Some(Budget { edge: 1280, fps: 20, kbps: 900 });
        let relay = Line { tier: Tier::Relay, budget, ..Default::default() };
        assert_eq!(relay.picture(1920, 1080), Picture { width: 1280, height: 720, fps: 20, bitrate: 900_000 });
        let lan = Line { tier: Tier::Lan, budget, ..Default::default() };
        assert_eq!(lan.picture(1920, 1080).fps, 60);
    }

    #[test]
    fn the_other_side_can_ask_for_less() {
        let choice = Choice { mode: SAVING, edge: 1280, fps: 30, kbps: 1500 };
        let p = Line { tier: Tier::Lan, choice, ..Default::default() }.picture(1920, 1080);
        assert_eq!((p.width, p.height, p.fps), (1280, 720, 30));
        assert!(p.bitrate <= 1_500_000);
    }

    #[test]
    fn congestion_rises_slowly_and_falls_again() {
        let (mut c, t) = (Congestion::default(), Instant::now());
        c.hint(t);
        c.hint(t + Duration::from_millis(100));
        assert_eq!(c.level(t + Duration::from_millis(200)), 1);
        c.hint(t + Duration::from_millis(1200));
        assert_eq!(c.level(t + Duration::from_secs(2)), 2);
        assert_eq!(c.level(t + Duration::from_secs(10)), 1);
        assert_eq!(c.level(t + Duration::from_secs(19)), 0);
    }
}
