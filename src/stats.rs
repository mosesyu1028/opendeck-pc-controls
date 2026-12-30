//! Everything that a key or graph can show.

use crate::{
    mdi,
    sensors::{Frames, Readings, Sensor},
};
use std::collections::{HashMap, VecDeque};

pub const CPU: &str = "#3B9EFF";
pub const GPU: &str = "#76B900";
pub const MEMORY: &str = "#B388FF";
/// Red of Catppuccin Latte. The lighter reds look pink on the knob lights.
pub const RED: &str = "#D20F39";
/// Red of Catppuccin Mocha.
pub const POWER: &str = "#F38BA8";
pub const GAME: &str = "#FFB300";

/// Longest history that a graph can show.
pub const MOST_SECONDS: usize = 600;

/// Names for the settings pages.
pub const COMMON: [(&str, &str); 11] = [
    ("cpu_usage", "CPU usage"),
    ("cpu_temperature", "CPU temperature"),
    ("cpu_power", "CPU power"),
    ("gpu_usage", "GPU usage"),
    ("gpu_temperature", "GPU temperature"),
    ("gpu_power", "GPU power"),
    ("power", "CPU+GPU power"),
    ("ram", "RAM"),
    ("vram", "VRAM"),
    ("fps", "FPS"),
    ("low_fps", "FPS 1% low"),
];

/// Any single reading from Afterburner is known as "sensor:" and its name.
const SENSOR: &str = "sensor:";

#[derive(Clone, Debug, PartialEq)]
pub struct Stat {
    pub label: String,
    pub icon: &'static str,
    pub color: &'static str,
    pub value: Option<f32>,
    pub unit: String,
    pub decimals: usize,
    /// The end of the scale, if there is a fixed one.
    pub most: Option<f32>,
}

impl Stat {
    pub fn text(&self) -> String {
        match self.value {
            Some(value) => format!("{value:.*}", self.decimals),
            None => "–".into(),
        }
    }
}

#[derive(Default)]
pub struct Sources {
    pub readings: Readings,
    pub sensors: Vec<Sensor>,
    pub frames: Frames,
}

impl Sources {
    pub fn stat(&self, id: &str) -> Option<Stat> {
        let r = &self.readings;
        let gb = |mb: Option<f32>| mb.map(|mb| mb / 1024.0);
        let (label, icon, color, value, unit, most) = match id {
            "cpu_usage" => ("CPU", mdi::CPU, CPU, r.cpu_usage, "%", Some(100.0)),
            "cpu_temperature" => (
                "CPU",
                mdi::THERMOMETER,
                CPU,
                r.cpu_temperature,
                "°C",
                Some(100.0),
            ),
            "cpu_power" => ("CPU", mdi::FLASH, CPU, r.cpu_power, "W", None),
            "gpu_usage" => ("GPU", mdi::GPU, GPU, r.gpu_usage, "%", Some(100.0)),
            "gpu_temperature" => (
                "GPU",
                mdi::THERMOMETER,
                GPU,
                r.gpu_temperature,
                "°C",
                Some(100.0),
            ),
            "gpu_power" => ("GPU", mdi::FLASH, GPU, r.gpu_power, "W", None),
            "power" => ("Power", mdi::FLASH, POWER, r.power(), "W", None),
            "ram" => (
                "RAM",
                mdi::MEMORY,
                MEMORY,
                gb(r.ram),
                "GB",
                gb(Some(r.ram_total)),
            ),
            "vram" => (
                "VRAM",
                mdi::GPU,
                MEMORY,
                gb(r.vram),
                "GB",
                gb(Some(r.vram_total)),
            ),
            "fps" => ("FPS", mdi::SPEEDOMETER, GAME, self.frames.fps(), "", None),
            "low_fps" => (
                "1% low",
                mdi::TRENDING_DOWN,
                GAME,
                self.frames.low_fps(),
                "",
                None,
            ),
            _ => return self.sensor(id),
        };
        Some(Stat {
            label: label.into(),
            icon,
            color,
            value,
            unit: unit.into(),
            decimals: usize::from(unit == "GB"),
            most,
        })
    }

    fn sensor(&self, id: &str) -> Option<Stat> {
        // Names can be typed in by hand.
        let name = id.strip_prefix(SENSOR)?.trim();
        let sensor = self
            .sensors
            .iter()
            .find(|sensor| sensor.name.eq_ignore_ascii_case(name));
        let name = sensor.map_or(name, |sensor| sensor.name.as_str());
        let unit = sensor.map(|sensor| sensor.unit.clone()).unwrap_or_default();
        Some(Stat {
            label: short_name(name).into(),
            icon: mdi::SPEEDOMETER,
            color: match name {
                _ if name.starts_with("CPU") => CPU,
                _ if name.starts_with("GPU") => GPU,
                _ if name.starts_with("Frame") => GAME,
                _ => MEMORY,
            },
            value: sensor.and_then(|sensor| sensor.value),
            decimals: if unit == "V" { 2 } else { 0 },
            most: matches!(unit.as_str(), "%" | "°C").then_some(100.0),
            unit,
        })
    }

    /// Every stat with its name, for the settings pages.
    pub fn choices(&self) -> Vec<(String, String)> {
        let common = COMMON.map(|(id, name)| (id.into(), name.into()));
        let sensors = self.sensors.iter();
        let sensors =
            sensors.map(|sensor| (format!("{SENSOR}{}", sensor.name), sensor.name.clone()));
        common.into_iter().chain(sensors).collect()
    }
}

/// The unit already tells these apart.
fn short_name(name: &str) -> &str {
    [" temperature", " usage", " clock", " power"]
        .iter()
        .find_map(|word| name.strip_suffix(word))
        .unwrap_or(name)
}

/// One value per second for every stat, so that a new graph starts filled.
#[derive(Default)]
pub struct History {
    values: HashMap<String, VecDeque<Option<f32>>>,
}

impl History {
    pub fn add(&mut self, sources: &Sources) {
        let mut now: HashMap<_, _> = sources
            .choices()
            .into_iter()
            .map(|(id, _)| (sources.stat(&id).and_then(|stat| stat.value), id))
            .map(|(value, id)| (id, value))
            .collect();
        // Sensors that are gone for now still move along.
        for (id, values) in &mut self.values {
            values.push_back(now.remove(id).flatten());
            if values.len() > MOST_SECONDS {
                values.pop_front();
            }
        }
        for (id, value) in now {
            self.values.insert(id, VecDeque::from([value]));
        }
    }

    /// Newest first.
    pub fn last(&self, id: &str, seconds: usize) -> Vec<Option<f32>> {
        let values = self.values.get(id);
        values.map_or(Vec::new(), |values| {
            values.iter().rev().take(seconds).copied().collect()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sources(value: Option<f32>) -> Sources {
        let mut sources = Sources::default();
        sources.readings.cpu_usage = value;
        sources.sensors = vec![Sensor {
            name: "CPU3 clock".into(),
            unit: "MHz".into(),
            value,
        }];
        sources
    }

    #[test]
    fn single_sensors_can_be_chosen() {
        let stat = sources(Some(5291.5)).stat("sensor:CPU3 clock").unwrap();
        assert_eq!((stat.text().as_str(), stat.unit.as_str()), ("5292", "MHz"));
        assert_eq!(
            (stat.label.as_str(), stat.color, stat.most),
            ("CPU3", CPU, None)
        );
        let stat = sources(Some(1.0)).stat("sensor: cpu3 CLOCK ").unwrap();
        assert_eq!(stat.value, Some(1.0));
        let stat = sources(None).stat("sensor:Gone").unwrap();
        assert_eq!((stat.text().as_str(), stat.unit.as_str()), ("–", ""));
        assert!(sources(None).stat("nothing").is_none());
    }

    #[test]
    fn every_choice_is_a_stat() {
        let sources = sources(None);
        for (id, _) in sources.choices() {
            assert!(sources.stat(&id).is_some(), "{id}");
        }
    }

    #[test]
    fn history_keeps_gaps_and_its_length() {
        let mut history = History::default();
        for value in [Some(1.0), None, Some(3.0)] {
            history.add(&sources(value));
        }
        assert_eq!(history.last("cpu_usage", 9), [Some(3.0), None, Some(1.0)]);
        assert_eq!(history.last("cpu_usage", 1), [Some(3.0)]);
        // A sensor that disappears leaves a gap.
        history.add(&Sources::default());
        assert_eq!(history.last("sensor:CPU3 clock", 2), [None, Some(3.0)]);
        for _ in 0..MOST_SECONDS {
            history.add(&sources(Some(2.0)));
        }
        assert_eq!(history.last("cpu_usage", 9999).len(), MOST_SECONDS);
    }
}
