use luma::palette::parse_hex;
use luma::settings::{ColorMode, ColorPreset};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// The palette menu: the built-in presets plus wallpaper and custom colors.
/// Serialized names of the presets are unchanged from earlier versions.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Palette {
    #[default]
    Original,
    Plasma,
    Poolside,
    Freedom,
    Aurora,
    /// Colors extracted from each display's wallpaper at startup.
    Wallpaper,
    /// The user's `customColors`.
    Custom,
}

impl Palette {
    fn preset(self) -> Option<ColorPreset> {
        match self {
            Palette::Original => Some(ColorPreset::Original),
            Palette::Plasma => Some(ColorPreset::Plasma),
            Palette::Poolside => Some(ColorPreset::Poolside),
            Palette::Freedom => Some(ColorPreset::Freedom),
            Palette::Aurora => Some(ColorPreset::Aurora),
            Palette::Wallpaper | Palette::Custom => None,
        }
    }
}

pub const MIN_CUSTOM_COLORS: usize = 2;
pub const MAX_CUSTOM_COLORS: usize = 8;

/// Starting point for the custom palette: a warm sunset ring.
pub const DEFAULT_CUSTOM_COLORS: [&str; 4] = ["#FF7A59", "#FFC15E", "#FF5C8A", "#8E6CFF"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Preferences {
    pub palette: Palette,
    /// `#RRGGBB` colors for the Custom palette, kept when another palette is
    /// selected so switching back restores them.
    pub custom_colors: Vec<String>,
    pub speed: u32,
    pub size: u32,
    pub quality: String,
    pub clock_enabled: bool,
    pub clock_monitor: String,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            palette: Palette::Original,
            custom_colors: DEFAULT_CUSTOM_COLORS.map(String::from).to_vec(),
            speed: 100,
            size: 100,
            quality: "Balanced".into(),
            clock_enabled: false,
            clock_monitor: "Primary".into(),
        }
    }
}

impl Preferences {
    pub fn parse(json: &str) -> Result<Self, String> {
        let prefs: Self = serde_json::from_str(json).map_err(|e| e.to_string())?;
        if ![50, 75, 100, 125, 150, 200].contains(&prefs.speed)
            || ![50, 75, 100, 125, 150, 200].contains(&prefs.size)
            || !["Low", "Balanced", "High"].contains(&prefs.quality.as_str())
            || prefs.clock_monitor.is_empty()
            || prefs.clock_monitor.len() > 64
            || !(MIN_CUSTOM_COLORS..=MAX_CUSTOM_COLORS).contains(&prefs.custom_colors.len())
            || prefs.custom_colors.iter().any(|c| parse_hex(c).is_none())
        {
            return Err("Unsupported preference value".into());
        }
        Ok(prefs)
    }

    /// Colors to render. `wallpaper` holds this display's wallpaper palette,
    /// if one could be read; without it the wallpaper choice shows Original.
    pub fn color_mode(&self, wallpaper: Option<&[[f32; 4]]>) -> ColorMode {
        match (self.palette.preset(), self.palette) {
            (Some(preset), _) => ColorMode::Preset(preset),
            (None, Palette::Custom) => ColorMode::Palette(
                self.custom_colors
                    .iter()
                    .filter_map(|c| parse_hex(c))
                    .collect(),
            ),
            (None, _) => wallpaper
                .filter(|colors| !colors.is_empty())
                .map(|colors| ColorMode::Palette(colors.to_vec()))
                .unwrap_or_default(),
        }
    }

    pub fn renderer_settings(&self, wallpaper: Option<&[[f32; 4]]>) -> luma::Settings {
        luma::Settings {
            color_mode: self.color_mode(wallpaper),
            overall_scale: self.size as f32 / 100.0,
            fluid_size: match self.quality.as_str() {
                "Low" => 64,
                "High" => 256,
                _ => 128,
            },
            ..Default::default()
        }
    }
}

pub fn path() -> Result<PathBuf, String> {
    std::env::var_os("LOCALAPPDATA")
        .map(|path| PathBuf::from(path).join("Luma").join("settings.json"))
        .ok_or_else(|| "The local application data folder is unavailable.".into())
}

pub fn load() -> Preferences {
    let result = path().and_then(|path| match std::fs::read_to_string(path) {
        Ok(json) => Preferences::parse(&json),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Preferences::default()),
        Err(error) => Err(error.to_string()),
    });
    match result {
        Ok(prefs) => prefs,
        Err(error) => {
            log::warn!("Cannot load preferences; using defaults: {error}");
            Preferences::default()
        }
    }
}

#[cfg(target_os = "windows")]
fn settings_command(script: &str, file: PathBuf) -> Result<std::process::Command, String> {
    use std::os::windows::process::CommandExt;
    // Embed the form so the installed .scr remains a standalone artifact.
    let powershell =
        PathBuf::from(std::env::var_os("SystemRoot").ok_or("SystemRoot is unavailable")?)
            .join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let mut command = std::process::Command::new(powershell);
    command
        .args(["-NoProfile", "-STA", "-NonInteractive", "-Command", script])
        .env("LUMA_SETTINGS_PATH", file)
        .creation_flags(0x08000000); // CREATE_NO_WINDOW: display only the settings form.
    Ok(command)
}

#[cfg(target_os = "windows")]
pub fn configure() -> Result<(), String> {
    let status = settings_command(include_str!("settings-form.ps1"), path()?)?
        .status()
        .map_err(|error| error.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err("The settings window could not be opened or completed.".into())
    }
}

#[cfg(not(target_os = "windows"))]
pub fn configure() -> Result<(), String> {
    Err("Settings are currently available on Windows only.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "windows")]
    #[test]
    #[ignore = "opens a Windows Forms settings panel"]
    fn embedded_settings_form_saves_and_cancels_through_the_production_launcher() {
        let directory =
            std::env::temp_dir().join(format!("luma-settings-test-{}", std::process::id()));
        let path = directory.join("settings.json");
        let script = include_str!("settings-form.ps1")
            .replace("param([switch]$TestMode)", "$TestMode = $true");
        let output = settings_command(&script, path.clone())
            .unwrap()
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let saved = Preferences::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved.palette, Palette::Plasma);
        assert_eq!(saved.custom_colors, ["#102030", "#405060", "#FFEEDD"]);
        assert_eq!(saved.speed, 150);
        assert_eq!(saved.size, 125);
        assert_eq!(saved.quality, "High");
        assert!(saved.clock_enabled);
        assert_eq!(saved.clock_monitor, "Primary");
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(directory).unwrap();
    }
    #[test]
    fn defaults_and_partial_files_preserve_original_rendering() {
        assert_eq!(Preferences::parse("{}").unwrap(), Preferences::default());
        let prefs = Preferences::parse(r#"{"palette":"Poolside"}"#).unwrap();
        assert_eq!(prefs.speed, 100);
        assert!(!prefs.clock_enabled);
        assert_eq!(prefs.clock_monitor, "Primary");
        assert_eq!(prefs.custom_colors, DEFAULT_CUSTOM_COLORS);
        assert_eq!(
            prefs.renderer_settings(None).color_mode,
            ColorMode::Preset(ColorPreset::Poolside)
        );
        assert_eq!(
            prefs.renderer_settings(None).fluid_size,
            luma::Settings::default().fluid_size
        );
    }
    #[test]
    fn existing_palette_names_keep_their_serialized_form() {
        for (name, preset) in [
            ("Original", ColorPreset::Original),
            ("Plasma", ColorPreset::Plasma),
            ("Poolside", ColorPreset::Poolside),
            ("Freedom", ColorPreset::Freedom),
            ("Aurora", ColorPreset::Aurora),
        ] {
            let prefs = Preferences::parse(&format!(r#"{{"palette":"{name}"}}"#)).unwrap();
            assert_eq!(prefs.color_mode(None), ColorMode::Preset(preset));
            assert!(serde_json::to_string(&prefs)
                .unwrap()
                .contains(&format!(r#""palette":"{name}""#)));
        }
    }
    #[test]
    fn custom_palette_renders_the_saved_colors_in_order() {
        let prefs = Preferences::parse(
            r##"{"palette":"Custom","customColors":["#FF0000","#00ff80","#0000FF"]}"##,
        )
        .unwrap();
        assert_eq!(
            prefs.color_mode(Some(&[[0.5, 0.5, 0.5, 1.0]])),
            ColorMode::Palette(vec![
                [1.0, 0.0, 0.0, 1.0],
                [0.0, 1.0, 128.0 / 255.0, 1.0],
                [0.0, 0.0, 1.0, 1.0],
            ])
        );
    }
    #[test]
    fn wallpaper_palette_uses_the_display_colors_or_falls_back_to_original() {
        let prefs = Preferences::parse(r#"{"palette":"Wallpaper"}"#).unwrap();
        let colors = [[0.2, 0.3, 0.9, 1.0], [0.9, 0.5, 0.2, 1.0]];
        assert_eq!(
            prefs.renderer_settings(Some(&colors)).color_mode,
            ColorMode::Palette(colors.to_vec())
        );
        assert_eq!(
            prefs.color_mode(None),
            ColorMode::Preset(ColorPreset::Original)
        );
        assert_eq!(
            prefs.color_mode(Some(&[])),
            ColorMode::Preset(ColorPreset::Original)
        );
    }
    #[test]
    fn rejects_corrupt_or_out_of_range_preferences() {
        for value in [
            "not json",
            r#"{"speed":0}"#,
            r#"{"size":10000}"#,
            r#"{"quality":"Ultra"}"#,
            r#"{"palette":"Unknown"}"#,
            r#"{"speed":null}"#,
            r##"{"customColors":["#FF0000"]}"##,
            r##"{"customColors":["#FF0000","red"]}"##,
            r##"{"customColors":["#FF0000","#00FF00","#0000FF","#FF0000","#00FF00","#0000FF","#FF0000","#00FF00","#0000FF"]}"##,
            r#"{"customColors":null}"#,
        ] {
            assert!(Preferences::parse(value).is_err());
        }
    }
    #[test]
    fn round_trip_maps_user_choices_without_changing_base_units() {
        let prefs = Preferences {
            palette: Palette::Custom,
            custom_colors: vec!["#123456".into(), "#ABCDEF".into()],
            speed: 150,
            size: 200,
            quality: "High".into(),
            clock_enabled: true,
            clock_monitor: "Primary".into(),
        };
        let reloaded = Preferences::parse(&serde_json::to_string(&prefs).unwrap()).unwrap();
        assert_eq!(reloaded, prefs);
        let settings = reloaded.renderer_settings(None);
        assert_eq!(settings.fluid_size, 256);
        assert_eq!(settings.overall_scale, 2.0);
        assert_eq!(settings.line_width, luma::Settings::default().line_width);
    }
}
