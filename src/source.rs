//! Where the anime comes from: AniList for searching, Megaplay for the stream.
//! Ported from isekari/kari (kari's AniCine provider: AniList search ->
//! Megaplay embed by MAL id -> AES token decrypt -> signed HLS URL).

use crate::http::Client;
use serde_json::{json, Value};
use std::io;

const ANILIST: &str = "https://graphql.anilist.co";
const MEGAPLAY: &str = "https://megaplay.buzz";
// Megaplay keys (kari: internal/provider/kit/megaplay.go)
const AES_KEY: &[u8; 32] = b"i?LMTAx0Q6,:}50U\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0";
const AES_IV: &[u8; 16] = b"W0;27ToaUpl_P%'c";
const CDN_SECRET: &[u8] = b"MpCdnT0k3n!9f2K#xQ7vL5mR8wN1pY4s";

#[derive(Clone, Debug)]
pub struct Anime {
    pub id: i64,
    pub mal_id: i64,
    /// Episodes out (for airing shows: the ones aired so far); 0 when unknown.
    pub episodes: i64,
    pub title: String,
    /// The line shown in search results.
    pub label: String,
}

pub fn anilist(c: &mut Client, query: &str, vars: Value) -> io::Result<Value> {
    let body = json!({ "query": query, "variables": vars }).to_string();
    let r = c
        .post(ANILIST, &[("Content-Type", "application/json"), ("Accept", "application/json")], body.as_bytes())
        .map_err(|e| io::Error::other(format!("Could not reach AniList ({e}).")))?;
    let v: Value = serde_json::from_slice(&r.body).unwrap_or(Value::Null);
    if let Some(msg) = v["errors"][0]["message"].as_str() {
        return Err(io::Error::other(format!("AniList error: {msg}")));
    }
    if !r.ok() {
        return Err(io::Error::other(format!("AniList error: HTTP {}", r.status)));
    }
    Ok(v)
}

fn title(m: &Value) -> String {
    m["title"]["english"]
        .as_str()
        .or(m["title"]["userPreferred"].as_str())
        .or(m["title"]["romaji"].as_str())
        .unwrap_or("?")
        .to_string()
}

/// Episodes out: all of them for finished shows, the aired ones for airing shows.
fn episodes_out(m: &Value) -> i64 {
    m["episodes"]
        .as_i64()
        .unwrap_or_else(|| m["nextAiringEpisode"]["episode"].as_i64().unwrap_or(1) - 1)
}

pub fn search(c: &mut Client, q: &str) -> io::Result<Vec<Anime>> {
    let v = anilist(
        c,
        "query($s:String){Page(page:1,perPage:30){media(search:$s,type:ANIME,sort:SEARCH_MATCH){id idMal format seasonYear episodes status nextAiringEpisode{episode} title{english romaji userPreferred}}}}",
        json!({ "s": q }),
    )?;
    let mut out = Vec::new();
    for m in v["data"]["Page"]["media"].as_array().into_iter().flatten() {
        let Some(mal_id) = m["idMal"].as_i64() else { continue };
        let n = episodes_out(m);
        let t = title(m);
        let year = m["seasonYear"].as_i64().map(|y| format!(", {y}")).unwrap_or_default();
        let eps = if n > 0 { format!("{n} eps") } else { "? eps".into() };
        out.push(Anime {
            id: m["id"].as_i64().unwrap_or(0),
            mal_id,
            episodes: n.max(0),
            label: format!("{t}  ({}{year}) [{eps}]", m["format"].as_str().unwrap_or("?")),
            title: t,
        });
    }
    Ok(out)
}

pub struct Stream {
    pub url: String,
    pub referer: String,
    pub sub_url: Option<String>,
}

/// Find the stream of episode `ep` (sub or dub) of the anime with MAL id `mal_id`.
pub fn resolve(c: &mut Client, mal_id: i64, ep: i64, mode: &str, sub_lang: &str) -> Result<Stream, String> {
    let embed = format!("{MEGAPLAY}/stream/mal/{mal_id}/{ep}/{mode}");
    let referer = format!("{MEGAPLAY}/");
    let page = c
        .get_ok(&embed, &[("Referer", &referer)])
        .map_err(|e| format!("Could not reach Megaplay ({e})."))?
        .text();
    let fid = file_id(&page).ok_or_else(|| format!("Episode {ep} ({mode}) is not available."))?;
    crate::ui::step("Getting stream...");
    let src = c
        .get_ok(&format!("{MEGAPLAY}/stream/getSources?id={fid}"), &[("Referer", &embed), ("X-Requested-With", "XMLHttpRequest")])
        .map_err(|e| format!("getSources request failed ({e})."))?;
    let src: Value = serde_json::from_slice(&src.body).map_err(|_| "No sources returned.".to_string())?;
    let enc = src["enc"].as_str().filter(|s| !s.is_empty()).ok_or("No sources returned.")?;
    let raw = decrypt_file(enc).ok_or("Failed to decrypt stream token.")?;
    let sub_url = if mode == "sub" && !sub_lang.eq_ignore_ascii_case("none") { pick_subtitle(&src, sub_lang) } else { None };
    Ok(Stream { url: sign_cdn_url(&raw), referer, sub_url })
}

/// The file id in the embed page: data-id="123", or "File 123 -" as a fallback.
fn file_id(page: &str) -> Option<String> {
    let digits = |s: &str| s.chars().take_while(|c| c.is_ascii_digit()).collect::<String>();
    if let Some(i) = page.find("data-id=\"") {
        let d = digits(&page[i + 9..]);
        if !d.is_empty() {
            return Some(d);
        }
    }
    let mut rest = page;
    while let Some(i) = rest.find("File") {
        let after = rest[i + 4..].trim_start();
        let d = digits(after);
        if !d.is_empty() && after[d.len()..].trim_start().starts_with('-') {
            return Some(d);
        }
        rest = &rest[i + 4..];
    }
    None
}

/// enc is base64url of AES-256-CBC(JSON with "file").
fn decrypt_file(enc: &str) -> Option<String> {
    use aes::cipher::{BlockModeDecrypt, KeyIvInit};
    use base64::Engine;
    let mut s: String = enc.chars().map(|c| match c { '-' => '+', '_' => '/', c => c }).collect();
    while s.len() % 4 != 0 {
        s.push('=');
    }
    let mut data = base64::engine::general_purpose::STANDARD.decode(s.trim()).ok()?;
    let dec = cbc::Decryptor::<aes::Aes256>::new(AES_KEY.into(), AES_IV.into());
    let plain = dec.decrypt_padded::<aes::cipher::block_padding::Pkcs7>(&mut data).ok()?;
    let v: Value = serde_json::from_slice(plain).ok()?;
    v["file"].as_str().filter(|s| !s.is_empty()).map(str::to_string)
}

/// HMAC-SHA256 CDN token with a 24 h lifetime (kari: kit.SignCDNURL).
fn sign_cdn_url(url: &str) -> String {
    use base64::Engine;
    use hmac::{KeyInit, Mac};
    let b64 = |b: &[u8]| base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b);
    let Some(pk) = path_key(url) else { return url.to_string() };
    let expires = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) + 86400;
    let msg = format!("{expires}|{pk}");
    let mut mac = hmac::Hmac::<sha2::Sha256>::new_from_slice(CDN_SECRET).expect("HMAC key");
    mac.update(msg.as_bytes());
    let sig = mac.finalize().into_bytes();
    let sep = if url.contains('?') { '&' } else { '?' };
    format!("{url}{sep}token={}.{}", b64(msg.as_bytes()), b64(&sig))
}

/// The "/<32 hex>/<32 hex>/" part of a CDN URL, lowercased, without the outer slashes.
fn path_key(url: &str) -> Option<String> {
    let hex32 = |s: &str| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit());
    let parts: Vec<&str> = url.split(['?', '#']).next()?.split('/').collect();
    // needs a slash after the second part, so neither may be the last path element
    for w in parts.windows(3) {
        if hex32(w[0]) && hex32(w[1]) {
            return Some(format!("{}/{}", w[0], w[1]).to_ascii_lowercase());
        }
    }
    None
}

fn pick_subtitle(src: &Value, lang: &str) -> Option<String> {
    let tracks: Vec<&Value> = src["tracks"]
        .as_array()?
        .iter()
        .filter(|t| t["kind"].as_str().unwrap_or("") != "thumbnails" && !t["file"].as_str().unwrap_or("").is_empty())
        .collect();
    let lang = lang.to_ascii_lowercase();
    let t = tracks
        .iter()
        .find(|t| t["label"].as_str().unwrap_or("").to_ascii_lowercase().starts_with(&lang))
        .or_else(|| tracks.iter().find(|t| t["default"].as_bool() == Some(true)))
        .or(tracks.first())?;
    t["file"].as_str().map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_ids() {
        assert_eq!(file_id(r#"<div data-id="12345" x>"#).as_deref(), Some("12345"));
        assert_eq!(file_id("<title>File 678 - Episode</title>").as_deref(), Some("678"));
        assert_eq!(file_id("nothing here"), None);
    }

    #[test]
    fn path_keys() {
        let a = "0123456789abcdef0123456789ABCDEF";
        let b = "fedcba9876543210fedcba9876543210";
        assert_eq!(path_key(&format!("https://c/anime/{a}/{b}/master.m3u8")), Some(format!("{}/{b}", a.to_lowercase())));
        assert_eq!(path_key(&format!("https://c/anime/{a}/{b}")), None);
    }

    #[test]
    fn decrypt_roundtrip() {
        use aes::cipher::{BlockModeEncrypt, KeyIvInit};
        use base64::Engine;
        let plain = br#"{"file":"https://x/y/master.m3u8"}"#;
        let mut buf = [0u8; 64];
        buf[..plain.len()].copy_from_slice(plain);
        let enc = cbc::Encryptor::<aes::Aes256>::new(AES_KEY.into(), AES_IV.into())
            .encrypt_padded::<aes::cipher::block_padding::Pkcs7>(&mut buf, plain.len())
            .unwrap();
        let s = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(enc);
        assert_eq!(decrypt_file(&s).as_deref(), Some("https://x/y/master.m3u8"));
    }
}
