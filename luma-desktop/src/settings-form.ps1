param([switch]$TestMode)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
[System.Windows.Forms.Application]::EnableVisualStyles()
$settingsPath = $env:LUMA_SETTINGS_PATH
if ([string]::IsNullOrWhiteSpace($settingsPath)) { throw 'The settings path is unavailable.' }
$defaultCustomColors = @('#FF7A59','#FFC15E','#FF5C8A','#8E6CFF')
$defaults = @{ palette = 'Original'; customColors = $defaultCustomColors; speed = 100; size = 100; quality = 'Balanced'; clockEnabled = $false; clockMonitor = 'Primary' }
$minCustomColors = 2
$maxCustomColors = 8
# Menu labels and their saved values; presets keep their historical names.
$paletteLabels = [ordered]@{
    'Original' = 'Original'; 'Plasma' = 'Plasma'; 'Poolside' = 'Poolside'; 'Freedom' = 'Freedom'; 'Aurora' = 'Aurora'
    'Desktop wallpaper' = 'Wallpaper'; 'Custom colors' = 'Custom'
}
function Test-CustomColors($colors) {
    $list = @($colors)
    if ($list.Count -lt $minCustomColors -or $list.Count -gt $maxCustomColors) { return $false }
    foreach ($color in $list) { if (-not ($color -is [string]) -or $color -notmatch '^#[0-9A-Fa-f]{6}$') { return $false } }
    return $true
}
$values = $defaults.Clone()
$warning = ''
if (Test-Path -LiteralPath $settingsPath) {
    try {
        $loaded = Get-Content -LiteralPath $settingsPath -Raw | ConvertFrom-Json
        foreach ($name in $defaults.Keys) {
            if ($loaded.PSObject.Properties.Name -contains $name) { $values[$name] = $loaded.$name }
        }
        if ($values.palette -notin @($paletteLabels.Values) -or
            -not (Test-CustomColors $values.customColors) -or
            $values.speed -notin @(50,75,100,125,150,200) -or
            $values.size -notin @(50,75,100,125,150,200) -or
            $values.quality -notin @('Low','Balanced','High')) { throw 'Invalid settings values.' }
    } catch {
        $values = $defaults.Clone()
        $warning = 'Saved settings could not be read. Defaults are shown; Save will replace the file.'
    }
}
$form = New-Object System.Windows.Forms.Form
$form.Text = 'Luma settings'
$form.StartPosition = 'CenterScreen'
$form.FormBorderStyle = 'FixedDialog'
$form.MaximizeBox = $false
$form.MinimizeBox = $false
$form.Font = New-Object System.Drawing.Font('Segoe UI', 10)
$form.AutoScaleMode = 'Dpi'
$form.ClientSize = New-Object System.Drawing.Size(460, 550)
$heading = New-Object System.Windows.Forms.Label
$heading.Text = 'Make Luma your own'
$heading.Font = New-Object System.Drawing.Font('Segoe UI', 15)
$heading.SetBounds(24, 18, 410, 35)
$form.Controls.Add($heading)
$controls = @{}
function Add-Choice($name, $labelText, $items, $top) {
    $label = New-Object System.Windows.Forms.Label
    $label.Text = $labelText
    $label.SetBounds(24, $top + 4, 165, 26)
    $combo = New-Object System.Windows.Forms.ComboBox
    $combo.Name = $name
    $combo.AccessibleName = $labelText
    $combo.DropDownStyle = 'DropDownList'
    $combo.SetBounds(200, $top, 232, 30)
    foreach ($item in $items) { [void]$combo.Items.Add([string]$item) }
    $form.Controls.Add($label)
    $form.Controls.Add($combo)
    $controls[$name] = $combo
}
Add-Choice 'palette' 'Color palette' @($paletteLabels.Keys) 70
# Palette details: editable swatches for custom colors, a note otherwise.
$customColors = New-Object 'System.Collections.Generic.List[string]'
$paletteNote = New-Object System.Windows.Forms.Label
$paletteNote.SetBounds(24, 112, 410, 70)
$form.Controls.Add($paletteNote)
$swatchPanel = New-Object System.Windows.Forms.Panel
$swatchPanel.SetBounds(24, 110, 320, 36)
$swatchPanel.AccessibleName = 'Custom colors'
$form.Controls.Add($swatchPanel)
$colorDialog = New-Object System.Windows.Forms.ColorDialog
$colorDialog.FullOpen = $true
$colorDialog.AnyColor = $true
$toolTip = New-Object System.Windows.Forms.ToolTip
function ConvertTo-Hex([System.Drawing.Color]$color) { '#{0:X2}{1:X2}{2:X2}' -f $color.R, $color.G, $color.B }
function Select-CustomColor([string]$initial) {
    $colorDialog.Color = [System.Drawing.ColorTranslator]::FromHtml($initial)
    if ($colorDialog.ShowDialog($form) -eq [System.Windows.Forms.DialogResult]::OK) { return (ConvertTo-Hex $colorDialog.Color) }
    return $null
}
$addColor = New-Object System.Windows.Forms.Button
$addColor.Text = '+'
$addColor.AccessibleName = 'Add color'
$addColor.SetBounds(356, 110, 36, 34)
$toolTip.SetToolTip($addColor, 'Add a color')
$form.Controls.Add($addColor)
$removeColor = New-Object System.Windows.Forms.Button
$removeColor.Text = [string][char]0x2212
$removeColor.AccessibleName = 'Remove last color'
$removeColor.SetBounds(396, 110, 36, 34)
$toolTip.SetToolTip($removeColor, 'Remove the last color')
$form.Controls.Add($removeColor)
$gradient = New-Object System.Windows.Forms.Panel
$gradient.SetBounds(24, 152, 408, 14)
$gradient.AccessibleName = 'Custom palette preview'
$form.Controls.Add($gradient)
$customHint = New-Object System.Windows.Forms.Label
$customHint.Text = "Click a color to change it. Use $minCustomColors to $maxCustomColors colors."
$customHint.SetBounds(24, 170, 410, 22)
$customHint.Font = New-Object System.Drawing.Font('Segoe UI', 8.5)
$form.Controls.Add($customHint)
$gradient.Add_Paint({
    param($sender, $paint)
    $ring = @($customColors | ForEach-Object { [System.Drawing.ColorTranslator]::FromHtml($_) })
    if ($ring.Count -lt 2 -or $sender.ClientRectangle.Width -le 0) { return }
    # The renderer wraps around, so the preview returns to the first color.
    $ring += $ring[0]
    $brush = New-Object System.Drawing.Drawing2D.LinearGradientBrush($sender.ClientRectangle, $ring[0], $ring[-1], [single]0)
    try {
        $blend = New-Object System.Drawing.Drawing2D.ColorBlend($ring.Count)
        $blend.Colors = [System.Drawing.Color[]]$ring
        $blend.Positions = [single[]]@(0..($ring.Count - 1) | ForEach-Object { $_ / ($ring.Count - 1) })
        $brush.InterpolationColors = $blend
        $paint.Graphics.FillRectangle($brush, $sender.ClientRectangle)
    } finally { $brush.Dispose() }
})
function Update-Swatches {
    foreach ($old in @($swatchPanel.Controls)) { $swatchPanel.Controls.Remove($old); $old.Dispose() }
    for ($i = 0; $i -lt $customColors.Count; $i++) {
        $swatch = New-Object System.Windows.Forms.Button
        $swatch.FlatStyle = 'Flat'
        $swatch.BackColor = [System.Drawing.ColorTranslator]::FromHtml($customColors[$i])
        $swatch.SetBounds($i * 40, 0, 34, 34)
        $swatch.Tag = $i
        $swatch.AccessibleName = "Color $($i + 1): $($customColors[$i])"
        $toolTip.SetToolTip($swatch, $customColors[$i])
        $swatch.Add_Click({
            $index = [int]$this.Tag
            $picked = Select-CustomColor $customColors[$index]
            if ($picked) { $customColors[$index] = $picked; Update-Swatches }
        })
        $swatchPanel.Controls.Add($swatch)
    }
    $addColor.Enabled = $customColors.Count -lt $maxCustomColors
    $removeColor.Enabled = $customColors.Count -gt $minCustomColors
    $gradient.Invalidate()
}
$addColor.Add_Click({
    if ($customColors.Count -ge $maxCustomColors) { return }
    $picked = Select-CustomColor $customColors[$customColors.Count - 1]
    if ($picked) { $customColors.Add($picked); Update-Swatches }
})
$removeColor.Add_Click({
    if ($customColors.Count -gt $minCustomColors) { $customColors.RemoveAt($customColors.Count - 1); Update-Swatches }
})
function Update-PaletteDetails {
    $palette = $paletteLabels[[string]$controls.palette.SelectedItem]
    $custom = $palette -eq 'Custom'
    foreach ($control in @($swatchPanel, $addColor, $removeColor, $gradient, $customHint)) { $control.Visible = $custom }
    $paletteNote.Visible = -not $custom
    $paletteNote.Text = switch ($palette) {
        'Wallpaper' { 'Each display takes its colors from its own wallpaper every time Luma starts. Solid-color backgrounds use shades of that color.' }
        'Original' { 'Colors follow the direction and speed of the flow. Choose Custom colors to define your own palette.' }
        default { 'A built-in palette. Choose Custom colors to define your own, or Desktop wallpaper to follow your background.' }
    }
}
$controls.palette.Add_SelectedIndexChanged({ Update-PaletteDetails })
Add-Choice 'speed' 'Animation speed (%)' @(50,75,100,125,150,200) 200
Add-Choice 'size' 'Line size (%)' @(50,75,100,125,150,200) 242
Add-Choice 'quality' 'Simulation quality' @('Low','Balanced','High') 284
$clock = New-Object System.Windows.Forms.CheckBox
$clock.Text = 'Show clock (24-hour, top center)'
$clock.AccessibleName = 'Show clock'
$clock.SetBounds(24, 326, 400, 30)
$form.Controls.Add($clock)
$monitorLabels = [ordered]@{ 'Primary display' = 'Primary' }
$index = 0
foreach ($screen in [System.Windows.Forms.Screen]::AllScreens) {
    $index++
    $label = "Display $index - $($screen.Bounds.Width) x $($screen.Bounds.Height)"
    if ($screen.Primary) { $label += ' (primary)' }
    $monitorLabels[$label] = $screen.DeviceName
}
if ($values.clockMonitor -and $values.clockMonitor -notin @($monitorLabels.Values)) {
    $monitorLabels["Unavailable display: $($values.clockMonitor)"] = $values.clockMonitor
}
Add-Choice 'clockMonitor' 'Clock display' @($monitorLabels.Keys) 368
$clock.Add_CheckedChanged({ $controls.clockMonitor.Enabled = $clock.Checked })
function Set-Choices($prefs) {
    foreach ($label in $paletteLabels.Keys) { if ($paletteLabels[$label] -eq $prefs.palette) { $controls.palette.SelectedItem = $label } }
    if ($null -ne $prefs.customColors) {
        $customColors.Clear()
        foreach ($color in @($prefs.customColors)) { $customColors.Add(([string]$color).ToUpperInvariant()) }
    }
    Update-Swatches
    Update-PaletteDetails
    foreach ($name in @('speed','size','quality')) { $controls[$name].SelectedItem = [string]$prefs[$name] }
    $clock.Checked = ($prefs.clockEnabled -eq $true)
    $selected = 'Primary display'
    foreach ($label in $monitorLabels.Keys) { if ($monitorLabels[$label] -eq $prefs.clockMonitor) { $selected = $label } }
    $controls.clockMonitor.SelectedItem = $selected
    $controls.clockMonitor.Enabled = $clock.Checked
}
Set-Choices $values
$note = New-Object System.Windows.Forms.Label
$note.Text = if ($warning) { $warning } else { 'Changes apply the next time Luma or its Windows preview starts. Higher quality uses more GPU resources.' }
$note.SetBounds(24, 416, 410, 60)
$form.Controls.Add($note)
$restore = New-Object System.Windows.Forms.Button
$restore.Text = 'Restore defaults'
$restore.SetBounds(24, 494, 140, 32)
$restore.Add_Click({ Set-Choices $defaults })
$form.Controls.Add($restore)
$cancel = New-Object System.Windows.Forms.Button
$cancel.Text = 'Cancel'
$cancel.SetBounds(236, 494, 90, 32)
$cancel.Add_Click({ $form.Close() })
$form.CancelButton = $cancel
$form.Controls.Add($cancel)
$save = New-Object System.Windows.Forms.Button
$save.Text = 'Save'
$save.SetBounds(338, 494, 94, 32)
$form.AcceptButton = $save
$form.Controls.Add($save)
function Save-Preferences {
    $result = [ordered]@{
        palette = [string]$paletteLabels[[string]$controls.palette.SelectedItem]
        customColors = [string[]]$customColors.ToArray()
        speed = [int]$controls.speed.SelectedItem
        size = [int]$controls.size.SelectedItem
        quality = [string]$controls.quality.SelectedItem
        clockEnabled = [bool]$clock.Checked
        clockMonitor = [string]$monitorLabels[[string]$controls.clockMonitor.SelectedItem]
    }
    $directory = Split-Path $settingsPath -Parent
    [void][System.IO.Directory]::CreateDirectory($directory)
    $temporary = Join-Path $directory ([Guid]::NewGuid().ToString() + '.tmp')
    try {
        [System.IO.File]::WriteAllText($temporary, ($result | ConvertTo-Json), (New-Object System.Text.UTF8Encoding($false)))
        if ([System.IO.File]::Exists($settingsPath)) {
            # Windows PowerShell converts $null to an empty string for this overload.
            # NullString passes an actual null backup path to .NET.
            [System.IO.File]::Replace($temporary, $settingsPath, [System.Management.Automation.Language.NullString]::Value)
        } else { [System.IO.File]::Move($temporary, $settingsPath) }
    } finally {
        if ([System.IO.File]::Exists($temporary)) { [System.IO.File]::Delete($temporary) }
    }
}
$save.Add_Click({
    try { Save-Preferences; $form.Close() }
    catch { [void][System.Windows.Forms.MessageBox]::Show($form, $_.Exception.Message, 'Unable to save Luma settings', 'OK', 'Error') }
})
try {
    if ($TestMode) {
        # The caller supplies an isolated test path; never point this at real preferences.
        $form.Show()
        [System.Windows.Forms.Application]::DoEvents()
        Set-Choices @{ palette='Plasma'; speed=150; size=125; quality='High'; clockEnabled=$true; clockMonitor='Primary' }
        Save-Preferences
        $saved = Get-Content -LiteralPath $settingsPath -Raw | ConvertFrom-Json
        if ($saved.palette -ne 'Plasma' -or $saved.speed -ne 150 -or $saved.size -ne 125 -or $saved.quality -ne 'High') { throw 'Preference save mismatch.' }
        if ((@($saved.customColors) -join ',') -ne ($defaultCustomColors -join ',')) { throw 'Default custom colors were not saved.' }
        # Menu labels map to saved names; custom colors persist in order.
        Set-Choices @{ palette='Custom'; customColors=@('#112233','#445566','#778899','#aabbcc'); speed=100; size=100; quality='Balanced' }
        if (-not $swatchPanel.Visible -or $paletteNote.Visible -or $swatchPanel.Controls.Count -ne 4) { throw 'Custom color controls are not shown.' }
        $removeColor.PerformClick(); $removeColor.PerformClick(); $removeColor.PerformClick()
        if ($customColors.Count -ne 2 -or $removeColor.Enabled) { throw 'Custom colors went below the minimum.' }
        Save-Preferences
        $custom = Get-Content -LiteralPath $settingsPath -Raw | ConvertFrom-Json
        if ($custom.palette -ne 'Custom' -or (@($custom.customColors) -join ',') -ne '#112233,#445566') { throw 'Custom palette save mismatch.' }
        Set-Choices @{ palette='Wallpaper'; speed=100; size=100; quality='Balanced' }
        if ($swatchPanel.Visible -or -not $paletteNote.Visible) { throw 'Wallpaper note is not shown.' }
        Save-Preferences
        $wallpaper = Get-Content -LiteralPath $settingsPath -Raw | ConvertFrom-Json
        if ($wallpaper.palette -ne 'Wallpaper' -or (@($wallpaper.customColors) -join ',') -ne '#112233,#445566') { throw 'Wallpaper palette save mismatch.' }
        # Exercise replacement as well as initial creation; the previous bug only
        # affected an existing settings file.
        Set-Choices @{ palette='Aurora'; speed=75; size=200; quality='Low' }
        Save-Preferences
        $replaced = Get-Content -LiteralPath $settingsPath -Raw | ConvertFrom-Json
        if ($replaced.palette -ne 'Aurora' -or $replaced.speed -ne 75 -or $replaced.size -ne 200 -or $replaced.quality -ne 'Low') { throw 'Preference replacement mismatch.' }
        Set-Choices @{ palette='Plasma'; customColors=@('#102030','#405060','#ffeedd'); speed=150; size=125; quality='High'; clockEnabled=$true; clockMonitor='Primary' }
        Save-Preferences
        $restore.PerformClick()
        if (($customColors -join ',') -ne ($defaultCustomColors -join ',')) { throw 'Restore defaults kept custom colors.' }
        if ($controls.palette.SelectedItem -ne 'Original' -or $controls.speed.SelectedItem -ne '100' -or $controls.size.SelectedItem -ne '100' -or $controls.quality.SelectedItem -ne 'Balanced') { throw 'Restore defaults failed.' }
        if ($clock.Checked -or $controls.clockMonitor.Enabled) { throw 'Clock defaults failed.' }
        $beforeCancel = Get-Content -LiteralPath $settingsPath -Raw
        $cancel.PerformClick()
        if ((Get-Content -LiteralPath $settingsPath -Raw) -ne $beforeCancel) { throw 'Cancel modified settings.' }
        Write-Output 'PASS: settings controls, persistence, defaults, and cancellation.'
    } else { [void]$form.ShowDialog() }
} finally { $form.Dispose() }
