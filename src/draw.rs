//! Pictures for keys (144x144) and knob screens (200x100), as SVG.

use crate::{
    audio::{AppVolume, Device},
    mdi,
};

const SELECTED: &str = "#00A2FF";
const GRAY: &str = "#A0A0A0";
const AUDIO: &str = "#55D6FF";
/// Red of Catppuccin Latte. The lighter reds look pink on the knob lights.
const RED: &str = "#D20F39";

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_cannot_break_the_picture() {
        assert!(app_key("a<b & \"c\"", None, None, false).contains("a&lt;b &amp; &quot;c&quot;"));
    }
}
