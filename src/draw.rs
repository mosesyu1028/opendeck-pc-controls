//! Pictures for keys (144x144) and knob screens (200x100), as SVG.

use crate::{
    audio::{AppVolume, Device},
    mdi,
    stats::{GAME, RED, Stat},
};
use std::collections::VecDeque;

const SELECTED: &str = "#00A2FF";
const GRAY: &str = "#A0A0A0";
const AUDIO: &str = "#55D6FF";

pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// OpenDeck draws knob screens with its own fonts, so those get Noto Sans.
fn picture(width: u32, height: u32, content: &str) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" width="{width}" height="{height}" font-family="'Segoe UI', 'Noto Sans'" font-weight="600" fill="#FFFFFF"><rect width="{width}" height="{height}" fill="#000000"/>{content}</svg>"##
    )
}

fn icon(path: &str, x: i32, y: i32, size: i32, color: &str) -> String {
    let scale = size as f32 / 24.0;
    format!(r#"<path transform="translate({x} {y}) scale({scale})" fill="{color}" d="{path}"/>"#)
}

/// Icon of the speaker or microphone knob.
pub fn audio_icon(device: Device, muted: bool) -> String {
    let path = match device {
        Device::Speakers => mdi::VOLUME_HIGH,
        Device::Microphone => mdi::MICROPHONE,
    };
    picture(
        48,
        48,
        &icon(path, 4, 4, 40, if muted { RED } else { AUDIO }),
    )
}

/// Icons that a device key can have.
fn device_icon(name: &str, kind: Device) -> &'static str {
    match name {
        "speaker" => mdi::SPEAKER,
        "headphones" => mdi::HEADPHONES,
        "headset" => mdi::HEADSET,
        "monitor" => mdi::MONITOR,
        "webcam" => mdi::WEBCAM,
        "microphone" => mdi::MICROPHONE,
        _ => match kind {
            Device::Speakers => mdi::VOLUME_HIGH,
            Device::Microphone => mdi::MICROPHONE,
        },
    }
}

/// A speaker or microphone. It is gray while it is not connected.
pub fn device_key(
    name: &str,
    icon_name: &str,
    kind: Device,
    in_use: bool,
    connected: bool,
) -> String {
    let mut content = if in_use { ring() } else { String::new() };
    let color = if connected { AUDIO } else { GRAY };
    content += &icon(device_icon(icon_name, kind), 42, 14, 60, color);

    let rows = two_rows(name);
    let longest = rows
        .iter()
        .map(|row| row.chars().count())
        .max()
        .unwrap_or(1);
    let size = (124.0 / longest.max(1) as f32 / 0.56)
        .clamp(13.0, if rows.len() == 1 { 28.0 } else { 23.0 });
    let first = if rows.len() == 1 { 114.0 } else { 100.0 };
    let color = if connected { "#FFFFFF" } else { GRAY };
    for (i, row) in rows.iter().enumerate() {
        content += &format!(
            r#"<text x="72" y="{:.0}" text-anchor="middle" font-size="{size:.0}" fill="{color}">{}</text>"#,
            first + i as f32 * 25.0,
            escape(row)
        );
    }
    picture(144, 144, &content)
}

/// Break a long name at the space closest to its middle.
fn two_rows(name: &str) -> Vec<&str> {
    let half = name.len() / 2;
    let space = name
        .match_indices(' ')
        .map(|(i, _)| i)
        .min_by_key(|i| i.abs_diff(half));
    match space {
        Some(i) if name.chars().count() > 10 => vec![&name[..i], &name[i + 1..]],
        _ => vec![name],
    }
}

fn ring() -> String {
    format!(
        r#"<rect x="4" y="4" width="136" height="136" rx="18" fill="{SELECTED}" fill-opacity="0.3" stroke="{SELECTED}" stroke-width="7"/>"#
    )
}

/// Icon for the app knob while no app is picked.
pub fn no_app_icon() -> String {
    picture(48, 48, &icon(mdi::APPLICATION, 4, 4, 40, GRAY))
}

/// An app with its volume. It is dimmed while it has no volume to change.
pub fn app_key(
    name: &str,
    app_icon: Option<&str>,
    volume: Option<&AppVolume>,
    selected: bool,
) -> String {
    let muted = volume.is_some_and(|volume| volume.muted);
    let opacity = if volume.is_none() || muted { 0.4 } else { 1.0 };
    let mut content = String::new();
    if selected {
        content += &ring();
    }
    content += &match app_icon {
        Some(image) => format!(
            r#"<image x="36" y="16" width="72" height="72" opacity="{opacity}" href="{image}"/>"#
        ),
        None => icon(mdi::APPLICATION, 36, 16, 72, GRAY),
    };
    if muted {
        content += &icon(mdi::VOLUME_OFF, 78, 54, 40, RED);
    }
    let text = match volume {
        Some(volume) => format!("{}%", volume.volume),
        None => escape(name),
    };
    let size = if volume.is_some() { 32 } else { 24 };
    let color = if volume.is_some() { "#FFFFFF" } else { GRAY };
    content += &format!(
        r#"<text x="72" y="123" text-anchor="middle" font-size="{size}" fill="{color}">{text}</text>"#
    );
    picture(144, 144, &content)
}

pub fn reading_key(stat: &Stat) -> String {
    let Stat { label, color, .. } = stat;
    let unit = if stat.value.is_some() {
        stat.unit.as_str()
    } else {
        ""
    };
    let mut content = icon(stat.icon, 8, 10, 34, color);
    // Long names and numbers get smaller text.
    let fit = |characters: usize, space: f32, largest: f32| {
        (space / characters.max(1) as f32 / 0.58).clamp(9.0, largest)
    };
    let label_size = fit(label.chars().count(), 92.0, 27.0);
    let label = escape(label);
    let size = fit(stat.text().len(), 100.0, 50.0);
    let unit = escape(unit);
    content += &format!(
        r#"<text x="48" y="37" font-size="{label_size:.0}" fill="{color}">{label}</text><text x="72" y="98" text-anchor="middle" font-size="{size:.0}">{}<tspan font-size="24" dx="3">{unit}</tspan></text>"#,
        stat.text(),
    );
    if let Some(most) = stat.most {
        let width = 120.0 * (stat.value.unwrap_or(0.0) / most).clamp(0.0, 1.0);
        content += &format!(
            r##"<rect x="12" y="118" width="120" height="10" rx="5" fill="#333333"/><rect x="12" y="118" width="{width:.0}" height="10" rx="5" fill="{color}"/>"##
        );
    }
    picture(144, 144, &content)
}

/// One line of a graph, with a value for every second and the newest first.
pub struct Line {
    pub stat: Stat,
    pub color: String,
    pub values: Vec<Option<f32>>,
}

impl Line {
    fn text(&self, x: u32, y: u32, size: f32, anchor: &str) -> String {
        let (label, value) = (escape(&self.stat.label), self.stat.text());
        let unit = if self.stat.value.is_some() {
            escape(&self.stat.unit)
        } else {
            String::new()
        };
        let color = &self.color;
        format!(
            r#"<text x="{x}" y="{y}" font-size="{size:.0}" text-anchor="{anchor}" fill="{color}">{label} {value}{unit}</text>"#
        )
    }

    fn text_length(&self) -> usize {
        [&self.stat.label, &self.stat.text(), &self.stat.unit]
            .map(|text| text.chars().count())
            .iter()
            .sum::<usize>()
            + 1
    }

    /// The end of the scale is a round number, unless the stat has a fixed one.
    fn most(&self) -> f32 {
        self.stat.most.unwrap_or_else(|| {
            let highest = self.values.iter().flatten().copied().fold(0.0, f32::max);
            let power = 10_f32.powf(highest.max(1.0).log10().floor());
            let steps = [1.0, 2.0, 5.0, 10.0].map(|step| step * power);
            steps
                .into_iter()
                .find(|most| highest <= *most)
                .unwrap_or(highest)
        })
    }

    fn draw(&self, seconds: usize, most: Option<f32>, width: f32, top: f32, bottom: f32) -> String {
        let most = most.unwrap_or_else(|| self.most()).max(0.001);
        // Long histories get one point per pixel, with the highest value.
        let group = seconds.div_ceil(width as usize);
        let step = width * group as f32 / (seconds - 1).max(1) as f32;
        let points: Vec<_> = self
            .values
            .chunks(group)
            .enumerate()
            .filter_map(|(i, values)| {
                let value = values.iter().flatten().copied().reduce(f32::max)?;
                let y = bottom - (bottom - top) * (value / most).clamp(0.0, 1.0);
                Some(format!("{:.1},{y:.1}", width - i as f32 * step))
            })
            .collect();
        if points.len() < 2 {
            return String::new();
        }
        format!(
            r#"<polyline fill="none" stroke="{}" stroke-width="2.5" stroke-linejoin="round" points="{}"/>"#,
            self.color,
            points.join(" ")
        )
    }
}

/// Graph of one or two stats, for a key or a knob screen.
pub fn graph(lines: &[Line], seconds: usize, most: Option<f32>, on_key: bool) -> String {
    let (width, height) = if on_key { (144, 144) } else { (200, 100) };
    // Long names get smaller text.
    let fit = |characters: usize, space: f32, largest: f32| {
        (space / characters as f32 / 0.58).clamp(9.0, largest)
    };
    let (texts, top) = match lines {
        [] => return message("Pick a stat", on_key),
        [line] if on_key => {
            let unit = if line.stat.value.is_some() {
                escape(&line.stat.unit)
            } else {
                String::new()
            };
            let size = fit(line.stat.label.chars().count(), 128.0, 24.0);
            let text = format!(
                r#"<text x="8" y="27" font-size="{size:.0}" fill="{}">{}</text><text x="8" y="62" font-size="34">{}<tspan font-size="19" dx="2">{unit}</tspan></text>"#,
                line.color,
                escape(&line.stat.label),
                line.stat.text(),
            );
            (text, 74)
        }
        lines if on_key => {
            let rows = lines.iter().zip([27, 54]);
            let text = rows
                .map(|(line, y)| line.text(8, y, fit(line.text_length(), 128.0, 24.0), "start"));
            (text.collect(), 66)
        }
        [line] => (
            line.text(6, 23, fit(line.text_length(), 188.0, 20.0), "start"),
            34,
        ),
        lines => {
            let length = lines.iter().map(Line::text_length).max().unwrap_or(1);
            let size = fit(length, 92.0, 20.0);
            if size < 14.0 {
                let rows = lines.iter().zip([17, 36]);
                let size = fit(length, 188.0, 17.0);
                (
                    rows.map(|(line, y)| line.text(6, y, size, "start"))
                        .collect(),
                    44,
                )
            } else {
                let sides = lines.iter().zip([(6, "start"), (194, "end")]);
                (
                    sides
                        .map(|(line, (x, anchor))| line.text(x, 23, size, anchor))
                        .collect(),
                    34,
                )
            }
        }
    };
    let bottom = height - 4;
    let mut content =
        format!(r##"<path stroke="#333333" d="M0 {top}H{width}M0 {bottom}H{width}"/>{texts}"##);
    for line in lines {
        content += &line.draw(seconds, most, width as f32, top as f32, bottom as f32);
    }
    picture(width, height, &content)
}

const TOP: f32 = 34.0;
const BOTTOM: f32 = 96.0;

fn height(share: f32) -> f32 {
    BOTTOM - (BOTTOM - TOP) * share.clamp(0.0, 1.0)
}

/// The longest frame time in ms for each pixel, so single slow frames stay visible.
fn frame_columns(times: &VecDeque<u32>, width: usize, seconds: u32) -> Vec<f32> {
    let pixel = seconds as f32 * 1e6 / width as f32;
    let mut columns = Vec::new();
    let mut age = 0.0;
    for time in times.iter().rev() {
        let time = *time as f32;
        let first = (age / pixel) as usize;
        age += time;
        for column in first..=((age / pixel) as usize).min(width) {
            if column == columns.len() {
                columns.push(0.0);
            }
            columns[column] = f32::max(columns[column], time / 1000.0);
        }
        if columns.len() > width {
            break;
        }
    }
    columns
}

/// Average frame time in ms over the last `seconds`.
fn average(times: &VecDeque<u32>, seconds: u32) -> f32 {
    let (mut total, mut count) = (0.0, 0.0);
    for time in times.iter().rev() {
        total += *time as f32 / 1000.0;
        count += 1.0;
        if total >= seconds as f32 * 1000.0 {
            break;
        }
    }
    total / f32::max(count, 1.0)
}

/// One part of a frame time graph that is spread over `parts` knob screens.
pub fn frame_graph(times: &VecDeque<u32>, seconds: u32, part: usize, parts: usize) -> String {
    let width = 200 * parts;
    let columns = frame_columns(times, width, seconds);
    let slowest = columns.iter().copied().fold(0.0, f32::max);
    let average = average(times, seconds);
    let scale = [10.0, 20.0, 40.0, 60.0, 100.0, 200.0, 500.0]
        .into_iter()
        .find(|scale| slowest <= *scale)
        .unwrap_or(1000.0);

    let points: Vec<_> = columns
        .iter()
        .enumerate()
        .map(|(i, time)| format!("{},{:.1}", width - i.min(width), height(time / scale)))
        .collect();
    let points = points.join(" ");
    let end = width - columns.len().saturating_sub(1).min(width);
    let mut content = format!(
        r##"<g transform="translate(-{} 0)"><path stroke="#333333" d="M0 {TOP}H{width}M0 {BOTTOM}H{width}"/><polygon fill="{GAME}" fill-opacity="0.25" points="{width},{BOTTOM} {points} {end},{BOTTOM}"/><polyline fill="none" stroke="{GAME}" stroke-width="2" stroke-linejoin="round" points="{points}"/></g>"##,
        200 * part,
    );
    if part == 0 {
        content += &format!(
            r#"<text x="6" y="23" font-size="18">Frametime <tspan fill="{GRAY}">{seconds} s</tspan></text>"#
        );
    }
    if part == parts - 1 && parts > 1 {
        content += &format!(
            r#"<text x="194" y="23" font-size="18" text-anchor="end">{average:.1} <tspan fill="{GRAY}">max</tspan> {slowest:.1} <tspan fill="{GRAY}">ms</tspan></text>"#
        );
    }
    picture(200, 100, &content)
}

pub fn message(text: &str, on_key: bool) -> String {
    let (width, height) = if on_key { (144, 144) } else { (200, 100) };
    let (x, y) = (width / 2, height / 2 + 6);
    let text = escape(text);
    picture(
        width,
        height,
        &format!(
            r#"<text x="{x}" y="{y}" font-size="20" text-anchor="middle" fill="{GRAY}">{text}</text>"#
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(values: Vec<Option<f32>>, most: Option<f32>) -> Line {
        let stat = crate::stats::Sources::default().stat("cpu_power").unwrap();
        Line {
            stat: Stat { most, ..stat },
            color: "#FFFFFF".into(),
            values,
        }
    }

    #[test]
    fn scale_ends_at_a_round_number() {
        for (highest, most) in [
            (0.0, 1.0),
            (7.0, 10.0),
            (53.0, 100.0),
            (130.0, 200.0),
            (5291.0, 10000.0),
        ] {
            assert_eq!(line(vec![Some(highest), None], None).most(), most);
        }
        assert_eq!(line(vec![Some(7.0)], Some(100.0)).most(), 100.0);
    }

    #[test]
    fn long_graphs_stay_small_and_keep_spikes() {
        let mut values = vec![Some(10.0); 600];
        values[301] = Some(100.0);
        let drawn = line(values, Some(100.0)).draw(600, None, 144.0, 0.0, 100.0);
        assert!(drawn.matches(',').count() <= 145);
        assert!(drawn.contains(",0.0"));
        assert_eq!(
            line(vec![None; 60], None).draw(60, None, 144.0, 0.0, 100.0),
            ""
        );
    }

    #[test]
    fn long_names_break_near_the_middle() {
        assert_eq!(two_rows("HD 600"), ["HD 600"]);
        assert_eq!(
            two_rows("Logitech Webcam C925e"),
            ["Logitech", "Webcam C925e"]
        );
        assert_eq!(two_rows("Loudspeakers"), ["Loudspeakers"]);
        assert_eq!(
            two_rows("Écouteurs très longs"),
            ["Écouteurs", "très longs"]
        );
    }

    #[test]
    fn slow_frame_stays_visible() {
        let mut times = VecDeque::from(vec![5000; 2000]);
        times[1500] = 50000;
        let columns = frame_columns(&times, 400, 10);
        assert_eq!(columns.iter().copied().fold(0.0, f32::max), 50.0);
    }

    #[test]
    fn average_counts_every_frame_once() {
        let mut times = VecDeque::from(vec![50000; 10]);
        times.extend(vec![10000; 100]);
        assert_eq!(average(&times, 1), 10.0);
        assert_eq!(average(&VecDeque::new(), 1), 0.0);
    }

    #[test]
    fn graph_ends_where_the_frames_end() {
        let times = VecDeque::from(vec![10000; 100]);
        let columns = frame_columns(&times, 400, 10);
        assert!((40..=41).contains(&columns.len()), "{}", columns.len());
        assert!(frame_columns(&VecDeque::new(), 400, 10).is_empty());
    }

    #[test]
    fn one_long_frame_fills_the_graph() {
        let columns = frame_columns(&VecDeque::from(vec![30_000_000]), 400, 10);
        assert_eq!(columns.len(), 401);
    }

    #[test]
    fn names_cannot_break_the_picture() {
        assert!(app_key("a<b & \"c\"", None, None, false).contains("a&lt;b &amp; &quot;c&quot;"));
    }
}
