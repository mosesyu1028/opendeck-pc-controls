//! Pictures for keys (144x144) and knob screens (200x100), as SVG.

use crate::{
    audio::{AppVolume, Device},
    mdi,
    stats::{RED, Stat},
};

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

#[cfg(test)]
mod tests {
    use super::*;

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
    fn names_cannot_break_the_picture() {
        assert!(app_key("a<b & \"c\"", None, None, false).contains("a&lt;b &amp; &quot;c&quot;"));
    }
}
