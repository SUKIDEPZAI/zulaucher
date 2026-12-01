use crate::mojang;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::PathBuf;
#[cfg(windows)]
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const GITHUB_LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/vietanh-1208/vn-launcher/releases/latest";
const RELEASE_ASSET_PREFIX: &str =
    "https://github.com/vietanh-1208/vn-launcher/releases/download/";
const MAX_UPDATE_BYTES: u64 = 128 * 1024 * 1024;

#[derive(Clone)]
pub enum UpdateState {
    Idle,
    Checking,
    UpToDate,
    Available { version: String, download_url: String },
    Downloading,
    Error(String),
}

pub fn parse_semver(s: &str) -> (u32, u32, u32) {
    let clean = s.trim().trim_start_matches('v').trim_start_matches('V');
    let mut parts = clean.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

fn release_tag_asset_name(tag: &str) -> Option<String> {
    let normalized = tag.trim_start_matches(|c| c == 'v' || c == 'V');
    if normalized.is_empty()
        || !normalized
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+' | '_'))
    {
        return None;
    }
    Some(format!("VN-Launcher-Setup-v{}.exe", normalized))
}

fn is_trusted_release_asset_url(url: &str) -> bool {
    url.starts_with(RELEASE_ASSET_PREFIX)
        && !url.contains('\\')
        && !url.chars().any(char::is_whitespace)
}

fn expected_release_asset_url(version: &str) -> Option<String> {
    let asset_name = release_tag_asset_name(version)?;
    Some(format!("{}v{}/{}", RELEASE_ASSET_PREFIX, version, asset_name))
}

fn is_expected_release_asset_url(url: &str, version: &str) -> bool {
    is_trusted_release_asset_url(url)
        && expected_release_asset_url(version).as_deref() == Some(url)
}

/// Select only the Windows setup executable that exactly matches the release version.
/// Portable launcher binaries and unrelated `.exe` assets must never be selected.
fn select_expected_release_asset(assets: &[serde_json::Value], version: &str) -> Option<String> {
    let expected_name = release_tag_asset_name(version)?;
    assets.iter().find_map(|asset| {
        let name = asset.get("name")?.as_str()?;
        if name != expected_name {
            return None;
        }
        let url = asset.get("browser_download_url")?.as_str()?;
        is_expected_release_asset_url(url, version).then(|| url.to_string())
    })
}

#[cfg(windows)]
fn set_error(
    state: &Arc<Mutex<UpdateState>>,
    status: &Arc<Mutex<String>>,
    message: String,
) {
    if let Ok(mut s) = state.lock() {
        *s = UpdateState::Error(message.clone());
    }
    if let Ok(mut st) = status.lock() {
        *st = message;
    }
}

pub fn spawn_update_check(state: Arc<Mutex<UpdateState>>, manual: bool) {
    if manual {
        if let Ok(mut s) = state.lock() {
            *s = UpdateState::Checking;
        }
    }
    thread::spawn(move || {
        let fail = |message: String| {
            if manual {
                if let Ok(mut s) = state.lock() {
                    *s = UpdateState::Error(message);
                }
            }
        };

        let Ok(client) = mojang::build_http_client(15) else {
            fail("Không tạo được kết nối mạng.".into());
            return;
        };
        let resp = client
            .get(GITHUB_LATEST_RELEASE_API)
            .header("User-Agent", concat!("VN-Launcher/", env!("CARGO_PKG_VERSION")))
            .header("Accept", "application/vnd.github+json")
            .send();
        let Ok(response) = resp else {
            fail("Không kết nối được GitHub để kiểm tra bản mới.".into());
            return;
        };
        if !response.status().is_success() {
            fail(format!("GitHub trả về mã {}", response.status()));
            return;
        }
        let Ok(json) = response.json::<serde_json::Value>() else {
            fail("Không đọc được metadata bản phát hành từ GitHub.".into());
            return;
        };

        let raw_tag = json["tag_name"].as_str().unwrap_or("").trim();
        let version = raw_tag.trim_start_matches(|c| c == 'v' || c == 'V').to_string();
        if version.is_empty() {
            fail("Bản phát hành GitHub không có tag phiên bản hợp lệ.".into());
            return;
        }

        if parse_semver(&version) > parse_semver(APP_VERSION) {
            let Some(expected_asset) = release_tag_asset_name(raw_tag) else {
                fail("Tag phiên bản GitHub chứa ký tự không hợp lệ.".into());
                return;
            };
            let download_url = json["assets"]
                .as_array()
                .and_then(|assets| select_expected_release_asset(assets, &version));

            let Some(download_url) = download_url else {
                fail(format!(
                    "GitHub có bản {} nhưng thiếu asset cài đặt Windows chính xác ({}).",
                    version, expected_asset
                ));
                return;
            };

            if let Ok(mut s) = state.lock() {
                *s = UpdateState::Available {
                    version,
                    download_url,
                };
            }
        } else if manual {
            if let Ok(mut s) = state.lock() {
                *s = UpdateState::UpToDate;
            }
        }
    });
}

fn create_update_staging_dir(version: &str) -> Result<PathBuf, String> {
    let safe_version: String = version
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '_' })
        .collect();
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_millis();
    let dir = std::env::temp_dir()
        .join("VNLauncherUpdate")
        .join(format!("{}-{}-{}", std::process::id(), stamp, safe_version));
    fs::create_dir_all(&dir).map_err(|e| format!("Không tạo được thư mục staging cập nhật: {}", e))?;
    Ok(dir)
}

fn download_installer(url: &str, version: &str) -> Result<PathBuf, String> {
    if !is_trusted_release_asset_url(url) {
        return Err("URL cập nhật không thuộc GitHub Release chính thức của VN Launcher.".into());
    }
    let asset_name = release_tag_asset_name(version)
        .ok_or_else(|| "Tag phiên bản cập nhật không hợp lệ.".to_string())?;

    let client = mojang::build_http_client(120)?;
    let response = client
        .get(url)
        .header("User-Agent", concat!("VN-Launcher/", env!("CARGO_PKG_VERSION")))
        .send()
        .map_err(|e| format!("Không tải được installer: {}", e))?;
    if !response.status().is_success() {
        return Err(format!("GitHub trả về HTTP {} khi tải installer.", response.status()));
    }
    if response.content_length().map(|n| n > MAX_UPDATE_BYTES).unwrap_or(false) {
        return Err("Installer vượt quá giới hạn dung lượng 128 MiB.".into());
    }

    let staging_dir = create_update_staging_dir(version)?;
    let installer_path = staging_dir.join(asset_name);
    let download_result = (|| -> Result<(), String> {
        let mut installer = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&installer_path)
            .map_err(|e| format!("Không tạo được file staging installer: {}", e))?;

        let mut limited_response = response.take(MAX_UPDATE_BYTES + 1);
        let copied = std::io::copy(&mut limited_response, &mut installer)
            .map_err(|e| format!("Lỗi ghi installer vào staging: {}", e))?;
        installer.flush().map_err(|e| e.to_string())?;
        installer.sync_all().map_err(|e| e.to_string())?;
        drop(installer);

        if copied == 0 || copied > MAX_UPDATE_BYTES {
            return Err(format!("Dung lượng installer không hợp lệ: {} bytes.", copied));
        }

        let mut file = File::open(&installer_path).map_err(|e| e.to_string())?;
        let mut signature = [0u8; 2];
        file.read_exact(&mut signature)
            .map_err(|_| "Installer tải về quá ngắn hoặc bị hỏng.".to_string())?;
        if signature != *b"MZ" {
            return Err("File tải về không có chữ ký Windows executable (MZ).".into());
        }
        Ok(())
    })();

    if let Err(error) = download_result {
        let _ = fs::remove_dir_all(&staging_dir);
        return Err(error);
    }
    Ok(installer_path)
}

pub fn start_self_update(
    url: String,
    version: String,
    state: Arc<Mutex<UpdateState>>,
    status: Arc<Mutex<String>>,
) {
    #[cfg(not(windows))]
    {
        let _ = (url, version);
        crate::ui::open_url_in_browser("https://github.com/vietanh-1208/vn-launcher/releases/latest");
        if let Ok(mut st) = status.lock() {
            *st = "Đã mở trang tải bản cập nhật mới trên trình duyệt.".into();
        }
        if let Ok(mut s) = state.lock() {
            *s = UpdateState::Idle;
        }
    }

    #[cfg(windows)]
    {
        if let Ok(mut s) = state.lock() {
            *s = UpdateState::Downloading;
        }
        if let Ok(mut st) = status.lock() {
            *st = "Đang tải bản cập nhật vào vùng staging...".into();
        }
        thread::spawn(move || {
            let mut staged_installer: Option<PathBuf> = None;
            let res = (|| -> Result<(), String> {
                let installer_path = download_installer(&url, &version)?;
                staged_installer = Some(installer_path.clone());
                let current_exe = std::env::current_exe()
                    .map_err(|e| format!("Không xác định được launcher hiện tại: {}", e))?;
                let install_dir = current_exe
                    .parent()
                    .ok_or_else(|| "Không xác định được thư mục cài đặt.".to_string())?;

                let mut command = Command::new(&installer_path);
                command
                    .arg("/silent")
                    .arg(install_dir)
                    .current_dir(install_dir);
                use std::os::windows::process::CommandExt;
                command.creation_flags(0x0800_0000);
                command.spawn().map_err(|e| format!("Không chạy được installer: {}", e))?;
                std::process::exit(0);
            })();

            if let Err(error) = res {
                if let Some(installer_path) = staged_installer {
                    if let Some(staging_dir) = installer_path.parent() {
                        let _ = fs::remove_dir_all(staging_dir);
                    }
                }
                set_error(
                    &state,
                    &status,
                    format!("Cập nhật thất bại, bản hiện tại chưa bị thay thế: {}", error),
                );
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn updater_selects_only_the_exact_setup_asset_name() {
        assert_eq!(release_tag_asset_name("v2.5.3").as_deref(), Some("VN-Launcher-Setup-v2.5.3.exe"));
        assert_eq!(release_tag_asset_name("2.5.3").as_deref(), Some("VN-Launcher-Setup-v2.5.3.exe"));
        assert!(release_tag_asset_name("v2.5.3/../../evil").is_none());
        assert!(is_trusted_release_asset_url(
            "https://github.com/vietanh-1208/vn-launcher/releases/download/v2.5.3/VN-Launcher-Setup-v2.5.3.exe"
        ));
        assert!(!is_expected_release_asset_url(
            "https://github.com/vietanh-1208/vn-launcher/releases/download/v2.5.2/VN-Launcher-Setup-v2.5.3.exe",
            "2.5.3"
        ));
        assert!(!is_trusted_release_asset_url("https://example.com/setup.exe"));
        assert!(!is_trusted_release_asset_url(
            "https://github.com.attacker.invalid/vietanh-1208/vn-launcher/releases/download/v2.5.3/setup.exe"
        ));
    }

    #[test]
    fn updater_selects_matching_setup_among_unrelated_release_assets() {
        let assets = vec![
            serde_json::json!({
                "name": "VN-Launcher-Windows-x64.exe",
                "browser_download_url": "https://github.com/vietanh-1208/vn-launcher/releases/download/v2.5.3/VN-Launcher-Windows-x64.exe"
            }),
            serde_json::json!({
                "name": "VN-Launcher-Setup-v2.5.2.exe",
                "browser_download_url": "https://github.com/vietanh-1208/vn-launcher/releases/download/v2.5.3/VN-Launcher-Setup-v2.5.2.exe"
            }),
            serde_json::json!({
                "name": "VN-Launcher-Setup-v2.5.3.exe",
                "browser_download_url": "https://github.com/vietanh-1208/vn-launcher/releases/download/v2.5.3/VN-Launcher-Setup-v2.5.3.exe"
            }),
            serde_json::json!({
                "name": "VN-Launcher-Setup-v2.5.3.exe",
                "browser_download_url": "https://example.invalid/VN-Launcher-Setup-v2.5.3.exe"
            }),
        ];

        assert_eq!(
            select_expected_release_asset(&assets, "2.5.3").as_deref(),
            Some("https://github.com/vietanh-1208/vn-launcher/releases/download/v2.5.3/VN-Launcher-Setup-v2.5.3.exe")
        );
    }

    #[test]
    fn updater_does_not_select_a_portable_exe_or_wrong_version_when_setup_is_missing() {
        let assets = vec![
            serde_json::json!({
                "name": "VN-Launcher-Windows-x64.exe",
                "browser_download_url": "https://github.com/vietanh-1208/vn-launcher/releases/download/v2.5.3/VN-Launcher-Windows-x64.exe"
            }),
            serde_json::json!({
                "name": "VN-Launcher-Setup-v2.5.2.exe",
                "browser_download_url": "https://github.com/vietanh-1208/vn-launcher/releases/download/v2.5.2/VN-Launcher-Setup-v2.5.2.exe"
            }),
        ];

        assert!(select_expected_release_asset(&assets, "2.5.3").is_none());
    }
}
