//! Live storefront catalog fetcher & Game Detail metadata service:
//! - `Featured`: Hydra Hot Catalogue (`hydra-api-us-east-1.losbroxas.org/catalogue/hot`)
//! - `Steam`: Steam `featuredcategories` + `featured` (hardware filtered out)
//! - `Epic`: Epic `storefrontLayout` (`saleCarousel` + `brandedList`/`group`) + `freeGamesPromotions`
//! - `Apps`: Flathub API v2 high-res **icons only** (never `screenshots[0]`!) + popular apps
//! - `GameDetail`: live Steam `appdetails` `short_description` + up to 3 gameplay screenshots.
//!
//! Zero mock/hardcoded games: every item displayed in Store comes from live API responses.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use crate::artwork;
use crate::library_scanner::SourceKind;
use crate::router::StoreTab;

/// Page size for paginated Hydra Catalogue & Flathub API v2 requests.
pub const STORE_PAGE_SIZE: usize = 24;

/// Multi-genre quick filter chips surfaced on the Storefront browse bar.
pub const QUICK_GENRE_CHIPS: &[&str] = &["Action", "Adventure", "RPG", "Indie", "Strategy"];

/// Sort order for Storefront browse grids.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StoreSort {
    #[default]
    Trending,
    TopRated,
    ReleaseDate,
    RecentlyUpdated,
    Alphabetical,
}

impl StoreSort {
    pub const ALL: [Self; 5] = [
        Self::Trending,
        Self::TopRated,
        Self::ReleaseDate,
        Self::RecentlyUpdated,
        Self::Alphabetical,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Trending => "Trending",
            Self::TopRated => "Top Rated",
            Self::ReleaseDate => "Release Date",
            Self::RecentlyUpdated => "Recently Updated",
            Self::Alphabetical => "Alphabetical",
        }
    }

    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Trending => Self::TopRated,
            Self::TopRated => Self::ReleaseDate,
            Self::ReleaseDate => Self::RecentlyUpdated,
            Self::RecentlyUpdated => Self::Alphabetical,
            Self::Alphabetical => Self::Trending,
        }
    }

    #[must_use]
    pub const fn api_sort(self) -> (&'static str, &'static str) {
        match self {
            Self::Trending => ("popular", "desc"),
            Self::TopRated => ("rating", "desc"),
            Self::ReleaseDate => ("releaseDate", "desc"),
            Self::RecentlyUpdated => ("updatedAt", "desc"),
            Self::Alphabetical => ("title", "asc"),
        }
    }
}

/// Curated Flathub API v2 category chips for `Store -> Apps (Flathub)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FlathubCategory {
    #[default]
    TvReady,
    Media,
    Gaming,
    Social,
    Streaming,
    Utilities,
}

impl FlathubCategory {
    pub const ALL: [Self; 6] = [
        Self::TvReady,
        Self::Media,
        Self::Gaming,
        Self::Social,
        Self::Streaming,
        Self::Utilities,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::TvReady => "TV & Controller Ready",
            Self::Media => "Media",
            Self::Gaming => "Gaming & Emulators",
            Self::Social => "Social",
            Self::Streaming => "Streaming",
            Self::Utilities => "Utilities",
        }
    }

    #[must_use]
    pub const fn api_collection_path(self) -> &'static str {
        match self {
            Self::TvReady => "collection/popular",
            Self::Media => "collection/category/AudioVideo",
            Self::Gaming => "collection/category/Game",
            Self::Social => "collection/category/Network",
            Self::Streaming => "collection/trending",
            Self::Utilities => "collection/category/Utility",
        }
    }
}

/// Active multi-select query filters and sort order for Storefront pagination.
#[derive(Debug, Clone, Default)]
pub struct StoreQueryFilters {
    pub query: String,
    pub genres: Vec<String>,
    pub source_filter: Option<SourceKind>,
    pub controller_only: bool,
    pub linux_gold_plus: bool,
    pub verified_only: bool,
    pub sort: StoreSort,
    pub flathub_category: FlathubCategory,
}

impl StoreQueryFilters {
    pub fn toggle_genre(&mut self, genre: &str) {
        if let Some(pos) = self
            .genres
            .iter()
            .position(|g| g.eq_ignore_ascii_case(genre))
        {
            self.genres.remove(pos);
        } else {
            self.genres.push(genre.to_string());
        }
    }

    #[must_use]
    pub fn has_genre(&self, genre: &str) -> bool {
        self.genres.iter().any(|g| g.eq_ignore_ascii_case(genre))
    }

    #[must_use]
    pub fn is_unfiltered(&self) -> bool {
        self.query.trim().is_empty()
            && self.genres.is_empty()
            && self.source_filter.is_none()
            && !self.controller_only
            && !self.linux_gold_plus
            && !self.verified_only
    }
}

/// Paginated response returned by [`fetch_store_page`].
#[derive(Debug, Clone)]
pub struct StorePageResult {
    pub tab: StoreTab,
    pub page: usize,
    pub total_count: u64,
    pub has_more: bool,
    pub items: Vec<StoreEntry>,
    pub query_gen: u64,
}

/// Live metadata fetched when opening `GameDetailView`.
#[derive(Debug, Clone, Default)]
pub struct GameDetailMetadata {
    pub short_description: Option<String>,
    pub screenshot_keys: Vec<String>,
    pub hero_key: Option<String>,
    pub cover_key: Option<String>,
}

fn detail_meta_cache() -> &'static Mutex<HashMap<String, GameDetailMetadata>> {
    static CACHE: OnceLock<Mutex<HashMap<String, GameDetailMetadata>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Returns cached Game Detail metadata for `id`, if previously fetched.
#[must_use]
pub fn get_cached_detail_metadata(id: &str) -> Option<GameDetailMetadata> {
    detail_meta_cache().lock().ok()?.get(id).cloned()
}

/// Strips HTML tags and decodes common entities returned by Steam `short_description`.
#[must_use]
pub fn clean_steam_text(raw: &str) -> String {
    let mut no_tags = String::with_capacity(raw.len());
    let mut in_tag = false;
    for ch in raw.chars() {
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
    decoded.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A live store entry from Hydra, Steam, Epic Games, LaunchBox Classics, or Flathub.
#[derive(Debug, Clone)]
pub struct StoreEntry {
    pub id: String,
    pub title: String,
    pub source: SourceKind,
    pub price_label: String,
    pub genre_meta: String,
    pub description: String,
    pub cover_url: Option<String>,
    pub cover_key: Option<String>,
    pub poster_url: Option<String>,
    pub poster_key: Option<String>,
    pub hero_url: Option<String>,
    pub banner_url: Option<String>,
    pub hero_key: Option<String>,
    pub screenshots: Vec<String>,
    pub steam_appid: Option<u32>,
    pub flatpak_id: Option<String>,
    pub epic_slug: Option<String>,
    pub is_free: bool,
    pub verified: bool,
    pub is_featured_pick: bool,
    pub is_app_icon: bool,
    pub genres: Vec<String>,
    pub release_year: Option<u32>,
    pub protondb_tier: Option<String>,
    pub controller_supported: bool,
    pub developer: Option<String>,
    pub installs_count: Option<u64>,
    pub platform_label: Option<String>,
    pub is_classic: bool,
    pub flathub_category: Option<FlathubCategory>,
}

impl Default for StoreEntry {
    fn default() -> Self {
        Self {
            id: String::new(),
            title: String::new(),
            source: SourceKind::Hydra,
            price_label: String::new(),
            genre_meta: String::new(),
            description: String::new(),
            cover_url: None,
            cover_key: None,
            poster_url: None,
            poster_key: None,
            hero_url: None,
            banner_url: None,
            hero_key: None,
            screenshots: Vec::new(),
            steam_appid: None,
            flatpak_id: None,
            epic_slug: None,
            is_free: false,
            verified: false,
            is_featured_pick: false,
            is_app_icon: false,
            genres: Vec::new(),
            release_year: None,
            protondb_tier: None,
            controller_supported: false,
            developer: None,
            installs_count: None,
            platform_label: None,
            is_classic: false,
            flathub_category: None,
        }
    }
}

/// Curated TV/console Flathub app IDs queried live against Flathub API v2.
const FLATHUB_TV_IDS: &[&str] = &[
    "tv.kodi.Kodi",
    "com.stremio.Stremio",
    "io.moonfin.Moonfin",
    "org.libretro.RetroArch",
    "com.spotify.Client",
    "dev.vencord.Vesktop",
    "com.github.iwalton3.jellyfin-media-player",
    "com.heroicgameslauncher.hgl",
    "org.videolan.VLC",
];

/// Fetches live catalog entries across Hydra Hot, Steam, Epic, and Flathub concurrently.
pub async fn fetch_all_store_catalogs() -> Vec<StoreEntry> {
    let Ok(client) = reqwest::Client::builder()
        .user_agent("AtriumTVOS/1.0")
        .timeout(std::time::Duration::from_secs(8))
        .build()
    else {
        return Vec::new();
    };

    let (hydra, steam, epic, flathub) = tokio::join!(
        fetch_hydra_hot(&client),
        fetch_steam_featured(&client),
        fetch_epic_catalog(&client),
        fetch_flathub_apps(&client),
    );

    let mut all = Vec::with_capacity(hydra.len() + steam.len() + epic.len() + flathub.len());
    all.extend(hydra);
    all.extend(steam);
    all.extend(epic);
    all.extend(flathub);
    all
}

/// Downloads cover artwork / app icons AND vertical spotlight posters concurrently into the
/// global image cache, invoking `on_cover_loaded(entry_id, cache_key)` and
/// `on_poster_loaded(entry_id, poster_key)` immediately as each finishes decoding.
pub async fn prefetch_store_artwork(
    entries: &[StoreEntry],
    on_cover_loaded: impl Fn(String, String) + Send + Sync + 'static,
    on_poster_loaded: impl Fn(String, String) + Send + Sync + 'static,
) {
    let Ok(client) = reqwest::Client::builder()
        .user_agent("AtriumTVOS/1.0")
        .timeout(std::time::Duration::from_secs(6))
        .build()
    else {
        return;
    };
    let on_cover = std::sync::Arc::new(on_cover_loaded);
    let on_poster = std::sync::Arc::new(on_poster_loaded);
    let mut join_set = tokio::task::JoinSet::new();

    // Prioritize Apps icons & Spotlight items first so every tab paints immediately.
    let mut ordered: Vec<&StoreEntry> = Vec::with_capacity(entries.len());
    ordered.extend(entries.iter().filter(|e| e.is_app_icon));
    ordered.extend(entries.iter().filter(|e| e.is_featured_pick));
    ordered.extend(
        entries
            .iter()
            .filter(|e| !e.is_app_icon && !e.is_featured_pick),
    );
    for entry in ordered.into_iter().take(80) {
        let mut urls = Vec::new();
        if let Some(u) = &entry.cover_url {
            urls.push(u.clone());
        }
        if !entry.is_app_icon {
            if let Some(u) = &entry.banner_url
                && !urls.contains(u)
            {
                urls.push(u.clone());
            }
            if let Some(u) = &entry.hero_url
                && !urls.contains(u)
            {
                urls.push(u.clone());
            }
        }
        if !urls.is_empty() {
            let client = client.clone();
            let entry_id = entry.id.clone();
            let key = format!("store:{entry_id}");
            let cb = std::sync::Arc::clone(&on_cover);
            join_set.spawn(async move {
                for url in urls {
                    if let Some(k) = artwork::fetch_remote_image(&client, &key, &url).await {
                        cb(entry_id, k);
                        break;
                    }
                }
            });
        }
    }

    // Fetch vertical 2:3 poster art for the first 3 non-app items of each Store tab.
    let mut poster_ids = std::collections::HashSet::new();
    let tab_preds: [fn(&StoreEntry) -> bool; 4] = [
        |e| e.is_featured_pick && !e.is_app_icon,
        |e| e.source == SourceKind::Steam && !e.is_featured_pick,
        |e| e.source == SourceKind::Epic,
        |e| e.is_free && !e.is_app_icon,
    ];
    for pred in tab_preds {
        for entry in entries.iter().filter(|e| pred(e)).take(3) {
            if !poster_ids.insert(entry.id.clone()) {
                continue;
            }
            let mut purls = Vec::new();
            if let Some(u) = &entry.poster_url {
                purls.push(u.clone());
            }
            if let Some(appid) = entry.steam_appid {
                let fallback_600 = format!(
                    "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/library_600x900.jpg"
                );
                if !purls.contains(&fallback_600) {
                    purls.push(fallback_600);
                }
            }
            if !purls.is_empty() {
                let client = client.clone();
                let entry_id = entry.id.clone();
                let key = format!("store:poster:{entry_id}");
                let cb = std::sync::Arc::clone(&on_poster);
                join_set.spawn(async move {
                    for url in purls {
                        if let Some(k) = artwork::fetch_remote_image(&client, &key, &url).await {
                            cb(entry_id, k);
                            break;
                        }
                    }
                });
            }
        }
    }

    while join_set.join_next().await.is_some() {}
}

/// TTL for persisted API metadata cache rows inside `atrium.db` (`24h`).
const METADATA_CACHE_TTL_SECS: i64 = 86_400;

/// Cached JSON payload stored inside `atrium.db` `metadata_cache.json_blob`.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct PersistedDetailBlob {
    short_description: Option<String>,
    screenshot_urls: Vec<String>,
}

/// Fetches full Game Detail metadata (`hero_key`, `cover_key`, real Steam `short_description`,
/// and up to 3 aligned 16:9 gameplay screenshot cache keys) asynchronously and caches the result
/// both in memory and inside crash-safe `atrium.db` (`metadata_cache`, 24h TTL).
pub async fn fetch_game_detail_metadata(
    entry_id: &str,
    steam_appid: Option<u32>,
    hero_url: Option<&str>,
    banner_url: Option<&str>,
    cover_url: Option<&str>,
) -> GameDetailMetadata {
    if let Some(cached) = get_cached_detail_metadata(entry_id) {
        return cached;
    }

    // Consult crash-safe SQLite metadata_cache (24h TTL) before issuing network requests.
    let now = atrium_db::now_unix_secs();
    let db_opt = atrium_db::AtriumDb::open_default().ok().map(|(db, _)| db);
    let persisted_hit: Option<PersistedDetailBlob> = db_opt
        .as_ref()
        .and_then(|db| db.get_fresh_metadata_cache(entry_id, now).ok().flatten())
        .and_then(|row| serde_json::from_str(&row.json_blob).ok());

    let Ok(client) = reqwest::Client::builder()
        .user_agent("AtriumTVOS/1.0")
        .timeout(std::time::Duration::from_secs(7))
        .build()
    else {
        return GameDetailMetadata::default();
    };

    // 1. Resolve wide hero backdrop.
    let mut hero_candidates: Vec<String> = Vec::new();
    if let Some(u) = hero_url {
        hero_candidates.push(u.to_string());
    }
    if let Some(appid) = steam_appid {
        hero_candidates.push(format!(
            "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/library_hero.jpg"
        ));
    }
    if let Some(u) = banner_url
        && !hero_candidates.iter().any(|x| x == u)
    {
        hero_candidates.push(u.to_string());
    }
    if let Some(appid) = steam_appid {
        let header = format!(
            "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/header.jpg"
        );
        if !hero_candidates.contains(&header) {
            hero_candidates.push(header);
        }
    }

    let hero_key = format!("detail:hero:{entry_id}");
    let mut resolved_hero = None;
    for url in hero_candidates {
        if let Some(k) = artwork::fetch_remote_image(&client, &hero_key, &url).await {
            resolved_hero = Some(k);
            break;
        }
    }

    // 2. Resolve cover fallback if not already cached.
    let mut resolved_cover = None;
    let cover_key = format!("store:{entry_id}");
    if !artwork::has_cached(&cover_key) {
        let mut cover_candidates: Vec<String> = Vec::new();
        if let Some(u) = cover_url {
            cover_candidates.push(u.to_string());
        }
        if let Some(u) = banner_url
            && !cover_candidates.iter().any(|x| x == u)
        {
            cover_candidates.push(u.to_string());
        }
        for url in cover_candidates {
            if let Some(k) = artwork::fetch_remote_image(&client, &cover_key, &url).await {
                resolved_cover = Some(k);
                break;
            }
        }
    }

    // 3. Fetch real short_description & up to 3 gameplay screenshots (using atrium.db cache if fresh).
    let mut short_description = None;
    let mut screenshot_keys = Vec::new();
    if let Some(appid) = steam_appid {
        let mut shot_urls: Vec<String> = Vec::new();
        if let Some(blob) = persisted_hit {
            short_description = blob.short_description;
            shot_urls = blob.screenshot_urls;
        } else {
            let url =
                format!("https://store.steampowered.com/api/appdetails?appids={appid}&l=english");
            if let Ok(resp) = client
                .get(&url)
                .timeout(std::time::Duration::from_secs(6))
                .send()
                .await
                && resp.status().is_success()
                && let Ok(val) = resp.json::<serde_json::Value>().await
            {
                let key_str = appid.to_string();
                let data = &val[&key_str]["data"];
                if let Some(desc_raw) = data["short_description"].as_str() {
                    let cleaned = clean_steam_text(desc_raw);
                    if !cleaned.is_empty() {
                        short_description = Some(cleaned);
                    }
                }
                if let Some(shots) = data["screenshots"].as_array() {
                    shot_urls = shots
                        .iter()
                        .take(3)
                        .filter_map(|shot| {
                            shot["path_thumbnail"]
                                .as_str()
                                .or_else(|| shot["path_full"].as_str())
                                .map(ToString::to_string)
                        })
                        .collect();
                }
                if let Some(db) = &db_opt
                    && (short_description.is_some() || !shot_urls.is_empty())
                    && let Ok(json_blob) = serde_json::to_string(&PersistedDetailBlob {
                        short_description: short_description.clone(),
                        screenshot_urls: shot_urls.clone(),
                    })
                {
                    let _ = db.put_metadata_cache(&atrium_db::MetadataCacheEntry {
                        game_key: entry_id.to_string(),
                        json_blob,
                        protondb_tier: None,
                        fetched_at: now,
                        ttl_secs: METADATA_CACHE_TTL_SECS,
                    });
                }
            }
        }

        if !shot_urls.is_empty() {
            let mut join_set = tokio::task::JoinSet::new();
            for (i, shot_url) in shot_urls.into_iter().take(3).enumerate() {
                let c = client.clone();
                let k = format!("detail:ss:{appid}:{i}");
                join_set.spawn(async move {
                    artwork::fetch_remote_image(&c, &k, &shot_url)
                        .await
                        .map(|loaded| (i, loaded))
                });
            }
            let mut ordered_shots: Vec<(usize, String)> = Vec::new();
            while let Some(res) = join_set.join_next().await {
                if let Ok(Some(pair)) = res {
                    ordered_shots.push(pair);
                }
            }
            ordered_shots.sort_by_key(|(i, _)| *i);
            screenshot_keys = ordered_shots.into_iter().map(|(_, k)| k).collect();
        }
    }

    let meta = GameDetailMetadata {
        short_description,
        screenshot_keys,
        hero_key: resolved_hero,
        cover_key: resolved_cover,
    };
    if let Ok(mut map) = detail_meta_cache().lock() {
        map.insert(entry_id.to_string(), meta.clone());
    }
    meta
}

async fn fetch_hydra_hot(client: &reqwest::Client) -> Vec<StoreEntry> {
    let url = "https://hydra-api-us-east-1.losbroxas.org/catalogue/hot?take=12&skip=0";
    let Ok(resp) = client.get(url).send().await else {
        return Vec::new();
    };
    if !resp.status().is_success() {
        return Vec::new();
    }
    let Ok(arr) = resp.json::<Vec<serde_json::Value>>().await else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in arr {
        let Some(title) = item["title"].as_str() else {
            continue;
        };
        let shop = item["shop"].as_str().unwrap_or("steam");
        let object_id = item["objectId"].as_str().unwrap_or(title);
        let steam_appid = if shop.eq_ignore_ascii_case("steam") {
            object_id.parse::<u32>().ok()
        } else {
            None
        };
        let source = if shop.eq_ignore_ascii_case("epic") {
            SourceKind::Epic
        } else {
            SourceKind::Hydra
        };
        let genres = item["genres"]
            .as_array()
            .map(|gs| {
                gs.iter()
                    .filter_map(|g| g.as_str())
                    .take(2)
                    .collect::<Vec<_>>()
                    .join("  •  ")
            })
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Trending".to_string());
        // NOTE: In Hydra's catalogue/hot JSON:
        // - `coverImageUrl` is the VERTICAL 2:3 poster (`library_600x900_2x.jpg` / `library_capsule_2x.jpg`)
        // - `libraryImageUrl` is the LANDSCAPE header (`header.jpg`, ~460:215)
        // - `libraryHeroImageUrl` is the WIDE hero backdrop (`library_hero.jpg`)
        let hero_url = item["libraryHeroImageUrl"]
            .as_str()
            .map(ToString::to_string)
            .or_else(|| {
                steam_appid.map(|a| {
                    format!(
                        "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{a}/library_hero.jpg"
                    )
                })
            });
        // Landscape header for 2x2 Store cards (zero sliced logos!).
        let banner_url = item["libraryImageUrl"]
            .as_str()
            .map(ToString::to_string)
            .or_else(|| {
                steam_appid.map(|a| {
                    format!(
                        "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{a}/header.jpg"
                    )
                })
            });
        // Vertical 2:3 poster for tall Spotlight cards.
        let poster_url = item["coverImageUrl"]
            .as_str()
            .map(ToString::to_string)
            .or_else(|| {
                steam_appid.map(|a| {
                    format!(
                        "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{a}/library_600x900_2x.jpg"
                    )
                })
            });
        let cover_url = banner_url
            .clone()
            .or_else(|| hero_url.clone())
            .or_else(|| poster_url.clone());
        out.push(StoreEntry {
            id: format!("hydra:{shop}:{object_id}"),
            title: title.to_string(),
            source,
            price_label: "Trending".to_string(),
            genre_meta: genres,
            description: String::new(),
            cover_url,
            cover_key: None,
            poster_url,
            poster_key: None,
            hero_url,
            banner_url,
            hero_key: None,
            screenshots: Vec::new(),
            steam_appid,
            flatpak_id: None,
            epic_slug: None,
            is_free: false,
            verified: true,
            is_featured_pick: true,
            is_app_icon: false,
            ..Default::default()
        });
    }
    out
}

fn is_steam_hardware(title: &str, item_type: Option<u64>) -> bool {
    if item_type.is_some() && item_type != Some(0) {
        return true;
    }
    let lower = title.to_ascii_lowercase();
    lower.contains("steam deck")
        || lower.contains("steam machine")
        || lower.contains("steam frame")
        || lower.contains("valve index")
        || lower.contains("steam controller")
}

async fn fetch_steam_featured(client: &reqwest::Client) -> Vec<StoreEntry> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();

    if let Ok(resp) = client
        .get("https://store.steampowered.com/api/featuredcategories?cc=us&l=en")
        .send()
        .await
        && resp.status().is_success()
        && let Ok(val) = resp.json::<serde_json::Value>().await
    {
        for bucket in ["top_sellers", "specials", "new_releases"] {
            let Some(items) = val[bucket]["items"].as_array() else {
                continue;
            };
            for item in items.iter().take(8) {
                let Some(appid) = item["id"].as_u64().and_then(|v| u32::try_from(v).ok()) else {
                    continue;
                };
                let Some(title) = item["name"].as_str() else {
                    continue;
                };
                if is_steam_hardware(title, item["type"].as_u64()) || !seen.insert(appid) {
                    continue;
                }
                let final_price = item["final_price"].as_u64().unwrap_or(0);
                let is_free = final_price == 0;
                let price_label = if is_free {
                    "Free".to_string()
                } else {
                    format!("${:.2}", final_price as f64 / 100.0)
                };
                let banner_url = item["header_image"]
                    .as_str()
                    .map(ToString::to_string)
                    .or_else(|| {
                        Some(format!(
                            "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/header.jpg"
                        ))
                    });
                let hero_url = Some(format!(
                    "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/library_hero.jpg"
                ));
                let poster_url = Some(format!(
                    "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/library_600x900_2x.jpg"
                ));
                // Landscape header for 2x2 Store cards.
                let cover_url = banner_url.clone().or_else(|| {
                    item["large_capsule_image"]
                        .as_str()
                        .map(ToString::to_string)
                });
                out.push(StoreEntry {
                    id: format!("steam:{appid}"),
                    title: title.to_string(),
                    source: SourceKind::Steam,
                    price_label,
                    genre_meta: "Game".to_string(),
                    description: String::new(),
                    cover_url,
                    cover_key: None,
                    poster_url,
                    poster_key: None,
                    hero_url,
                    banner_url,
                    hero_key: None,
                    screenshots: Vec::new(),
                    steam_appid: Some(appid),
                    flatpak_id: None,
                    epic_slug: None,
                    is_free,
                    verified: true,
                    is_featured_pick: false,
                    is_app_icon: false,
                    ..Default::default()
                });
            }
        }
    }

    if let Ok(resp) = client
        .get("https://store.steampowered.com/api/featured/?cc=us&l=en")
        .send()
        .await
        && resp.status().is_success()
        && let Ok(val) = resp.json::<serde_json::Value>().await
        && let Some(items) = val["featured_win"].as_array()
    {
        for item in items.iter().take(8) {
            let Some(appid) = item["id"].as_u64().and_then(|v| u32::try_from(v).ok()) else {
                continue;
            };
            let Some(title) = item["name"].as_str() else {
                continue;
            };
            if is_steam_hardware(title, item["type"].as_u64()) || !seen.insert(appid) {
                continue;
            }
            let final_price = item["final_price"].as_u64().unwrap_or(0);
            let is_free = final_price == 0;
            let price_label = if is_free {
                "Free".to_string()
            } else {
                format!("${:.2}", final_price as f64 / 100.0)
            };
            let banner_url = item["header_image"]
                .as_str()
                .map(ToString::to_string)
                .or_else(|| {
                    Some(format!(
                        "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/header.jpg"
                    ))
                });
            let hero_url = Some(format!(
                "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/library_hero.jpg"
            ));
            let poster_url = Some(format!(
                "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/library_600x900_2x.jpg"
            ));
            let cover_url = banner_url.clone().or_else(|| {
                item["large_capsule_image"]
                    .as_str()
                    .map(ToString::to_string)
            });
            out.push(StoreEntry {
                id: format!("steam:{appid}"),
                title: title.to_string(),
                source: SourceKind::Steam,
                price_label,
                genre_meta: "Featured".to_string(),
                description: String::new(),
                cover_url,
                cover_key: None,
                poster_url,
                poster_key: None,
                hero_url,
                banner_url,
                hero_key: None,
                screenshots: Vec::new(),
                steam_appid: Some(appid),
                flatpak_id: None,
                epic_slug: None,
                is_free,
                verified: true,
                is_featured_pick: false,
                is_app_icon: false,
                ..Default::default()
            });
        }
    }

    out
}

async fn fetch_epic_catalog(client: &reqwest::Client) -> Vec<StoreEntry> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();

    // Fetch Epic storefrontLayout and weekly freeGamesPromotions concurrently (~0.7s total).
    let layout_url = "https://store-site-backend-static.ak.epicgames.com/storefrontLayout?locale=en-US&country=US&start=0&count=5";
    let free_url = "https://store-site-backend-static.ak.epicgames.com/freeGamesPromotions?locale=en-US&country=US&allowCountries=US";
    let (layout_res, free_res) = tokio::join!(
        client
            .get(layout_url)
            .timeout(std::time::Duration::from_secs(7))
            .send(),
        client
            .get(free_url)
            .timeout(std::time::Duration::from_secs(7))
            .send()
    );
    if let Ok(resp) = layout_res
        && resp.status().is_success()
        && let Ok(val) = resp.json::<serde_json::Value>().await
        && let Some(mods) =
            val["data"]["Storefront"]["storefrontModulesPaginated"]["modules"].as_array()
    {
        for m in mods {
            if let Some(slides) = m["slides"].as_array() {
                for slide in slides.iter().take(6) {
                    let Some(title) = slide["title"].as_str() else {
                        continue;
                    };
                    let lower = title.to_ascii_lowercase();
                    if lower.contains("mystery game") || !seen.insert(lower) {
                        continue;
                    }
                    let cover_url = slide["image"]["src"].as_str().map(ToString::to_string);
                    let hero_url = cover_url.clone();
                    let slug = slide["link"]["src"]
                        .as_str()
                        .map(|s| s.trim_start_matches("/p/").trim_matches('/').to_string());
                    let desc = slide["description"]
                        .as_str()
                        .unwrap_or("Featured on Epic Games Store.")
                        .to_string();
                    let id_part = slug.as_deref().unwrap_or(title);
                    out.push(StoreEntry {
                        id: format!("epic:{id_part}"),
                        title: title.to_string(),
                        source: SourceKind::Epic,
                        price_label: "Featured".to_string(),
                        genre_meta: "Showcase".to_string(),
                        description: desc,
                        cover_url,
                        cover_key: None,
                        poster_url: None,
                        poster_key: None,
                        hero_url,
                        banner_url: None,
                        hero_key: None,
                        screenshots: Vec::new(),
                        steam_appid: None,
                        flatpak_id: None,
                        epic_slug: slug,
                        is_free: false,
                        verified: true,
                        is_featured_pick: false,
                        is_app_icon: false,
                        ..Default::default()
                    });
                }
            }
            if let Some(offers) = m["offers"].as_array() {
                for wrap in offers.iter().take(10) {
                    if out.len() >= 18 {
                        break;
                    }
                    let of = &wrap["offer"];
                    let Some(title) = of["title"].as_str() else {
                        continue;
                    };
                    let lower = title.to_ascii_lowercase();
                    if lower.contains("mystery game") || !seen.insert(lower) {
                        continue;
                    }
                    let fmt_price = of["price"]["totalPrice"]["fmtPrice"]["discountPrice"]
                        .as_str()
                        .unwrap_or("");
                    let discount_price = of["price"]["totalPrice"]["discountPrice"]
                        .as_u64()
                        .unwrap_or(0);
                    let is_free = discount_price == 0 || fmt_price == "0";
                    let price_label = if is_free {
                        "Free".to_string()
                    } else if !fmt_price.is_empty() {
                        fmt_price.to_string()
                    } else {
                        format!("${:.2}", discount_price as f64 / 100.0)
                    };
                    let hero_url = of["keyImages"].as_array().and_then(|imgs| {
                        imgs.iter()
                            .find(|i| matches!(i["type"].as_str(), Some("OfferImageWide")))
                            .and_then(|i| i["url"].as_str())
                            .map(ToString::to_string)
                    });
                    let banner_url = of["keyImages"].as_array().and_then(|imgs| {
                        imgs.iter()
                            .find(|i| {
                                matches!(
                                    i["type"].as_str(),
                                    Some("DieselStoreFrontWide" | "Thumbnail")
                                )
                            })
                            .or_else(|| imgs.first())
                            .and_then(|i| i["url"].as_str())
                            .map(ToString::to_string)
                    });
                    let poster_url = of["keyImages"].as_array().and_then(|imgs| {
                        imgs.iter()
                            .find(|i| {
                                matches!(
                                    i["type"].as_str(),
                                    Some(
                                        "OfferImageTall"
                                            | "DieselStoreFrontTall"
                                            | "CodeRedemption_340x440"
                                    )
                                )
                            })
                            .and_then(|i| i["url"].as_str())
                            .map(ToString::to_string)
                    });
                    let cover_url = hero_url.clone().or_else(|| banner_url.clone());
                    let slug = of["productSlug"]
                        .as_str()
                        .or_else(|| of["urlSlug"].as_str())
                        .map(ToString::to_string);
                    let id_part = slug.as_deref().unwrap_or(title);
                    out.push(StoreEntry {
                        id: format!("epic:{id_part}"),
                        title: title.to_string(),
                        source: SourceKind::Epic,
                        price_label,
                        genre_meta: "Game".to_string(),
                        description: String::new(),
                        cover_url,
                        cover_key: None,
                        poster_url,
                        poster_key: None,
                        hero_url,
                        banner_url,
                        hero_key: None,
                        screenshots: Vec::new(),
                        steam_appid: None,
                        flatpak_id: None,
                        epic_slug: slug,
                        is_free,
                        verified: true,
                        is_featured_pick: false,
                        is_app_icon: false,
                        ..Default::default()
                    });
                }
            }
        }
    }

    // 2. Weekly Free Games promotions.
    if let Ok(resp) = free_res
        && resp.status().is_success()
        && let Ok(val) = resp.json::<serde_json::Value>().await
        && let Some(elements) = val["data"]["Catalog"]["searchStore"]["elements"].as_array()
    {
        for el in elements.iter().take(10) {
            let Some(title) = el["title"].as_str() else {
                continue;
            };
            let lower = title.to_ascii_lowercase();
            if lower.contains("mystery game") || !seen.insert(lower) {
                continue;
            }
            let slug = el["productSlug"]
                .as_str()
                .or_else(|| el["urlSlug"].as_str())
                .map(ToString::to_string);
            let desc = el["description"]
                .as_str()
                .unwrap_or("Epic Games Store title.")
                .to_string();
            let discount_price = el["price"]["totalPrice"]["discountPrice"]
                .as_u64()
                .unwrap_or(0);
            let is_free = discount_price == 0;
            let price_label = el["price"]["totalPrice"]["fmtPrice"]["discountPrice"]
                .as_str()
                .filter(|s| !s.is_empty() && *s != "0")
                .map(ToString::to_string)
                .unwrap_or_else(|| {
                    if is_free {
                        "Free".to_string()
                    } else {
                        format!("${:.2}", discount_price as f64 / 100.0)
                    }
                });
            let hero_url = el["keyImages"].as_array().and_then(|imgs| {
                imgs.iter()
                    .find(|i| matches!(i["type"].as_str(), Some("OfferImageWide")))
                    .and_then(|i| i["url"].as_str())
                    .map(ToString::to_string)
            });
            let banner_url = el["keyImages"].as_array().and_then(|imgs| {
                imgs.iter()
                    .find(|i| {
                        matches!(
                            i["type"].as_str(),
                            Some("DieselStoreFrontWide" | "Thumbnail")
                        )
                    })
                    .or_else(|| imgs.first())
                    .and_then(|i| i["url"].as_str())
                    .map(ToString::to_string)
            });
            let poster_url = el["keyImages"].as_array().and_then(|imgs| {
                imgs.iter()
                    .find(|i| {
                        matches!(
                            i["type"].as_str(),
                            Some(
                                "OfferImageTall"
                                    | "DieselStoreFrontTall"
                                    | "CodeRedemption_340x440"
                            )
                        )
                    })
                    .and_then(|i| i["url"].as_str())
                    .map(ToString::to_string)
            });
            let cover_url = hero_url.clone().or_else(|| banner_url.clone());
            let id_part = slug.as_deref().unwrap_or(title);
            out.push(StoreEntry {
                id: format!("epic:{id_part}"),
                title: title.to_string(),
                source: SourceKind::Epic,
                price_label,
                genre_meta: if is_free {
                    "Free Weekly".to_string()
                } else {
                    "Game".to_string()
                },
                description: desc,
                cover_url,
                cover_key: None,
                poster_url,
                poster_key: None,
                hero_url,
                banner_url,
                hero_key: None,
                screenshots: Vec::new(),
                steam_appid: None,
                flatpak_id: None,
                epic_slug: slug,
                is_free,
                verified: true,
                is_featured_pick: false,
                is_app_icon: false,
                ..Default::default()
            });
        }
    }

    out
}

async fn fetch_flathub_apps(client: &reqwest::Client) -> Vec<StoreEntry> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut join_set = tokio::task::JoinSet::new();

    for &app_id in FLATHUB_TV_IDS {
        let client = client.clone();
        let app_id = app_id.to_string();
        join_set.spawn(async move {
            let url = format!("https://flathub.org/api/v2/appstream/{app_id}");
            let resp = client.get(&url).send().await.ok()?;
            if !resp.status().is_success() {
                return None;
            }
            let val = resp.json::<serde_json::Value>().await.ok()?;
            let id = val["id"].as_str().unwrap_or(&app_id).to_string();
            let title = val["name"].as_str().unwrap_or(&id).to_string();
            let desc = val["summary"].as_str().unwrap_or_default().to_string();
            let verified = val["metadata"]["flathub::verification::verified"]
                .as_bool()
                .unwrap_or(false);
            // CRITICAL: strictly use high-res app icon — NEVER desktop `screenshots[0]`!
            let cover_url = val["icon"].as_str().map(ToString::to_string);
            Some(StoreEntry {
                id: format!("flatpak:{id}"),
                title,
                source: SourceKind::Flathub,
                price_label: "Free".to_string(),
                genre_meta: if verified {
                    "Verified".to_string()
                } else {
                    "App".to_string()
                },
                description: desc,
                cover_url,
                cover_key: None,
                poster_url: None,
                poster_key: None,
                hero_url: None,
                banner_url: None,
                hero_key: None,
                screenshots: Vec::new(),
                steam_appid: None,
                flatpak_id: Some(id),
                epic_slug: None,
                is_free: true,
                verified,
                is_featured_pick: false,
                is_app_icon: true,
                ..Default::default()
            })
        });
    }

    while let Some(res) = join_set.join_next().await {
        if let Ok(Some(entry)) = res
            && let Some(fp) = &entry.flatpak_id
            && seen.insert(fp.clone())
        {
            out.push(entry);
        }
    }

    // Supplement with popular Flathub apps (also icon-only!).
    if let Ok(resp) = client
        .get("https://flathub.org/api/v2/collection/popular?page=1&per_page=10")
        .send()
        .await
        && resp.status().is_success()
        && let Ok(val) = resp.json::<serde_json::Value>().await
        && let Some(hits) = val["hits"].as_array()
    {
        for hit in hits {
            let Some(id) = hit["app_id"].as_str() else {
                continue;
            };
            if !seen.insert(id.to_string()) {
                continue;
            }
            let title = hit["name"].as_str().unwrap_or(id).to_string();
            let desc = hit["summary"].as_str().unwrap_or_default().to_string();
            let verified = hit["verification_verified"].as_bool().unwrap_or(false);
            let cover_url = hit["icon"].as_str().map(ToString::to_string);
            out.push(StoreEntry {
                id: format!("flatpak:{id}"),
                title,
                source: SourceKind::Flathub,
                price_label: "Free".to_string(),
                genre_meta: if verified {
                    "Verified".to_string()
                } else {
                    "Popular".to_string()
                },
                description: desc,
                cover_url,
                cover_key: None,
                poster_url: None,
                poster_key: None,
                hero_url: None,
                banner_url: None,
                hero_key: None,
                screenshots: Vec::new(),
                steam_appid: None,
                flatpak_id: Some(id.to_string()),
                epic_slug: None,
                is_free: true,
                verified,
                is_featured_pick: false,
                is_app_icon: true,
                ..Default::default()
            });
        }
    }

    out
}

/// Deduplicates `incoming` against `existing` using `id`, `steam_appid`, `flatpak_id`,
/// and normalized lowercase title so ZERO duplicates appear across pages or Spotlight/Grid.
pub fn dedup_store_entries(existing: &mut Vec<StoreEntry>, incoming: Vec<StoreEntry>) -> usize {
    let mut seen_ids = std::collections::HashSet::new();
    let mut seen_appids = std::collections::HashSet::new();
    let mut seen_flatpaks = std::collections::HashSet::new();
    let mut seen_titles = std::collections::HashSet::new();
    for item in existing.iter() {
        seen_ids.insert(item.id.clone());
        if let Some(a) = item.steam_appid {
            seen_appids.insert(a);
        }
        if let Some(fp) = &item.flatpak_id {
            seen_flatpaks.insert(fp.clone());
        }
        seen_titles.insert(item.title.trim().to_ascii_lowercase());
    }
    let mut added = 0usize;
    for item in incoming {
        let norm_title = item.title.trim().to_ascii_lowercase();
        if norm_title.is_empty() {
            continue;
        }
        if !seen_ids.insert(item.id.clone()) {
            continue;
        }
        if let Some(a) = item.steam_appid
            && !seen_appids.insert(a)
        {
            continue;
        }
        if let Some(fp) = &item.flatpak_id
            && !seen_flatpaks.insert(fp.clone())
        {
            continue;
        }
        if !seen_titles.insert(norm_title) {
            continue;
        }
        existing.push(item);
        added += 1;
    }
    added
}

/// Parses a Hydra `POST /catalogue/search` JSON payload into `(total_count, entries)`.
#[must_use]
pub fn parse_hydra_search_response(
    val: &serde_json::Value,
    is_classic: bool,
) -> (u64, Vec<StoreEntry>) {
    let total = val["count"].as_u64().unwrap_or(0);
    let Some(edges) = val["edges"].as_array() else {
        return (total, Vec::new());
    };
    let mut out = Vec::with_capacity(edges.len());
    for item in edges {
        let Some(title) = item["title"].as_str() else {
            continue;
        };
        let shop = item["shop"].as_str().unwrap_or("steam");
        let object_id = item["objectId"].as_str().unwrap_or(title);
        let steam_appid = if shop.eq_ignore_ascii_case("steam") {
            object_id.parse::<u32>().ok()
        } else {
            None
        };
        let source = if shop.eq_ignore_ascii_case("epic") {
            SourceKind::Epic
        } else if shop.eq_ignore_ascii_case("steam") {
            SourceKind::Steam
        } else {
            SourceKind::Hydra
        };
        let genres: Vec<String> = item["genres"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|g| g.as_str().map(ToString::to_string))
                    .collect()
            })
            .unwrap_or_default();
        let release_year = item["releaseYear"]
            .as_u64()
            .and_then(|y| u32::try_from(y).ok());
        let deck_compat = item["deckCompatibility"].as_str().unwrap_or("");
        let controller_supported =
            matches!(deck_compat, "verified" | "playable" | "native") || is_classic;
        let protondb_tier = item["tier"]
            .as_str()
            .or_else(|| item["protondbSupportBadge"].as_str())
            .filter(|t| !t.is_empty())
            .map(ToString::to_string);
        let platform_label = item["platform"].as_str().map(ToString::to_string);
        let developer = item["developers"]
            .as_array()
            .and_then(|a| a.first())
            .and_then(|d| d.as_str())
            .map(ToString::to_string);
        let banner_url = item["libraryImageUrl"]
            .as_str()
            .map(ToString::to_string)
            .or_else(|| {
                steam_appid.map(|a| {
                    format!(
                        "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{a}/header.jpg"
                    )
                })
            });
        let hero_url = item["libraryHeroImageUrl"]
            .as_str()
            .map(ToString::to_string)
            .or_else(|| {
                steam_appid.map(|a| {
                    format!(
                        "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{a}/library_hero.jpg"
                    )
                })
            })
            .or_else(|| banner_url.clone());
        let poster_url = item["coverImageUrl"]
            .as_str()
            .map(ToString::to_string)
            .or_else(|| {
                steam_appid.map(|a| {
                    format!(
                        "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{a}/library_600x900_2x.jpg"
                    )
                })
            });
        let cover_url = banner_url
            .clone()
            .or_else(|| hero_url.clone())
            .or_else(|| poster_url.clone());
        let genre_meta = if let Some(ref plat) = platform_label {
            plat.clone()
        } else if !genres.is_empty() {
            genres
                .iter()
                .take(2)
                .cloned()
                .collect::<Vec<_>>()
                .join(" • ")
        } else {
            "Catalogue".to_string()
        };
        let price_label = if let Some(y) = release_year {
            y.to_string()
        } else if is_classic {
            "Classic".to_string()
        } else {
            "Catalogue".to_string()
        };
        out.push(StoreEntry {
            id: format!("hydra:{shop}:{object_id}"),
            title: title.to_string(),
            source,
            price_label,
            genre_meta,
            description: String::new(),
            cover_url,
            poster_url,
            hero_url,
            banner_url,
            steam_appid,
            verified: true,
            genres,
            release_year,
            protondb_tier,
            controller_supported,
            developer,
            platform_label,
            is_classic,
            ..Default::default()
        });
    }
    (total, out)
}

/// Parses Flathub API v2 collection/search JSON hits strictly using high-res `icon` ONLY
/// (never reading `screenshots[0]` or raw desktop windows!).
#[must_use]
pub fn parse_flathub_collection_hits(
    val: &serde_json::Value,
    category: FlathubCategory,
) -> (u64, Vec<StoreEntry>) {
    let total = val["totalHits"].as_u64().unwrap_or(0);
    let Some(hits) = val["hits"].as_array() else {
        return (total, Vec::new());
    };
    let mut out = Vec::with_capacity(hits.len());
    for hit in hits {
        let Some(app_id) = hit["app_id"].as_str() else {
            continue;
        };
        let title = hit["name"].as_str().unwrap_or(app_id).to_string();
        let desc = hit["summary"].as_str().unwrap_or_default().to_string();
        let verified = hit["verification_verified"].as_bool().unwrap_or(false);
        let developer = hit["developer_name"].as_str().map(ToString::to_string);
        let installs_count = hit["installs_last_month"].as_u64();
        // STRICT RULE: icon ONLY — never screenshots[0]!
        let cover_url = hit["icon"].as_str().map(ToString::to_string);
        let price_label = match installs_count {
            Some(n) if n >= 1000 => format!("{}K/mo", n / 1000),
            _ => "Free".to_string(),
        };
        out.push(StoreEntry {
            id: format!("flatpak:{app_id}"),
            title,
            source: SourceKind::Flathub,
            price_label,
            genre_meta: if verified {
                "Verified".to_string()
            } else {
                category.label().to_string()
            },
            description: desc,
            cover_url,
            flatpak_id: Some(app_id.to_string()),
            is_free: true,
            verified,
            is_app_icon: true,
            controller_supported: matches!(
                category,
                FlathubCategory::TvReady | FlathubCategory::Gaming
            ),
            developer,
            installs_count,
            flathub_category: Some(category),
            ..Default::default()
        });
    }
    (total, out)
}

/// Applies local query/chip refinement and sort order cleanly across any Store tab.
pub fn apply_store_filters_and_sort(items: &mut Vec<StoreEntry>, filters: &StoreQueryFilters) {
    let q = filters.query.trim().to_ascii_lowercase();
    items.retain(|it| {
        if !q.is_empty()
            && !it.title.to_ascii_lowercase().contains(&q)
            && !it.description.to_ascii_lowercase().contains(&q)
            && !it.genre_meta.to_ascii_lowercase().contains(&q)
        {
            return false;
        }
        if let Some(src) = filters.source_filter
            && it.source != src
        {
            return false;
        }
        if filters.verified_only && !it.verified {
            return false;
        }
        if filters.controller_only && !it.controller_supported && !it.is_classic {
            return false;
        }
        if filters.linux_gold_plus {
            let ok = it.protondb_tier.as_deref().is_some_and(|t| {
                matches!(
                    t.to_ascii_lowercase().as_str(),
                    "native" | "platinum" | "gold"
                )
            });
            if !ok && !it.is_app_icon {
                return false;
            }
        }
        if !filters.genres.is_empty() && !it.is_app_icon {
            let has_any = filters.genres.iter().any(|want| {
                it.genres.iter().any(|g| g.eq_ignore_ascii_case(want))
                    || it
                        .genre_meta
                        .to_ascii_lowercase()
                        .contains(&want.to_ascii_lowercase())
            });
            if !has_any {
                return false;
            }
        }
        true
    });

    match filters.sort {
        StoreSort::Alphabetical => items.sort_by(|a, b| {
            a.title
                .to_ascii_lowercase()
                .cmp(&b.title.to_ascii_lowercase())
        }),
        StoreSort::ReleaseDate => {
            items.sort_by_key(|it| std::cmp::Reverse(it.release_year.unwrap_or(0)));
        }
        StoreSort::TopRated => {
            items.sort_by_key(|it| {
                std::cmp::Reverse((
                    it.verified,
                    it.installs_count.unwrap_or(0),
                    it.release_year.unwrap_or(0),
                ))
            });
        }
        StoreSort::RecentlyUpdated | StoreSort::Trending => {}
    }
}

async fn fetch_hydra_search_page(
    client: &reqwest::Client,
    filters: &StoreQueryFilters,
    page: usize,
    is_classic: bool,
    extra_tags: &[&str],
) -> (u64, Vec<StoreEntry>) {
    let mut body = serde_json::json!({
        "title": filters.query.trim(),
        "take": STORE_PAGE_SIZE,
        "skip": page * STORE_PAGE_SIZE,
        "genres": filters.genres,
    });
    if is_classic {
        body["shops"] = serde_json::json!(["launchbox"]);
    }
    if !extra_tags.is_empty() {
        body["tags"] = serde_json::json!(extra_tags);
    }
    if filters.controller_only {
        body["deckCompatibility"] = serde_json::json!(["verified", "playable"]);
    }
    if filters.linux_gold_plus {
        body["protondbSupportBadges"] = serde_json::json!(["native", "platinum", "gold"]);
    }
    let resp = client
        .post("https://hydra-api-us-east-1.losbroxas.org/catalogue/search")
        .json(&body)
        .send()
        .await;
    let Ok(r) = resp else {
        return (0, Vec::new());
    };
    if !r.status().is_success() {
        return (0, Vec::new());
    }
    let Ok(val) = r.json::<serde_json::Value>().await else {
        return (0, Vec::new());
    };
    parse_hydra_search_response(&val, is_classic)
}

async fn fetch_hydra_list_page(
    client: &reqwest::Client,
    category: &str,
    page: usize,
) -> Vec<StoreEntry> {
    let url = format!(
        "https://hydra-api-us-east-1.losbroxas.org/catalogue/{category}?take={STORE_PAGE_SIZE}&skip={}",
        page * STORE_PAGE_SIZE
    );
    let Ok(resp) = client.get(&url).send().await else {
        return Vec::new();
    };
    if !resp.status().is_success() {
        return Vec::new();
    }
    let Ok(arr) = resp.json::<Vec<serde_json::Value>>().await else {
        return Vec::new();
    };
    let wrapped = serde_json::json!({ "count": arr.len(), "edges": arr });
    parse_hydra_search_response(&wrapped, false).1
}

/// Fetches a single paginated Store page live for the active `StoreTab` and `StoreQueryFilters`.
pub async fn fetch_store_page(
    tab: StoreTab,
    filters: StoreQueryFilters,
    page: usize,
    query_gen: u64,
) -> StorePageResult {
    let Ok(client) = reqwest::Client::builder()
        .user_agent("AtriumTVOS/1.0")
        .timeout(std::time::Duration::from_secs(9))
        .build()
    else {
        return StorePageResult {
            tab,
            page,
            total_count: 0,
            has_more: false,
            items: Vec::new(),
            query_gen,
        };
    };

    let mut items = Vec::new();
    let mut total_count = 0u64;
    let mut has_more = false;

    match tab {
        StoreTab::Catalogue => {
            let (total, batch) = fetch_hydra_search_page(&client, &filters, page, false, &[]).await;
            total_count = total;
            has_more = ((page + 1) * STORE_PAGE_SIZE) < (total as usize) && !batch.is_empty();
            dedup_store_entries(&mut items, batch);
            apply_store_filters_and_sort(&mut items, &filters);
        }
        StoreTab::Trending => {
            let batch = fetch_hydra_list_page(&client, "hot", page).await;
            if batch.is_empty() && page == 0 {
                let (total, fb) =
                    fetch_hydra_search_page(&client, &filters, page, false, &[]).await;
                total_count = total;
                has_more = ((page + 1) * STORE_PAGE_SIZE) < (total as usize) && !fb.is_empty();
                dedup_store_entries(&mut items, fb);
            } else {
                has_more = batch.len() >= STORE_PAGE_SIZE;
                total_count = (page * STORE_PAGE_SIZE + batch.len()) as u64;
                dedup_store_entries(&mut items, batch);
            }
            apply_store_filters_and_sort(&mut items, &filters);
        }
        StoreTab::ForYou => {
            let batch = fetch_hydra_list_page(&client, "weekly", page).await;
            if page == 0 && filters.is_unfiltered() {
                let steam = fetch_steam_featured(&client).await;
                dedup_store_entries(&mut items, batch);
                dedup_store_entries(&mut items, steam);
            } else {
                dedup_store_entries(&mut items, batch);
            }
            total_count = items.len() as u64;
            has_more = items.len() >= STORE_PAGE_SIZE;
            apply_store_filters_and_sort(&mut items, &filters);
        }
        StoreTab::Steam => {
            let (total, batch) = fetch_hydra_search_page(&client, &filters, page, false, &[]).await;
            let steam_only: Vec<StoreEntry> = batch
                .into_iter()
                .filter(|e| e.source == SourceKind::Steam || e.steam_appid.is_some())
                .collect();
            if page == 0 && filters.is_unfiltered() {
                let featured = fetch_steam_featured(&client).await;
                dedup_store_entries(&mut items, featured);
            }
            dedup_store_entries(&mut items, steam_only);
            total_count = total.max(items.len() as u64);
            has_more = ((page + 1) * STORE_PAGE_SIZE) < (total as usize);
            apply_store_filters_and_sort(&mut items, &filters);
        }
        StoreTab::Epic => {
            let epic = fetch_epic_catalog(&client).await;
            dedup_store_entries(&mut items, epic);
            apply_store_filters_and_sort(&mut items, &filters);
            total_count = items.len() as u64;
            has_more = false;
        }
        StoreTab::Free => {
            if page == 0 {
                let epic = fetch_epic_catalog(&client).await;
                let free_epic: Vec<StoreEntry> = epic.into_iter().filter(|e| e.is_free).collect();
                dedup_store_entries(&mut items, free_epic);
                let steam = fetch_steam_featured(&client).await;
                let free_steam: Vec<StoreEntry> = steam.into_iter().filter(|e| e.is_free).collect();
                dedup_store_entries(&mut items, free_steam);
            }
            let (total, batch) =
                fetch_hydra_search_page(&client, &filters, page, false, &["Free to Play"]).await;
            let marked: Vec<StoreEntry> = batch
                .into_iter()
                .map(|mut e| {
                    e.is_free = true;
                    e.price_label = "Free".to_string();
                    e
                })
                .collect();
            dedup_store_entries(&mut items, marked);
            total_count = total.max(items.len() as u64);
            has_more = ((page + 1) * STORE_PAGE_SIZE) < (total as usize);
            apply_store_filters_and_sort(&mut items, &filters);
        }
        StoreTab::Classics => {
            let (total, batch) = fetch_hydra_search_page(&client, &filters, page, true, &[]).await;
            total_count = total;
            has_more = ((page + 1) * STORE_PAGE_SIZE) < (total as usize) && !batch.is_empty();
            dedup_store_entries(&mut items, batch);
            apply_store_filters_and_sort(&mut items, &filters);
        }
        StoreTab::Apps => {
            if page == 0
                && filters.query.trim().is_empty()
                && filters.flathub_category == FlathubCategory::TvReady
            {
                let curated = fetch_flathub_apps(&client).await;
                dedup_store_entries(&mut items, curated);
            }
            let flathub_page = page + 1;
            let val_opt = if !filters.query.trim().is_empty() {
                client
                    .post("https://flathub.org/api/v2/search")
                    .json(&serde_json::json!({
                        "query": filters.query.trim(),
                        "page": flathub_page,
                        "hits_per_page": STORE_PAGE_SIZE,
                    }))
                    .send()
                    .await
                    .ok()
            } else {
                let path = filters.flathub_category.api_collection_path();
                let url = format!(
                    "https://flathub.org/api/v2/{path}?page={flathub_page}&per_page={STORE_PAGE_SIZE}"
                );
                client.get(&url).send().await.ok()
            };
            if let Some(resp) = val_opt
                && resp.status().is_success()
                && let Ok(val) = resp.json::<serde_json::Value>().await
            {
                let (total, batch) = parse_flathub_collection_hits(&val, filters.flathub_category);
                total_count = total;
                has_more = flathub_page < val["totalPages"].as_u64().unwrap_or(1) as usize
                    && !batch.is_empty();
                dedup_store_entries(&mut items, batch);
            }
            apply_store_filters_and_sort(&mut items, &filters);
            if total_count == 0 {
                total_count = items.len() as u64;
            }
        }
        StoreTab::DownloadSources | StoreTab::Downloads => {}
    }

    StorePageResult {
        tab,
        page,
        total_count,
        has_more,
        items,
        query_gen,
    }
}

/// Downloads cover artwork / app icons AND Hero backdrop for a freshly loaded Store page.
pub async fn prefetch_store_page_artwork(
    entries: &[StoreEntry],
    on_cover_loaded: impl Fn(String, String) + Send + Sync + 'static,
    on_hero_loaded: impl Fn(String, String) + Send + Sync + 'static,
) {
    let Ok(client) = reqwest::Client::builder()
        .user_agent("AtriumTVOS/1.0")
        .timeout(std::time::Duration::from_secs(7))
        .build()
    else {
        return;
    };
    let on_cover = std::sync::Arc::new(on_cover_loaded);
    let on_hero = std::sync::Arc::new(on_hero_loaded);
    let mut join_set = tokio::task::JoinSet::new();

    if let Some(spot) = entries.first()
        && !spot.is_app_icon
    {
        let mut hurls = Vec::new();
        if let Some(u) = &spot.hero_url {
            hurls.push(u.clone());
        }
        if let Some(u) = &spot.banner_url
            && !hurls.contains(u)
        {
            hurls.push(u.clone());
        }
        if !hurls.is_empty() {
            let client = client.clone();
            let entry_id = spot.id.clone();
            let key = format!("store:hero:{entry_id}");
            let cb = std::sync::Arc::clone(&on_hero);
            join_set.spawn(async move {
                for url in hurls {
                    if let Some(k) = artwork::fetch_remote_image(&client, &key, &url).await {
                        cb(entry_id, k);
                        break;
                    }
                }
            });
        }
    }

    for entry in entries.iter().take(STORE_PAGE_SIZE + 8) {
        let mut urls = Vec::new();
        if let Some(u) = &entry.cover_url {
            urls.push(u.clone());
        }
        if !entry.is_app_icon {
            if let Some(u) = &entry.banner_url
                && !urls.contains(u)
            {
                urls.push(u.clone());
            }
            if let Some(u) = &entry.poster_url
                && !urls.contains(u)
            {
                urls.push(u.clone());
            }
        }
        if !urls.is_empty() {
            let client = client.clone();
            let entry_id = entry.id.clone();
            let key = format!("store:{entry_id}");
            let cb = std::sync::Arc::clone(&on_cover);
            join_set.spawn(async move {
                for url in urls {
                    if let Some(k) = artwork::fetch_remote_image(&client, &key, &url).await {
                        cb(entry_id, k);
                        break;
                    }
                }
            });
        }
    }

    while join_set.join_next().await.is_some() {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_steam_html_entities_and_tags() {
        let raw = "Fight <b>boldly</b> &amp; survive &quot;night&quot; in a&#39;s&nbsp;arena.";
        assert_eq!(
            clean_steam_text(raw),
            "Fight boldly & survive \"night\" in a's arena."
        );
    }

    #[test]
    fn dedup_store_entries_removes_id_appid_flatpak_and_title_dupes() {
        let mut existing = vec![
            StoreEntry {
                id: "steam:1174180".into(),
                title: "Red Dead Redemption 2".into(),
                steam_appid: Some(1174180),
                ..Default::default()
            },
            StoreEntry {
                id: "flatpak:tv.kodi.Kodi".into(),
                title: "Kodi".into(),
                flatpak_id: Some("tv.kodi.Kodi".into()),
                is_app_icon: true,
                ..Default::default()
            },
        ];
        let incoming = vec![
            StoreEntry {
                id: "hydra:steam:1174180".into(),
                title: "Red Dead Redemption 2".into(),
                steam_appid: Some(1174180),
                ..Default::default()
            },
            StoreEntry {
                id: "other:kodi".into(),
                title: "kodi".into(),
                flatpak_id: Some("tv.kodi.Kodi".into()),
                ..Default::default()
            },
            StoreEntry {
                id: "steam:1091500".into(),
                title: "Cyberpunk 2077".into(),
                steam_appid: Some(1091500),
                ..Default::default()
            },
        ];
        let added = dedup_store_entries(&mut existing, incoming);
        assert_eq!(added, 1);
        assert_eq!(existing.len(), 3);
        assert_eq!(existing[2].title, "Cyberpunk 2077");
    }

    #[test]
    fn parses_flathub_hits_strictly_using_icon_only() {
        let val = serde_json::json!({
            "totalHits": 42,
            "hits": [{
                "app_id": "tv.kodi.Kodi",
                "name": "Kodi",
                "summary": "10-foot media center",
                "icon": "https://dl.flathub.org/kodi-128.png",
                "screenshots": ["https://dl.flathub.org/desktop-window.png"],
                "verification_verified": true,
                "developer_name": "XBMC Foundation",
                "installs_last_month": 54000
            }]
        });
        let (total, items) = parse_flathub_collection_hits(&val, FlathubCategory::Media);
        assert_eq!(total, 42);
        assert_eq!(items.len(), 1);
        assert!(items[0].is_app_icon);
        assert!(items[0].verified);
        assert_eq!(
            items[0].cover_url.as_deref(),
            Some("https://dl.flathub.org/kodi-128.png")
        );
        assert_eq!(items[0].developer.as_deref(), Some("XBMC Foundation"));
        assert_eq!(items[0].price_label, "54K/mo");
    }

    #[test]
    fn parses_hydra_search_and_classics_entries() {
        let val = serde_json::json!({
            "count": 26872,
            "edges": [{
                "objectId": "scus97399",
                "title": "God of War",
                "shop": "launchbox",
                "platform": "Sony Playstation 2",
                "genres": ["Action", "Adventure"],
                "releaseYear": 2005,
                "developers": ["SCE Santa Monica Studio"]
            }]
        });
        let (total, items) = parse_hydra_search_response(&val, true);
        assert_eq!(total, 26872);
        assert_eq!(items.len(), 1);
        assert!(items[0].is_classic);
        assert_eq!(
            items[0].platform_label.as_deref(),
            Some("Sony Playstation 2")
        );
        assert_eq!(items[0].release_year, Some(2005));
    }

    #[test]
    fn filters_and_sorts_store_items_cleanly() {
        let mut items = vec![
            StoreEntry {
                id: "1".into(),
                title: "Zelda".into(),
                release_year: Some(2017),
                protondb_tier: Some("gold".into()),
                controller_supported: true,
                genres: vec!["Adventure".into()],
                ..Default::default()
            },
            StoreEntry {
                id: "2".into(),
                title: "Alpha".into(),
                release_year: Some(2024),
                protondb_tier: Some("borked".into()),
                controller_supported: false,
                genres: vec!["Strategy".into()],
                ..Default::default()
            },
        ];
        let filters = StoreQueryFilters {
            controller_only: true,
            linux_gold_plus: true,
            sort: StoreSort::Alphabetical,
            ..Default::default()
        };
        apply_store_filters_and_sort(&mut items, &filters);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "Zelda");
    }
}
