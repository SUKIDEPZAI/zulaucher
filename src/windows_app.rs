#[cfg(windows)]
use std::fs;
use std::path::PathBuf;
#[cfg(windows)]
use std::process::Command;
#[cfg(windows)]
use std::thread;

#[allow(dead_code)]
pub fn installed_app_exe_path() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Programs")
        .join("VN Launcher")
        .join("VN Launcher.exe")
}

#[allow(dead_code)]
pub fn start_menu_shortcut_path() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs")
        .join("VN Launcher.lnk")
}

#[cfg(windows)]
fn stage_copy_and_replace(source: &std::path::Path, destination: &std::path::Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
    };

    let parent = destination
        .parent()
        .ok_or_else(|| "Không xác định được thư mục đích.".to_string())?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let name = destination.file_name().and_then(|n| n.to_str()).unwrap_or("launcher.bin");
    let staged = parent.join(format!(".{}.{}.staging", name, std::process::id()));
    let _ = fs::remove_file(&staged);
    fs::copy(source, &staged).map_err(|e| format!("Không tạo được file staging: {}", e))?;

    let staged_wide: Vec<u16> = staged.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let destination_wide: Vec<u16> = destination
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let flags = MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH;
    let result = unsafe { MoveFileExW(staged_wide.as_ptr(), destination_wide.as_ptr(), flags) };
    if result == 0 {
        let error = std::io::Error::last_os_error();
        let _ = fs::remove_file(&staged);
        return Err(format!("Không thay thế được file đích (có thể đang được sử dụng): {}", error));
    }
    Ok(())
}

/// Automatically installs VN Launcher into `%LOCALAPPDATA%\Programs\VN Launcher\VN Launcher.exe`,
/// creates Start Menu & Desktop shortcuts, and registers in Windows Installed Apps & App Paths.
#[cfg(windows)]
pub fn install_windows_app(app_version: &str, force_shortcuts: bool) -> Result<(), String> {
    let cur_exe = std::env::current_exe().map_err(|e| format!("Không xác định được executable hiện tại: {}", e))?;
    let target_exe = installed_app_exe_path();
    let target_dir = target_exe.parent().ok_or_else(|| "Không xác định được thư mục cài đặt.".to_string())?;
    fs::create_dir_all(target_dir).map_err(|e| format!("Không tạo được thư mục ứng dụng: {}", e))?;

    if cur_exe != target_exe {
        let should_copy = match (fs::metadata(&cur_exe), fs::metadata(&target_exe)) {
            (Ok(src_m), Ok(dst_m)) => src_m.len() != dst_m.len() || force_shortcuts,
            (Ok(_), Err(_)) => true,
            _ => false,
        };
        if should_copy {
            // Atomic replacement never terminates a running process. If Windows
            // keeps the destination locked, the old executable remains intact.
            stage_copy_and_replace(&cur_exe, &target_exe)?;
        }
        if let Some(cur_dir) = cur_exe.parent() {
            let src_dll = cur_dir.join("WebView2Loader.dll");
            let dst_dll = target_dir.join("WebView2Loader.dll");
            if src_dll.exists() && (!dst_dll.exists() || should_copy) {
                let _ = stage_copy_and_replace(&src_dll, &dst_dll);
            }
        }
    }

    let start_lnk = start_menu_shortcut_path();
    if !force_shortcuts && start_lnk.exists() {
        return Ok(());
    }

    let exe_str = target_exe.to_string_lossy().to_string();
    let dir_str = target_dir.to_string_lossy().to_string();
    let start_str = start_lnk.to_string_lossy().to_string();
    let ver_str = app_version.to_string();

    thread::spawn(move || {
        let ps_script = format!(
            r#"$exe = '{exe}'; $dir = '{dir}'; $startLnk = '{start}'; $ver = '{ver}';
$deskLnk = Join-Path ([Environment]::GetFolderPath('Desktop')) 'VN Launcher.lnk';
$wsh = New-Object -ComObject WScript.Shell;
foreach ($lnkPath in @($startLnk, $deskLnk)) {{
    $sc = $wsh.CreateShortcut($lnkPath);
    $sc.TargetPath = $exe;
    $sc.WorkingDirectory = $dir;
    $sc.IconLocation = "$exe,0";
    $sc.Description = 'VN Launcher - Minecraft: Java Edition Launcher';
    $sc.Save();
}}
$uninst = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\VNLauncher';
New-Item -Path $uninst -Force | Out-Null;
Set-ItemProperty -Path $uninst -Name 'DisplayName' -Value 'VN Launcher';
Set-ItemProperty -Path $uninst -Name 'DisplayIcon' -Value "$exe,0";
Set-ItemProperty -Path $uninst -Name 'DisplayVersion' -Value $ver;
Set-ItemProperty -Path $uninst -Name 'Publisher' -Value 'zú';
Set-ItemProperty -Path $uninst -Name 'InstallLocation' -Value $dir;
Set-ItemProperty -Path $uninst -Name 'UninstallString' -Value "`"$exe`" --uninstall";
Set-ItemProperty -Path $uninst -Name 'NoModify' -Value 1 -Type DWord;
Set-ItemProperty -Path $uninst -Name 'NoRepair' -Value 1 -Type DWord;
foreach ($ap in @('VN Launcher.exe','vn-launcher.exe')) {{
    $apKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\App Paths\$ap";
    New-Item -Path $apKey -Force | Out-Null;
    Set-Item -Path $apKey -Value $exe;
    Set-ItemProperty -Path $apKey -Name 'Path' -Value $dir;
}}"#,
            exe = exe_str.replace('\'', "''"),
            dir = dir_str.replace('\'', "''"),
            start = start_str.replace('\'', "''"),
            ver = ver_str.replace('\'', "''"),
        );
        let mut cmd = Command::new("powershell");
        cmd.args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps_script]);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        let _ = cmd.status();
    });
    Ok(())
}

#[cfg(not(windows))]
pub fn install_windows_app(_app_version: &str, _force_shortcuts: bool) -> Result<(), String> { Ok(()) }

#[cfg(windows)]
pub fn uninstall_windows_app() {
    let Ok(current_exe) = std::env::current_exe() else { return };
    let Some(install_dir) = current_exe.parent() else { return };

    // Remove only the executable that launched this uninstall request and its
    // adjacent runtime DLL. Minecraft data/config/instances are intentionally kept.
    let script = r#"
$ErrorActionPreference = 'SilentlyContinue'
$exe = [IO.Path]::GetFullPath($env:VN_LAUNCHER_UNINSTALL_EXE)
$dir = [IO.Path]::GetFullPath($env:VN_LAUNCHER_UNINSTALL_DIR)
$parentPid = [int]$env:VN_LAUNCHER_UNINSTALL_PID

while (Get-Process -Id $parentPid -ErrorAction SilentlyContinue) {
    Start-Sleep -Milliseconds 200
}

function Test-SamePath([string]$left, [string]$right) {
    if ([string]::IsNullOrWhiteSpace($left) -or [string]::IsNullOrWhiteSpace($right)) { return $false }
    try {
        $leftFull = [IO.Path]::GetFullPath($left)
        $rightFull = [IO.Path]::GetFullPath($right)
        $leftRoot = [IO.Path]::GetPathRoot($leftFull)
        $rightRoot = [IO.Path]::GetPathRoot($rightFull)
        if ($leftFull.Length -gt $leftRoot.Length) { $leftFull = $leftFull.TrimEnd([char[]]@('\', '/')) }
        if ($rightFull.Length -gt $rightRoot.Length) { $rightFull = $rightFull.TrimEnd([char[]]@('\', '/')) }
        return [string]::Equals($leftFull, $rightFull, [StringComparison]::OrdinalIgnoreCase)
    } catch { return $false }
}

# Gracefully close only other processes launched from this exact installation.
# If one refuses to close, abort before changing Registry or shortcuts.
$deadline = [DateTime]::UtcNow.AddSeconds(15)
$activeIds = @()
do {
    $activeIds = @()
    foreach ($process in [Diagnostics.Process]::GetProcesses()) {
        try {
            if ($process.Id -ne $parentPid -and (Test-SamePath $process.MainModule.FileName $exe)) {
                [void]$process.CloseMainWindow()
                $activeIds += $process.Id
            }
        } catch { }
        finally { $process.Dispose() }
    }
    if ($activeIds.Count -gt 0) { Start-Sleep -Milliseconds 250 }
} while ($activeIds.Count -gt 0 -and [DateTime]::UtcNow -lt $deadline)

if ($activeIds.Count -gt 0) {
    try {
        $wsh = New-Object -ComObject WScript.Shell
        [void]$wsh.Popup('Không thể gỡ cài đặt vì VN Launcher tại đúng thư mục này vẫn đang chạy. Hãy đóng ứng dụng rồi thử lại.', 0, 'VN Launcher Uninstall', 48)
    } catch { }
    exit 2
}

# Delete the executable before removing its registration. If Windows still has
# it locked, leave Registry and shortcuts intact so the user can retry.
Remove-Item -LiteralPath $exe -Force
if (Test-Path -LiteralPath $exe) {
    try {
        $wsh = New-Object -ComObject WScript.Shell
        [void]$wsh.Popup('Không xóa được file launcher. Hãy khởi động lại Windows hoặc kiểm tra quyền thư mục rồi thử lại.', 0, 'VN Launcher Uninstall', 48)
    } catch { }
    exit 3
}

# Remove registration only when it belongs to this exact installation directory.
$uninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\VNLauncher'
$registered = Get-ItemProperty -LiteralPath $uninstallKey -ErrorAction SilentlyContinue
if ($registered -and (Test-SamePath ([string]$registered.InstallLocation) $dir)) {
    Remove-Item -LiteralPath $uninstallKey -Recurse -Force
}

# Remove App Paths entries only when their default executable value matches this executable.
foreach ($appName in @('VN Launcher.exe', 'vn-launcher.exe')) {
    $appKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\App Paths\' + $appName
    $key = Get-Item -LiteralPath $appKey -ErrorAction SilentlyContinue
    if ($key -and (Test-SamePath ([string]$key.GetValue('')) $exe)) {
        Remove-Item -LiteralPath $appKey -Recurse -Force
    }
}

# A shortcut with the same display name may belong to another installation.
# Delete it only when its actual target points to this executable.
try {
    $shell = New-Object -ComObject WScript.Shell
    $shortcutPaths = @(
        (Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\VN Launcher.lnk'),
        (Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) 'VN Launcher.lnk')
    )
    foreach ($shortcutPath in $shortcutPaths) {
        if (Test-Path -LiteralPath $shortcutPath) {
            $shortcut = $shell.CreateShortcut($shortcutPath)
            if (Test-SamePath ([string]$shortcut.TargetPath) $exe) {
                Remove-Item -LiteralPath $shortcutPath -Force
            }
        }
    }
} catch { }

$dll = Join-Path $dir 'WebView2Loader.dll'
if (Test-Path -LiteralPath $dll) { Remove-Item -LiteralPath $dll -Force }

# Keep user data, Minecraft instances, worlds, accounts and config. Remove the
# program directory only if it is now completely empty.
if (Test-Path -LiteralPath $dir) {
    $remaining = Get-ChildItem -LiteralPath $dir -Force
    if (-not $remaining) { Remove-Item -LiteralPath $dir -Force }
}
"#;

    let mut command = Command::new("powershell");
    command
        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", script])
        .env("VN_LAUNCHER_UNINSTALL_EXE", &current_exe)
        .env("VN_LAUNCHER_UNINSTALL_DIR", install_dir)
        .env("VN_LAUNCHER_UNINSTALL_PID", std::process::id().to_string());
    use std::os::windows::process::CommandExt;
    command.creation_flags(0x0800_0000);
    let _ = command.spawn();
}

#[cfg(not(windows))]
pub fn uninstall_windows_app() {}
