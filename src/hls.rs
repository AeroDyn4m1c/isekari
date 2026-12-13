//! HLS playlists: choosing a quality from a master playlist, and rewriting a
//! media playlist so every segment (and key) goes through the local proxy.

use crate::http::join;

/// Pick a variant URI from a master playlist. `quality` is best, worst or a
/// height like 720 (falls back to the best when that height doesn't exist).
pub fn pick_variant(master: &str, quality: &str) -> Option<String> {
    let mut variants: Vec<(u64, u64, String)> = Vec::new(); // bandwidth, height, uri
    let mut lines = master.lines().map(str::trim);
    while let Some(l) = lines.next() {
        if let Some(attrs) = l.strip_prefix("#EXT-X-STREAM-INF:") {
            let bw = attr(attrs, "BANDWIDTH").and_then(|v| v.parse().ok()).unwrap_or(0);
            let h = attr(attrs, "RESOLUTION").and_then(|r| r.split('x').nth(1)?.parse().ok()).unwrap_or(0);
            if let Some(uri) = lines.by_ref().find(|l| !l.is_empty() && !l.starts_with('#')) {
                variants.push((bw, h, uri.to_string()));
            }
        }
    }
    let best = variants.iter().max_by_key(|v| v.0)?;
    let pick = match quality {
        "worst" => variants.iter().min_by_key(|v| v.0)?,
        q => match q.parse::<u64>() {
            Ok(h) => variants.iter().find(|v| v.1 == h).unwrap_or(best),
            Err(_) => best,
        },
    };
    Some(pick.2.clone())
}

fn attr<'a>(attrs: &'a str, name: &str) -> Option<&'a str> {
    // attributes are comma separated, but quoted values may contain commas
    let mut rest = attrs;
    while !rest.is_empty() {
        let (k, after) = rest.split_once('=')?;
        let (v, next) = if let Some(q) = after.strip_prefix('"') {
            let end = q.find('"')?;
            (&q[..end], q[end + 1..].trim_start_matches(','))
        } else {
            match after.split_once(',') {
                Some((v, n)) => (v, n),
                None => (after, ""),
            }
        };
        if k.trim() == name {
            return Some(v);
        }
        rest = next;
    }
    None
}

/// Rewrite a media playlist: each segment and URI="..." becomes
/// `{proxy}{n}.ts`, numbered from 1. Returns the new playlist and the
/// original absolute URLs in the same order.
pub fn rewrite(media: &str, playlist_url: &str, proxy: &str) -> (String, Vec<String>) {
    let mut urls = Vec::new();
    let mut out = String::new();
    for l in media.lines().map(|l| l.trim_end_matches('\r')) {
        if l.trim().is_empty() {
            continue;
        }
        if l.starts_with('#') {
            if let Some(i) = l.find("URI=\"") {
                let start = i + 5;
                if let Some(len) = l[start..].find('"') {
                    urls.push(join(playlist_url, &l[start..start + len]));
                    out.push_str(&format!("{}{}{}.ts{}\n", &l[..start], proxy, urls.len(), &l[start + len..]));
                    continue;
                }
            }
            out.push_str(l);
            out.push('\n');
        } else {
            urls.push(join(playlist_url, l.trim()));
            out.push_str(&format!("{proxy}{}.ts\n", urls.len()));
        }
    }
    (out, urls)
}

/// The absolute URLs of a media playlist's segments.
pub fn segments(media: &str, playlist_url: &str) -> Vec<String> {
    media.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(|l| join(playlist_url, l)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const MASTER: &str = "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=800000,RESOLUTION=640x360,CODECS=\"avc1,mp4a\"\n360/index.m3u8\n#EXT-X-STREAM-INF:BANDWIDTH=2800000,RESOLUTION=1280x720\n720/index.m3u8\n#EXT-X-STREAM-INF:BANDWIDTH=5000000,RESOLUTION=1920x1080\n1080/index.m3u8\n";

    #[test]
    fn variants() {
        assert_eq!(pick_variant(MASTER, "best").unwrap(), "1080/index.m3u8");
        assert_eq!(pick_variant(MASTER, "worst").unwrap(), "360/index.m3u8");
        assert_eq!(pick_variant(MASTER, "720").unwrap(), "720/index.m3u8");
        assert_eq!(pick_variant(MASTER, "480").unwrap(), "1080/index.m3u8");
        assert_eq!(pick_variant("#EXTM3U\n#EXTINF:4,\na.ts\n", "best"), None);
    }

    #[test]
    fn segment_list() {
        assert_eq!(segments("#EXTM3U\n#EXTINF:4,\na.ts\n\n#EXTINF:4,\n/b.ts\n", "https://h/x/i.m3u8"), ["https://h/x/a.ts", "https://h/b.ts"]);
    }

    #[test]
    fn rewrites() {
        let media = "#EXTM3U\r\n#EXT-X-KEY:METHOD=AES-128,URI=\"key.bin\"\r\n#EXTINF:4.0,\r\nseg1.ts\r\n\r\n#EXTINF:4.0,\r\n/abs/seg2.ts\r\n#EXT-X-ENDLIST\r\n";
        let (out, urls) = rewrite(media, "https://cdn/a/b/index.m3u8?t=1", "http://127.0.0.1:8642/7/");
        assert_eq!(urls, ["https://cdn/a/b/key.bin", "https://cdn/a/b/seg1.ts", "https://cdn/abs/seg2.ts"]);
        assert_eq!(
            out,
            "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"http://127.0.0.1:8642/7/1.ts\"\n#EXTINF:4.0,\nhttp://127.0.0.1:8642/7/2.ts\n#EXTINF:4.0,\nhttp://127.0.0.1:8642/7/3.ts\n#EXT-X-ENDLIST\n"
        );
    }
}
