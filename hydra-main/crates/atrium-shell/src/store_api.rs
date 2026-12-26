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

/// A live store entry from Hydra, Steam, Epic Games, or Flathub.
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
            });
        }
    }

    out
}

async fn fetch_epic_catalog(client: &reqwest::Client) -> Vec<StoreEntry> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();

    // 1. Live Epic storefront layout (`saleCarousel` slides + `brandedList`/`group` offers).
    let layout_url = "https://store-site-backend-static.ak.epicgames.com/storefrontLayout?locale=en-US&country=US&start=0&count=5";
    if let Ok(resp) = client
        .get(layout_url)
        .timeout(std::time::Duration::from_secs(9))
        .send()
        .await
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
                    });
                }
            }
        }
    }

    // 2. Weekly Free Games promotions.
    let free_url = "https://store-site-backend-static.ak.epicgames.com/freeGamesPromotions?locale=en-US&country=US&allowCountries=US";
    if let Ok(resp) = client.get(free_url).send().await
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
            });
        }
    }

    out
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
}
