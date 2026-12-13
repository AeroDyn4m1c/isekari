//! News about followed anime: new episodes since following, sequel seasons,
//! and movies, specials and OVAs (announced, airing or out). One AniList
//! request per 50 followed anime. Ported from isekari's check_news.

use crate::http::Client;
use crate::source::anilist;
use crate::state::{self, say};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

/// One line of the news file.
#[derive(Clone, Debug)]
pub struct Item {
    /// ep (new episodes of a followed anime), new (a related anime to watch),
    /// soon (announced, nothing to watch yet)
    pub kind: String,
    pub id: i64,
    pub mal_id: i64,
    pub episodes: i64,
    pub title: String,
    pub start_ep: i64,
    pub label: String,
}

impl Item {
    pub fn parse(l: &str) -> Option<Item> {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() < 7 {
            return None;
        }
        Some(Item {
            kind: f[0].into(),
            id: f[1].parse().ok()?,
            mal_id: f[2].parse().unwrap_or(0),
            episodes: f[3].parse().unwrap_or(0),
            title: f[4].into(),
            start_ep: f[5].parse().unwrap_or(1),
            label: f[6].into(),
        })
    }
    pub fn line(&self) -> String {
        format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}",
            self.kind,
            self.id,
            self.mal_id,
            self.episodes,
            state::clean(&self.title),
            self.start_ep,
            state::clean(&self.label)
        )
    }
    /// The same news with more episodes out counts as new again.
    pub fn key(&self) -> String {
        format!("{}:{}:{}", self.kind, self.id, self.episodes)
    }
}

pub fn items() -> Vec<Item> {
    state::lines("news").iter().filter_map(|l| Item::parse(l)).collect()
}

/// How many news items haven't been shown in the News menu yet.
pub fn unseen() -> usize {
    let seen: HashSet<String> = state::lines("news_seen").into_iter().collect();
    items().iter().filter(|i| !seen.contains(&i.key())).count()
}

pub fn mark_seen() {
    let mut seen: Vec<String> = state::lines("news_seen");
    let have: HashSet<String> = seen.iter().cloned().collect();
    seen.extend(items().iter().map(Item::key).filter(|k| !have.contains(k)));
    state::write("news_seen", &seen);
}

fn title(m: &Value) -> String {
    m["title"]["english"].as_str().or(m["title"]["userPreferred"].as_str()).or(m["title"]["romaji"].as_str()).unwrap_or("?").to_string()
}

fn avail(m: &Value) -> i64 {
    match m["nextAiringEpisode"]["episode"].as_i64() {
        Some(n) => n - 1,
        None => m["episodes"].as_i64().unwrap_or(0),
    }
}

fn when(m: &Value) -> String {
    const MON: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let d = &m["startDate"];
    match (d["year"].as_i64(), d["month"].as_i64(), d["day"].as_i64()) {
        (None, _, _) => "date TBA".into(),
        (Some(y), None, _) => y.to_string(),
        (Some(y), Some(mo), None) => format!("{} {y}", MON[(mo as usize).clamp(1, 12) - 1]),
        (Some(y), Some(mo), Some(day)) => format!("{} {day}, {y}", MON[(mo as usize).clamp(1, 12) - 1]),
    }
}

fn kind(m: &Value) -> &'static str {
    match m["format"].as_str().unwrap_or("") {
        "TV" | "TV_SHORT" => "season",
        "ONA" => "ONA",
        "OVA" => "OVA",
        "MOVIE" => "movie",
        "SPECIAL" => "special",
        _ => "anime",
    }
}

/// Check every followed anime and rewrite the news file.
pub fn check(c: &mut Client) -> Result<(), String> {
    let follow: Vec<Vec<String>> = state::lines("following").iter().map(|l| l.split('\t').map(str::to_string).collect()).collect();
    if follow.is_empty() {
        state::write("news", &[]);
        return Ok(());
    }
    crate::ui::info(&format!("Checking news for {} followed anime...", follow.len()));
    let ids: Vec<i64> = follow.iter().filter_map(|f| f[0].parse().ok()).collect();
    let fol: HashSet<i64> = ids.iter().copied().collect();
    // first check after following: remember what was already out
    let fresh: HashSet<i64> = follow.iter().filter(|f| f.get(2).map(String::as_str) != Some("1")).filter_map(|f| f[0].parse().ok()).collect();
    let base: HashMap<i64, i64> = follow.iter().filter_map(|f| Some((f[0].parse().ok()?, f.get(3)?.parse().ok()?))).collect();
    let watched: HashMap<i64, i64> = state::history().iter().map(|e| (e.id, e.ep)).collect();
    let mut known: HashSet<i64> = state::lines("news_known").iter().filter_map(|l| l.parse().ok()).collect();
    let mut new_known = Vec::new();
    let mut new_base: HashMap<i64, i64> = HashMap::new();
    let mut news: Vec<Item> = Vec::new();

    let mut page = 1;
    loop {
        let v = anilist(
            c,
            "query($ids:[Int],$p:Int){Page(page:$p,perPage:50){pageInfo{hasNextPage} media(id_in:$ids,type:ANIME){id idMal status episodes nextAiringEpisode{episode} title{english romaji userPreferred} relations{edges{relationType node{id idMal type format status episodes nextAiringEpisode{episode} startDate{year month day} title{english romaji userPreferred}}}}}}}",
            json!({ "ids": ids, "p": page }),
        )
        .map_err(|e| e.to_string())?;
        for m in v["data"]["Page"]["media"].as_array().into_iter().flatten() {
            let id = m["id"].as_i64().unwrap_or(0);
            let mt = title(m);
            let isnew = fresh.contains(&id);
            let w = watched.get(&id).copied().unwrap_or(0);
            let av = avail(m);
            if isnew {
                new_base.insert(id, av);
            } else {
                // episodes out since following (or since the last one watched, if later)
                let seen = w.max(base.get(&id).copied().unwrap_or(0));
                if m["idMal"].as_i64().is_some() && av > seen {
                    let eps = if av == seen + 1 { format!("episode {av}") } else { format!("episodes {}-{av}", seen + 1) };
                    news.push(Item {
                        kind: "ep".into(),
                        id,
                        mal_id: m["idMal"].as_i64().unwrap_or(0),
                        episodes: av,
                        title: mt.clone(),
                        start_ep: if w > 0 { w + 1 } else { seen + 1 },
                        label: format!("{mt}: new {eps} out ({})", m["status"].as_str().unwrap_or("").to_ascii_lowercase()),
                    });
                }
            }
            for e in m["relations"]["edges"].as_array().into_iter().flatten() {
                let n = &e["node"];
                let rt = e["relationType"].as_str().unwrap_or("");
                let fmt = n["format"].as_str().unwrap_or("");
                let status = n["status"].as_str().unwrap_or("");
                if n["type"].as_str() != Some("ANIME") || status == "CANCELLED" {
                    continue;
                }
                if !(rt == "SEQUEL" || (rt == "SIDE_STORY" && ["MOVIE", "SPECIAL", "OVA", "ONA", "TV_SHORT"].contains(&fmt))) {
                    continue;
                }
                let nid = n["id"].as_i64().unwrap_or(0);
                if watched.contains_key(&nid) || known.contains(&nid) || fol.contains(&nid) {
                    continue;
                }
                let nt = title(n);
                let item = |k: &str, label: String| Item {
                    kind: k.into(),
                    id: nid,
                    mal_id: n["idMal"].as_i64().unwrap_or(0),
                    episodes: if k == "soon" { 0 } else { avail(n) },
                    title: nt.clone(),
                    start_ep: 1,
                    label,
                };
                if isnew && rt != "SEQUEL" && status == "FINISHED" {
                    // extras that were already out when following don't count as news
                    known.insert(nid);
                    new_known.push(nid.to_string());
                } else if status == "NOT_YET_RELEASED" {
                    news.push(item("soon", format!("{mt}: new {} announced ({}) - {nt}", kind(n), when(n))));
                } else if n["idMal"].as_i64().is_none() {
                } else if status == "RELEASING" {
                    news.push(item("new", format!("{mt}: new {} airing, {} eps out - {nt}", kind(n), avail(n))));
                } else {
                    news.push(item("new", format!("{mt}: new {} out - {nt}", kind(n))));
                }
            }
        }
        if v["data"]["Page"]["pageInfo"]["hasNextPage"].as_bool() != Some(true) {
            break;
        }
        page += 1;
    }

    let mut ids_seen = HashSet::new();
    news.retain(|i| ids_seen.insert(i.id));
    state::write("news", &news.iter().map(Item::line).collect::<Vec<_>>());
    if !new_known.is_empty() {
        let mut k = state::lines("news_known");
        k.extend(new_known);
        state::write("news_known", &k);
    }
    // every followed anime is checked now; remember the episode counts of new ones
    let follow_out: Vec<String> = follow
        .iter()
        .map(|f| {
            let id: i64 = f[0].parse().unwrap_or(0);
            let b = new_base.get(&id).copied().unwrap_or_else(|| f.get(3).and_then(|b| b.parse().ok()).unwrap_or(0));
            format!("{}\t{}\t1\t{b}", f[0], f.get(1).map(String::as_str).unwrap_or(""))
        })
        .collect();
    state::write("following", &follow_out);
    state::write("news_day", &[state::today()]);
    Ok(())
}

/// Check once a day, the first time the start menu opens.
pub fn auto(c: &mut Client) {
    if state::count("following") == 0 || state::read("news_day") == state::today() {
        return;
    }
    if check(c).is_err() {
        say("Could not check news (AniList down?). Try n later.");
        state::write("news_day", &[state::today()]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_roundtrip() {
        let l = "ep\t21\t21\t1180\tONE PIECE\t1101\tONE PIECE: new episodes 1101-1180 out (releasing)";
        let i = Item::parse(l).unwrap();
        assert_eq!(i.line(), l);
        assert_eq!(i.key(), "ep:21:1180");
    }

    #[test]
    fn dates() {
        assert_eq!(when(&json!({"startDate": {"year": 2027, "month": null, "day": null}})), "2027");
        assert_eq!(when(&json!({"startDate": {"year": 2027, "month": 4, "day": null}})), "Apr 2027");
        assert_eq!(when(&json!({"startDate": {"year": 2027, "month": 4, "day": 9}})), "Apr 9, 2027");
        assert_eq!(when(&json!({"startDate": {"year": null}})), "date TBA");
    }
}
