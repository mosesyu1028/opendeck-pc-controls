//! What pressing and releasing a knob does to its mute.

use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

/// Faster than a hand can release a knob.
const INSTANT: Duration = Duration::from_millis(40);
/// How long to wait for a release that looks like another press.
const LONGEST_TOGGLE: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Every press switches the mute.
    Toggle,
    /// The mute is only switched while the knob is held.
    Hold,
    /// A short press works like toggle and a long one like hold.
    #[default]
    Latch,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MuteSettings {
    pub mode: Mode,
    /// Presses longer than this are not latched.
    pub seconds: f32,
}

impl Default for MuteSettings {
    fn default() -> Self {
        Self {
            mode: Mode::default(),
            seconds: 0.7,
        }
    }
}

impl MuteSettings {
    pub fn is_valid(&self) -> bool {
        (0.1..=10.0).contains(&self.seconds)
    }
}

/// Some decks send a full press when the knob goes down and another when it comes up,
/// so a press while the knob is already down is its release.
#[derive(Default)]
pub struct Knob {
    pressed: Option<Instant>,
}

impl Knob {
    /// Returns whether to switch the mute.
    pub fn down(&mut self, now: Instant, settings: MuteSettings) -> bool {
        let waited = self.pressed.map(|pressed| now - pressed);
        match waited {
            Some(held) if settings.mode != Mode::Toggle || held < LONGEST_TOGGLE => {
                self.release(held, settings)
            }
            _ => {
                self.pressed = Some(now);
                true
            }
        }
    }

    /// Returns whether to switch the mute.
    pub fn up(&mut self, now: Instant, settings: MuteSettings) -> bool {
        match self.pressed.map(|pressed| now - pressed) {
            Some(held) if held >= INSTANT => self.release(held, settings),
            _ => false,
        }
    }

    fn release(&mut self, held: Duration, settings: MuteSettings) -> bool {
        self.pressed = None;
        match settings.mode {
            Mode::Toggle => false,
            Mode::Hold => true,
            Mode::Latch => held.as_secs_f32() >= settings.seconds,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Presses the knob for each of the given times and returns the mute
    /// while it is held and after it is released.
    fn mutes(mode: Mode, holds: &[u64], real_release: bool) -> Vec<(bool, bool)> {
        let settings = MuteSettings {
            mode,
            ..Default::default()
        };
        let mut now = Instant::now();
        let (mut knob, mut muted) = (Knob::default(), false);
        let mut result = Vec::new();
        for hold in holds {
            muted ^= knob.down(now, settings);
            if !real_release {
                muted ^= knob.up(now + Duration::from_millis(2), settings);
            }
            let held = muted;
            now += Duration::from_millis(*hold);
            if !real_release {
                muted ^= knob.down(now, settings);
            }
            muted ^= knob.up(now + Duration::from_millis(2), settings);
            result.push((held, muted));
            now += Duration::from_millis(300);
        }
        result
    }

    #[test]
    fn modes_work_with_and_without_real_releases() {
        for real in [true, false] {
            assert_eq!(
                mutes(Mode::Toggle, &[150, 2000, 150], real),
                [(true, true), (false, false), (true, true)]
            );
            assert_eq!(
                mutes(Mode::Hold, &[150, 5000], real),
                [(true, false), (true, false)]
            );
            assert_eq!(
                mutes(Mode::Latch, &[150, 150, 2000, 150], real),
                [(true, true), (false, false), (true, false), (true, true)]
            );
        }
    }

    #[test]
    fn settings_have_defaults() {
        let settings: MuteSettings = serde_json::from_str("{}").unwrap();
        assert_eq!((settings.mode, settings.seconds), (Mode::Latch, 0.7));
        let settings: MuteSettings = serde_json::from_str(r#"{"mode":"hold"}"#).unwrap();
        assert_eq!((settings.mode, settings.seconds), (Mode::Hold, 0.7));
    }
}
