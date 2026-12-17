# Luma v0.2.0 — Wallpaper and custom colors

Luma can now take its colors from your desktop wallpaper, or from a palette you build yourself.

## Downloads

- **Luma-0.2.0-Setup-x64.msi** — recommended graphical installer for the current user. No administrator rights are needed.
- **Luma-0.2.0-windows-x64.zip** — alternative package. Extract all files and run `Install.cmd`.
- **SHA256SUMS.txt** — SHA-256 checksums for these exact packages.

## New

- **Desktop wallpaper palette.** Every time Luma starts, each display extracts its dominant colors from its own wallpaper, including per-display wallpapers and slideshows. Colors are brightened so lines stay visible on dark pictures, and a solid-color background gives shades of that color. If the wallpaper cannot be read, Luma uses Original and records the reason in `Luma.log`.
- **Custom colors.** Choose 2 to 8 colors with the Windows color picker. Click a swatch to change it, use **+** and **−** to add or remove colors, and check the ring preview below the swatches. Your colors are kept when you switch to another palette.
- The settings window describes the selected palette and is slightly taller to make room for the color controls.

## Notes

- Wallpaper colors are read when the screensaver, its preview, or the desktop window starts. A wallpaper that changes while Luma runs is picked up at the next start.
- Existing preferences keep working unchanged. If you return to an older Luma version after selecting Desktop wallpaper or Custom colors, that version starts with default settings until you save new ones.

## Updating

Close Luma, its preview, and Windows Screen Saver Settings before updating.

- **Existing MSI installation:** run the new MSI. Appearance preferences are preserved.
- **Existing ZIP installation:** extract the new ZIP and run `Install.cmd`. ZIP scripts do not manage MSI-owned files or create an Installed Apps entry.
- **Old v0.1.0 Inno EXE installation → ZIP:** uninstall the old copy through Windows Installed Apps first, then install the ZIP. Appearance preferences are kept.

Open Windows Screen Saver Settings afterward to check your selection, preview, wait time and sign-in preference.

## Known MSI uninstall rollback limitation

The known limitation from v0.1.1 remains: if an MSI uninstall fails and rolls back, a later uninstall can report success while leaving files. Normal installation and removal tests pass; this release does not fix the rollback defect.

The tested recovery is to run the same MSI again to reinstall/repair, then retry removal. Keep the MSI if you need recovery. Do not manually delete Windows Installer registry entries. [Investigation and evidence](https://github.com/Ken5998/luma/blob/main/docs/MSI-RELEASE.md) · [Upstream report](https://github.com/wixtoolset/issues/issues/8574#issuecomment-6101186682).

Luma remains an independent MIT-licensed fork of Flux by Sander Melnikov. Appearance preferences in `%LOCALAPPDATA%\Luma\settings.json` are preserved.
