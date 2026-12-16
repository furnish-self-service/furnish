//! The window's title and icon, and the macOS Dock icon, follow the branding: its name and logo,
//! else furnish's own. Windows shows the window icon in the title bar, taskbar and Alt+Tab. On
//! Linux, X11 taskbars show it; Wayland compositors and app menus take the icon from the installed
//! furnish.desktop and its per-user branding override. macOS windows have no icon; the Dock icon set here
//! lasts while furnish runs.

use std::{fs, path::{Path, PathBuf}, sync::Mutex, time::SystemTime};

use furnish::catalog;
use tauri::{AppHandle, Manager};

/// Pixels per side: Windows scales it down from Alt+Tab's largest size to the title bar's 16; the
/// Dock magnifies icons, at 2x on Retina screens.
const SIZE: u32 = if cfg!(target_os = "macos") { 512 } else { 256 };

/// The name and logo (with when it changed) shown, so the icon is only made again when they change.
type Key = (String, Option<(PathBuf, Option<SystemTime>)>);

static SHOWN: Mutex<Option<Key>> = Mutex::new(None);

/// Show the branding's name and logo, if they changed since the last call. Cheap otherwise.
pub fn refresh(app: &AppHandle, name: &str) {
    let Some(window) = app.get_webview_window("main") else { return };
    let logo = catalog::branding_logo().map(|p| {
        let modified = fs::metadata(&p).and_then(|m| m.modified()).ok();
        (p, modified)
    });
    let key = (name.to_string(), logo);
    let mut shown = SHOWN.lock().unwrap_or_else(|e| e.into_inner());
    if shown.as_ref() == Some(&key) {
        return;
    }
    if let Err(err) = window.set_title(name) {
        eprintln!("warning: can't change the window title: {err:#}");
    }
    let rgba = key.1.as_ref().and_then(|(path, _)| {
        render(path, cfg!(target_os = "macos"))
            .inspect_err(|err| eprintln!("warning: window icon: can't show the branding logo {}: {err:#}", path.display()))
            .ok()
    });
    #[cfg(not(target_os = "macos"))]
    {
        let icon = match &rgba {
            Some(rgba) => Some(tauri::image::Image::new(rgba, SIZE, SIZE)),
            None => app.default_window_icon().cloned(),
        };
        if let Some(icon) = icon
            && let Err(err) = window.set_icon(icon)
        {
            eprintln!("warning: can't change the window icon: {err:#}");
        }
    }
    #[cfg(target_os = "linux")]
    if let Err(err) = crate::desktop_entry::refresh(&glib::user_data_dir(), &glib::system_data_dirs(), name, rgba.as_deref()) {
        eprintln!("warning: can't update the desktop entry: {err:#}");
        return;
    }
    #[cfg(target_os = "macos")]
    dock::set(app, rgba);
    *shown = Some(key);
}

/// The logo as a SIZE x SIZE RGBA image. `inset`: on Apple's icon grid, where the artwork fills
/// 824 of 1024 points, centered; a logo filling the square looks larger than every other icon in
/// the Dock.
fn render(path: &Path, inset: bool) -> anyhow::Result<Vec<u8>> {
    if !inset {
        return crate::tray_icon::render_file(path, SIZE);
    }
    let inner = SIZE * 824 / 1024;
    let offset = (SIZE - inner) / 2;
    let art = crate::tray_icon::render_file(path, inner)?;
    let mut rgba = vec![0; (SIZE * SIZE * 4) as usize];
    for (y, row) in art.chunks_exact((inner * 4) as usize).enumerate() {
        let start = (((offset + y as u32) * SIZE + offset) * 4) as usize;
        rgba[start..start + row.len()].copy_from_slice(row);
    }
    Ok(rgba)
}

#[cfg(target_os = "macos")]
mod dock {
    use super::png;

    /// The Dock icon from SIZE x SIZE RGBA; `None`: the app bundle's icon again.
    pub fn set(app: &tauri::AppHandle, rgba: Option<Vec<u8>>) {
        let png = rgba.and_then(|rgba| png(&rgba).inspect_err(|err| eprintln!("warning: can't make the Dock icon: {err:#}")).ok());
        let _ = app.run_on_main_thread(move || {
            use objc2::{AllocAnyThread, MainThreadMarker};
            use objc2_app_kit::{NSApplication, NSImage};
            use objc2_foundation::NSData;
            let Some(mtm) = MainThreadMarker::new() else { return };
            let image = png.and_then(|png| NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(&png)));
            // SAFETY: on the main thread; nil restores the app's own icon.
            unsafe { NSApplication::sharedApplication(mtm).setApplicationIconImage(image.as_deref()) };
        });
    }

}

#[cfg(any(target_os = "macos", target_os = "linux"))]
pub(super) fn png(rgba: &[u8]) -> Result<Vec<u8>, png::EncodingError> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, SIZE, SIZE);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(rgba)?;
    writer.finish()?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED_SQUARE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10" fill="#f00"/></svg>"##;

    fn alpha(rgba: &[u8], x: u32, y: u32) -> u8 {
        rgba[((y * SIZE + x) * 4 + 3) as usize]
    }

    #[test]
    fn dock_icon_leaves_apples_margin() {
        let dir = tempfile::tempdir().unwrap();
        let logo = dir.path().join("logo.svg");
        fs::write(&logo, RED_SQUARE).unwrap();

        let full = render(&logo, false).unwrap();
        assert_eq!((alpha(&full, 0, 0), alpha(&full, SIZE - 1, SIZE - 1)), (255, 255));

        let inset = render(&logo, true).unwrap();
        assert_eq!(inset.len(), (SIZE * SIZE * 4) as usize);
        // 100 of 1024 points free on each side.
        let margin = SIZE * 100 / 1024;
        for (x, y) in [(0, 0), (margin - 1, SIZE / 2), (SIZE / 2, margin - 1), (SIZE - margin, SIZE / 2), (SIZE / 2, SIZE - margin)] {
            assert_eq!(alpha(&inset, x, y), 0, "transparent at {x},{y}");
        }
        for (x, y) in [(SIZE / 2, SIZE / 2), (margin + 1, SIZE / 2), (SIZE - margin - 2, SIZE / 2), (SIZE / 2, margin + 1)] {
            assert_eq!(&inset[((y * SIZE + x) * 4) as usize..][..4], [255, 0, 0, 255], "red at {x},{y}");
        }
    }
}
