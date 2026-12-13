//! Watch order: the whole franchise of an anime by release date. Walks
//! AniList's relations (sequels, prequels, parent stories, side stories,
//! spin-offs) from the picked anime. Spin-offs are listed but their own
//! relations are not followed; recaps, crossovers, remakes and music videos
//! are left out. AniList fills in relations for two levels per request.

use crate::http::Client;
use crate::source::anilist;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

const FIELDS: &str = "id idMal type format status episodes nextAiringEpisode{episode} startDate{year month day} title{english romaji userPreferred}";

struct Walk {
    all: HashMap<i64, (Value, bool)>, // media without relations, only reached through spin-offs
    done: HashSet<i64>,
    front: HashMap<i64, bool>,
}

fn followed(e: &Value) -> bool {
    e["node"]["type"].as_str() == Some("ANIME")
        && e["node"]["format"].as_str() != Some("MUSIC")
        && matches!(e["relationType"].as_str(), Some("PREQUEL" | "SEQUEL" | "PARENT" | "SIDE_STORY" | "SPIN_OFF"))
}

impl Walk {
    fn visit(&mut self, m: &Value, leaf: bool, depth: u32) {
        let Some(id) = m["id"].as_i64() else { return };
        if m.get("startDate").is_some() {
            let mut data = m.clone();
            if let Some(o) = data.as_object_mut() {
                o.remove("relations");
            }
            let e = self.all.entry(id).or_insert((data, leaf));
            e.1 &= leaf;
        }
        if leaf {
            return;
        }
        // AniList leaves relations empty below the second level: fetch those next round
        if depth >= 2 || m.get("startDate").is_none() {
            if !self.done.contains(&id) {
                let e = self.front.entry(id).or_insert(leaf);
                *e &= leaf;
            }
            return;
        }
        self.done.insert(id);
        self.front.remove(&id);
        for e in m["relations"]["edges"].as_array().into_iter().flatten().filter(|e| followed(e)) {
            self.visit(&e["node"], e["relationType"].as_str() == Some("SPIN_OFF"), depth + 1);
        }
    }
}

/// Media with two levels of relations (AniList's limit), for ids $ids.
fn query() -> String {
    let rel = "relations{edges{relationType node{";
    let close = "}}}"; // node, edges, relations
    format!(
        "query($ids:[Int],$p:Int){{Page(page:$p,perPage:50){{pageInfo{{hasNextPage}} media(id_in:$ids,type:ANIME){{{FIELDS} {rel}{FIELDS} {rel}{FIELDS}{close}{close}}}}}}}"
    )
}

/// Print the watch order for the anime with AniList id `start`.
pub fn show(c: &mut Client, start: i64, start_title: &str) -> Result<(), String> {
    crate::ui::info(&format!("Building the watch order for {start_title}..."));
    let q = query();
    let mut w = Walk { all: HashMap::new(), done: HashSet::new(), front: HashMap::from([(start, false)]) };
    for _ in 0..10 {
        let ids: Vec<i64> = w.front.keys().copied().filter(|i| !w.done.contains(i)).collect();
        if ids.is_empty() || w.all.len() >= 150 {
            break;
        }
        let leaf: HashMap<i64, bool> = w.front.clone();
        w.front.clear();
        let mut page = 1;
        loop {
            let v = anilist(c, &q, json!({ "ids": ids, "p": page })).map_err(|e| e.to_string())?;
            for m in v["data"]["Page"]["media"].as_array().into_iter().flatten() {
                let id = m["id"].as_i64().unwrap_or(0);
                w.visit(m, leaf.get(&id).copied().unwrap_or(false), 0);
            }
            if v["data"]["Page"]["pageInfo"]["hasNextPage"].as_bool() != Some(true) {
                break;
            }
            page += 1;
        }
    }
    let mut list: Vec<&(Value, bool)> = w.all.values().collect();
    if list.is_empty() {
        return Err("No watch order found.".into());
    }
    let date = |m: &Value, k: &str, none: i64| m["startDate"][k].as_i64().unwrap_or(none);
    list.sort_by_key(|(m, _)| (date(m, "year", 9999), date(m, "month", 13), date(m, "day", 32)));
    println!("\n\x1b[1;35mWatch order: {start_title}\x1b[0m\n\x1b[2mBy release date.\x1b[0m");
    for (i, (m, leaf)) in list.iter().enumerate() {
        let tag = if *leaf {
            "Spin-off"
        } else {
            match m["format"].as_str().unwrap_or("") {
                "TV" => "Season",
                "TV_SHORT" => "Shorts",
                "MOVIE" => "Movie",
                "OVA" => "OVA",
                "ONA" => "ONA",
                "SPECIAL" => "Special",
                _ => "Other",
            }
        };
        let t = m["title"]["english"].as_str().or(m["title"]["userPreferred"].as_str()).or(m["title"]["romaji"].as_str()).unwrap_or("?");
        let n = match m["nextAiringEpisode"]["episode"].as_i64() {
            Some(e) => e - 1,
            None => m["episodes"].as_i64().unwrap_or(0),
        };
        let mut info = vec![m["startDate"]["year"].as_i64().map(|y| y.to_string()).unwrap_or_else(|| "TBA".into())];
        if m["status"].as_str() == Some("NOT_YET_RELEASED") {
            info.push("not out yet".into());
        } else if n > 1 {
            info.push(format!("{n} eps"));
        }
        let here = if m["id"].as_i64() == Some(start) { "  \x1b[1;35m<- searched\x1b[0m" } else { "" };
        println!("\x1b[1;36m{:>2}.\x1b[0m {tag:<9} {t}  \x1b[2m({})\x1b[0m{here}", i + 1, info.join(", "));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn query_braces_balance() {
        let q = super::query();
        assert_eq!(q.matches('{').count(), q.matches('}').count(), "{q}");
        assert!(q.ends_with("}}}}}}}}}"));
    }
}
