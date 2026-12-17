//! Colors for the "Desktop wallpaper" palette.
//!
//! Each display gets a palette extracted from its own wallpaper, read once
//! when Luma starts. Solid-color backgrounds produce shades of that color;
//! anything unreadable falls back to the Original colors.

use luma::palette;
use std::path::{Path, PathBuf};

pub type Palette = Vec<[f32; 4]>;

/// A display's bounds in physical desktop coordinates.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Bounds {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Bounds {
    pub fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self {
            left: x,
            top: y,
            right: x.saturating_add(width as i32),
            bottom: y.saturating_add(height as i32),
        }
    }

    fn contains(&self, x: i32, y: i32) -> bool {
        (self.left..self.right).contains(&x) && (self.top..self.bottom).contains(&y)
    }

    fn center(&self) -> (i32, i32) {
        (
            self.left + (self.right - self.left) / 2,
            self.top + (self.bottom - self.top) / 2,
        )
    }
}

/// What Windows reports about the desktop background.
#[derive(Clone, Debug, Default)]
pub struct Desktop {
    /// Per-display wallpaper files; an empty path means no picture there.
    pub displays: Vec<(Bounds, String)>,
    /// The single wallpaper reported by the classic API, if any.
    pub shared_path: Option<String>,
    /// Windows' own JPEG copy of the current wallpaper, readable for any
    /// source format (and for Spotlight, which reports no path).
    pub transcoded_path: Option<PathBuf>,
    /// The background color shown around or instead of a picture.
    pub background: Option<[u8; 3]>,
    /// The personalization setting is "Solid color".
    pub solid_color: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Source {
    File(PathBuf),
    Solid,
}

impl Desktop {
    /// Choose the wallpaper source for a display. `None` means the primary
    /// display, as used by the windowed and preview modes.
    fn source_for(&self, display: Option<Bounds>) -> Source {
        if self.solid_color {
            return Source::Solid;
        }
        let matched = match display {
            Some(bounds) => self
                .displays
                .iter()
                .find(|(b, _)| *b == bounds)
                .or_else(|| {
                    let (x, y) = bounds.center();
                    self.displays.iter().find(|(b, _)| b.contains(x, y))
                }),
            None => self.displays.iter().find(|(b, _)| b.contains(0, 0)),
        };
        let path = matched
            .map(|(_, path)| path.as_str())
            .or(self.shared_path.as_deref())
            .filter(|path| !path.trim().is_empty());
        match (path, &self.transcoded_path) {
            (Some(path), _) => Source::File(PathBuf::from(path)),
            (None, Some(transcoded)) => Source::File(transcoded.clone()),
            (None, None) => Source::Solid,
        }
    }

    fn palette_for(&self, source: &Source) -> Option<Palette> {
        let from_file = match source {
            Source::File(path) => read_palette(path).or_else(|| {
                // The original may use a format Luma does not decode (HEIC,
                // TIFF...); Windows keeps a JPEG copy of the current wallpaper.
                self.transcoded_path
                    .as_deref()
                    .filter(|transcoded| *transcoded != path.as_path())
                    .and_then(read_palette)
            }),
            Source::Solid => None,
        };
        from_file.or_else(|| {
            self.background
                .map(|rgb| palette::from_solid_color(rgb, palette::DEFAULT_COLOR_COUNT))
        })
    }

    /// One palette per display, decoding each distinct wallpaper only once.
    pub fn palettes(&self, displays: &[Option<Bounds>]) -> Vec<Option<Palette>> {
        let sources: Vec<Source> = displays.iter().map(|d| self.source_for(*d)).collect();
        let mut unique: Vec<&Source> = Vec::new();
        for source in &sources {
            if !unique.contains(&source) {
                unique.push(source);
            }
        }
        let decoded: Vec<(Source, Option<Palette>)> = std::thread::scope(|scope| {
            let jobs: Vec<_> = unique
                .iter()
                .map(|source| scope.spawn(|| ((*source).clone(), self.palette_for(source))))
                .collect();
            jobs.into_iter()
                .map(|job| job.join().unwrap_or((Source::Solid, None)))
                .collect()
        });
        sources
            .iter()
            .map(|source| {
                decoded
                    .iter()
                    .find(|(s, _)| s == source)
                    .and_then(|(_, palette)| palette.clone())
            })
            .collect()
    }
}

/// Read, downscale and extract a palette from an image file.
pub fn read_palette(path: &Path) -> Option<Palette> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => {
            log::warn!("Cannot read wallpaper {}: {error}", path.display());
            return None;
        }
    };
    let image = match image::load_from_memory(&bytes) {
        Ok(image) => image,
        Err(error) => {
            log::warn!("Cannot decode wallpaper {}: {error}", path.display());
            return None;
        }
    };
    let thumbnail = image.thumbnail(160, 160).to_rgba8();
    palette::from_image(&thumbnail, palette::DEFAULT_COLOR_COUNT)
}

/// Wallpaper palettes for the given displays, in order. Entries are `None`
/// where no colors could be determined; callers then use Original.
pub fn palettes(displays: &[Option<Bounds>]) -> Vec<Option<Palette>> {
    let started = std::time::Instant::now();
    let Some(desktop) = query_desktop() else {
        return vec![None; displays.len()];
    };
    log::info!("Desktop background: {desktop:?}");
    let palettes = desktop.palettes(displays);
    for (display, palette) in displays.iter().zip(&palettes) {
        log::info!(
            "Wallpaper colors for {display:?}: {:?}",
            palette
                .as_ref()
                .map(|p| p.iter().map(|c| palette::to_hex(*c)).collect::<Vec<_>>())
        );
    }
    log::info!("Wallpaper colors ready in {:?}", started.elapsed());
    palettes
}

#[cfg(target_os = "windows")]
fn query_desktop() -> Option<Desktop> {
    // Explorer answers IDesktopWallpaper; never let a stuck shell hold the
    // screensaver back. A late answer is dropped with its thread.
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(windows_desktop::query());
    });
    match rx.recv_timeout(std::time::Duration::from_secs(2)) {
        Ok(desktop) => Some(desktop),
        Err(_) => {
            log::warn!("Timed out reading the desktop wallpaper; using Original colors");
            None
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn query_desktop() -> Option<Desktop> {
    log::info!("Wallpaper colors are available on Windows only; using Original colors");
    None
}

#[cfg(target_os = "windows")]
mod windows_desktop {
    use super::{Bounds, Desktop};
    use std::path::PathBuf;
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{DesktopWallpaper, IDesktopWallpaper};

    /// Take ownership of a COM-allocated string.
    unsafe fn take(value: PWSTR) -> String {
        let text = unsafe { value.to_string() }.unwrap_or_default();
        unsafe { CoTaskMemFree(Some(value.0 as *const _)) };
        text
    }

    fn query_displays(desktop: &mut Desktop) -> windows::core::Result<()> {
        unsafe {
            let wallpaper: IDesktopWallpaper =
                CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
            if let Ok(color) = wallpaper.GetBackgroundColor() {
                let c = color.0;
                desktop.background = Some([c as u8, (c >> 8) as u8, (c >> 16) as u8]);
            }
            for index in 0..wallpaper.GetMonitorDevicePathCount()? {
                let Ok(id) = wallpaper.GetMonitorDevicePathAt(index) else {
                    continue;
                };
                let monitor = PCWSTR(id.0);
                // Detached displays stay in the list but have no bounds.
                let rect = wallpaper.GetMonitorRECT(monitor);
                let path = wallpaper.GetWallpaper(monitor).map(|p| take(p));
                let _ = take(id);
                if let (Ok(rect), Ok(path)) = (rect, path) {
                    let bounds = Bounds {
                        left: rect.left,
                        top: rect.top,
                        right: rect.right,
                        bottom: rect.bottom,
                    };
                    desktop.displays.push((bounds, path));
                }
            }
        }
        Ok(())
    }

    fn shared_path() -> Option<String> {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            SystemParametersInfoW, SPI_GETDESKWALLPAPER,
        };
        let mut buffer = [0u16; 1024];
        let ok = unsafe {
            SystemParametersInfoW(
                SPI_GETDESKWALLPAPER,
                buffer.len() as u32,
                buffer.as_mut_ptr().cast(),
                0,
            )
        };
        let len = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
        (ok != 0 && len > 0).then(|| String::from_utf16_lossy(&buffer[..len]))
    }

    /// Windows 10/11 personalization: 0 picture, 1 solid color, 2 slideshow,
    /// 3 Spotlight. Missing on older systems.
    fn background_type() -> Option<u32> {
        use windows_sys::Win32::System::Registry::{
            RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD,
        };
        let key: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Wallpapers\0"
            .encode_utf16()
            .collect();
        let value: Vec<u16> = "BackgroundType\0".encode_utf16().collect();
        let mut data = 0u32;
        let mut size = std::mem::size_of::<u32>() as u32;
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_DWORD,
                std::ptr::null_mut(),
                (&mut data as *mut u32).cast(),
                &mut size,
            )
        };
        (status == 0).then_some(data)
    }

    pub fn query() -> Desktop {
        let mut desktop = Desktop {
            shared_path: shared_path(),
            transcoded_path: std::env::var_os("APPDATA")
                .map(|appdata| {
                    PathBuf::from(appdata).join("Microsoft\\Windows\\Themes\\TranscodedWallpaper")
                })
                .filter(|path| path.is_file()),
            solid_color: background_type() == Some(1),
            ..Desktop::default()
        };
        let initialized = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
        if let Err(error) = query_displays(&mut desktop) {
            log::warn!("IDesktopWallpaper is unavailable: {error}");
        }
        if initialized {
            unsafe { CoUninitialize() };
        }
        desktop
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    fn left() -> Bounds {
        Bounds::new(0, 0, 2560, 1440)
    }
    fn right() -> Bounds {
        Bounds::new(2560, -200, 1920, 1080)
    }

    fn write_image(dir: &Path, name: &str, rgb: [u8; 3]) -> String {
        let path = dir.join(name);
        // Windows' transcoded copy has no extension: name the format.
        RgbaImage::from_pixel(32, 20, Rgba([rgb[0], rgb[1], rgb[2], 255]))
            .save_with_format(&path, image::ImageFormat::Png)
            .unwrap();
        path.to_string_lossy().into_owned()
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("luma-wallpaper-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn each_display_uses_its_own_wallpaper_and_preview_uses_the_primary() {
        let dir = temp_dir("per-display");
        let red = write_image(&dir, "red.png", [210, 30, 30]);
        let blue = write_image(&dir, "blue.png", [30, 50, 210]);
        let desktop = Desktop {
            displays: vec![(left(), red), (right(), blue)],
            ..Desktop::default()
        };
        let palettes = desktop.palettes(&[Some(right()), Some(left()), None]);
        let reddest = |p: &Palette| p.iter().map(|c| c[0] - c[2]).fold(f32::MIN, f32::max);
        let right_palette = palettes[0].as_ref().unwrap();
        let left_palette = palettes[1].as_ref().unwrap();
        assert!(reddest(left_palette) > 0.3, "{left_palette:?}");
        assert!(reddest(right_palette) < 0.0, "{right_palette:?}");
        assert_eq!(palettes[2], palettes[1]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn shifted_bounds_match_by_center_and_unknown_displays_use_the_shared_path() {
        let desktop = Desktop {
            displays: vec![(left(), "a.jpg".into())],
            shared_path: Some("shared.jpg".into()),
            ..Desktop::default()
        };
        // Same display reported with a taskbar-sized difference.
        assert_eq!(
            desktop.source_for(Some(Bounds::new(0, 0, 2560, 1400))),
            Source::File("a.jpg".into())
        );
        assert_eq!(
            desktop.source_for(Some(right())),
            Source::File("shared.jpg".into())
        );
    }

    #[test]
    fn empty_paths_use_the_transcoded_copy_unless_the_background_is_solid() {
        let mut desktop = Desktop {
            displays: vec![(left(), String::new())],
            transcoded_path: Some("TranscodedWallpaper".into()),
            background: Some([0, 99, 177]),
            ..Desktop::default()
        };
        assert_eq!(
            desktop.source_for(Some(left())),
            Source::File("TranscodedWallpaper".into())
        );
        desktop.solid_color = true;
        assert_eq!(desktop.source_for(Some(left())), Source::Solid);
        let palette = desktop.palettes(&[Some(left())])[0].clone().unwrap();
        assert!(palette.iter().all(|c| c[2] > c[0]), "{palette:?}");
    }

    #[test]
    fn unreadable_wallpapers_fall_back_to_the_transcoded_copy_then_the_background() {
        let dir = temp_dir("fallback");
        let green = write_image(&dir, "TranscodedWallpaper", [30, 190, 60]);
        let broken = dir.join("photo.heic");
        std::fs::write(&broken, b"not an image").unwrap();
        let mut desktop = Desktop {
            displays: vec![(left(), broken.to_string_lossy().into_owned())],
            transcoded_path: Some(green.into()),
            ..Desktop::default()
        };
        let palette = desktop.palettes(&[Some(left())])[0].clone().unwrap();
        assert!(
            palette.iter().all(|c| c[1] > c[0] && c[1] > c[2]),
            "{palette:?}"
        );

        desktop.transcoded_path = None;
        assert_eq!(desktop.palettes(&[Some(left())]), vec![None]);
        desktop.background = Some([200, 40, 40]);
        assert!(desktop.palettes(&[Some(left())])[0].is_some());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
