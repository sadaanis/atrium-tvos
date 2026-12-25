//! Live storefront catalog fetcher (Flathub API v2, Steam Store API, Epic Games Storefront).
//!
//! Zero mock/hardcoded games: every item displayed in Store comes from live API responses.
//! Offline failures cleanly return an empty list so the UI renders an honest offline state.

use crate::artwork;
use crate::library_scanner::SourceKind;

/// A live store entry from Flathub, Steam, or Epic Games.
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
    pub steam_appid: Option<u32>,
    pub flatpak_id: Option<String>,
    pub epic_slug: Option<String>,
    pub is_free: bool,
    pub verified: bool,
}

/// Curated Flathub TV/console app IDs queried live against Flathub API v2.
const FLATHUB_TV_IDS: &[&str] = &[
    "tv.kodi.Kodi",
    "com.stremio.Stremio",
    "io.moonfin.Moonfin",
    "org.libretro.RetroArch",
    "com.spotify.Client",
    "org.videolan.VLC",
    "com.heroicgameslauncher.hgl",
    "com.valvesoftware.Steam",
];

/// Fetches live catalog entries across Flathub, Steam, and Epic in one async pass.
pub async fn fetch_all_store_catalogs() -> Vec<StoreEntry> {
    let Ok(client) = reqwest::Client::builder()
        .user_agent("AtriumTVOS/1.0")
        .timeout(std::time::Duration::from_secs(6))
        .build()
    else {
        return Vec::new();
    };

    let (steam, epic, flathub) = tokio::join!(
        fetch_steam_featured(&client),
        fetch_epic_promotions(&client),
        fetch_flathub_apps(&client),
    );

    let mut all = Vec::with_capacity(steam.len() + epic.len() + flathub.len());
    all.extend(steam);
    all.extend(epic);
    all.extend(flathub);
    all
}

/// Downloads cover artwork for store entries concurrently into the global WebP image cache,
/// invoking `on_loaded(entry_id, cache_key)` immediately as each cover finishes decoding.
pub async fn prefetch_store_artwork(
    entries: &[StoreEntry],
    on_loaded: impl Fn(String, String) + Send + Sync + 'static,
) {
    let Ok(client) = reqwest::Client::builder()
        .user_agent("AtriumTVOS/1.0")
        .timeout(std::time::Duration::from_secs(5))
        .build()
    else {
        return;
    };
    let on_loaded = std::sync::Arc::new(on_loaded);
    let mut join_set = tokio::task::JoinSet::new();
    for entry in entries.iter().take(24) {
        if let Some(url) = entry.cover_url.clone() {
            let client = client.clone();
            let entry_id = entry.id.clone();
            let key = format!("store:{entry_id}");
            let cb = std::sync::Arc::clone(&on_loaded);
            join_set.spawn(async move {
                if let Some(k) = artwork::fetch_remote_image(&client, &key, &url).await {
                    cb(entry_id, k);
                }
            });
        }
    }
    while join_set.join_next().await.is_some() {}
}

async fn fetch_steam_featured(client: &reqwest::Client) -> Vec<StoreEntry> {
    let url = "https://store.steampowered.com/api/featuredcategories?cc=us&l=en";
    let Ok(resp) = client.get(url).send().await else {
        return Vec::new();
    };
    if !resp.status().is_success() {
        return Vec::new();
    }
    let Ok(val) = resp.json::<serde_json::Value>().await else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for bucket in ["top_sellers", "specials", "new_releases"] {
        let Some(items) = val[bucket]["items"].as_array() else {
            continue;
        };
        for item in items.iter().take(6) {
            let Some(appid) = item["id"].as_u64().and_then(|v| u32::try_from(v).ok()) else {
                continue;
            };
            if !seen.insert(appid) {
                continue;
            }
            let Some(title) = item["name"].as_str() else {
                continue;
            };
            // Filter out Steam hardware listings (only keep games/apps where type == 0).
            if item["type"].as_u64() != Some(0) {
                continue;
            }
            let lower_title = title.to_ascii_lowercase();
            if lower_title.contains("steam deck")
                || lower_title.contains("steam machine")
                || lower_title.contains("steam frame")
                || lower_title.contains("valve index")
                || lower_title.contains("steam controller")
            {
                continue;
            }
            let final_price = item["final_price"].as_u64().unwrap_or(0);
            let is_free = final_price == 0;
            let price_label = if is_free {
                "Free".to_string()
            } else {
                format!("${:.2}", final_price as f64 / 100.0)
            };
            let cover_url = item["large_capsule_image"]
                .as_str()
                .or_else(|| item["header_image"].as_str())
                .map(ToString::to_string);
            out.push(StoreEntry {
                id: format!("steam:{appid}"),
                title: title.to_string(),
                source: SourceKind::Steam,
                price_label,
                genre_meta: "Steam Store".to_string(),
                description: format!("Steam catalog title (App ID {appid})."),
                cover_url,
                cover_key: None,
                steam_appid: Some(appid),
                flatpak_id: None,
                epic_slug: None,
                is_free,
                verified: true,
            });
        }
    }
    out
}

async fn fetch_epic_promotions(client: &reqwest::Client) -> Vec<StoreEntry> {
    let url = "https://store-site-backend-static.ak.epicgames.com/freeGamesPromotions?locale=en-US&country=US&allowCountries=US";
    let Ok(resp) = client.get(url).send().await else {
        return Vec::new();
    };
    if !resp.status().is_success() {
        return Vec::new();
    }
    let Ok(val) = resp.json::<serde_json::Value>().await else {
        return Vec::new();
    };
    let Some(elements) = val["data"]["Catalog"]["searchStore"]["elements"].as_array() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for el in elements.iter().take(10) {
        let Some(title) = el["title"].as_str() else {
            continue;
        };
        let lower = title.to_ascii_lowercase();
        if lower.contains("mystery game") {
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
        let cover_url = el["keyImages"].as_array().and_then(|imgs| {
            imgs.iter()
                .find(|i| {
                    matches!(
                        i["type"].as_str(),
                        Some("OfferImageWide" | "DieselStoreFrontWide" | "Thumbnail")
                    )
                })
                .or_else(|| imgs.first())
                .and_then(|i| i["url"].as_str())
                .map(ToString::to_string)
        });
        let id_part = slug.as_deref().unwrap_or(title);
        out.push(StoreEntry {
            id: format!("epic:{id_part}"),
            title: title.to_string(),
            source: SourceKind::Epic,
            price_label,
            genre_meta: "Epic Games".to_string(),
            description: desc,
            cover_url,
            cover_key: None,
            steam_appid: None,
            flatpak_id: None,
            epic_slug: slug,
            is_free,
            verified: true,
        });
    }
    out
}

async fn fetch_flathub_apps(client: &reqwest::Client) -> Vec<StoreEntry> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for app_id in FLATHUB_TV_IDS {
        let url = format!("https://flathub.org/api/v2/appstream/{app_id}");
        let Ok(resp) = client.get(&url).send().await else {
            continue;
        };
        if !resp.status().is_success() {
            continue;
        }
        let Ok(val) = resp.json::<serde_json::Value>().await else {
            continue;
        };
        let id = val["id"].as_str().unwrap_or(app_id).to_string();
        if !seen.insert(id.clone()) {
            continue;
        }
        let title = val["name"].as_str().unwrap_or(&id).to_string();
        let desc = val["summary"].as_str().unwrap_or_default().to_string();
        let verified = val["metadata"]["flathub::verification::verified"]
            .as_bool()
            .unwrap_or(false);
        let cover_url = val["screenshots"]
            .as_array()
            .and_then(|arr| arr.first())
            .and_then(|s| s["sizes"].as_array())
            .and_then(|sizes| sizes.first())
            .and_then(|sz| sz["src"].as_str())
            .or_else(|| val["icon"].as_str())
            .map(ToString::to_string);
        out.push(StoreEntry {
            id: format!("flatpak:{id}"),
            title,
            source: SourceKind::Flathub,
            price_label: "Free".to_string(),
            genre_meta: if verified {
                "Verified Flatpak".to_string()
            } else {
                "Flathub App".to_string()
            },
            description: desc,
            cover_url,
            cover_key: None,
            steam_appid: None,
            flatpak_id: Some(id),
            epic_slug: None,
            is_free: true,
            verified,
        });
    }
    out
}
