//! Icons taken from the apps themselves, kept on disk for when an app is closed.

use crate::process;
use base64::{Engine, engine::general_purpose::STANDARD};
use image::{ImageFormat, RgbaImage, imageops};
use std::{
    collections::HashMap,
    fs,
    io::Cursor,
    path::PathBuf,
    sync::{LazyLock, Mutex},
};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits, ReleaseDC,
};
use windows::Win32::UI::Shell::SHDefExtractIconW;
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};
use windows::core::HSTRING;

const SIZE: u32 = 96;
static ICONS: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Default::default);

/// The icon as a data URL.
pub fn app_icon(app: &str, path: Option<&str>) -> Option<String> {
    if let Some(icon) = ICONS.lock().unwrap().get(app) {
        return Some(icon.clone());
    }
    let png = path
        .map(str::to_string)
        .or_else(|| process::find(app))
        .and_then(|path| extract(&path))
        .inspect(|png| save(app, png))
        .or_else(|| fs::read(file(app)?).ok())?;
    let icon = format!("data:image/png;base64,{}", STANDARD.encode(png));
    ICONS.lock().unwrap().insert(app.to_string(), icon.clone());
    Some(icon)
}

fn file(app: &str) -> Option<PathBuf> {
    // The name comes from the settings, so it must not point to another folder.
    if app.is_empty() || app.contains(['/', '\\', ':']) {
        return None;
    }
    let folder = std::env::current_exe().ok()?.parent()?.join("app-icons");
    Some(folder.join(format!("{app}.png")))
}

fn save(app: &str, png: &[u8]) {
    let Some(file) = file(app) else { return };
    let result = fs::create_dir_all(file.parent().unwrap()).and_then(|_| fs::write(file, png));
    if let Err(err) = result {
        log::warn!("Could not save the icon of {app}: {err}");
    }
}

fn extract(path: &str) -> Option<Vec<u8>> {
    let image = unsafe {
        let mut icon = HICON::default();
        SHDefExtractIconW(&HSTRING::from(path), 0, 0, Some(&mut icon), None, 256)
            .ok()
            .ok()?;
        let image = pixels(icon);
        let _ = DestroyIcon(icon);
        image?
    };
    let image = imageops::resize(&image, SIZE, SIZE, imageops::FilterType::Lanczos3);
    let mut png = Cursor::new(Vec::new());
    image.write_to(&mut png, ImageFormat::Png).ok()?;
    Some(png.into_inner())
}

unsafe fn pixels(icon: HICON) -> Option<RgbaImage> {
    unsafe {
        let mut info = ICONINFO::default();
        GetIconInfo(icon, &mut info).ok()?;
        let screen = GetDC(None);
        let mut bitmap = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                ..Default::default()
            },
            ..Default::default()
        };
        // The first call only fills in the size.
        GetDIBits(
            screen,
            info.hbmColor,
            0,
            0,
            None,
            &mut bitmap,
            DIB_RGB_COLORS,
        );
        let (width, height) = (bitmap.bmiHeader.biWidth, bitmap.bmiHeader.biHeight.abs());
        let mut data = vec![0u8; (width * height * 4) as usize];
        bitmap.bmiHeader.biHeight = -height;
        bitmap.bmiHeader.biBitCount = 32;
        bitmap.bmiHeader.biCompression = BI_RGB.0;
        let rows = GetDIBits(
            screen,
            info.hbmColor,
            0,
            height as u32,
            Some(data.as_mut_ptr().cast()),
            &mut bitmap,
            DIB_RGB_COLORS,
        );
        ReleaseDC(None, screen);
        let _ = DeleteObject(info.hbmColor.into());
        let _ = DeleteObject(info.hbmMask.into());
        if rows == 0 {
            return None;
        }
        for pixel in data.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        RgbaImage::from_raw(width as u32, height as u32, data)
    }
}
