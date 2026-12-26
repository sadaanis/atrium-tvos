//! Phase 5 — Rich Game Detail Metadata, 24h SQLite Prefetch Cache, ProtonDB Summary,
//! Hydra Community Reviews, Fullscreen Screenshot Gallery, and SteamGridDB / Local Custom Artwork.
//!
//! Zero blocking I/O on the UI thread; zero `unwrap`/`expect`/`panic` in runtime paths.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use serde::{Deserialize, Serialize};

use crate::artwork;
use crate::store_api;

/// 24-hour TTL for persisted metadata cache rows inside `atrium.db`.
pub const METADATA_TTL_SECS: i64 = 86_400;

/// Minimum playtime required to unlock user rating & review submission (15 minutes).
pub const REVIEW_PLAYTIME_GATE_SECS: u64 = 900;

/// Request payload used for both `> 180ms` hover/focus prefetch and opening `GameDetailView`.
#[derive(Debug, Clone)]
pub struct DetailFetchRequest {
    pub game_key: String,
    pub title: String,
    pub shop: String,
    pub object_id: String,
    pub steam_appid: Option<u32>,
    pub hero_url: Option<String>,
    pub banner_url: Option<String>,
    pub cover_url: Option<String>,
    pub fallback_description: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SystemRequirements {
    pub minimum: Option<String>,
    pub recommended: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScreenshotEntry {
    pub thumb_url: String,
    pub full_url: String,
    #[serde(default)]
    pub thumb_key: Option<String>,
    #[serde(default)]
    pub full_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameTrailer {
    pub name: String,
    pub thumb_url: String,
    #[serde(default)]
    pub thumb_key: Option<String>,
    pub stream_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameReview {
    pub author: String,
    pub score: u8,
    pub playtime_secs: u64,
    pub text: String,
    pub upvotes: u64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserReviewRecord {
    pub game_key: String,
    pub rating: u8,
    pub text: String,
    pub updated_at: i64,
}

/// Complete rich Game Detail model cached in memory and persisted inside `atrium.db`.
#[derive(Debug, Clone, Default)]
pub struct RichGameDetail {
    pub game_key: String,
    pub title: String,
    pub shop: String,
    pub object_id: String,
    pub steam_appid: Option<u32>,
    pub short_description: String,
    pub full_description: String,
    pub developers: Vec<String>,
    pub publishers: Vec<String>,
    pub release_date: Option<String>,
    pub genres: Vec<String>,
    pub categories: Vec<String>,
    pub controller_support: Option<String>,
    pub protondb_tier: Option<String>,
    pub protondb_reports: Option<u64>,
    pub pc_requirements: SystemRequirements,
    pub screenshots: Vec<ScreenshotEntry>,
    pub trailers: Vec<GameTrailer>,
    pub reviews: Vec<GameReview>,
    pub reviews_total: u64,
    pub achievements_total: Option<u32>,
    pub hero_key: Option<String>,
    pub cover_key: Option<String>,
    pub logo_key: Option<String>,
    pub icon_key: Option<String>,
    pub download_options_count: usize,
    pub has_custom_cover: bool,
    pub has_custom_hero: bool,
    pub has_custom_logo: bool,
    pub has_custom_icon: bool,
}

/// Serializable JSON blob stored in `atrium.db`'s `metadata_cache.json_blob`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct PersistedRichMetadata {
    #[serde(default)]
    name: Option<String>,
    short_description: String,
    full_description: String,
    developers: Vec<String>,
    publishers: Vec<String>,
    release_date: Option<String>,
    genres: Vec<String>,
    categories: Vec<String>,
    controller_support: Option<String>,
    protondb_tier: Option<String>,
    protondb_reports: Option<u64>,
    pc_requirements: SystemRequirements,
    screenshots: Vec<ScreenshotEntry>,
    trailers: Vec<GameTrailer>,
    reviews: Vec<GameReview>,
    reviews_total: u64,
    achievements_total: Option<u32>,
    hero_url: Option<String>,
    cover_url: Option<String>,
    logo_url: Option<String>,
    icon_url: Option<String>,
}

/// Parsed fields from Steam Store `appdetails`.
#[derive(Debug, Clone, Default)]
pub struct SteamAppDetailsParsed {
    pub name: Option<String>,
    pub short_description: String,
    pub full_description: String,
    pub developers: Vec<String>,
    pub publishers: Vec<String>,
    pub release_date: Option<String>,
    pub genres: Vec<String>,
    pub categories: Vec<String>,
    pub controller_support: Option<String>,
    pub screenshots: Vec<ScreenshotEntry>,
    pub trailers: Vec<GameTrailer>,
    pub pc_requirements: SystemRequirements,
    pub achievements_total: Option<u32>,
}

/// Customizable artwork slots persisted in `atrium.db` `custom_artwork`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ArtworkSlot {
    #[default]
    Cover,
    Hero,
    Logo,
    Icon,
}

impl ArtworkSlot {
    pub const ALL: [Self; 4] = [Self::Cover, Self::Hero, Self::Logo, Self::Icon];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Cover => "Cover (2:3)",
            Self::Hero => "Hero (Wide)",
            Self::Logo => "Logo (PNG)",
            Self::Icon => "Icon",
        }
    }

    #[must_use]
    pub const fn sgdb_kind(self) -> &'static str {
        match self {
            Self::Cover => "grids",
            Self::Hero => "heroes",
            Self::Logo => "logos",
            Self::Icon => "icons",
        }
    }

    #[must_use]
    pub const fn file_suffix(self) -> &'static str {
        match self {
            Self::Cover => "cover",
            Self::Hero => "hero",
            Self::Logo => "logo",
            Self::Icon => "icon",
        }
    }
}

/// Candidate item displayed inside the Customize Artwork modal.
#[derive(Debug, Clone)]
pub struct ArtworkCandidate {
    pub id: String,
    pub label: String,
    pub thumb_url: String,
    pub full_url: String,
    pub thumb_key: Option<String>,
    pub source_tag: String,
}

fn rich_cache() -> &'static Mutex<HashMap<String, RichGameDetail>> {
    static CACHE: OnceLock<Mutex<HashMap<String, RichGameDetail>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Returns a cached rich detail record for `game_key` if already loaded into memory.
#[must_use]
pub fn get_cached_rich_detail(game_key: &str) -> Option<RichGameDetail> {
    rich_cache().lock().ok()?.get(game_key).cloned()
}

/// Normalizes a game title for matching against `download_source_entries.normalized_title`.
#[must_use]
pub fn normalize_title(raw: &str) -> String {
    let mut cleaned = String::with_capacity(raw.len());
    let mut prev_space = true;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            cleaned.push(ch.to_ascii_lowercase());
            prev_space = false;
        } else if !prev_space {
            cleaned.push(' ');
            prev_space = true;
        }
    }
    cleaned.trim().to_string()
}

/// Strips HTML tags while preserving line breaks from `<br>`, `<p>`, and `<li>` elements.
#[must_use]
pub fn html_to_readable_text(raw: &str) -> String {
    let with_breaks = raw
        .replace("<br>", "\n")
        .replace("<br/>", "\n")
        .replace("<br />", "\n")
        .replace("</p>", "\n\n")
        .replace("</li>", "\n")
        .replace("<li>", "• ")
        .replace("</ul>", "\n")
        .replace("</h2>", "\n")
        .replace("</strong>", " ");
    let mut no_tags = String::with_capacity(with_breaks.len());
    let mut in_tag = false;
    for ch in with_breaks.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => no_tags.push(ch),
            _ => {}
        }
    }
    let decoded = no_tags
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
        .replace("&trade;", "™")
        .replace("&reg;", "®");

    let mut out_lines: Vec<String> = Vec::new();
    let mut blank_streak = 0usize;
    for line in decoded.lines() {
        let collapsed = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if collapsed.is_empty() {
            blank_streak += 1;
            if blank_streak <= 1 && !out_lines.is_empty() {
                out_lines.push(String::new());
            }
        } else {
            blank_streak = 0;
            out_lines.push(collapsed);
        }
    }
    while out_lines.last().is_some_and(String::is_empty) {
        out_lines.pop();
    }
    out_lines.join("\n")
}

/// Parses Steam Store `appdetails` JSON for `appid`.
#[must_use]
pub fn parse_steam_appdetails(val: &serde_json::Value, appid: u32) -> SteamAppDetailsParsed {
    let key = appid.to_string();
    let data = &val[&key]["data"];
    if !data.is_object() {
        return SteamAppDetailsParsed::default();
    }
    let name = data["name"]
        .as_str()
        .map(store_api::clean_steam_text)
        .filter(|s| !s.is_empty());
    let short_description = data["short_description"]
        .as_str()
        .map(store_api::clean_steam_text)
        .unwrap_or_default();
    let full_raw = data["about_the_game"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| data["detailed_description"].as_str())
        .unwrap_or_default();
    let full_description = html_to_readable_text(full_raw);

    let developers = data["developers"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(ToString::to_string))
                .collect()
        })
        .unwrap_or_default();
    let publishers = data["publishers"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(ToString::to_string))
                .collect()
        })
        .unwrap_or_default();
    let release_date = data["release_date"]["date"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .map(ToString::to_string);
    let genres = data["genres"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|g| g["description"].as_str().map(ToString::to_string))
                .collect()
        })
        .unwrap_or_default();
    let categories: Vec<String> = data["categories"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|c| c["description"].as_str().map(ToString::to_string))
                .collect()
        })
        .unwrap_or_default();

    let controller_support = if categories
        .iter()
        .any(|c| c.eq_ignore_ascii_case("Full controller support"))
    {
        Some("Full Controller".to_string())
    } else if categories
        .iter()
        .any(|c| c.eq_ignore_ascii_case("Partial Controller Support"))
    {
        Some("Partial Controller".to_string())
    } else {
        None
    };

    let screenshots = data["screenshots"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .take(8)
                .filter_map(|s| {
                    let thumb = s["path_thumbnail"]
                        .as_str()
                        .or_else(|| s["path_full"].as_str())?;
                    let full = s["path_full"].as_str().unwrap_or(thumb);
                    Some(ScreenshotEntry {
                        thumb_url: thumb.to_string(),
                        full_url: full.to_string(),
                        thumb_key: None,
                        full_key: None,
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let trailers = data["movies"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .take(3)
                .filter_map(|m| {
                    let name = m["name"].as_str().unwrap_or("Trailer").to_string();
                    let thumb_url = m["thumbnail"].as_str()?.to_string();
                    let stream_url = m["mp4"]["480"]
                        .as_str()
                        .or_else(|| m["webm"]["480"].as_str())
                        .or_else(|| m["mp4"]["max"].as_str())
                        .map(ToString::to_string);
                    Some(GameTrailer {
                        name,
                        thumb_url,
                        thumb_key: None,
                        stream_url,
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let pc_req = &data["pc_requirements"];
    let minimum = pc_req["minimum"]
        .as_str()
        .map(html_to_readable_text)
        .filter(|s| !s.is_empty());
    let recommended = pc_req["recommended"]
        .as_str()
        .map(html_to_readable_text)
        .filter(|s| !s.is_empty());

    let achievements_total = data["achievements"]["total"]
        .as_u64()
        .and_then(|n| u32::try_from(n).ok());

    SteamAppDetailsParsed {
        name,
        short_description,
        full_description,
        developers,
        publishers,
        release_date,
        genres,
        categories,
        controller_support,
        screenshots,
        trailers,
        pc_requirements: SystemRequirements {
            minimum,
            recommended,
        },
        achievements_total,
    }
}

/// Parses ProtonDB summary JSON (`tier` + `total` reports).
#[must_use]
pub fn parse_protondb_summary(val: &serde_json::Value) -> (Option<String>, Option<u64>) {
    let tier = val["tier"]
        .as_str()
        .or_else(|| val["trendingTier"].as_str())
        .or_else(|| val["bestReportedTier"].as_str())
        .filter(|t| !t.trim().is_empty())
        .map(|t| t.trim().to_ascii_lowercase());
    let total = val["total"].as_u64();
    (tier, total)
}

/// Parses Hydra `/games/{shop}/{object_id}/reviews` JSON response.
#[must_use]
pub fn parse_hydra_reviews(val: &serde_json::Value) -> (u64, Vec<GameReview>) {
    let total = val["totalCount"].as_u64().unwrap_or(0);
    let reviews = val["reviews"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .take(5)
                .filter_map(|r| {
                    let author = r["user"]["displayName"]
                        .as_str()
                        .unwrap_or("Player")
                        .to_string();
                    let score = r["score"]
                        .as_u64()
                        .and_then(|s| u8::try_from(s.min(5)).ok())
                        .unwrap_or(0);
                    let playtime_secs = r["playTimeInSeconds"].as_u64().unwrap_or(0);
                    let text = r["reviewHtml"]
                        .as_str()
                        .map(store_api::clean_steam_text)
                        .unwrap_or_default();
                    if text.is_empty() {
                        return None;
                    }
                    let upvotes = r["upvotes"].as_u64().unwrap_or(0);
                    let created_at = r["createdAt"]
                        .as_str()
                        .map(|s| s.chars().take(10).collect())
                        .unwrap_or_default();
                    Some(GameReview {
                        author,
                        score,
                        playtime_secs,
                        text,
                        upvotes,
                        created_at,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    (total, reviews)
}

/// Directory storing user-selected custom artwork overrides (`$XDG_DATA_HOME/atrium/artwork`).
#[must_use]
pub fn custom_artwork_dir() -> PathBuf {
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME")
        && !xdg.is_empty()
    {
        return PathBuf::from(xdg).join("atrium").join("artwork");
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join(".local/share/atrium/artwork")
}

/// Path storing an optional user-supplied SteamGridDB API key.
#[must_use]
pub fn sgdb_key_path() -> PathBuf {
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME")
        && !xdg.is_empty()
    {
        return PathBuf::from(xdg).join("atrium").join("steamgriddb.key");
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join(".config/atrium/steamgriddb.key")
}

/// Loads SteamGridDB API key from `STEAMGRIDDB_API_KEY` env or config file.
#[must_use]
pub fn load_sgdb_api_key() -> Option<String> {
    if let Ok(env_k) = std::env::var("STEAMGRIDDB_API_KEY") {
        let trimmed = env_k.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    let text = fs::read_to_string(sgdb_key_path()).ok()?;
    let trimmed = text.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

/// Saves a user-supplied SteamGridDB API key to `~/.config/atrium/steamgriddb.key`.
pub fn save_sgdb_api_key(key: &str) -> Result<(), String> {
    let path = sgdb_key_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Could not create config dir: {e}"))?;
    }
    fs::write(&path, key.trim()).map_err(|e| format!("Could not save SteamGridDB key: {e}"))
}

fn sanitize_key(raw: &str) -> String {
    raw.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Cache key format used for persisted custom artwork overrides.
#[must_use]
pub fn custom_art_cache_key(game_key: &str, slot: ArtworkSlot) -> String {
    format!("custom:{}:{}", sanitize_key(game_key), slot.file_suffix())
}

fn load_custom_artwork_keys(
    db: Option<&atrium_db::AtriumDb>,
    game_key: &str,
) -> (
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
) {
    let Some(db) = db else {
        return (None, None, None, None);
    };
    let Ok(Some(rec)) = db.get_custom_artwork(game_key) else {
        return (None, None, None, None);
    };
    let load_slot = |path_opt: Option<String>, slot: ArtworkSlot| -> Option<String> {
        let p = path_opt?;
        let path = Path::new(&p);
        if !path.is_file() {
            return None;
        }
        let k = custom_art_cache_key(game_key, slot);
        artwork::load_local_image(&k, path)
    };
    (
        load_slot(rec.cover_path, ArtworkSlot::Cover),
        load_slot(rec.hero_path, ArtworkSlot::Hero),
        load_slot(rec.logo_path, ArtworkSlot::Logo),
        load_slot(rec.icon_path, ArtworkSlot::Icon),
    )
}

fn query_download_options_count(db: Option<&atrium_db::AtriumDb>, title: &str) -> usize {
    let Some(db) = db else {
        return 0;
    };
    let norm = normalize_title(title);
    db.count_download_options_for_title(&norm)
        .ok()
        .and_then(|c| usize::try_from(c.max(0)).ok())
        .unwrap_or(0)
}

/// Fetches rich Game Detail metadata with 24h SQLite caching, concurrent Steam/ProtonDB/Hydra
/// fetches, asset prefetching, custom artwork overrides, and live download-option count.
pub async fn fetch_rich_game_detail(req: DetailFetchRequest) -> RichGameDetail {
    let db_opt = atrium_db::AtriumDb::open_default().ok().map(|(db, _)| db);

    if let Some(mut cached) = get_cached_rich_detail(&req.game_key) {
        let (cc, ch, cl, ci) = load_custom_artwork_keys(db_opt.as_ref(), &req.game_key);
        if let Some(k) = cc {
            cached.cover_key = Some(k);
            cached.has_custom_cover = true;
        }
        if let Some(k) = ch {
            cached.hero_key = Some(k);
            cached.has_custom_hero = true;
        }
        if let Some(k) = cl {
            cached.logo_key = Some(k);
            cached.has_custom_logo = true;
        }
        if let Some(k) = ci {
            cached.icon_key = Some(k);
            cached.has_custom_icon = true;
        }
        cached.download_options_count = query_download_options_count(db_opt.as_ref(), &req.title);
        return cached;
    }

    let now = atrium_db::now_unix_secs();
    let persisted: Option<PersistedRichMetadata> = db_opt
        .as_ref()
        .and_then(|db| {
            db.get_fresh_metadata_cache(&req.game_key, now)
                .ok()
                .flatten()
        })
        .and_then(|row| serde_json::from_str(&row.json_blob).ok());

    let Ok(client) = reqwest::Client::builder()
        .user_agent("AtriumTVOS/1.0")
        .timeout(std::time::Duration::from_secs(7))
        .build()
    else {
        return RichGameDetail {
            game_key: req.game_key,
            title: req.title,
            shop: req.shop,
            object_id: req.object_id,
            steam_appid: req.steam_appid,
            short_description: req.fallback_description,
            ..Default::default()
        };
    };

    let mut blob = if let Some(hit) = persisted {
        hit
    } else {
        let steam_fut = async {
            let appid = req.steam_appid?;
            let url =
                format!("https://store.steampowered.com/api/appdetails?appids={appid}&l=english");
            let resp = client.get(&url).send().await.ok()?;
            if !resp.status().is_success() {
                return None;
            }
            let val = resp.json::<serde_json::Value>().await.ok()?;
            Some(parse_steam_appdetails(&val, appid))
        };
        let proton_fut = async {
            let appid = req.steam_appid?;
            let url = format!("https://www.protondb.com/api/v1/reports/summaries/{appid}.json");
            let resp = client.get(&url).send().await.ok()?;
            if !resp.status().is_success() {
                return None;
            }
            let val = resp.json::<serde_json::Value>().await.ok()?;
            Some(parse_protondb_summary(&val))
        };
        let assets_fut = async {
            if req.object_id.is_empty() || req.shop == "flathub" {
                return None;
            }
            let url = format!(
                "https://hydra-api-us-east-1.losbroxas.org/games/{}/{}/assets",
                req.shop, req.object_id
            );
            let resp = client.get(&url).send().await.ok()?;
            if !resp.status().is_success() {
                return None;
            }
            resp.json::<serde_json::Value>().await.ok()
        };
        let reviews_fut = async {
            if req.object_id.is_empty() || req.shop == "flathub" {
                return None;
            }
            let url = format!(
                "https://hydra-api-us-east-1.losbroxas.org/games/{}/{}/reviews?take=5&skip=0",
                req.shop, req.object_id
            );
            let resp = client.get(&url).send().await.ok()?;
            if !resp.status().is_success() {
                return None;
            }
            let val = resp.json::<serde_json::Value>().await.ok()?;
            Some(parse_hydra_reviews(&val))
        };

        let (steam_opt, proton_opt, assets_opt, reviews_opt) =
            tokio::join!(steam_fut, proton_fut, assets_fut, reviews_fut);

        let mut built = PersistedRichMetadata {
            short_description: req.fallback_description.clone(),
            hero_url: req.hero_url.clone(),
            cover_url: req.cover_url.clone(),
            ..Default::default()
        };

        if let Some(st) = steam_opt {
            if st.name.is_some() {
                built.name = st.name;
            }
            if !st.short_description.is_empty() {
                built.short_description = st.short_description;
            }
            built.full_description = st.full_description;
            built.developers = st.developers;
            built.publishers = st.publishers;
            built.release_date = st.release_date;
            built.genres = st.genres;
            built.categories = st.categories;
            built.controller_support = st.controller_support;
            built.screenshots = st.screenshots;
            built.trailers = st.trailers;
            built.pc_requirements = st.pc_requirements;
            built.achievements_total = st.achievements_total;
        }
        if let Some((tier, reports)) = proton_opt {
            built.protondb_tier = tier;
            built.protondb_reports = reports;
        }
        if let Some(a) = assets_opt {
            if let Some(h) = a["libraryHeroImageUrl"].as_str() {
                built.hero_url = Some(h.to_string());
            }
            if let Some(c) = a["libraryImageUrl"].as_str() {
                built.cover_url = Some(c.to_string());
            }
            if let Some(l) = a["logoImageUrl"].as_str() {
                built.logo_url = Some(l.to_string());
            }
            if let Some(i) = a["iconUrl"].as_str() {
                built.icon_url = Some(i.to_string());
            }
        }
        if let Some((total, revs)) = reviews_opt {
            built.reviews_total = total;
            built.reviews = revs;
        }

        if let Some(db) = &db_opt
            && let Ok(json_blob) = serde_json::to_string(&built)
        {
            let _ = db.put_metadata_cache(&atrium_db::MetadataCacheEntry {
                game_key: req.game_key.clone(),
                json_blob,
                protondb_tier: built.protondb_tier.clone(),
                fetched_at: now,
                ttl_secs: METADATA_TTL_SECS,
            });
        }
        built
    };

    // Fetch hero, logo, icon, cover, screenshot thumbnails, and trailer thumbnails concurrently.
    let mut hero_key: Option<String> = None;
    let mut cover_key: Option<String> = None;
    let mut logo_key: Option<String> = None;
    let mut icon_key: Option<String> = None;

    let mut hero_candidates = Vec::new();
    if let Some(u) = &blob.hero_url {
        hero_candidates.push(u.clone());
    }
    if let Some(appid) = req.steam_appid {
        let h = format!(
            "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/library_hero.jpg"
        );
        if !hero_candidates.contains(&h) {
            hero_candidates.push(h);
        }
    }
    if let Some(u) = &req.banner_url
        && !hero_candidates.contains(u)
    {
        hero_candidates.push(u.clone());
    }

    let safe_id = sanitize_key(&req.game_key);
    let mut join_set = tokio::task::JoinSet::new();

    if !hero_candidates.is_empty() {
        let c = client.clone();
        let k = format!("detail:hero:{safe_id}");
        join_set.spawn(async move {
            for u in hero_candidates {
                if let Some(loaded) = artwork::fetch_remote_image(&c, &k, &u).await {
                    return ("hero".to_string(), 0usize, loaded);
                }
            }
            ("none".to_string(), 0usize, String::new())
        });
    }
    if let Some(lurl) = blob.logo_url.clone().or_else(|| {
        req.steam_appid.map(|a| {
            format!(
                "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{a}/logo.png"
            )
        })
    }) {
        let c = client.clone();
        let k = format!("detail:logo:{safe_id}");
        join_set.spawn(async move {
            match artwork::fetch_remote_image(&c, &k, &lurl).await {
                Some(loaded) => ("logo".to_string(), 0usize, loaded),
                None => ("none".to_string(), 0usize, String::new()),
            }
        });
    }
    if let Some(iurl) = blob.icon_url.clone() {
        let c = client.clone();
        let k = format!("detail:icon:{safe_id}");
        join_set.spawn(async move {
            match artwork::fetch_remote_image(&c, &k, &iurl).await {
                Some(loaded) => ("icon".to_string(), 0usize, loaded),
                None => ("none".to_string(), 0usize, String::new()),
            }
        });
    }
    if let Some(curl) = blob.cover_url.clone() {
        let c = client.clone();
        let k = format!("detail:cover:{safe_id}");
        join_set.spawn(async move {
            match artwork::fetch_remote_image(&c, &k, &curl).await {
                Some(loaded) => ("cover".to_string(), 0usize, loaded),
                None => ("none".to_string(), 0usize, String::new()),
            }
        });
    }
    for (idx, shot) in blob.screenshots.iter().enumerate() {
        let c = client.clone();
        let k = format!("detail:ss:{safe_id}:{idx}");
        let u = shot.thumb_url.clone();
        join_set.spawn(async move {
            match artwork::fetch_remote_image(&c, &k, &u).await {
                Some(loaded) => ("ss".to_string(), idx, loaded),
                None => ("none".to_string(), idx, String::new()),
            }
        });
    }
    for (idx, tr) in blob.trailers.iter().enumerate() {
        let c = client.clone();
        let k = format!("detail:tr:{safe_id}:{idx}");
        let u = tr.thumb_url.clone();
        join_set.spawn(async move {
            match artwork::fetch_remote_image(&c, &k, &u).await {
                Some(loaded) => ("tr".to_string(), idx, loaded),
                None => ("none".to_string(), idx, String::new()),
            }
        });
    }

    while let Some(Ok((kind, idx, key))) = join_set.join_next().await {
        if key.is_empty() {
            continue;
        }
        match kind.as_str() {
            "hero" => hero_key = Some(key),
            "cover" => cover_key = Some(key),
            "logo" => logo_key = Some(key),
            "icon" => icon_key = Some(key),
            "ss" => {
                if let Some(s) = blob.screenshots.get_mut(idx) {
                    s.thumb_key = Some(key);
                }
            }
            "tr" => {
                if let Some(t) = blob.trailers.get_mut(idx) {
                    t.thumb_key = Some(key);
                }
            }
            _ => {}
        }
    }

    // Apply persisted local custom artwork overrides (always win over remote defaults).
    let (cc, ch, cl, ci) = load_custom_artwork_keys(db_opt.as_ref(), &req.game_key);
    let has_custom_cover = cc.is_some();
    let has_custom_hero = ch.is_some();
    let has_custom_logo = cl.is_some();
    let has_custom_icon = ci.is_some();
    if let Some(k) = cc {
        cover_key = Some(k);
    }
    if let Some(k) = ch {
        hero_key = Some(k);
    }
    if let Some(k) = cl {
        logo_key = Some(k);
    }
    if let Some(k) = ci {
        icon_key = Some(k);
    }

    let resolved_title = if req.title.trim().is_empty() || req.title.starts_with("Steam App ") {
        blob.name.clone().unwrap_or(req.title)
    } else {
        req.title
    };
    let download_options_count = query_download_options_count(db_opt.as_ref(), &resolved_title);

    let detail = RichGameDetail {
        game_key: req.game_key.clone(),
        title: resolved_title,
        shop: req.shop,
        object_id: req.object_id,
        steam_appid: req.steam_appid,
        short_description: blob.short_description,
        full_description: blob.full_description,
        developers: blob.developers,
        publishers: blob.publishers,
        release_date: blob.release_date,
        genres: blob.genres,
        categories: blob.categories,
        controller_support: blob.controller_support,
        protondb_tier: blob.protondb_tier,
        protondb_reports: blob.protondb_reports,
        pc_requirements: blob.pc_requirements,
        screenshots: blob.screenshots,
        trailers: blob.trailers,
        reviews: blob.reviews,
        reviews_total: blob.reviews_total,
        achievements_total: blob.achievements_total,
        hero_key,
        cover_key,
        logo_key,
        icon_key,
        download_options_count,
        has_custom_cover,
        has_custom_hero,
        has_custom_logo,
        has_custom_icon,
    };

    if let Ok(mut map) = rich_cache().lock() {
        map.insert(req.game_key, detail.clone());
    }
    detail
}

/// Fetches a full-resolution screenshot when opening the fullscreen lightbox.
pub async fn fetch_full_screenshot(game_key: &str, idx: usize, full_url: &str) -> Option<String> {
    let client = reqwest::Client::builder()
        .user_agent("AtriumTVOS/1.0")
        .timeout(std::time::Duration::from_secs(9))
        .build()
        .ok()?;
    let key = format!("detail:ss_full:{}:{idx}", sanitize_key(game_key));
    let loaded = artwork::fetch_remote_image(&client, &key, full_url).await?;
    if let Ok(mut map) = rich_cache().lock()
        && let Some(d) = map.get_mut(game_key)
        && let Some(s) = d.screenshots.get_mut(idx)
    {
        s.full_key = Some(loaded.clone());
    }
    Some(loaded)
}

fn url_encode_segment(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for b in raw.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Searches SteamGridDB (when API key is configured) plus official Hydra/Steam CDN artwork
/// candidates for the chosen `ArtworkSlot`, prefetching thumbnails concurrently.
pub async fn search_artwork_candidates(
    query: &str,
    steam_appid: Option<u32>,
    shop: &str,
    object_id: &str,
    slot: ArtworkSlot,
) -> Vec<ArtworkCandidate> {
    let Ok(client) = reqwest::Client::builder()
        .user_agent("AtriumTVOS/1.0")
        .timeout(std::time::Duration::from_secs(7))
        .build()
    else {
        return Vec::new();
    };

    let mut candidates: Vec<ArtworkCandidate> = Vec::new();
    let mut seen_urls = std::collections::HashSet::new();
    let mut push_cand = |id: String, label: String, thumb: String, full: String, tag: &str| {
        if full.trim().is_empty() || !seen_urls.insert(full.clone()) {
            return;
        }
        candidates.push(ArtworkCandidate {
            id,
            label,
            thumb_url: thumb,
            full_url: full,
            thumb_key: None,
            source_tag: tag.to_string(),
        });
    };

    // 1. Official SteamGridDB v2 API when user has configured a key.
    if let Some(api_key) = load_sgdb_api_key()
        && !query.trim().is_empty()
    {
        let encoded = url_encode_segment(query.trim());
        let search_url =
            format!("https://www.steamgriddb.com/api/v2/search/autocomplete/{encoded}");
        if let Ok(resp) = client.get(&search_url).bearer_auth(&api_key).send().await
            && resp.status().is_success()
            && let Ok(val) = resp.json::<serde_json::Value>().await
            && let Some(sgdb_id) = val["data"][0]["id"].as_u64()
        {
            let art_url = format!(
                "https://www.steamgriddb.com/api/v2/{}/game/{sgdb_id}?nsfw=false",
                slot.sgdb_kind()
            );
            if let Ok(aresp) = client.get(&art_url).bearer_auth(&api_key).send().await
                && aresp.status().is_success()
                && let Ok(aval) = aresp.json::<serde_json::Value>().await
                && let Some(arr) = aval["data"].as_array()
            {
                for item in arr.iter().take(12) {
                    let Some(url) = item["url"].as_str() else {
                        continue;
                    };
                    let thumb = item["thumb"].as_str().unwrap_or(url);
                    let id = item["id"].as_u64().unwrap_or(0);
                    let style = item["style"].as_str().unwrap_or("SteamGridDB");
                    push_cand(
                        format!("sgdb:{id}"),
                        style.to_string(),
                        thumb.to_string(),
                        url.to_string(),
                        "SteamGridDB",
                    );
                }
            }
        }
    }

    // 2. Hydra catalogue `/assets` endpoint (always live without API key).
    if !object_id.is_empty() && shop != "flathub" {
        let hurl =
            format!("https://hydra-api-us-east-1.losbroxas.org/games/{shop}/{object_id}/assets");
        if let Ok(resp) = client.get(&hurl).send().await
            && resp.status().is_success()
            && let Ok(val) = resp.json::<serde_json::Value>().await
        {
            let fields: &[(&str, &str)] = match slot {
                ArtworkSlot::Cover => &[
                    ("libraryImageUrl", "Library Cover"),
                    ("libraryHeroImageUrl", "Hero Banner"),
                ],
                ArtworkSlot::Hero => &[
                    ("libraryHeroImageUrl", "Hero Banner"),
                    ("libraryImageUrl", "Library Cover"),
                ],
                ArtworkSlot::Logo => &[("logoImageUrl", "Transparent Logo")],
                ArtworkSlot::Icon => &[("iconUrl", "Game Icon")],
            };
            for (field, label) in fields {
                if let Some(u) = val[*field].as_str() {
                    push_cand(
                        format!("hydra:{field}"),
                        (*label).to_string(),
                        u.to_string(),
                        u.to_string(),
                        "Hydra",
                    );
                }
            }
        }
    }

    // 3. Official Steam CDN slot variants.
    if let Some(appid) = steam_appid {
        let steam_variants: Vec<(&str, String)> = match slot {
            ArtworkSlot::Cover => vec![
                (
                    "Steam 600×900 (2x)",
                    format!(
                        "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/library_600x900_2x.jpg"
                    ),
                ),
                (
                    "Steam 600×900",
                    format!(
                        "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/library_600x900.jpg"
                    ),
                ),
                (
                    "Steam Header",
                    format!(
                        "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/header.jpg"
                    ),
                ),
            ],
            ArtworkSlot::Hero => vec![
                (
                    "Steam Library Hero",
                    format!(
                        "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/library_hero.jpg"
                    ),
                ),
                (
                    "Steam Header",
                    format!(
                        "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/header.jpg"
                    ),
                ),
                (
                    "Steam Capsule 616×353",
                    format!(
                        "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/capsule_616x353.jpg"
                    ),
                ),
            ],
            ArtworkSlot::Logo => vec![(
                "Steam Logo PNG",
                format!(
                    "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/logo.png"
                ),
            )],
            ArtworkSlot::Icon => vec![
                (
                    "Steam Capsule",
                    format!(
                        "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/capsule_231x87.jpg"
                    ),
                ),
                (
                    "Steam Header",
                    format!(
                        "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/header.jpg"
                    ),
                ),
            ],
        };
        for (idx, (label, url)) in steam_variants.into_iter().enumerate() {
            push_cand(
                format!("steam:{slot:?}:{idx}"),
                label.to_string(),
                url.clone(),
                url,
                "Steam CDN",
            );
        }
    }

    // Prefetch candidate thumbnails concurrently.
    let mut join_set = tokio::task::JoinSet::new();
    for (idx, cand) in candidates.iter().enumerate() {
        let c = client.clone();
        let k = format!("cand:{}:{}", sanitize_key(&cand.id), slot.file_suffix());
        let u = cand.thumb_url.clone();
        join_set.spawn(async move {
            artwork::fetch_remote_image(&c, &k, &u)
                .await
                .map(|loaded| (idx, loaded))
        });
    }
    while let Some(Ok(Some((idx, key)))) = join_set.join_next().await {
        if let Some(c) = candidates.get_mut(idx) {
            c.thumb_key = Some(key);
        }
    }

    candidates
}

fn infer_extension(url_or_path: &str) -> &'static str {
    let base = url_or_path
        .split('?')
        .next()
        .unwrap_or(url_or_path)
        .to_ascii_lowercase();
    if base.ends_with(".png") {
        "png"
    } else if base.ends_with(".webp") {
        "webp"
    } else if base.ends_with(".svg") {
        "svg"
    } else if base.ends_with(".ico") {
        "ico"
    } else {
        "jpg"
    }
}

fn update_rich_cache_slot(game_key: &str, slot: ArtworkSlot, cache_key: Option<String>) {
    if let Ok(mut map) = rich_cache().lock()
        && let Some(d) = map.get_mut(game_key)
    {
        match slot {
            ArtworkSlot::Cover => {
                d.cover_key = cache_key;
                d.has_custom_cover = d.cover_key.is_some();
            }
            ArtworkSlot::Hero => {
                d.hero_key = cache_key;
                d.has_custom_hero = d.hero_key.is_some();
            }
            ArtworkSlot::Logo => {
                d.logo_key = cache_key;
                d.has_custom_logo = d.logo_key.is_some();
            }
            ArtworkSlot::Icon => {
                d.icon_key = cache_key;
                d.has_custom_icon = d.icon_key.is_some();
            }
        }
    }
}

fn persist_custom_artwork_slot(
    db: &atrium_db::AtriumDb,
    game_key: &str,
    slot: ArtworkSlot,
    path_opt: Option<String>,
) -> Result<atrium_db::CustomArtworkRecord, String> {
    let mut rec = db
        .get_custom_artwork(game_key)
        .map_err(|e| e.to_string())?
        .unwrap_or(atrium_db::CustomArtworkRecord {
            game_key: game_key.to_string(),
            cover_path: None,
            hero_path: None,
            logo_path: None,
            icon_path: None,
        });
    match slot {
        ArtworkSlot::Cover => rec.cover_path = path_opt,
        ArtworkSlot::Hero => rec.hero_path = path_opt,
        ArtworkSlot::Logo => rec.logo_path = path_opt,
        ArtworkSlot::Icon => rec.icon_path = path_opt,
    }
    db.upsert_custom_artwork(&rec).map_err(|e| e.to_string())?;
    Ok(rec)
}

/// Downloads a remote candidate URL into `$XDG_DATA_HOME/atrium/artwork/` and persists it.
pub async fn apply_remote_artwork_override(
    game_key: &str,
    slot: ArtworkSlot,
    url: &str,
) -> Result<(atrium_db::CustomArtworkRecord, String), String> {
    let client = reqwest::Client::builder()
        .user_agent("AtriumTVOS/1.0")
        .timeout(std::time::Duration::from_secs(12))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;
    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Download failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Server returned HTTP {}", resp.status()));
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("Read bytes failed: {e}"))?;

    let dir = custom_artwork_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Cannot create artwork dir: {e}"))?;
    let dest = dir.join(format!(
        "{}_{}.{}",
        sanitize_key(game_key),
        slot.file_suffix(),
        infer_extension(url)
    ));
    fs::write(&dest, &bytes).map_err(|e| format!("Write failed: {e}"))?;

    let cache_key = custom_art_cache_key(game_key, slot);
    let loaded = artwork::load_local_image_replace(&cache_key, &dest)
        .ok_or_else(|| "Downloaded file is not a valid image".to_string())?;
    let (db, _) = atrium_db::AtriumDb::open_default().map_err(|e| e.to_string())?;
    let rec = persist_custom_artwork_slot(&db, game_key, slot, Some(dest.display().to_string()))?;
    update_rich_cache_slot(game_key, slot, Some(loaded.clone()));
    Ok((rec, loaded))
}

/// Copies a local image/SVG file into `$XDG_DATA_HOME/atrium/artwork/` and persists it.
pub fn apply_local_artwork_override(
    game_key: &str,
    slot: ArtworkSlot,
    src_path: &Path,
) -> Result<(atrium_db::CustomArtworkRecord, String), String> {
    if !src_path.is_file() {
        return Err(format!("File not found: {}", src_path.display()));
    }
    let (db, _) = atrium_db::AtriumDb::open_default().map_err(|e| e.to_string())?;
    apply_local_artwork_override_with_db(&db, &custom_artwork_dir(), game_key, slot, src_path)
}

/// Testable helper backing [`apply_local_artwork_override`].
pub fn apply_local_artwork_override_with_db(
    db: &atrium_db::AtriumDb,
    dir: &Path,
    game_key: &str,
    slot: ArtworkSlot,
    src_path: &Path,
) -> Result<(atrium_db::CustomArtworkRecord, String), String> {
    fs::create_dir_all(dir).map_err(|e| format!("Cannot create artwork dir: {e}"))?;
    let ext = infer_extension(&src_path.display().to_string());
    let dest = dir.join(format!(
        "{}_{}.{}",
        sanitize_key(game_key),
        slot.file_suffix(),
        ext
    ));
    fs::copy(src_path, &dest).map_err(|e| format!("Copy failed: {e}"))?;
    let cache_key = custom_art_cache_key(game_key, slot);
    let loaded = artwork::load_local_image_replace(&cache_key, &dest)
        .ok_or_else(|| "Selected file is not a supported image/SVG".to_string())?;
    let rec = persist_custom_artwork_slot(db, game_key, slot, Some(dest.display().to_string()))?;
    update_rich_cache_slot(game_key, slot, Some(loaded.clone()));
    Ok((rec, loaded))
}

/// Clears a custom artwork override slot from `atrium.db` and evicts its cached image.
pub fn clear_artwork_override(
    game_key: &str,
    slot: ArtworkSlot,
) -> Result<atrium_db::CustomArtworkRecord, String> {
    let (db, _) = atrium_db::AtriumDb::open_default().map_err(|e| e.to_string())?;
    let existing = db.get_custom_artwork(game_key).map_err(|e| e.to_string())?;
    if let Some(rec) = existing {
        let old_path = match slot {
            ArtworkSlot::Cover => rec.cover_path,
            ArtworkSlot::Hero => rec.hero_path,
            ArtworkSlot::Logo => rec.logo_path,
            ArtworkSlot::Icon => rec.icon_path,
        };
        if let Some(p) = old_path {
            let _ = fs::remove_file(p);
        }
    }
    artwork::remove_cached(&custom_art_cache_key(game_key, slot));
    let updated = persist_custom_artwork_slot(&db, game_key, slot, None)?;
    update_rich_cache_slot(game_key, slot, None);
    Ok(updated)
}

/// Path storing local playtime-gated user reviews (`$XDG_DATA_HOME/atrium/reviews.json`).
#[must_use]
pub fn user_reviews_path() -> PathBuf {
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME")
        && !xdg.is_empty()
    {
        return PathBuf::from(xdg).join("atrium").join("reviews.json");
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join(".local/share/atrium/reviews.json")
}

/// Saves a local user review (only called when playtime >= 15 min).
pub fn save_user_review(game_key: &str, rating: u8, text: &str) -> Result<(), String> {
    let path = user_reviews_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut map: HashMap<String, UserReviewRecord> = fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    map.insert(
        game_key.to_string(),
        UserReviewRecord {
            game_key: game_key.to_string(),
            rating: rating.clamp(1, 5),
            text: text.trim().to_string(),
            updated_at: atrium_db::now_unix_secs(),
        },
    );
    let data = serde_json::to_string_pretty(&map).map_err(|e| e.to_string())?;
    fs::write(&path, data).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_steam_appdetails_full_fields() {
        let val = serde_json::json!({
            "1174180": {
                "success": true,
                "data": {
                    "short_description": "Winner of <b>175+</b> Game of the Year Awards.",
                    "about_the_game": "<p>America, 1899.</p><p>Arthur Morgan&nbsp;rides again.</p>",
                    "developers": ["Rockstar Games"],
                    "publishers": ["Rockstar Games"],
                    "release_date": { "date": "5 Dec, 2019" },
                    "genres": [{"description": "Action"}, {"description": "Adventure"}],
                    "categories": [{"description": "Single-player"}, {"description": "Full controller support"}],
                    "screenshots": [
                        {"path_thumbnail": "https://cdn/t0.jpg", "path_full": "https://cdn/f0.jpg"},
                        {"path_thumbnail": "https://cdn/t1.jpg", "path_full": "https://cdn/f1.jpg"}
                    ],
                    "movies": [
                        {"name": "Launch Trailer", "thumbnail": "https://cdn/tr.jpg", "mp4": {"480": "https://cdn/tr.mp4"}}
                    ],
                    "pc_requirements": {
                        "minimum": "<strong>Minimum:</strong><br><ul><li>OS: Windows 10</li><li>RAM: 8 GB</li></ul>",
                        "recommended": "<strong>Recommended:</strong><br><ul><li>RAM: 12 GB</li></ul>"
                    },
                    "achievements": { "total": 51 }
                }
            }
        });
        let parsed = parse_steam_appdetails(&val, 1174180);
        assert_eq!(
            parsed.short_description,
            "Winner of 175+ Game of the Year Awards."
        );
        assert!(parsed.full_description.contains("America, 1899."));
        assert_eq!(parsed.developers, vec!["Rockstar Games"]);
        assert_eq!(parsed.release_date.as_deref(), Some("5 Dec, 2019"));
        assert_eq!(
            parsed.controller_support.as_deref(),
            Some("Full Controller")
        );
        assert_eq!(parsed.screenshots.len(), 2);
        assert_eq!(parsed.trailers.len(), 1);
        assert_eq!(parsed.achievements_total, Some(51));
        assert!(
            parsed
                .pc_requirements
                .minimum
                .as_deref()
                .is_some_and(|m| m.contains("RAM: 8 GB"))
        );
    }

    #[test]
    fn parses_protondb_summary_cleanly() {
        let val = serde_json::json!({
            "tier": "gold",
            "total": 1488,
            "trendingTier": "platinum"
        });
        let (tier, total) = parse_protondb_summary(&val);
        assert_eq!(tier.as_deref(), Some("gold"));
        assert_eq!(total, Some(1488));
    }

    #[test]
    fn parses_hydra_reviews_stripping_html() {
        let val = serde_json::json!({
            "totalCount": 1205,
            "reviews": [{
                "reviewHtml": "<p>Masterpiece <b>10/10</b>.</p>",
                "score": 5,
                "playTimeInSeconds": 7200,
                "upvotes": 42,
                "createdAt": "2026-01-12T10:00:00.000Z",
                "user": { "displayName": "alex" }
            }]
        });
        let (total, revs) = parse_hydra_reviews(&val);
        assert_eq!(total, 1205);
        assert_eq!(revs.len(), 1);
        assert_eq!(revs[0].author, "alex");
        assert_eq!(revs[0].score, 5);
        assert_eq!(revs[0].text, "Masterpiece 10/10.");
        assert_eq!(revs[0].created_at, "2026-01-12");
    }

    #[test]
    fn normalizes_titles_for_download_option_matching() {
        assert_eq!(
            normalize_title("Red Dead Redemption 2: Special Edition!"),
            "red dead redemption 2 special edition"
        );
    }

    #[test]
    fn applies_local_svg_artwork_override_and_persists_in_db()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = std::env::temp_dir().join(format!("atrium_p5_art_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp)?;
        let svg_path = tmp.join("logo.svg");
        fs::write(
            &svg_path,
            br##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"><circle cx="32" cy="32" r="24" fill="#ffffff"/></svg>"##,
        )?;
        let (db, _) = atrium_db::AtriumDb::open(tmp.join("test.db"))?;
        let (rec, key) = apply_local_artwork_override_with_db(
            &db,
            &tmp.join("art"),
            "steam:1174180",
            ArtworkSlot::Logo,
            &svg_path,
        )?;
        assert!(rec.logo_path.is_some());
        assert!(artwork::has_cached(&key));
        let stored = db
            .get_custom_artwork("steam:1174180")?
            .ok_or("missing custom_artwork row")?;
        assert_eq!(stored.logo_path, rec.logo_path);
        let _ = fs::remove_dir_all(&tmp);
        Ok(())
    }
}
