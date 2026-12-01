use crate::config::ModLoader;
use crate::mojang::{download_file_verified, download_file_verified_limited, verify_file_sha1};
use rayon::prelude::*;
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const API: &str = "https://api.modrinth.com/v2";
const UA: &str = "VN-Launcher/2.0 (open-source Minecraft launcher)";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentKind {
    Mod,
    ResourcePack,
    Shader,
    Modpack,
}

impl ContentKind {
    pub fn label(&self) -> &'static str {
        match self {
            ContentKind::Mod => "Mod",
            ContentKind::ResourcePack => "Gói tài nguyên",
            ContentKind::Shader => "Shader",
            ContentKind::Modpack => "Modpack",
        }
    }
    pub fn project_type(&self) -> &'static str {
        match self {
            ContentKind::Mod => "mod",
            ContentKind::ResourcePack => "resourcepack",
            ContentKind::Shader => "shader",
            ContentKind::Modpack => "modpack",
        }
    }
    pub fn folder(&self) -> &'static str {
        match self {
            ContentKind::Mod => "mods",
            ContentKind::ResourcePack => "resourcepacks",
            ContentKind::Shader => "shaderpacks",
            ContentKind::Modpack => "modpacks",
        }
    }
    pub fn file_ext(&self) -> &'static str {
        match self {
            ContentKind::Mod => "jar",
            ContentKind::Modpack => "mrpack",
            _ => "zip",
        }
    }
}

/// Full 20-mod Ultra-FPS suite for all Minecraft versions (1.16.5 -> 26.3+)
/// (Bobby / Distant Horizons 1024-chunk mods are NOT auto-installed here; they are optional 1-click downloads on the Home tab)
pub const FPS_PACK: &[(&str, &str)] = &[
    ("fabric-api", "Fabric API – Thư viện nền tảng bắt buộc"),
    ("sodium", "Sodium – Tăng 300–500% FPS & tối ưu render GPU"),
    ("lithium", "Lithium – Tối ưu vật lý, AI quái & chunk tick"),
    ("ferrite-core", "FerriteCore – Giảm ~45% lượng RAM tiêu thụ"),
    ("modernfix", "ModernFix – Tăng tốc mở game, giảm RAM sâu & chống tràn bộ nhớ"),
    ("immediatelyfast", "ImmediatelyFast – Tối ưu render GUI, HUD, Entity & Block Entity"),
    ("entityculling", "EntityCulling – Ẩn thực thể/khối bị tường che khuất"),
    ("moreculling", "More Culling – Ẩn mặt khối, lá cây & khung vật phẩm bị khuất"),
    ("badoptimizations", "BadOptimizations – Tối ưu lightmap, bầu trời & các tác vụ thừa"),
    ("noisium", "Noisium – Tăng tốc 30% thuật toán tạo địa hình (Worldgen)"),
    ("krypton", "Krypton – Tối ưu nén gói tin mạng, giảm trễ khi chơi server"),
    ("fast-ip-ping", "Fast IP Ping – Tối ưu kết nối & ping máy chủ tức thì"),
    ("sodium-extra", "Sodium Extra – Tuỳ chỉnh chi tiết sương mù, hạt & hiệu ứng"),
    ("reeses-sodium-options", "Reese's Sodium Options – Giao diện cài đặt đồ hoạ gọn đẹp"),
    ("dynamic-fps", "Dynamic FPS – Tự giảm tải GPU/CPU khi thu nhỏ cửa sổ"),
    ("iris", "Iris Shaders – Hỗ trợ chạy Shader mượt kèm Sodium"),
    ("appleskin", "AppleSkin – Hiển thị độ no & hồi máu của thức ăn"),
    ("inventoryhud", "Inventory HUD+ – Hiển thị giáp, túi đồ & độ bền trên màn hình"),
    ("simple-voice-chat", "Simple Voice Chat – Nói chuyện bằng Mic trực tiếp trong game (phím V)"),
    ("modmenu", "Mod Menu – Danh sách & chỉnh cài đặt mod trong game"),
];
/// Extra legacy optimization mods automatically included when installing on older MC versions (1.16.5..1.20.4)
pub const LEGACY_EXTRA_MODS: &[(&str, &str)] = &[
    ("indium", "Indium – Tương thích Fabric Rendering API cho Sodium bản cũ"),
    ("lazydfu", "LazyDFU – Tăng tốc khởi động cho Minecraft 1.16–1.19"),
    ("starlight", "Starlight – Tối ưu hệ thống ánh sáng cho Minecraft 1.16–1.20.4"),
];
pub const DH_SLUG: &str = "distanthorizons";
pub const IRIS_SLUG: &str = "iris";

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct FamousMod {
    pub slug: String,
    pub name: String,
    pub desc: String,
}

pub const FAMOUS_MODS_FALLBACK: &[(&str, &str, &str)] = &[
    ("jei", "Just Enough Items (JEI)", "Xem công thức chế tạo, nấu chảy & cách kiếm mọi vật phẩm"),
    ("xaeros-minimap", "Xaero's Minimap", "Bản đồ nhỏ góc màn hình, đánh dấu toạ độ nhà & chỗ chết"),
    ("xaeros-world-map", "Xaero's World Map", "Bản đồ thế giới toàn cảnh (bấm M) đồng bộ với Minimap"),
    ("jade", "Jade (WAILA)", "Chỉ tâm vào khối, rương hoặc quái là hiện tên & lượng máu"),
    ("zoomify", "Zoomify", "Phóng to tầm nhìn mượt mà (phím C) thay thế OptiFine Zoom"),
    ("continuity", "Continuity", "Nối liền viền kính & khối giống hệt OptiFine"),
    ("lambdynamiclights", "LambDynamicLights", "Cầm đuốc trên tay hoặc ném ra đất là tự phát sáng xung quanh"),
    ("mouse-tweaks", "Mouse Tweaks", "Giữ & kéo chuột chuyển đồ siêu nhanh trong rương/túi đồ"),
    ("item-scroller", "Item Scroller", "Lăn con lăn chuột để chuyển hoặc chế tạo hàng loạt vật phẩm"),
    ("3dskinlayers", "3D Skin Layers", "Biến lớp áo khoác, mũ, tóc của Skin thành khối nổi 3D cực đẹp"),
    ("not-enough-animations", "Not Enough Animations", "Thêm hoạt ảnh ăn uống, chèo thuyền, cầm bản đồ thật hơn"),
    ("visuality", "Visuality", "Hiệu ứng hạt lấp lánh khi đánh quái, đào quặng & đom đóm ban đêm"),
    ("sound-physics-remastered", "Sound Physics Remastered", "Hiệu ứng âm thanh vang dội trong hang động & dưới nước cực thật"),
    ("presence-footsteps", "Presence Footsteps", "Âm thanh bước chân chi tiết theo từng loại cỏ, đá, gỗ, tuyết"),
    ("chat-heads", "Chat Heads", "Hiện đầu nhân vật bên cạnh tên người chơi trong khung chat"),
    ("betterf3", "BetterF3", "Làm đẹp & tô màu bảng thông số F3 giúp dễ đọc FPS, toạ độ"),
    ("controlling", "Controlling", "Tìm kiếm phím tắt & kiểm tra trùng phím trong cài đặt điều khiển"),
    ("gamma-utils", "Gamma Utils (Fullbright)", "Bật sáng ban đêm & trong hang tối chỉ với 1 phím bấm"),
    ("clumps", "Clumps", "Gộp hàng trăm hạt kinh nghiệm XP thành 1 cục chống lag máy farm"),
    ("fallingtree", "FallingTree", "Chặt 1 khúc gỗ dưới gốc là đổ cả cây (tiện chơi sinh tồn)"),
    ("shulkerboxtooltip", "Shulker Box Tooltip", "Di chuột vào hộp Shulker là xem ngay đồ bên trong"),
    ("waystones", "Waystones", "Đặt cột đá dịch chuyển nhanh giữa các căn cứ trong sinh tồn"),
    ("travelersbackpack", "Traveler's Backpack", "Ba lô đeo lưng mở rộng túi đồ kèm bình chứa & túi ngủ"),
    ("litematica", "Litematica", "Hiện bản vẽ mẫu (Schematic) giúp xây công trình lớn chuẩn từng khối"),
    ("tweakeroo", "Tweakeroo", "Bộ công cụ hỗ trợ đặt khối, Redstone & sinh tồn chuyên nghiệp"),
    ("minihud", "MiniHUD", "Hiện gọn toạ độ, FPS, ranh giới Chunk & vùng quái spawn"),
    ("freecam", "Freecam", "Tách camera bay tự do quan sát công trình khi nhân vật đứng yên"),
    ("replaymod", "Replay Mod", "Ghi lại toàn bộ quá trình chơi để quay video góc nhìn điện ảnh"),
    ("worldedit", "WorldEdit", "Xây dựng, sao chép & tạo địa hình hàng loạt bằng lệnh"),
    ("axiom", "Axiom", "Công cụ xây dựng 3D & điêu khắc địa hình hiện đại cho Builder"),
    ("simple-voice-chat", "Simple Voice Chat", "Trò chuyện bằng mic trực tiếp trong game theo khoảng cách gần xa"),
    ("emotecraft", "Emotecraft", "Nhảy múa, vẫy tay & thực hiện các động tác biểu cảm nhân vật"),
];

pub const FAMOUS_PACKS_FALLBACK: &[(&str, &str, &str)] = &[
    ("fresh-animations", "Fresh Animations", "Hoạt ảnh quái, dân làng & động vật sống động như trailer Minecraft"),
    ("faithful-32x", "Faithful 32x", "Nâng độ phân giải khối & vật phẩm lên 32x sắc nét, giữ đúng chất gốc"),
    ("faithful-64x", "Faithful 64x", "Phiên bản 64x siêu chi tiết & sắc nét cho máy tầm trung - cao"),
    ("bare-bones", "Bare Bones", "Đồ hoạ phẳng tối giản giống hệt trailer chính thức, cực nhẹ & tăng FPS"),
    ("better-leaves", "Motschen's Better Leaves", "Làm tán lá cây xum xuê, tự nhiên mà vẫn giữ FPS cao"),
    ("xalis-enhanced-vanilla", "xali's Enhanced Vanilla", "Tăng chi tiết gạch đá, hoa cỏ, đèn lồng cực đẹp theo phong cách Vanilla"),
    ("default-dark-mode", "Default Dark Mode", "Đổi toàn bộ menu, rương, túi đồ sang nền tối (Dark Mode) dịu mắt"),
    ("clean-connected-glass", "Clean Connected Glass", "Kính trong suốt & nối liền viền gọn đẹp"),
    ("even-better-enchants", "Even Better Enchants", "Mỗi cuốn sách phù phép có hình vẽ riêng biệt cực dễ phân biệt"),
    ("icons", "Icons", "Thêm các biểu tượng nhỏ tinh tế vào nút bấm và menu trong game"),
];

pub const FAMOUS_SHADERS_FALLBACK: &[(&str, &str, &str)] = &[
    ("makeup-ultra-fast-shaders", "MakeUp - Ultra Fast", "Shader siêu nhẹ FPS cao nhất, phù hợp cả máy yếu & laptop văn phòng"),
    ("mellow", "Mellow", "Shader nhẹ nhàng, ánh nắng ấm áp và mặt nước mượt mà"),
    ("complementary-reimagined", "Complementary Reimagined", "Shader nổi tiếng nhất: giữ chất khối Minecraft nhưng ánh sáng & nước cực đẹp"),
    ("complementary-unbound", "Complementary Unbound", "Mây thể tích, nước phản chiếu chân thật & hiệu ứng bầu trời đỉnh cao"),
    ("bsl-shaders", "BSL Shaders", "Màu sắc rực rỡ, ánh nắng ấm & sương mù kinh điển"),
    ("sildurs-vibrant-shaders", "Sildur's Vibrant Shaders", "Màu sắc sống động, có sẵn nhiều mức từ Lite đến Extreme"),
    ("photon-shader", "Photon Shaders", "Ánh sáng bầu trời thực tế & mây nhiều tầng cực chân thật"),
    ("solas-shader", "Solas Shader", "Ánh sáng ban đêm, cực quang & hang động huyền ảo"),
    ("bliss-shader", "Bliss Shaders", "Hiệu ứng sương mù & thời tiết thay đổi theo vùng cực tự nhiên"),
    ("super-duper-vanilla", "Super Duper Vanilla", "Phong cách ánh sáng sắc nét giống trailer Minecraft"),
    ("rethinking-voxels", "Rethinking Voxels", "Ánh sáng dò tia (Path-tracing) bóng đổ siêu thực cho máy cấu hình mạnh"),
    ("insanity-shader", "Insanity Shader", "Không khí u ám, sương mù rùng rợn chuyên chơi map kinh dị"),
];

fn to_famous_vec(slice: &[(&str, &str, &str)]) -> Vec<FamousMod> {
    slice
        .iter()
        .map(|(slug, name, desc)| FamousMod {
            slug: (*slug).to_string(),
            name: (*name).to_string(),
            desc: (*desc).to_string(),
        })
        .collect()
}

pub fn default_famous_packs() -> Vec<FamousMod> {
    to_famous_vec(FAMOUS_PACKS_FALLBACK)
}

pub fn default_famous_shaders() -> Vec<FamousMod> {
    to_famous_vec(FAMOUS_SHADERS_FALLBACK)
}

/// Fetches curated resource-pack or shader recommendations from the project data repository.
pub fn fetch_remote_famous_list(client: &Client, file_name: &str) -> Option<Vec<FamousMod>> {
    let url = format!("https://raw.githubusercontent.com/vietanh-1208/vn-launcher/main/{}", file_name);
    let resp = client
        .get(&url)
        .header("User-Agent", UA)
        .timeout(Duration::from_secs(10))
        .send()
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let list: Vec<FamousMod> = resp.json().ok()?;
    if list.is_empty() { None } else { Some(list) }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SearchResponse {
    pub hits: Vec<SearchHit>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SearchHit {
    pub project_id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub author: String,
    pub downloads: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct ProjectVersion {
    #[serde(default)]
    pub(crate) version_number: Option<String>,
    #[serde(default)]
    pub(crate) version_type: Option<String>,
    #[serde(default)]
    pub(crate) game_versions: Vec<String>,
    #[serde(default)]
    pub(crate) loaders: Vec<String>,
    pub(crate) files: Vec<VersionFile>,
    #[serde(default)]
    pub(crate) dependencies: Vec<Dependency>,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct VersionFile {
    pub(crate) url: String,
    pub(crate) filename: String,
    pub(crate) primary: Option<bool>,
    pub(crate) hashes: Option<Hashes>,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Hashes {
    pub(crate) sha1: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Dependency {
    pub(crate) project_id: Option<String>,
    pub(crate) version_id: Option<String>,
    pub(crate) dependency_type: String,
}

#[derive(Debug, Clone)]
pub struct InstalledItem {
    pub name: String,
    pub path: PathBuf,
    pub enabled: bool,
    pub size_kb: u64,
    pub is_dir: bool,
    pub mod_id: Option<String>,
    pub display_name: Option<String>,
    pub version: Option<String>,
    pub description: Option<String>,
    pub loader_hint: Option<String>,
}

#[derive(Default)]
struct JarMetadata {
    mod_id: Option<String>,
    display_name: Option<String>,
    version: Option<String>,
    description: Option<String>,
    loader_hint: Option<String>,
}

fn parse_toml_field(content: &str, key: &str) -> Option<String> {
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            if k.trim() == key {
                let val = v.trim();
                let cleaned = val.trim_matches('"').trim_matches('\'').trim();
                if !cleaned.is_empty() {
                    return Some(cleaned.to_string());
                }
            }
        }
    }
    None
}

fn parse_jar_metadata(path: &Path) -> JarMetadata {
    let Ok(file) = fs::File::open(path) else {
        return JarMetadata::default();
    };
    let Ok(mut archive) = zip::ZipArchive::new(file) else {
        return JarMetadata::default();
    };

    if let Ok(mut f) = archive.by_name("fabric.mod.json") {
        let mut raw = String::new();
        if std::io::Read::read_to_string(&mut f, &mut raw).is_ok() {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                return JarMetadata {
                    mod_id: v.get("id").and_then(|x| x.as_str()).map(String::from),
                    display_name: v.get("name").and_then(|x| x.as_str()).map(String::from),
                    version: v.get("version").and_then(|x| x.as_str()).map(String::from),
                    description: v.get("description").and_then(|x| x.as_str()).map(|s| {
                        s.lines().next().unwrap_or(s).chars().take(120).collect()
                    }),
                    loader_hint: Some("fabric".into()),
                };
            }
        }
    }

    for (entry_name, loader) in [
        ("META-INF/neoforge.mods.toml", "neoforge"),
        ("META-INF/mods.toml", "forge"),
    ] {
        if let Ok(mut f) = archive.by_name(entry_name) {
            let mut raw = String::new();
            if std::io::Read::read_to_string(&mut f, &mut raw).is_ok() {
                return JarMetadata {
                    mod_id: parse_toml_field(&raw, "modId"),
                    display_name: parse_toml_field(&raw, "displayName"),
                    version: parse_toml_field(&raw, "version"),
                    description: parse_toml_field(&raw, "description").map(|s| s.chars().take(120).collect()),
                    loader_hint: Some(loader.into()),
                };
            }
        }
    }

    JarMetadata::default()
}

pub fn content_dir_fingerprint(kind: ContentKind, game_dir: &Path) -> u64 {
    let dir = game_dir.join(kind.folder());
    let Ok(entries) = fs::read_dir(&dir) else {
        return 0;
    };
    let mut hash: u64 = 14695981039346656037;
    for entry in entries.flatten() {
        if let Some(name) = entry.file_name().to_str() {
            for b in name.as_bytes() {
                hash ^= *b as u64;
                hash = hash.wrapping_mul(1099511628211);
            }
        }
        if let Ok(meta) = entry.metadata() {
            hash ^= meta.len();
            hash = hash.wrapping_mul(1099511628211);
        }
    }
    hash
}

pub fn search(client: &Client, kind: ContentKind, query: &str, mc_version: &str, loader_slug: &str) -> Result<Vec<SearchHit>, String> {
    let loader = if loader_slug.is_empty() || loader_slug == "vanilla" { "fabric" } else { loader_slug };
    let facets = match kind {
        ContentKind::Mod | ContentKind::Modpack => format!(
            "[[\"project_type:{}\"],[\"versions:{}\"],[\"categories:{}\"]]",
            kind.project_type(),
            mc_version,
            loader
        ),
        _ => format!(
            "[[\"project_type:{}\"],[\"versions:{}\"]]",
            kind.project_type(),
            mc_version
        ),
    };
    let index = if query.trim().is_empty() { "downloads" } else { "relevance" };
    let resp = client
        .get(format!("{}/search", API))
        .header("User-Agent", UA)
        .query(&[("query", query), ("facets", facets.as_str()), ("index", index), ("limit", "30")])
        .timeout(Duration::from_secs(20))
        .send()
        .map_err(|e| format!("Không kết nối được Modrinth: {}", e))?;
    if !resp.status().is_success() {
        return Err(format!("Modrinth trả về lỗi HTTP {}", resp.status()));
    }
    resp.json::<SearchResponse>()
        .map(|r| r.hits)
        .map_err(|e| format!("Lỗi đọc kết quả Modrinth: {}", e))
}

pub(crate) fn fetch_versions(
    client: &Client,
    project: &str,
    loaders: Option<&str>,
    mc_version: Option<&str>,
) -> Result<Vec<ProjectVersion>, String> {
    let mut query: Vec<(&str, String)> = Vec::new();
    if let Some(l) = loaders {
        query.push(("loaders", l.to_string()));
    }
    if let Some(v) = mc_version {
        query.push(("game_versions", format!("[\"{}\"]", v)));
    }
    let resp = client
        .get(format!("{}/project/{}/version", API, project))
        .header("User-Agent", UA)
        .query(&query)
        .timeout(Duration::from_secs(20))
        .send()
        .map_err(|e| format!("Không kết nối được Modrinth: {}", e))?;
    if !resp.status().is_success() {
        return Err(format!("Không tìm thấy '{}' trên Modrinth (HTTP {})", project, resp.status()));
    }
    resp.json().map_err(|e| format!("Lỗi đọc phiên bản '{}': {}", project, e))
}

/// Installs a mod / resource pack / shader for the given Minecraft version.
/// Mods also pull their required dependencies automatically.
pub fn install_project(
    client: &Client,
    kind: ContentKind,
    project: &str,
    mc_version: &str,
    game_dir: &Path,
    status: &Arc<Mutex<String>>,
) -> Result<String, String> {
    install_project_for_loader(client, kind, project, mc_version, "fabric", game_dir, status)
}

pub fn install_project_for_loader(
    client: &Client,
    kind: ContentKind,
    project: &str,
    mc_version: &str,
    loader_slug: &str,
    game_dir: &Path,
    status: &Arc<Mutex<String>>,
) -> Result<String, String> {
    let target = game_dir.join(kind.folder());
    fs::create_dir_all(&target).map_err(|e| e.to_string())?;
    let mut visited = HashSet::new();
    let l = if loader_slug.is_empty() || loader_slug == "vanilla" { "fabric" } else { loader_slug };
    let res = install_recursive(client, kind, project, mc_version, l, &target, status, &mut visited)?;
    if kind == ContentKind::Mod && l == "fabric" && project != "sodium" {
        reconcile_sodium_version(client, mc_version, l, &target, status);
    }
    Ok(res)
}

fn compatible_mc_fallbacks(mc_version: &str) -> Vec<&'static str> {
    match mc_version {
        "1.21.1" => vec!["1.21"],
        "1.21.3" => vec!["1.21.2"],
        "1.20.6" => vec!["1.20.5"],
        "1.20.4" => vec!["1.20.3", "1.20.2"],
        "1.20.1" => vec!["1.20"],
        "1.19.4" => vec!["1.19.3"],
        "1.19.2" => vec!["1.19.1", "1.19"],
        "1.18.2" => vec!["1.18.1"],
        "1.16.5" => vec!["1.16.4"],
        _ => Vec::new(),
    }
}

fn shared_mod_cache_dir(target_mods_dir: &Path, loader_slug: &str, mc_version: &str) -> Option<PathBuf> {
    // target_mods_dir is `<data_dir>/instances/<id>/.minecraft/mods`
    let data_dir = target_mods_dir.parent()?.parent()?.parent()?.parent()?;
    Some(data_dir.join("shared").join("mod_cache").join(loader_slug).join(mc_version))
}

pub(crate) fn fetch_version_by_id(client: &Client, version_id: &str) -> Result<ProjectVersion, String> {
    let resp = client
        .get(format!("{}/version/{}", API, version_id))
        .header("User-Agent", UA)
        .timeout(Duration::from_secs(20))
        .send()
        .map_err(|e| format!("Không kết nối được Modrinth: {}", e))?;
    if !resp.status().is_success() {
        return Err(format!("Không tìm thấy phiên bản '{}' trên Modrinth (HTTP {})", version_id, resp.status()));
    }
    resp.json().map_err(|e| format!("Lỗi đọc phiên bản '{}': {}", version_id, e))
}

/// Orders Modrinth versions by stability (`release` -> `beta` -> `alpha`), preserving newest-first within each tier.
pub(crate) fn order_versions_by_stability(versions: &[ProjectVersion]) -> Vec<&ProjectVersion> {
    let mut releases = Vec::new();
    let mut betas = Vec::new();
    let mut others = Vec::new();
    for v in versions {
        match v.version_type.as_deref() {
            Some("release") => releases.push(v),
            Some("beta") => betas.push(v),
            _ => others.push(v),
        }
    }
    releases.extend(betas);
    releases.extend(others);
    releases
}

pub(crate) fn parse_java_major_constraint(raw: &str) -> Option<u32> {
    let s = raw.trim();
    if let Some(rest) = s.strip_prefix(">=") {
        rest.trim().split('.').next()?.parse::<u32>().ok()
    } else if let Some(rest) = s.strip_prefix('>') {
        rest.trim().split('.').next()?.parse::<u32>().ok().map(|n| n + 1)
    } else if let Some(rest) = s.trim_start_matches(['^', '~', '=']).split('.').next() {
        rest.trim().parse::<u32>().ok()
    } else {
        None
    }
}

/// Reads `fabric.mod.json` inside a `.jar` to extract `(mod_id, required_java_major)`.
pub fn jar_fabric_id_and_java(jar_path: &Path) -> (Option<String>, Option<u32>) {
    let Ok(file) = fs::File::open(jar_path) else {
        return (None, None);
    };
    let Ok(mut archive) = zip::ZipArchive::new(file) else {
        return (None, None);
    };
    let Ok(mut entry) = archive.by_name("fabric.mod.json") else {
        return (None, None);
    };
    let mut buf = String::new();
    if entry.read_to_string(&mut buf).is_err() {
        return (None, None);
    }
    let Ok(val) = serde_json::from_str::<serde_json::Value>(&buf) else {
        return (None, None);
    };
    let mod_id = val.get("id").and_then(|v| v.as_str()).map(|s| s.to_string());
    let req_java = val.get("depends").and_then(|d| d.get("java")).and_then(|j| {
        if let Some(s) = j.as_str() {
            parse_java_major_constraint(s)
        } else if let Some(arr) = j.as_array() {
            arr.iter()
                .filter_map(|x| x.as_str().and_then(parse_java_major_constraint))
                .max()
        } else {
            None
        }
    });
    (mod_id, req_java)
}

pub fn jar_required_java_major(jar_path: &Path) -> Option<u32> {
    jar_fabric_id_and_java(jar_path).1
}

/// Removes any other `.jar` in `target` that declares the same Fabric `mod_id` (prevents duplicate/conflicting versions).
fn remove_other_jars_with_mod_id(target: &Path, keep_path: &Path, mod_id: &str) {
    let Ok(entries) = fs::read_dir(target) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p == keep_path {
            continue;
        }
        let is_jar = p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("jar")).unwrap_or(false);
        if !is_jar {
            continue;
        }
        if jar_fabric_id_and_java(&p).0.as_deref() == Some(mod_id) {
            let _ = fs::remove_file(&p);
        }
    }
}

fn is_windows_reserved_component(component: &str) -> bool {
    let device = component
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end_matches([' ', '.'])
        .to_ascii_uppercase();
    matches!(device.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CLOCK$" | "CONIN$" | "CONOUT$")
        || (1..=9).any(|n| device == format!("COM{}", n) || device == format!("LPT{}", n))
}

fn validate_modrinth_filename(filename: &str) -> Result<(), String> {
    if filename.trim().is_empty()
        || filename == "."
        || filename == ".."
        || filename.contains('/')
        || filename.contains('\\')
        || filename.contains(':')
        || filename.ends_with([' ', '.'])
        || filename.encode_utf16().count() > 240
        || filename.chars().any(|c| c.is_control() || matches!(c, '<' | '>' | '"' | '|' | '?' | '*'))
        || is_windows_reserved_component(filename)
    {
        return Err(format!("Modrinth trả về filename không an toàn: '{}'.", filename));
    }
    Ok(())
}

fn download_version_file(
    client: &Client,
    kind: ContentKind,
    project: &str,
    ver: &ProjectVersion,
    loader_slug: &str,
    mc_version: &str,
    target: &Path,
    status: &Arc<Mutex<String>>,
) -> Result<PathBuf, String> {
    let file = ver
        .files
        .iter()
        .find(|f| f.primary.unwrap_or(false))
        .or_else(|| ver.files.first())
        .ok_or_else(|| format!("'{}' không có file tải về", project))?;

    validate_modrinth_filename(&file.filename)?;
    let dest = target.join(&file.filename);
    let sha1 = file.hashes.as_ref().and_then(|h| h.sha1.as_deref());
    if sha1.is_some() && dest.exists() && verify_file_sha1(&dest, sha1) {
        return Ok(dest);
    }
    if dest.exists() {
        fs::remove_file(&dest).map_err(|e| format!("Không thể loại bỏ file mod cũ '{}': {}", dest.display(), e))?;
    }

    let cache_file = if kind == ContentKind::Mod {
        shared_mod_cache_dir(target, loader_slug, mc_version).map(|d| d.join(&file.filename))
    } else {
        None
    };
    if let Some(ref cf) = cache_file {
        // Reuse cached artifacts only when a real checksum is available.
        if sha1.is_some() && cf.exists() && verify_file_sha1(cf, sha1) {
            if fs::copy(cf, &dest).is_ok() && verify_file_sha1(&dest, sha1) {
                return Ok(dest);
            }
            let _ = fs::remove_file(&dest);
        }
    }

    set_status(status, &format!("Đang tải {}...", file.filename));
    download_file_verified(client, &file.url, &dest, sha1)?;
    if let Some(ref cf) = cache_file {
        // The shared cache is an optimization, not a requirement for successful installation.
        if let Some(parent) = cf.parent() {
            if fs::create_dir_all(parent).is_ok() {
                let _ = fs::copy(&dest, cf);
            }
        }
    }
    Ok(dest)
}

fn install_required_dependencies(
    client: &Client,
    kind: ContentKind,
    dependencies: &[Dependency],
    mc_version: &str,
    loader_slug: &str,
    target: &Path,
    status: &Arc<Mutex<String>>,
    visited: &mut HashSet<String>,
    owner: &str,
) -> Result<(), String> {
    if kind != ContentKind::Mod {
        return Ok(());
    }
    for dep in dependencies.iter().filter(|dep| dep.dependency_type == "required") {
        let project_id = dep.project_id.as_deref().ok_or_else(|| {
            format!("Mod '{}' khai báo dependency bắt buộc nhưng thiếu project_id.", owner)
        })?;
        if let Some(version_id) = dep.version_id.as_deref() {
            let key = format!("{}:{}", project_id, version_id);
            if visited.insert(key) {
                install_exact_version(
                    client,
                    kind,
                    project_id,
                    version_id,
                    mc_version,
                    loader_slug,
                    target,
                    status,
                    visited,
                )
                .map_err(|e| format!("Dependency bắt buộc '{}' (version {}): {}", project_id, version_id, e))?;
            }
        } else {
            install_recursive(
                client,
                kind,
                project_id,
                mc_version,
                loader_slug,
                target,
                status,
                visited,
            )
            .map_err(|e| format!("Dependency bắt buộc '{}': {}", project_id, e))?;
        }
    }
    Ok(())
}

fn install_exact_version(
    client: &Client,
    kind: ContentKind,
    project: &str,
    version_id: &str,
    mc_version: &str,
    loader_slug: &str,
    target: &Path,
    status: &Arc<Mutex<String>>,
    visited: &mut HashSet<String>,
) -> Result<String, String> {
    let ver = fetch_version_by_id(client, version_id)?;
    install_required_dependencies(
        client,
        kind,
        &ver.dependencies,
        mc_version,
        loader_slug,
        target,
        status,
        visited,
        project,
    )?;
    let dest = download_version_file(client, kind, project, &ver, loader_slug, mc_version, target, status)?;
    if kind == ContentKind::Mod {
        if let (Some(mod_id), _) = jar_fabric_id_and_java(&dest) {
            remove_other_jars_with_mod_id(target, &dest, &mod_id);
        }
    }
    Ok(dest.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_string())
}

fn install_recursive(
    client: &Client,
    kind: ContentKind,
    project: &str,
    mc_version: &str,
    loader_slug: &str,
    target: &Path,
    status: &Arc<Mutex<String>>,
    visited: &mut HashSet<String>,
) -> Result<String, String> {
    if !visited.insert(project.to_string()) {
        return Ok(String::new());
    }
    if kind == ContentKind::Mod && project == "inventoryhud" {
        return install_inventory_hud(client, mc_version, target, status);
    }
    let loaders = match kind {
        ContentKind::Mod | ContentKind::Modpack => format!("[\"{}\"]", loader_slug),
        ContentKind::ResourcePack => "[\"minecraft\"]".to_string(),
        ContentKind::Shader => "[\"iris\"]".to_string(),
    };
    let mut versions = fetch_versions(client, project, Some(&loaders), Some(mc_version)).unwrap_or_default();
    if versions.is_empty() && kind != ContentKind::Mod {
        versions = fetch_versions(client, project, Some(&loaders), None).unwrap_or_default();
        if versions.is_empty() {
            versions = fetch_versions(client, project, None, None).unwrap_or_default();
        }
    }
    if versions.is_empty() && kind == ContentKind::Mod {
        for fb in compatible_mc_fallbacks(mc_version) {
            versions = fetch_versions(client, project, Some(&loaders), Some(fb)).unwrap_or_default();
            if !versions.is_empty() {
                break;
            }
        }
    }
    if versions.is_empty() && kind == ContentKind::Mod && project == "modernfix" {
        // ModernFix-mVUS provides officially maintained builds for 1.21.4..1.21.11 & 26.x
        versions = fetch_versions(client, "modernfix-mvus", Some(&loaders), Some(mc_version)).unwrap_or_default();
        if versions.is_empty() {
            for fb in compatible_mc_fallbacks(mc_version) {
                versions = fetch_versions(client, "modernfix-mvus", Some(&loaders), Some(fb)).unwrap_or_default();
                if !versions.is_empty() {
                    break;
                }
            }
        }
    }
    if versions.is_empty() && kind == ContentKind::Shader {
        // Many shader packs work on every version even if not tagged
        versions = fetch_versions(client, project, Some(&loaders), None)?;
    }

    let ordered = order_versions_by_stability(&versions);
    if ordered.is_empty() {
        return Err(format!("'{}' chưa có bản cho Minecraft {}", project, mc_version));
    }

    let rec_java = crate::java::recommended_java_major(mc_version, None);
    let max_tries = if kind == ContentKind::Mod { ordered.len().min(6) } else { 1 };
    let mut chosen_dest: Option<PathBuf> = None;
    let mut chosen_ver: Option<&ProjectVersion> = None;

    for ver in ordered.into_iter().take(max_tries) {
        let dest = download_version_file(client, kind, project, ver, loader_slug, mc_version, target, status)?;
        if kind == ContentKind::Mod {
            if let Some(req_java) = jar_required_java_major(&dest) {
                if req_java > rec_java {
                    // Skip builds requiring a newer Java (e.g. c2me 0.4.0-alpha requiring Java 25 on MC 1.21.1)
                    let _ = fs::remove_file(&dest);
                    continue;
                }
            }
        }
        chosen_dest = Some(dest);
        chosen_ver = Some(ver);
        break;
    }

    let (Some(dest), Some(ver)) = (chosen_dest, chosen_ver) else {
        return Err(format!(
            "'{}' chỉ có bản yêu cầu Java mới hơn Java {} cho Minecraft {}",
            project, rec_java, mc_version
        ));
    };

    if kind == ContentKind::Mod {
        if let Err(error) = install_required_dependencies(
            client,
            kind,
            &ver.dependencies,
            mc_version,
            loader_slug,
            target,
            status,
            visited,
            project,
        ) {
            // Do not leave the parent mod installed when one of its required
            // dependencies failed; that would make a failed operation look partial-successful.
            let _ = fs::remove_file(&dest);
            return Err(error);
        }
        if let (Some(mod_id), _) = jar_fabric_id_and_java(&dest) {
            remove_other_jars_with_mod_id(target, &dest, &mod_id);
        }
    }

    Ok(dest.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_string())
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SimpleSemver {
    nums: [u32; 3],
    pre: Option<String>,
}

fn parse_simple_semver(raw: &str) -> Option<SimpleSemver> {
    let base = raw.trim().split('+').next()?.trim();
    let (core, pre) = match base.split_once('-') {
        Some((c, p)) => (c, Some(p.to_string())),
        None => (base, None),
    };
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u32>().ok()?;
    let minor = parts.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
    let patch = parts.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
    Some(SimpleSemver {
        nums: [major, minor, patch],
        pre,
    })
}

fn cmp_prerelease(pa: &str, pb: &str) -> std::cmp::Ordering {
    let mut ia = pa.split('.');
    let mut ib = pb.split('.');
    loop {
        match (ia.next(), ib.next()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, Some(_)) => return std::cmp::Ordering::Less,
            (Some(_), None) => return std::cmp::Ordering::Greater,
            (Some(sa), Some(sb)) => {
                let ord = match (sa.parse::<u32>(), sb.parse::<u32>()) {
                    (Ok(na), Ok(nb)) => na.cmp(&nb),
                    (Ok(_), Err(_)) => std::cmp::Ordering::Less,
                    (Err(_), Ok(_)) => std::cmp::Ordering::Greater,
                    (Err(_), Err(_)) => sa.cmp(sb),
                };
                if ord != std::cmp::Ordering::Equal {
                    return ord;
                }
            }
        }
    }
}

fn cmp_semver(a: &SimpleSemver, b: &SimpleSemver) -> std::cmp::Ordering {
    match a.nums.cmp(&b.nums) {
        std::cmp::Ordering::Equal => match (&a.pre, &b.pre) {
            (None, None) => std::cmp::Ordering::Equal,
            (None, Some(_)) => std::cmp::Ordering::Greater, // release > pre-release
            (Some(_), None) => std::cmp::Ordering::Less,
            (Some(pa), Some(pb)) => cmp_prerelease(pa, pb),
        },
        ord => ord,
    }
}

pub(crate) fn satisfies_single_constraint(ver: &str, raw_constraint: &str) -> bool {
    let c = raw_constraint.trim();
    if c.is_empty() || c == "*" {
        return true;
    }
    if let Some(rest) = c.strip_prefix(">=") {
        if let (Some(va), Some(vb)) = (parse_simple_semver(ver), parse_simple_semver(rest)) {
            return cmp_semver(&va, &vb) != std::cmp::Ordering::Less;
        }
    } else if let Some(rest) = c.strip_prefix("<=") {
        if let (Some(va), Some(vb)) = (parse_simple_semver(ver), parse_simple_semver(rest)) {
            return cmp_semver(&va, &vb) != std::cmp::Ordering::Greater;
        }
    } else if let Some(rest) = c.strip_prefix('>') {
        if let (Some(va), Some(vb)) = (parse_simple_semver(ver), parse_simple_semver(rest)) {
            return cmp_semver(&va, &vb) == std::cmp::Ordering::Greater;
        }
    } else if let Some(rest) = c.strip_prefix('<') {
        if let (Some(va), Some(vb)) = (parse_simple_semver(ver), parse_simple_semver(rest)) {
            return cmp_semver(&va, &vb) == std::cmp::Ordering::Less;
        }
    } else if let Some(rest) = c.strip_prefix('^') {
        if let (Some(va), Some(vb)) = (parse_simple_semver(ver), parse_simple_semver(rest)) {
            return va.nums[0] == vb.nums[0] && cmp_semver(&va, &vb) != std::cmp::Ordering::Less;
        }
    } else if let Some(rest) = c.strip_prefix('~') {
        if let (Some(va), Some(vb)) = (parse_simple_semver(ver), parse_simple_semver(rest)) {
            return va.nums[0] == vb.nums[0]
                && va.nums[1] == vb.nums[1]
                && cmp_semver(&va, &vb) != std::cmp::Ordering::Less;
        }
    } else {
        let target = c.strip_prefix('=').unwrap_or(c).trim();
        if let Some(prefix) = target.strip_suffix(".x").or_else(|| target.strip_suffix(".*")) {
            return ver == prefix || ver.starts_with(&format!("{}.", prefix));
        }
        if ver.trim() == target {
            return true;
        }
        if let (Some(va), Some(vb)) = (parse_simple_semver(ver), parse_simple_semver(target)) {
            return va == vb;
        }
    }
    false
}

pub(crate) fn satisfies_all_constraints(ver: &str, depends: &[String], breaks: &[String]) -> bool {
    let deps_ok = depends.is_empty()
        || depends.iter().any(|c| {
            c.split(' ')
                .filter(|s| !s.trim().is_empty())
                .all(|part| satisfies_single_constraint(ver, part))
        });
    let breaks_hit = breaks.iter().any(|c| {
        c.split(' ')
            .filter(|s| !s.trim().is_empty())
            .all(|part| satisfies_single_constraint(ver, part))
    });
    deps_ok && !breaks_hit
}

fn extract_sodium_constraints(val: &serde_json::Value, section: &str, out: &mut Vec<String>) {
    let Some(entry) = val.get(section).and_then(|s| s.get("sodium")) else {
        return;
    };
    if let Some(s) = entry.as_str() {
        out.push(s.to_string());
    } else if let Some(arr) = entry.as_array() {
        for item in arr {
            if let Some(s) = item.as_str() {
                out.push(s.to_string());
            }
        }
    }
}

/// Ensures the installed `sodium` jar satisfies `depends.sodium` and `breaks.sodium` of all other mods in `mods_dir`.
fn reconcile_sodium_version(
    client: &Client,
    mc_version: &str,
    loader_slug: &str,
    mods_dir: &Path,
    status: &Arc<Mutex<String>>,
) {
    let Ok(entries) = fs::read_dir(mods_dir) else {
        return;
    };
    let mut current_sodium_ver: Option<String> = None;
    let mut depends: Vec<String> = Vec::new();
    let mut breaks: Vec<String> = Vec::new();

    for entry in entries.flatten() {
        let p = entry.path();
        if !p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("jar")).unwrap_or(false) {
            continue;
        }
        let Ok(file) = fs::File::open(&p) else { continue };
        let Ok(mut archive) = zip::ZipArchive::new(file) else { continue };
        let Ok(mut fmj) = archive.by_name("fabric.mod.json") else { continue };
        let mut buf = String::new();
        if fmj.read_to_string(&mut buf).is_err() {
            continue;
        }
        let Ok(val) = serde_json::from_str::<serde_json::Value>(&buf) else { continue };
        if val.get("id").and_then(|v| v.as_str()) == Some("sodium") {
            current_sodium_ver = val.get("version").and_then(|v| v.as_str()).map(|s| s.to_string());
        } else {
            extract_sodium_constraints(&val, "depends", &mut depends);
            extract_sodium_constraints(&val, "breaks", &mut breaks);
        }
    }

    if depends.is_empty() && breaks.is_empty() {
        return;
    }
    if let Some(ref cur) = current_sodium_ver {
        if satisfies_all_constraints(cur, &depends, &breaks) {
            return;
        }
    }

    let loaders = format!("[\"{}\"]", loader_slug);
    let Ok(versions) = fetch_versions(client, "sodium", Some(&loaders), Some(mc_version)) else {
        return;
    };
    let ordered = order_versions_by_stability(&versions);
    let matching = ordered.into_iter().find(|v| {
        v.version_number
            .as_deref()
            .map(|vn| satisfies_all_constraints(vn, &depends, &breaks))
            .unwrap_or(false)
    });
    if let Some(ver) = matching {
        set_status(status, "🔄 Đang đồng bộ phiên bản Sodium tương thích...");
        if let Ok(dest) = download_version_file(client, ContentKind::Mod, "sodium", ver, loader_slug, mc_version, mods_dir, status) {
            remove_other_jars_with_mod_id(mods_dir, &dest, "sodium");
        }
    }
}

pub fn list_installed(kind: ContentKind, game_dir: &Path) -> Vec<InstalledItem> {
    let dir = game_dir.join(kind.folder());
    let mut list = Vec::new();
    let Ok(entries) = fs::read_dir(&dir) else {
        return list;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()).map(|s| s.to_string()) else {
            continue;
        };
        let is_dir = path.is_dir();
        let enabled = match kind {
            ContentKind::Mod => {
                if name.ends_with(".jar") {
                    true
                } else if name.ends_with(".jar.disabled") {
                    false
                } else {
                    continue;
                }
            }
            _ => {
                if !(is_dir || name.ends_with(".zip")) {
                    continue;
                }
                true
            }
        };
        let size_kb = if is_dir { 0 } else { entry.metadata().map(|m| m.len() / 1024).unwrap_or(0) };
        let meta = if kind == ContentKind::Mod && !is_dir {
            parse_jar_metadata(&path)
        } else {
            JarMetadata::default()
        };
        list.push(InstalledItem {
            name,
            path,
            enabled,
            size_kb,
            is_dir,
            mod_id: meta.mod_id,
            display_name: meta.display_name,
            version: meta.version,
            description: meta.description,
            loader_hint: meta.loader_hint,
        });
    }
    list.sort_by_key(|a| a.name.to_lowercase());
    list
}

pub fn matches_mod_slug(filename: &str, slug: &str) -> bool {
    let lower = filename.to_lowercase();
    let s = slug.to_lowercase();
    if s == "sodium" {
        return lower.starts_with("sodium-") && !lower.starts_with("sodium-extra");
    }
    let clean_file = lower.replace(['-', '_', '.'], "");
    let clean_slug = s.replace(['-', '_', '.'], "");
    clean_file.contains(&clean_slug)
}

pub fn has_mod(game_dir: &Path, needle: &str) -> bool {
    list_installed(ContentKind::Mod, game_dir)
        .iter()
        .any(|m| m.enabled && matches_mod_slug(&m.name, needle))
}

/// Returns a friendly Vietnamese title + description for known optimization/utility mod JARs
pub fn describe_mod_file(filename: &str) -> Option<&'static str> {
    for (slug, label) in FPS_PACK.iter().chain(LEGACY_EXTRA_MODS.iter()) {
        if matches_mod_slug(filename, slug) {
            return Some(*label);
        }
    }
    if matches_mod_slug(filename, DH_SLUG) {
        return Some("Distant Horizons – Vẽ địa hình giả lập LOD tầm xa (tới 1024 chunk)");
    }
    for (slug, _name, desc) in FAMOUS_MODS_FALLBACK {
        if matches_mod_slug(filename, slug) {
            return Some(*desc);
        }
    }
    None
}

fn install_inventory_hud(
    client: &Client,
    mc_version: &str,
    target: &Path,
    status: &Arc<Mutex<String>>,
) -> Result<String, String> {
    #[derive(Deserialize)]
    struct CfWidget {
        files: Vec<CfFile>,
    }
    #[derive(Deserialize)]
    struct CfFile {
        id: u64,
        name: String,
        #[serde(default)]
        versions: Vec<String>,
    }
    let resp = client
        .get("https://api.cfwidget.com/357540")
        .header("User-Agent", UA)
        .timeout(Duration::from_secs(20))
        .send()
        .map_err(|e| format!("Không kết nối được kho Inventory HUD+: {}", e))?;
    let mut files = resp
        .json::<CfWidget>()
        .map_err(|e| format!("Lỗi đọc phiên bản Inventory HUD+: {}", e))?
        .files;
    files.sort_by(|a, b| b.id.cmp(&a.id));
    let needle = format!(".{}-", mc_version);
    let file = files
        .into_iter()
        .find(|f| {
            let n = f.name.to_lowercase();
            n.contains("fabric") && (n.contains(&needle) || f.versions.iter().any(|v| v == mc_version))
        })
        .ok_or_else(|| format!("Inventory HUD+ chưa có bản cho Minecraft {}", mc_version))?;
    let dest = target.join(&file.name);
    if !dest.exists() {
        set_status(status, &format!("Đang tải {}...", file.name));
        let url = format!(
            "https://edge.forgecdn.net/files/{}/{}/{}",
            file.id / 1000,
            file.id % 1000,
            file.name
        );
        download_file_verified(client, &url, &dest, None)?;
    }
    Ok(file.name)
}

pub fn toggle_mod(item: &InstalledItem) -> Result<(), String> {
    let new_name = if item.enabled {
        format!("{}.disabled", item.name)
    } else {
        item.name.trim_end_matches(".disabled").to_string()
    };
    let new_path = item.path.parent().unwrap_or_else(|| Path::new(".")).join(new_name);
    fs::rename(&item.path, new_path).map_err(|e| format!("Không đổi được trạng thái: {}", e))
}

pub fn delete_item(item: &InstalledItem) -> Result<(), String> {
    if item.is_dir {
        fs::remove_dir_all(&item.path).map_err(|e| e.to_string())
    } else {
        fs::remove_file(&item.path).map_err(|e| e.to_string())
    }
}

fn set_status(status: &Arc<Mutex<String>>, msg: &str) {
    if let Ok(mut g) = status.lock() {
        *g = msg.to_string();
    }
}

#[derive(Debug, Clone, Deserialize)]
struct MrpackIndex {
    #[serde(default, rename = "formatVersion")]
    format_version: u32,
    #[serde(default)]
    game: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    dependencies: HashMap<String, String>,
    #[serde(default)]
    files: Vec<MrpackFile>,
}

#[derive(Debug, Clone, Deserialize)]
struct MrpackFile {
    path: String,
    #[serde(default)]
    downloads: Vec<String>,
    hashes: Option<Hashes>,
    env: Option<MrpackEnv>,
}

#[derive(Debug, Clone, Deserialize)]
struct MrpackEnv {
    client: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MrpackMetadata {
    pub name: String,
    pub mc_version: String,
    pub loader: ModLoader,
    pub loader_version: Option<String>,
}

#[derive(Debug, Clone)]
pub struct MrpackInstallReport {
    pub metadata: MrpackMetadata,
    pub downloaded_files: usize,
    pub override_files: usize,
}

const MAX_MRPACK_ARCHIVE_BYTES: u64 = 1024 * 1024 * 1024;
const MAX_MRPACK_INDEX_BYTES: u64 = 4 * 1024 * 1024;
const MAX_MRPACK_ENTRY_BYTES: u64 = 256 * 1024 * 1024;
const MAX_MRPACK_TOTAL_UNCOMPRESSED_BYTES: u64 = 1024 * 1024 * 1024;
const MAX_MRPACK_TOTAL_DOWNLOAD_BYTES: u64 = 1024 * 1024 * 1024;
const MAX_MRPACK_ENTRIES: usize = 10_000;

fn validate_minecraft_version(raw: &str) -> Result<String, String> {
    let version = raw.trim();
    let bytes = version.as_bytes();
    let separators = |byte: u8| matches!(byte, b'.' | b'-' | b'_' | b'+');
    let valid = !bytes.is_empty()
        && bytes.len() <= 32
        && bytes.first().is_some_and(|byte| byte.is_ascii_alphanumeric())
        && bytes.last().is_some_and(|byte| byte.is_ascii_alphanumeric())
        && bytes.iter().any(|byte| byte.is_ascii_digit())
        && bytes.iter().all(|byte| byte.is_ascii_alphanumeric() || separators(*byte))
        && !bytes.windows(2).any(|pair| separators(pair[0]) && separators(pair[1]));

    if !valid {
        return Err(format!(
            "Phiên bản Minecraft trong modpack không hợp lệ: '{}'.",
            version
        ));
    }
    Ok(version.to_string())
}

fn parse_mrpack_metadata(index: &MrpackIndex) -> Result<MrpackMetadata, String> {
    if index.format_version != 1 {
        return Err(format!(
            "Không hỗ trợ Modrinth modpack formatVersion {} (chỉ hỗ trợ version 1).",
            index.format_version
        ));
    }
    if index.game != "minecraft" {
        return Err(format!(
            "Archive khai báo game '{}' thay vì 'minecraft'.",
            index.game
        ));
    }

    let mc_version = index
        .dependencies
        .get("minecraft")
        .map(String::as_str)
        .ok_or_else(|| "Modpack không khai báo phiên bản Minecraft trong dependencies.minecraft.".to_string())
        .and_then(validate_minecraft_version)?;

    let pack_name = if index.name.trim().is_empty() {
        "Modpack".to_string()
    } else {
        index.name.trim().to_string()
    };
    if pack_name.chars().count() > 80 || pack_name.chars().any(|c| c.is_control()) {
        return Err("Tên modpack quá dài hoặc chứa ký tự điều khiển (giới hạn 80 ký tự).".to_string());
    }

    let loader_specs = [
        ("fabric-loader", ModLoader::Fabric),
        ("neoforge", ModLoader::NeoForge),
        ("forge", ModLoader::Forge),
    ];
    for dependency_id in index.dependencies.keys() {
        if !matches!(
            dependency_id.as_str(),
            "minecraft" | "fabric-loader" | "neoforge" | "forge" | "quilt-loader"
        ) {
            return Err(format!(
                "Modpack '{}' yêu cầu dependency/loader '{}', VN Launcher chưa hỗ trợ ID này nên không thể chọn loader an toàn.",
                pack_name, dependency_id
            ));
        }
    }
    if let Some(quilt_version) = index.dependencies.get("quilt-loader") {
        return Err(format!(
            "Modpack '{}' yêu cầu Quilt Loader {}, nhưng VN Launcher hiện chưa hỗ trợ Quilt. Không tạo instance sai cấu hình.",
            pack_name, quilt_version
        ));
    }

    let selected: Vec<(&str, ModLoader, String)> = loader_specs
        .iter()
        .filter_map(|(key, loader)| {
            index.dependencies.get(*key).map(|version| (*key, *loader, version.trim().to_string()))
        })
        .collect();
    if selected.len() > 1 {
        return Err(format!(
            "Modpack '{}' khai báo nhiều mod loader cùng lúc: {}.",
            pack_name,
            selected.iter().map(|(key, _, _)| *key).collect::<Vec<_>>().join(", ")
        ));
    }

    let (loader, loader_version) = match selected.first() {
        Some((_, _loader, version)) if version.is_empty() => {
            return Err(format!("Modpack '{}' khai báo loader nhưng không có phiên bản loader.", pack_name));
        }
        Some((_, loader, version)) => {
            if version.len() > 64
                || !version.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'))
            {
                return Err(format!("Phiên bản loader trong modpack không hợp lệ: '{}'.", version));
            }
            (*loader, Some(version.clone()))
        }
        None => (ModLoader::Vanilla, None),
    };

    Ok(MrpackMetadata {
        name: pack_name,
        mc_version,
        loader,
        loader_version,
    })
}

/// Convert a path stored in an untrusted mrpack into a safe, relative path.
/// Both slash styles are normalized so Windows paths are rejected on every OS.
fn safe_mrpack_relative_path(raw: &str) -> Result<PathBuf, String> {
    let normalized = raw.replace('\\', "/");
    let trimmed = normalized.trim_end_matches('/');
    if trimmed.is_empty() || normalized.starts_with('/') || normalized.starts_with("//") {
        return Err(format!("Đường dẫn archive không hợp lệ: '{}'.", raw));
    }

    let mut relative = PathBuf::new();
    for component in trimmed.split('/') {
        if component.is_empty()
            || component == "."
            || component == ".."
            || component.contains(':')
            || component.ends_with([' ', '.'])
            || component.encode_utf16().count() > 240
            || component.chars().any(|c| c.is_control() || matches!(c, '<' | '>' | '"' | '|' | '?' | '*'))
            || is_windows_reserved_component(component)
        {
            return Err(format!("Đường dẫn archive không an toàn: '{}'.", raw));
        }
        relative.push(component);
    }
    Ok(relative)
}

fn validate_mrpack_archive(path: &Path, archive: &mut zip::ZipArchive<fs::File>) -> Result<(), String> {
    let archive_size = fs::metadata(path).map_err(|e| format!("Không đọc được kích thước .mrpack: {}", e))?.len();
    if archive_size > MAX_MRPACK_ARCHIVE_BYTES {
        return Err(format!(
            "File .mrpack quá lớn ({} MiB). Giới hạn hiện tại là {} MiB.",
            archive_size / (1024 * 1024),
            MAX_MRPACK_ARCHIVE_BYTES / (1024 * 1024)
        ));
    }
    if archive.len() > MAX_MRPACK_ENTRIES {
        return Err(format!(
            "Archive có {} mục; vượt giới hạn {} mục.",
            archive.len(), MAX_MRPACK_ENTRIES
        ));
    }

    let mut total_uncompressed = 0u64;
    for i in 0..archive.len() {
        let entry = archive.by_index(i).map_err(|e| format!("Không đọc được mục archive #{}: {}", i, e))?;
        let name = entry.name().to_string();
        let normalized_name = name.replace('\\', "/");
        let size = entry.size();
        if size > MAX_MRPACK_ENTRY_BYTES {
            return Err(format!(
                "Mục '{}' vượt giới hạn {} MiB.",
                name,
                MAX_MRPACK_ENTRY_BYTES / (1024 * 1024)
            ));
        }
        total_uncompressed = total_uncompressed
            .checked_add(size)
            .ok_or_else(|| "Tổng dung lượng giải nén bị tràn số.".to_string())?;
        if total_uncompressed > MAX_MRPACK_TOTAL_UNCOMPRESSED_BYTES {
            return Err(format!(
                "Archive có tổng dung lượng giải nén vượt giới hạn {} MiB.",
                MAX_MRPACK_TOTAL_UNCOMPRESSED_BYTES / (1024 * 1024)
            ));
        }
        if name == "modrinth.index.json" && size > MAX_MRPACK_INDEX_BYTES {
            return Err("modrinth.index.json vượt giới hạn 4 MiB.".to_string());
        }
        if let Some(mode) = entry.unix_mode() {
            if mode & 0o170000 == 0o120000 {
                return Err(format!("Archive chứa symbolic link không được hỗ trợ: '{}'.", name));
            }
        }
        if let Some(rel) = normalized_name
            .strip_prefix("overrides/")
            .or_else(|| normalized_name.strip_prefix("client-overrides/"))
        {
            if !(rel.is_empty() && entry.is_dir()) {
                safe_mrpack_relative_path(rel)?;
            }
        }
    }
    Ok(())
}

fn read_mrpack_index(archive: &mut zip::ZipArchive<fs::File>) -> Result<MrpackIndex, String> {
    let mut entry = archive
        .by_name("modrinth.index.json")
        .map_err(|_| "File .mrpack thiếu modrinth.index.json.".to_string())?;
    let mut raw = String::new();
    entry
        .by_ref()
        .take(MAX_MRPACK_INDEX_BYTES + 1)
        .read_to_string(&mut raw)
        .map_err(|e| format!("Không đọc được modrinth.index.json: {}", e))?;
    if raw.len() as u64 > MAX_MRPACK_INDEX_BYTES {
        return Err("modrinth.index.json vượt giới hạn 4 MiB.".to_string());
    }
    serde_json::from_str(&raw).map_err(|e| format!("Lỗi đọc modrinth.index.json: {}", e))
}

/// Read and validate the metadata before creating a new instance.
pub fn inspect_mrpack_file(path: &Path) -> Result<MrpackMetadata, String> {
    let file = fs::File::open(path).map_err(|e| format!("Không mở được file .mrpack: {}", e))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("File .mrpack không hợp lệ: {}", e))?;
    validate_mrpack_archive(path, &mut archive)?;
    let index = read_mrpack_index(&mut archive)?;
    let metadata = parse_mrpack_metadata(&index)?;

    if index.files.len() > MAX_MRPACK_ENTRIES {
        return Err(format!(
            "modrinth.index.json khai báo {} file; vượt giới hạn {} file.",
            index.files.len(), MAX_MRPACK_ENTRIES
        ));
    }
    let mut seen_paths = HashSet::new();
    for file in &index.files {
        if file.path.ends_with('/') || file.path.ends_with('\\') {
            return Err(format!("Đường dẫn file trong modpack kết thúc bằng dấu phân cách: '{}'.", file.path));
        }
        let relative = safe_mrpack_relative_path(&file.path)?;
        let key = relative.to_string_lossy().to_lowercase();
        if !seen_paths.insert(key) {
            return Err(format!("Modpack chứa đường dẫn file bị trùng: '{}'.", file.path));
        }
        let sha1 = file
            .hashes
            .as_ref()
            .and_then(|hashes| hashes.sha1.as_deref())
            .ok_or_else(|| format!("File '{}' thiếu SHA-1 để xác minh tính toàn vẹn.", file.path))?;
        if sha1.len() != 40 || !sha1.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(format!("File '{}' có SHA-1 không hợp lệ.", file.path));
        }
    }
    Ok(metadata)
}

fn create_mrpack_staging_dir(game_dir: &Path) -> Result<PathBuf, String> {
    let parent = game_dir
        .parent()
        .ok_or_else(|| "Không xác định được thư mục cha của instance.".to_string())?;
    fs::create_dir_all(parent).map_err(|e| format!("Không tạo được thư mục instance: {}", e))?;
    let base = game_dir.file_name().and_then(|s| s.to_str()).unwrap_or("minecraft");
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    for attempt in 0..10u32 {
        let candidate = parent.join(format!(
            ".{}.mrpack-staging-{}-{}-{}",
            base,
            std::process::id(),
            now,
            attempt
        ));
        match fs::create_dir(&candidate) {
            Ok(()) => return Ok(candidate),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("Không tạo được thư mục staging: {}", e)),
        }
    }
    Err("Không tạo được thư mục staging duy nhất cho modpack.".to_string())
}

fn format_failed_mrpack_files(pack_name: &str, errors: &[String]) -> String {
    let mut sorted = errors.to_vec();
    sorted.sort();
    sorted.dedup();
    format!(
        "Không thể cài hoàn chỉnh modpack '{}' ({} file lỗi):\n{}",
        pack_name,
        sorted.len(),
        sorted.iter().map(|e| format!("- {}", e)).collect::<Vec<_>>().join("\n")
    )
}

/// Installs a `.mrpack` into a fresh instance directory using staging + atomic promotion.
/// A partially installed pack is discarded and is never reported as successful.
pub fn install_mrpack_file(
    client: &Client,
    mrpack_path: &Path,
    game_dir: &Path,
    expected_metadata: &MrpackMetadata,
    status: &Arc<Mutex<String>>,
) -> Result<MrpackInstallReport, String> {
    let metadata = inspect_mrpack_file(mrpack_path)?;
    if &metadata != expected_metadata {
        return Err("Metadata của file .mrpack đã thay đổi sau bước kiểm tra; đã hủy cài đặt để tránh tạo instance sai phiên bản.".to_string());
    }
    if game_dir.exists() {
        return Err(format!(
            "Thư mục đích '{}' đã tồn tại. Import modpack cần một instance mới để không ghi đè dữ liệu hiện có.",
            game_dir.display()
        ));
    }

    let archive_file = fs::File::open(mrpack_path).map_err(|e| format!("Không mở lại được file .mrpack: {}", e))?;
    let mut archive = zip::ZipArchive::new(archive_file).map_err(|e| format!("File .mrpack không hợp lệ: {}", e))?;
    validate_mrpack_archive(mrpack_path, &mut archive)?;
    let index = read_mrpack_index(&mut archive)?;
    let staging_dir = create_mrpack_staging_dir(game_dir)?;

    let install_result = (|| -> Result<MrpackInstallReport, String> {
        let client_files: Vec<MrpackFile> = index
            .files
            .into_iter()
            .filter(|mf| {
                mf.env
                    .as_ref()
                    .and_then(|e| e.client.as_deref())
                    .map(|c| c != "unsupported")
                    .unwrap_or(true)
            })
            .collect();
        let total = client_files.len();
        set_status(status, &format!("Đang tải {} file của {}...", total, metadata.name));

        let mut failed_files = Vec::new();
        let mut total_downloaded_bytes = 0u64;
        for (index, mf) in client_files.iter().enumerate() {
            let rel = match safe_mrpack_relative_path(&mf.path) {
                Ok(path) => path,
                Err(e) => {
                    failed_files.push(format!("{}: {}", mf.path, e));
                    set_status(status, &format!("Đang cài {} ({}/{})...", metadata.name, index + 1, total));
                    continue;
                }
            };
            let dest = staging_dir.join(&rel);
            let mut file_error = None;
            if let Some(parent) = dest.parent() {
                if let Err(e) = fs::create_dir_all(parent) {
                    file_error = Some(format!("không tạo được thư mục cha: {}", e));
                }
            }
            if file_error.is_none() {
                if mf.downloads.is_empty() {
                    file_error = Some("không có URL tải xuống".to_string());
                } else {
                    let remaining_bytes = MAX_MRPACK_TOTAL_DOWNLOAD_BYTES.saturating_sub(total_downloaded_bytes);
                    let file_limit = MAX_MRPACK_ENTRY_BYTES.min(remaining_bytes);
                    if file_limit == 0 {
                        file_error = Some(format!(
                            "đã vượt giới hạn tổng dung lượng tải xuống {} MiB",
                            MAX_MRPACK_TOTAL_DOWNLOAD_BYTES / (1024 * 1024)
                        ));
                    } else {
                        let sha1 = mf.hashes.as_ref().and_then(|h| h.sha1.as_deref());
                        let mut last_error = None;
                        let mut downloaded = false;
                        for url in &mf.downloads {
                            if !url.to_ascii_lowercase().starts_with("https://") {
                                last_error = Some("chỉ chấp nhận URL HTTPS trong modpack".to_string());
                                continue;
                            }
                            match download_file_verified_limited(client, url, &dest, sha1, file_limit) {
                                Ok(bytes) => {
                                    total_downloaded_bytes = total_downloaded_bytes.saturating_add(bytes);
                                    downloaded = true;
                                    break;
                                }
                                Err(e) => last_error = Some(e),
                            }
                        }
                        if !downloaded {
                            file_error = Some(last_error.unwrap_or_else(|| "không tải được từ URL nào".to_string()));
                        }
                    }
                }
            }
            if let Some(reason) = file_error {
                failed_files.push(format!("{}: {}", mf.path, reason));
            }
            set_status(status, &format!("Đang cài {} ({}/{})...", metadata.name, index + 1, total));
        }

        set_status(status, &format!("Đang giải nén cấu hình {}...", metadata.name));
        let mut override_files = 0usize;
        let mut total_override_bytes = 0u64;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).map_err(|e| format!("Không đọc được mục archive #{}: {}", i, e))?;
            let name = entry.name().replace('\\', "/");
            let rel_opt = name
                .strip_prefix("overrides/")
                .or_else(|| name.strip_prefix("client-overrides/"));
            let Some(rel) = rel_opt else { continue };
            if rel.is_empty() && entry.is_dir() {
                continue;
            }
            let relative = match safe_mrpack_relative_path(rel) {
                Ok(path) => path,
                Err(e) => {
                    failed_files.push(format!("{}: {}", name, e));
                    continue;
                }
            };
            let dest = staging_dir.join(relative);
            if entry.is_dir() {
                if let Err(e) = fs::create_dir_all(&dest) {
                    failed_files.push(format!("{}: không tạo được thư mục: {}", name, e));
                }
                continue;
            }
            if let Some(parent) = dest.parent() {
                if let Err(e) = fs::create_dir_all(parent) {
                    failed_files.push(format!("{}: không tạo được thư mục cha: {}", name, e));
                    continue;
                }
            }
            let expected_size = entry.size();
            let remaining_total = MAX_MRPACK_TOTAL_UNCOMPRESSED_BYTES.saturating_sub(total_override_bytes);
            let allowed_bytes = MAX_MRPACK_ENTRY_BYTES.min(remaining_total);
            match fs::File::create(&dest) {
                Ok(mut out) => {
                    let mut limited_reader = (&mut entry).take(allowed_bytes.saturating_add(1));
                    let copy_result = std::io::copy(&mut limited_reader, &mut out);
                    match copy_result {
                        Ok(copied) => {
                            total_override_bytes = total_override_bytes.saturating_add(copied);
                            if copied > allowed_bytes {
                                failed_files.push(format!(
                                    "{}: dữ liệu giải nén thực tế vượt giới hạn dung lượng.", name
                                ));
                            } else if copied == expected_size {
                                override_files += 1;
                            } else {
                                failed_files.push(format!(
                                    "{}: kích thước giải nén không khớp ({} / {} byte)",
                                    name, copied, expected_size
                                ));
                            }
                        }
                        Err(e) => {
                            total_override_bytes = MAX_MRPACK_TOTAL_UNCOMPRESSED_BYTES;
                            failed_files.push(format!("{}: lỗi giải nén: {}", name, e));
                        }
                    }
                }
                Err(e) => failed_files.push(format!("{}: không tạo được file: {}", name, e)),
            }
        }

        if !failed_files.is_empty() {
            return Err(format_failed_mrpack_files(&metadata.name, &failed_files));
        }

        if game_dir.exists() {
            return Err(format!("Thư mục đích '{}' xuất hiện trong lúc cài đặt; giữ nguyên dữ liệu hiện có.", game_dir.display()));
        }
        fs::rename(&staging_dir, game_dir)
            .map_err(|e| format!("Cài file xong nhưng không thể đưa modpack vào instance: {}", e))?;

        Ok(MrpackInstallReport {
            metadata: metadata.clone(),
            downloaded_files: total,
            override_files,
        })
    })();

    if install_result.is_err() {
        let _ = fs::remove_dir_all(&staging_dir);
    }
    install_result
}

/// Download a Modrinth project archive to a unique temporary path, then inspect its metadata.
pub fn download_mrpack_from_modrinth(
    client: &Client,
    project: &str,
    status: &Arc<Mutex<String>>,
) -> Result<(PathBuf, MrpackMetadata), String> {
    let versions = fetch_versions(client, project, None, None)?;
    let ordered = order_versions_by_stability(&versions);
    let file = ordered
        .iter()
        .flat_map(|version| version.files.iter())
        .find(|file| file.filename.to_lowercase().ends_with(".mrpack") && file.primary.unwrap_or(false))
        .or_else(|| {
            ordered
                .iter()
                .flat_map(|version| version.files.iter())
                .find(|file| file.filename.to_lowercase().ends_with(".mrpack"))
        })
        .ok_or_else(|| format!("Không tìm thấy file .mrpack của Modrinth project '{}'.", project))?;

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let temp_path = std::env::temp_dir().join(format!(
        "vn-launcher-modpack-{}-{}.mrpack",
        std::process::id(),
        now
    ));
    set_status(status, &format!("Đang tải modpack {}...", file.filename));
    if !file.url.to_ascii_lowercase().starts_with("https://") {
        return Err("Modrinth trả về URL modpack không phải HTTPS.".to_string());
    }
    if let Err(e) = download_file_verified_limited(
        client,
        &file.url,
        &temp_path,
        file.hashes.as_ref().and_then(|hashes| hashes.sha1.as_deref()),
        MAX_MRPACK_ARCHIVE_BYTES,
    ) {
        let _ = fs::remove_file(&temp_path);
        return Err(e);
    }
    match inspect_mrpack_file(&temp_path) {
        Ok(metadata) => Ok((temp_path, metadata)),
        Err(e) => {
            let _ = fs::remove_file(&temp_path);
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn test_fps_pack_excludes_heavy_stutter_mods() {
        let slugs: Vec<&str> = FPS_PACK.iter().map(|(s, _)| *s).collect();
        assert_eq!(slugs.len(), 20);
        assert!(!slugs.contains(&"c2me-fabric"));
        assert!(!slugs.contains(&"exordium"));
        assert!(!slugs.contains(&"threadtweak"));
        assert!(slugs.contains(&"sodium"));
        assert!(slugs.contains(&"lithium"));
    }

    #[test]
    fn test_order_versions_by_stability() {
        let mk = |vn: &str, vt: &str| ProjectVersion {
            version_number: Some(vn.to_string()),
            version_type: Some(vt.to_string()),
            game_versions: Vec::new(),
            loaders: Vec::new(),
            files: Vec::new(),
            dependencies: Vec::new(),
        };
        let list = vec![
            mk("0.4.0-alpha", "alpha"),
            mk("0.8.14-beta.3", "beta"),
            mk("0.6.13", "release"),
        ];
        let ordered = order_versions_by_stability(&list);
        assert_eq!(ordered[0].version_number.as_deref(), Some("0.6.13"));
        assert_eq!(ordered[1].version_number.as_deref(), Some("0.8.14-beta.3"));
        assert_eq!(ordered[2].version_number.as_deref(), Some("0.4.0-alpha"));
    }

    #[test]
    fn test_sodium_constraint_matching() {
        let deps = vec!["0.9.3+mc26.3".to_string()];
        let breaks = vec!["<=0.9.3-beta.1".to_string()];
        assert!(!satisfies_all_constraints("0.9.2+mc26.3", &deps, &breaks));
        assert!(satisfies_all_constraints("0.9.3+mc26.3", &deps, &breaks));

        let deps_beta = vec!["0.8.14-beta.2+mc1.21.1".to_string()];
        assert!(satisfies_all_constraints("0.8.14-beta.2+mc1.21.1", &deps_beta, &[]));
        assert!(!satisfies_all_constraints("0.8.14-beta.3+mc1.21.1", &deps_beta, &[]));
    }


    #[test]
    fn test_required_dependency_without_project_id_is_not_silently_skipped() {
        let client = Client::new();
        let status = Arc::new(Mutex::new(String::new()));
        let mut visited = HashSet::new();
        let dependencies = vec![Dependency {
            project_id: None,
            version_id: None,
            dependency_type: "required".to_string(),
        }];
        let error = install_required_dependencies(
            &client,
            ContentKind::Mod,
            &dependencies,
            "1.21.1",
            "fabric",
            Path::new("."),
            &status,
            &mut visited,
            "parent-mod",
        )
        .unwrap_err();
        assert!(error.contains("thiếu project_id"));
    }

    #[test]
    fn test_optional_dependency_without_project_id_is_ignored() {
        let client = Client::new();
        let status = Arc::new(Mutex::new(String::new()));
        let mut visited = HashSet::new();
        let dependencies = vec![Dependency {
            project_id: None,
            version_id: None,
            dependency_type: "optional".to_string(),
        }];
        assert!(install_required_dependencies(
            &client,
            ContentKind::Mod,
            &dependencies,
            "1.21.1",
            "fabric",
            Path::new("."),
            &status,
            &mut visited,
            "parent-mod",
        )
        .is_ok());
    }

    #[test]
    fn test_safe_mrpack_relative_paths() {
        assert!(safe_mrpack_relative_path("config/modmenu.json").is_ok());
        assert!(safe_mrpack_relative_path("mods\\example.jar").is_ok());
        for bad in [
            "../outside.txt",
            "mods/../../outside.jar",
            "/etc/passwd",
            r"C:\Windows\win.ini",
            r"\\server\share\x",
            "mods/a:b.jar",
            "mods/NUL.txt",
            "mods/bad?.jar",
        ] {
            assert!(safe_mrpack_relative_path(bad).is_err(), "must reject {}", bad);
        }
    }

    #[test]
    fn test_inspect_mrpack_rejects_path_traversal_in_index_file_entries() {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "vn_launcher_unsafe_index_path_{}_{}.mrpack",
            std::process::id(),
            now
        ));
        {
            let file = fs::File::create(&path).unwrap();
            let mut archive = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default();
            archive.start_file("modrinth.index.json", options).unwrap();
            archive.write_all(
                br#"{"formatVersion":1,"game":"minecraft","name":"Traversal Test","dependencies":{"minecraft":"1.21.1"},"files":[{"path":"mods/../../outside.jar","downloads":["https://example.invalid/outside.jar"],"hashes":{"sha1":"0000000000000000000000000000000000000000"}}]}"#,
            ).unwrap();
            archive.finish().unwrap();
        }

        let result = inspect_mrpack_file(&path);
        let _ = fs::remove_file(&path);
        assert!(result.is_err(), "traversal in index file paths must be rejected");
    }

    #[test]
    fn test_inspect_mrpack_rejects_invalid_minecraft_version_in_index() {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "vn_launcher_invalid_mc_version_{}_{}.mrpack",
            std::process::id(),
            now
        ));
        {
            let file = fs::File::create(&path).unwrap();
            let mut archive = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default();
            archive.start_file("modrinth.index.json", options).unwrap();
            archive.write_all(
                br#"{"formatVersion":1,"game":"minecraft","name":"Invalid Version","dependencies":{"minecraft":"../1.21.1"},"files":[]}"#,
            ).unwrap();
            archive.finish().unwrap();
        }

        let result = inspect_mrpack_file(&path);
        let _ = fs::remove_file(&path);
        let error = result.unwrap_err();
        assert!(
            error.to_lowercase().contains("phiên bản minecraft không hợp lệ"),
            "unexpected error: {}",
            error
        );
    }

    #[test]
    fn test_inspect_mrpack_rejects_traversal_in_override_entries() {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "vn_launcher_unsafe_mrpack_{}_{}.mrpack",
            std::process::id(),
            now
        ));
        {
            let file = fs::File::create(&path).unwrap();
            let mut archive = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default();
            archive.start_file("modrinth.index.json", options).unwrap();
            archive
                .write_all(br#"{"formatVersion":1,"game":"minecraft","name":"Test","dependencies":{"minecraft":"1.21.1"},"files":[]}"#)
                .unwrap();
            archive.start_file("overrides/../outside.txt", options).unwrap();
            archive.write_all(b"must be rejected").unwrap();
            archive.finish().unwrap();
        }

        let result = inspect_mrpack_file(&path);
        let _ = fs::remove_file(&path);
        assert!(result.is_err(), "unsafe override path must be rejected");
    }

    #[test]
    fn test_mrpack_rejects_malformed_or_missing_minecraft_versions() {
        for invalid in [
            "",
            "latest",
            "..",
            "1..21.1",
            "1.21.1-",
            "../1.21.1",
            "1.21.1/../../outside",
            "C:\\Windows",
            "1.21.1+ build",
            "1.21.1?preview",
        ] {
            let mut dependencies = HashMap::new();
            dependencies.insert("minecraft".to_string(), invalid.to_string());
            let index = MrpackIndex {
                format_version: 1,
                game: "minecraft".to_string(),
                name: "Malformed Version".to_string(),
                dependencies,
                files: Vec::new(),
            };
            assert!(
                parse_mrpack_metadata(&index).is_err(),
                "Minecraft version '{}' must be rejected by the modpack parser",
                invalid
            );
        }

        for valid in ["1.21.11", "1.21.1-rc1", "26.1-snapshot-3", "1.20.1+build.4", "b1.7.3"] {
            assert_eq!(validate_minecraft_version(valid).unwrap(), valid);
        }

        let missing = MrpackIndex {
            format_version: 1,
            game: "minecraft".to_string(),
            name: "Missing Version".to_string(),
            dependencies: HashMap::new(),
            files: Vec::new(),
        };
        assert!(parse_mrpack_metadata(&missing)
            .unwrap_err()
            .contains("dependencies.minecraft"));
    }

    #[test]
    fn test_mrpack_metadata_rejects_unsupported_format_and_non_minecraft_game() {
        let mut dependencies = HashMap::new();
        dependencies.insert("minecraft".to_string(), "1.21.1".to_string());
        let mut unsupported_format = MrpackIndex {
            format_version: 2,
            game: "minecraft".to_string(),
            name: "Unsupported Format".to_string(),
            dependencies: dependencies.clone(),
            files: Vec::new(),
        };
        assert!(parse_mrpack_metadata(&unsupported_format)
            .unwrap_err()
            .contains("formatVersion"));

        unsupported_format.format_version = 1;
        unsupported_format.game = "other-game".to_string();
        assert!(parse_mrpack_metadata(&unsupported_format)
            .unwrap_err()
            .contains("thay vì 'minecraft'"));
    }

    #[test]
    fn test_mrpack_metadata_preserves_minecraft_and_fabric_loader() {
        let mut dependencies = HashMap::new();
        dependencies.insert("minecraft".to_string(), "1.21.1".to_string());
        dependencies.insert("fabric-loader".to_string(), "0.16.10".to_string());
        let index = MrpackIndex {
            format_version: 1,
            game: "minecraft".to_string(),
            name: "Pack Test".to_string(),
            dependencies,
            files: Vec::new(),
        };
        let metadata = parse_mrpack_metadata(&index).unwrap();
        assert_eq!(metadata.name, "Pack Test");
        assert_eq!(metadata.mc_version, "1.21.1");
        assert_eq!(metadata.loader, ModLoader::Fabric);
        assert_eq!(metadata.loader_version.as_deref(), Some("0.16.10"));
    }

    #[test]
    fn test_mrpack_metadata_preserves_forge_and_neoforge_versions() {
        let mut forge = HashMap::new();
        forge.insert("minecraft".to_string(), "1.20.1".to_string());
        forge.insert("forge".to_string(), "47.2.0".to_string());
        let forge_metadata = parse_mrpack_metadata(&MrpackIndex {
            format_version: 1,
            game: "minecraft".to_string(),
            name: "Forge Pack".to_string(),
            dependencies: forge,
            files: Vec::new(),
        }).unwrap();
        assert_eq!(forge_metadata.loader, ModLoader::Forge);
        assert_eq!(forge_metadata.loader_version.as_deref(), Some("47.2.0"));

        let mut neoforge = HashMap::new();
        neoforge.insert("minecraft".to_string(), "1.21.1".to_string());
        neoforge.insert("neoforge".to_string(), "21.1.172".to_string());
        let neo_metadata = parse_mrpack_metadata(&MrpackIndex {
            format_version: 1,
            game: "minecraft".to_string(),
            name: "NeoForge Pack".to_string(),
            dependencies: neoforge,
            files: Vec::new(),
        }).unwrap();
        assert_eq!(neo_metadata.loader, ModLoader::NeoForge);
        assert_eq!(neo_metadata.loader_version.as_deref(), Some("21.1.172"));
    }

    #[test]
    fn test_mrpack_rejects_unknown_dependency_id_instead_of_assuming_vanilla() {
        let mut dependencies = HashMap::new();
        dependencies.insert("minecraft".to_string(), "1.21.1".to_string());
        dependencies.insert("future-loader".to_string(), "1.0.0".to_string());
        let result = parse_mrpack_metadata(&MrpackIndex {
            format_version: 1,
            game: "minecraft".to_string(),
            name: "Future Pack".to_string(),
            dependencies,
            files: Vec::new(),
        });
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("future-loader"));
    }

    #[test]
    fn test_mrpack_without_loader_is_vanilla() {
        let mut dependencies = HashMap::new();
        dependencies.insert("minecraft".to_string(), "1.20.4".to_string());
        let metadata = parse_mrpack_metadata(&MrpackIndex {
            format_version: 1,
            game: "minecraft".to_string(),
            name: "Vanilla Pack".to_string(),
            dependencies,
            files: Vec::new(),
        }).unwrap();
        assert_eq!(metadata.loader, ModLoader::Vanilla);
        assert_eq!(metadata.loader_version, None);
    }

    #[test]
    fn test_mrpack_metadata_rejects_unsupported_or_conflicting_loaders() {
        let mut quilt = HashMap::new();
        quilt.insert("minecraft".to_string(), "1.20.1".to_string());
        quilt.insert("quilt-loader".to_string(), "0.26.0".to_string());
        assert!(parse_mrpack_metadata(&MrpackIndex {
            format_version: 1,
            game: "minecraft".to_string(),
            name: "Quilt Pack".to_string(),
            dependencies: quilt,
            files: Vec::new(),
        }).is_err());

        let mut conflicting = HashMap::new();
        conflicting.insert("minecraft".to_string(), "1.20.1".to_string());
        conflicting.insert("fabric-loader".to_string(), "0.15.0".to_string());
        conflicting.insert("forge".to_string(), "47.2.0".to_string());
        assert!(parse_mrpack_metadata(&MrpackIndex {
            format_version: 1,
            game: "minecraft".to_string(),
            name: "Conflicting Pack".to_string(),
            dependencies: conflicting,
            files: Vec::new(),
        }).is_err());
    }

    #[test]
    fn test_failed_mrpack_report_lists_every_failed_file() {
        let message = format_failed_mrpack_files("Example", &[
            "mods/a.jar: HTTP 404".to_string(),
            "config/b.json: permission denied".to_string(),
        ]);
        assert!(message.contains("mods/a.jar"));
        assert!(message.contains("config/b.json"));
        assert!(message.contains("2 file lỗi"));
    }

    #[test]
    fn test_jar_fabric_id_and_java_parsing() {
        let tmp = std::env::temp_dir().join("vn_launcher_test_c2me_java25.jar");
        {
            let f = fs::File::create(&tmp).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("fabric.mod.json", opts).unwrap();
            zw.write_all(br#"{"id":"c2me-opts-natives-math","version":"0.4.0","depends":{"java":">=25"}}"#).unwrap();
            zw.finish().unwrap();
        }
        let (mid, req_java) = jar_fabric_id_and_java(&tmp);
        let _ = fs::remove_file(&tmp);
        assert_eq!(mid.as_deref(), Some("c2me-opts-natives-math"));
        assert_eq!(req_java, Some(25));
    }
}
