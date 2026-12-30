//! Readings shared by MSI Afterburner, and frame times shared by RivaTuner.
//! The layouts are from MAHMSharedMemory.h and RTSSSharedMemory.h in their SDK folders.

use crate::shared_memory::SharedMemory;
use std::{collections::VecDeque, sync::LazyLock};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};
use windows::Win32::System::SystemInformation::{
    GetTickCount, GlobalMemoryStatusEx, MEMORYSTATUSEX,
};

/// In MB.
static RAM: LazyLock<f32> = LazyLock::new(|| {
    let mut status = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    let _ = unsafe { GlobalMemoryStatusEx(&mut status) };
    status.ullTotalPhys as f32 / 1024.0 / 1024.0
});

/// Memory of the largest graphics card, in MB.
static VRAM: LazyLock<f32> = LazyLock::new(|| unsafe {
    let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() else {
        return 0.0;
    };
    (0..)
        .map_while(|i| factory.EnumAdapters1(i).ok())
        .filter_map(|adapter| adapter.GetDesc1().ok())
        .map(|adapter| adapter.DedicatedVideoMemory as f32 / 1024.0 / 1024.0)
        .fold(0.0, f32::max)
});

#[derive(Clone, Default, Debug)]
pub struct Readings {
    pub cpu_usage: Option<f32>,
    pub cpu_temperature: Option<f32>,
    pub cpu_power: Option<f32>,
    pub gpu_usage: Option<f32>,
    pub gpu_temperature: Option<f32>,
    pub gpu_power: Option<f32>,
    pub ram: Option<f32>,
    pub ram_total: f32,
    pub vram: Option<f32>,
    pub vram_total: f32,
}

impl Readings {
    /// CPU and GPU together. The rest of the PC does not report its power.
    pub fn power(&self) -> Option<f32> {
        Some(self.cpu_power? + self.gpu_power?)
    }
}

/// A single reading, as Afterburner names it.
#[derive(Clone, Debug)]
pub struct Sensor {
    pub name: String,
    pub unit: String,
    pub value: Option<f32>,
}

/// The main readings and every single one. Returns None while Afterburner is not running.
pub fn readings() -> Option<(Readings, Vec<Sensor>)> {
    const WHOLE_CPU: u32 = u32::MAX;
    const FIRST_GPU: u32 = 0;

    let memory = SharedMemory::open("MAHMSharedMemory", b"MAHM")?;
    let header = memory.u32(8)? as usize;
    let count = memory.u32(12)? as usize;
    let size = memory.u32(16)? as usize;

    let mut readings = Readings {
        ram_total: *RAM,
        vram_total: *VRAM,
        ..Default::default()
    };
    let mut sensors = Vec::new();
    for i in 0..count {
        let entry = header + i * size;
        // Readings that are not available are sent as the largest possible number.
        let value = memory.f32(entry + 1300).filter(|value| *value < 1e6);
        sensors.push(Sensor {
            name: memory.text(entry, 260)?,
            unit: memory.text(entry + 260, 260)?,
            value,
        });
        let device = memory.u32(entry + 1316)?;
        let source = memory.u32(entry + 1320)?;
        let reading = match (source, device) {
            (0x00, FIRST_GPU) => &mut readings.gpu_temperature,
            (0x30, FIRST_GPU) => &mut readings.gpu_usage,
            (0x31, FIRST_GPU) => &mut readings.vram,
            (0x61, FIRST_GPU) => &mut readings.gpu_power,
            (0x80, WHOLE_CPU) => &mut readings.cpu_temperature,
            (0x90, WHOLE_CPU) => &mut readings.cpu_usage,
            (0x100, WHOLE_CPU) => &mut readings.cpu_power,
            (0x91, _) => &mut readings.ram,
            _ => continue,
        };
        *reading = value;
    }
    Some((readings, sensors))
}

const BUFFER: usize = 1024;
const LONGEST_HISTORY: u64 = 60_000_000;

/// Frame times of the running game in microseconds, oldest first.
#[derive(Default)]
pub struct Frames {
    pub times: VecDeque<u32>,
    pub rivatuner_running: bool,
    total: u64,
    process: u32,
    position: usize,
}

impl Frames {
    /// Add the frames since the last update.
    pub fn update(&mut self) {
        let memory = SharedMemory::open("RTSSSharedMemoryV2", b"RTSS");
        self.rivatuner_running = memory.is_some();
        if memory.and_then(|memory| self.read(&memory)).is_none() {
            *self = Self {
                rivatuner_running: self.rivatuner_running,
                ..Default::default()
            };
        }
    }

    /// Average over the last second.
    pub fn fps(&self) -> Option<f32> {
        let (mut total, mut count) = (0, 0);
        for time in self.times.iter().rev() {
            total += time;
            count += 1;
            if total >= 1_000_000 {
                break;
            }
        }
        (count > 0).then_some(count as f32 * 1e6 / total as f32)
    }

    /// 99% of the frames in the last minute were faster than this.
    pub fn low_fps(&self) -> Option<f32> {
        let mut times: Vec<_> = self.times.iter().copied().collect();
        if times.len() < 100 {
            return None;
        }
        let index = times.len() * 99 / 100;
        let (_, time, _) = times.select_nth_unstable(index);
        Some(1e6 / *time as f32)
    }

    fn read(&mut self, memory: &SharedMemory) -> Option<()> {
        let game = find_game(memory)?;
        let process = memory.u32(game)?;
        let position = memory.u32(game + 5020)? as usize % BUFFER;
        let count = if process == self.process {
            (position + BUFFER - self.position) % BUFFER
        } else {
            self.times.clear();
            self.total = 0;
            BUFFER
        };
        for i in 0..count {
            let slot = (position + BUFFER - count + i) % BUFFER;
            let time = memory.u32(game + 924 + slot * 4)?;
            if time > 0 {
                self.times.push_back(time);
                self.total += u64::from(time);
            }
        }
        while self.total > LONGEST_HISTORY {
            self.total -= u64::from(self.times.pop_front()?);
        }
        self.process = process;
        self.position = position;
        Some(())
    }
}

/// Offset of the game in front, or else of the one that drew last.
fn find_game(memory: &SharedMemory) -> Option<usize> {
    let size = memory.u32(8)? as usize;
    let start = memory.u32(12)? as usize;
    let count = memory.u32(16)? as usize;
    let in_front = memory.u32(68)?;
    let now = unsafe { GetTickCount() };

    (0..count)
        .map(|i| start + i * size)
        .filter_map(|game| {
            let process = memory.u32(game)?;
            let draws = memory.u32(game + 264)? & 0xFFFF != 0;
            let age = now.wrapping_sub(memory.u32(game + 272)?) as i32;
            (process != 0 && draws && age < 2000).then_some((game, process == in_front, age))
        })
        .max_by_key(|(_, in_front, age)| (*in_front, -age))
        .map(|(game, ..)| game)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fps_and_low_fps() {
        let mut frames = Frames::default();
        assert_eq!((frames.fps(), frames.low_fps()), (None, None));
        frames.times = (0..1000)
            .map(|i| if i < 20 { 50_000 } else { 10_000 })
            .collect();
        assert_eq!((frames.fps(), frames.low_fps()), (Some(100.0), Some(20.0)));
    }
}
