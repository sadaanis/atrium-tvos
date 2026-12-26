//! Debrid provider configuration (`0600` perms), live account verification, and
//! link/magnet unrestriction for TorBox, Real-Debrid, AllDebrid, and Premiumize.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Supported Debrid services.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DebridProvider {
    TorBox,
    RealDebrid,
    AllDebrid,
    Premiumize,
}

impl DebridProvider {
    pub const ALL: [Self; 4] = [
        Self::TorBox,
        Self::RealDebrid,
        Self::AllDebrid,
        Self::Premiumize,
    ];

    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "torbox" | "tor_box" => Some(Self::TorBox),
            "real_debrid" | "real-debrid" | "realdebrid" | "rd" => Some(Self::RealDebrid),
            "all_debrid" | "all-debrid" | "alldebrid" | "ad" => Some(Self::AllDebrid),
            "premiumize" | "pm" => Some(Self::Premiumize),
            _ => None,
        }
    }

    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::TorBox => "torbox",
            Self::RealDebrid => "real_debrid",
            Self::AllDebrid => "all_debrid",
            Self::Premiumize => "premiumize",
        }
    }

    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::TorBox => "TorBox",
            Self::RealDebrid => "Real-Debrid",
            Self::AllDebrid => "AllDebrid",
            Self::Premiumize => "Premiumize",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProviderCredential {
    pub token: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DebridConfig {
    pub torbox: ProviderCredential,
    pub real_debrid: ProviderCredential,
    pub all_debrid: ProviderCredential,
    pub premiumize: ProviderCredential,
}

impl DebridConfig {
    #[must_use]
    pub fn get(&self, provider: DebridProvider) -> &ProviderCredential {
        match provider {
            DebridProvider::TorBox => &self.torbox,
            DebridProvider::RealDebrid => &self.real_debrid,
            DebridProvider::AllDebrid => &self.all_debrid,
            DebridProvider::Premiumize => &self.premiumize,
        }
    }

    pub fn set(&mut self, provider: DebridProvider, token: String, enabled: bool) {
        let slot = match provider {
            DebridProvider::TorBox => &mut self.torbox,
            DebridProvider::RealDebrid => &mut self.real_debrid,
            DebridProvider::AllDebrid => &mut self.all_debrid,
            DebridProvider::Premiumize => &mut self.premiumize,
        };
        if !token.trim().is_empty() {
            slot.token = token.trim().to_string();
        }
        slot.enabled = enabled;
    }

    #[must_use]
    pub fn has_active_provider(&self) -> bool {
        DebridProvider::ALL.into_iter().any(|p| {
            let c = self.get(p);
            c.enabled && !c.token.trim().is_empty()
        })
    }

    /// Returns masked provider state safe to expose over D-Bus/UI (never leaks raw tokens).
    #[must_use]
    pub fn to_public_states(&self) -> Vec<DebridPublicState> {
        DebridProvider::ALL
            .into_iter()
            .map(|p| {
                let c = self.get(p);
                let configured = !c.token.trim().is_empty();
                let tail = if c.token.len() >= 4 {
                    format!("••••{}", &c.token[c.token.len() - 4..])
                } else if configured {
                    "••••".to_string()
                } else {
                    String::new()
                };
                DebridPublicState {
                    provider: p.key().to_string(),
                    display_name: p.display_name().to_string(),
                    configured,
                    enabled: c.enabled,
                    masked_token: tail,
                }
            })
            .collect()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DebridPublicState {
    pub provider: String,
    pub display_name: String,
    pub configured: bool,
    pub enabled: bool,
    pub masked_token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DebridTestResult {
    pub ok: bool,
    pub username: Option<String>,
    pub premium: bool,
    pub message: String,
}

/// Canonical path `$XDG_CONFIG_HOME/atrium/debrid.json`.
#[must_use]
pub fn default_config_path() -> PathBuf {
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME")
        && !xdg.is_empty()
    {
        return PathBuf::from(xdg).join("atrium").join("debrid.json");
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join(".config/atrium/debrid.json")
}

/// Loads `DebridConfig` from disk (returning defaults if absent).
#[must_use]
pub fn load_config(path: &Path) -> DebridConfig {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Saves `DebridConfig` atomically with `0600` permissions on Unix.
pub fn save_config(path: &Path, cfg: &DebridConfig) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Cannot create config dir: {e}"))?;
    }
    let raw = serde_json::to_string_pretty(cfg).map_err(|e| format!("Serialize error: {e}"))?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, raw).map_err(|e| format!("Write error: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
    }
    fs::rename(&tmp, path).map_err(|e| format!("Atomic rename error: {e}"))?;
    Ok(())
}

/// Tests live account credentials against the chosen Debrid provider API.
pub async fn test_connection(
    client: &reqwest::Client,
    provider: DebridProvider,
    token: &str,
) -> DebridTestResult {
    let tok = token.trim();
    if tok.is_empty() {
        return DebridTestResult {
            ok: false,
            username: None,
            premium: false,
            message: "No API token saved yet.".to_string(),
        };
    }

    match provider {
        DebridProvider::TorBox => {
            let res = client
                .get("https://api.torbox.app/v1/api/user/me")
                .bearer_auth(tok)
                .send()
                .await;
            match res {
                Ok(resp) if resp.status().is_success() => {
                    let val: Value = resp.json().await.unwrap_or(Value::Null);
                    let ok = val["success"].as_bool().unwrap_or(false);
                    let email = val["data"]["email"].as_str().map(ToString::to_string);
                    let plan = val["data"]["plan"].as_u64().unwrap_or(0);
                    DebridTestResult {
                        ok,
                        username: email,
                        premium: plan > 0,
                        message: if ok {
                            "Connected to TorBox".to_string()
                        } else {
                            "TorBox rejected token".to_string()
                        },
                    }
                }
                Ok(resp) => err_result(format!("TorBox HTTP {}", resp.status())),
                Err(e) => err_result(format!("TorBox unreachable: {e}")),
            }
        }
        DebridProvider::RealDebrid => {
            let res = client
                .get("https://api.real-debrid.com/rest/1.0/user")
                .bearer_auth(tok)
                .send()
                .await;
            match res {
                Ok(resp) if resp.status().is_success() => {
                    let val: Value = resp.json().await.unwrap_or(Value::Null);
                    let user = val["username"].as_str().map(ToString::to_string);
                    let premium = val["type"].as_str() == Some("premium");
                    DebridTestResult {
                        ok: user.is_some(),
                        username: user,
                        premium,
                        message: "Connected to Real-Debrid".to_string(),
                    }
                }
                Ok(resp) => err_result(format!("Real-Debrid HTTP {}", resp.status())),
                Err(e) => err_result(format!("Real-Debrid unreachable: {e}")),
            }
        }
        DebridProvider::AllDebrid => {
            let res = client
                .get("https://api.alldebrid.com/v4/user?agent=AtriumTVOS")
                .bearer_auth(tok)
                .send()
                .await;
            match res {
                Ok(resp) if resp.status().is_success() => {
                    let val: Value = resp.json().await.unwrap_or(Value::Null);
                    let ok = val["status"].as_str() == Some("success");
                    let user = val["data"]["user"]["username"]
                        .as_str()
                        .map(ToString::to_string);
                    let premium = val["data"]["user"]["isPremium"].as_bool().unwrap_or(false);
                    DebridTestResult {
                        ok,
                        username: user,
                        premium,
                        message: if ok {
                            "Connected to AllDebrid".to_string()
                        } else {
                            "AllDebrid rejected token".to_string()
                        },
                    }
                }
                Ok(resp) => err_result(format!("AllDebrid HTTP {}", resp.status())),
                Err(e) => err_result(format!("AllDebrid unreachable: {e}")),
            }
        }
        DebridProvider::Premiumize => {
            let url = format!("https://www.premiumize.me/api/account/info?apikey={tok}");
            let res = client.get(&url).send().await;
            match res {
                Ok(resp) if resp.status().is_success() => {
                    let val: Value = resp.json().await.unwrap_or(Value::Null);
                    let ok = val["status"].as_str() == Some("success");
                    let user = val["customer_id"].as_u64().map(|id| format!("ID {id}"));
                    let premium = val["premium_until"].as_u64().unwrap_or(0) > 0;
                    DebridTestResult {
                        ok,
                        username: user,
                        premium,
                        message: if ok {
                            "Connected to Premiumize".to_string()
                        } else {
                            "Premiumize rejected token".to_string()
                        },
                    }
                }
                Ok(resp) => err_result(format!("Premiumize HTTP {}", resp.status())),
                Err(e) => err_result(format!("Premiumize unreachable: {e}")),
            }
        }
    }
}

fn err_result(message: String) -> DebridTestResult {
    DebridTestResult {
        ok: false,
        username: None,
        premium: false,
        message,
    }
}

/// Attempts to unrestrict a hoster link or magnet via the first enabled Debrid provider.
pub async fn unrestrict_uri(
    client: &reqwest::Client,
    cfg: &DebridConfig,
    uri: &str,
) -> Result<Vec<String>, String> {
    let is_magnet = uri.trim().to_ascii_lowercase().starts_with("magnet:?");
    for provider in DebridProvider::ALL {
        let cred = cfg.get(provider);
        if !cred.enabled || cred.token.trim().is_empty() {
            continue;
        }
        let tok = cred.token.trim();
        let attempt = match (provider, is_magnet) {
            (DebridProvider::RealDebrid, false) => unrestrict_rd_link(client, tok, uri).await,
            (DebridProvider::AllDebrid, false) => unrestrict_ad_link(client, tok, uri).await,
            (DebridProvider::Premiumize, _) => unrestrict_pm_directdl(client, tok, uri).await,
            (DebridProvider::TorBox, true) => unrestrict_torbox_magnet(client, tok, uri).await,
            _ => Err(format!(
                "{} does not support direct unrestriction for this link type",
                provider.display_name()
            )),
        };
        if let Ok(urls) = attempt
            && !urls.is_empty()
        {
            return Ok(urls);
        }
    }
    Err("No enabled Debrid provider could unrestrict this link".to_string())
}

async fn unrestrict_rd_link(
    client: &reqwest::Client,
    token: &str,
    link: &str,
) -> Result<Vec<String>, String> {
    let resp = client
        .post("https://api.real-debrid.com/rest/1.0/unrestrict/link")
        .bearer_auth(token)
        .form(&[("link", link)])
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let val: Value = resp.json().await.map_err(|e| e.to_string())?;
    val["download"]
        .as_str()
        .map(|s| vec![s.to_string()])
        .ok_or_else(|| "Real-Debrid returned no download URL".to_string())
}

async fn unrestrict_ad_link(
    client: &reqwest::Client,
    token: &str,
    link: &str,
) -> Result<Vec<String>, String> {
    let resp = client
        .post("https://api.alldebrid.com/v4/link/unlock?agent=AtriumTVOS")
        .bearer_auth(token)
        .form(&[("link", link)])
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let val: Value = resp.json().await.map_err(|e| e.to_string())?;
    val["data"]["link"]
        .as_str()
        .map(|s| vec![s.to_string()])
        .ok_or_else(|| "AllDebrid returned no unlocked link".to_string())
}

async fn unrestrict_pm_directdl(
    client: &reqwest::Client,
    token: &str,
    src: &str,
) -> Result<Vec<String>, String> {
    let resp = client
        .post("https://www.premiumize.me/api/transfer/directdl")
        .form(&[("apikey", token), ("src", src)])
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let val: Value = resp.json().await.map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    if let Some(arr) = val["content"].as_array() {
        for item in arr {
            if let Some(link) = item["link"].as_str() {
                out.push(link.to_string());
            }
        }
    }
    if let Some(loc) = val["location"].as_str()
        && out.is_empty()
    {
        out.push(loc.to_string());
    }
    if out.is_empty() {
        Err("Premiumize returned no direct links".to_string())
    } else {
        Ok(out)
    }
}

async fn unrestrict_torbox_magnet(
    client: &reqwest::Client,
    token: &str,
    magnet: &str,
) -> Result<Vec<String>, String> {
    let create = client
        .post("https://api.torbox.app/v1/api/torrents/createtorrent")
        .bearer_auth(token)
        .form(&[("magnet", magnet), ("allow_zip", "false")])
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let cval: Value = create.json().await.map_err(|e| e.to_string())?;
    let tid = cval["data"]["torrent_id"]
        .as_u64()
        .ok_or_else(|| "TorBox did not return torrent_id".to_string())?;
    let info = client
        .get(format!(
            "https://api.torbox.app/v1/api/torrents/mylist?id={tid}&bypass_cache=true"
        ))
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let ival: Value = info.json().await.map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    if let Some(files) = ival["data"]["files"].as_array() {
        for f in files.iter().take(16) {
            if let Some(fid) = f["id"].as_u64() {
                let dl_url = format!(
                    "https://api.torbox.app/v1/api/torrents/requestdl?token={token}&torrent_id={tid}&file_id={fid}"
                );
                if let Ok(dr) = client.get(&dl_url).send().await
                    && let Ok(dv) = dr.json::<Value>().await
                    && let Some(link) = dv["data"].as_str()
                {
                    out.push(link.to_string());
                }
            }
        }
    }
    if out.is_empty() {
        Err("TorBox torrent is not cached yet".to_string())
    } else {
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persists_debrid_config_and_masks_tokens() -> Result<(), Box<dyn std::error::Error>> {
        let tmp = std::env::temp_dir().join(format!("atrium_debrid_{}", std::process::id()));
        let path = tmp.join("debrid.json");
        let mut cfg = DebridConfig::default();
        cfg.set(DebridProvider::RealDebrid, "secret_token_9876".into(), true);
        save_config(&path, &cfg)?;
        let loaded = load_config(&path);
        assert!(loaded.has_active_provider());
        let states = loaded.to_public_states();
        let rd = states
            .iter()
            .find(|s| s.provider == "real_debrid")
            .ok_or("missing real_debrid")?;
        assert!(rd.configured);
        assert!(rd.enabled);
        assert_eq!(rd.masked_token, "••••9876");
        assert!(!rd.masked_token.contains("secret"));
        let _ = fs::remove_dir_all(&tmp);
        Ok(())
    }
}
