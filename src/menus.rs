//! The start menu (`maku` on its own) and its lists: watchlist, following,
//! news and history. Same keys as isekari: a number picks, d2 deletes entry
//! 2, typing a name searches or adds, Enter goes back.

use crate::news;
use crate::source::{anilist, Anime};
use crate::state::{self, say, screen, Entry};
use crate::{search_and_pick, select_episode, ui, App};
use serde_json::json;

fn line(key: &str, label: &str) {
    eprintln!("\x1b[1;36m{key:>3}\x1b[0m {label}");
}

fn title(t: &str) {
    eprintln!("\x1b[1;35m{t}\x1b[0m");
}

/// "d2" or "d 2" -> Some(2)
fn delete_number(s: &str) -> Option<usize> {
    let rest = s.strip_prefix(['d', 'D'])?.trim();
    rest.parse().ok().filter(|_| rest.chars().all(|c| c.is_ascii_digit()))
}

/// `maku` with no arguments. True when an anime and episode were picked.
pub fn start(app: &mut App) -> bool {
    news::auto(&mut app.client);
    loop {
        let recent: Vec<Entry> = state::history().into_iter().filter(|e| !e.finished()).take(5).collect();
        screen();
        title(&format!("maku {}", crate::VERSION));
        for (i, e) in recent.iter().enumerate() {
            let total = if e.count > 0 { e.count.to_string() } else { "?".into() };
            line(&(i + 1).to_string(), &format!("{} - next: ep {}/{total} ({})", e.title, e.ep + 1, e.mode));
        }
        line("w", &format!("Watchlist ({})", state::count("watchlist")));
        line("f", &format!("Following ({})", state::count("following")));
        let (nn, nu) = (news::items().len(), news::unseen());
        if nu > 0 {
            eprintln!("\x1b[1;36m{:>3}\x1b[0m \x1b[1;32mNews ({nn}, {nu} new!)\x1b[0m", "n");
        } else if nn > 0 {
            line("n", &format!("News ({nn})"));
        } else {
            line("n", "News");
        }
        line("h", "All history");
        if !crate::sync::enabled() {
            line("s", "Set up sync with your other devices");
        }
        let a = ui::prompt("Number, letter, or an anime name to search (Enter quits): ");
        let a = a.trim();
        match a {
            "" => return false,
            "w" | "W" => {
                if watchlist(app) {
                    return true;
                }
            }
            "f" | "F" => following(app),
            "n" | "N" => {
                if news_menu(app) {
                    return true;
                }
            }
            "s" | "S" if !crate::sync::enabled() => crate::sync::setup(&mut app.client),
            "h" | "H" => {
                if history(app) {
                    return true;
                }
            }
            _ => {
                if let Ok(n) = a.parse::<usize>() {
                    if (1..=recent.len()).contains(&n) {
                        resume(app, &recent[n - 1]);
                        return true;
                    }
                }
                if search_and_pick(app, a) && select_episode(app) {
                    return true;
                }
            }
        }
    }
}

/// Load a history entry and move to the next episode, refreshing the episode
/// count for airing shows (kept as saved when AniList can't be reached).
pub fn resume(app: &mut App, e: &Entry) {
    let mut count = e.count;
    if let Ok(v) = anilist(&mut app.client, "query($id:Int){Media(id:$id){episodes nextAiringEpisode{episode}}}", json!({ "id": e.id })) {
        let m = &v["data"]["Media"];
        let n = m["episodes"].as_i64().unwrap_or_else(|| m["nextAiringEpisode"]["episode"].as_i64().unwrap_or(1) - 1);
        if n > 0 {
            count = n;
        }
    }
    app.anime = Some(Anime { id: e.id, mal_id: e.mal_id, episodes: count, title: e.title.clone(), label: e.title.clone() });
    app.mode = e.mode.clone();
    app.ep = if count <= 0 || e.ep < count { e.ep + 1 } else { e.ep };
}

/// `maku -c`: pick from the whole history.
pub fn continue_picker(app: &mut App) -> bool {
    let h = state::history();
    if h.is_empty() {
        ui::info("No watch history yet.");
        return false;
    }
    let labels: Vec<String> = h.iter().map(Entry::label).collect();
    match ui::menu("Continue watching: ", &labels) {
        Some(i) => {
            resume(app, &h[i]);
            true
        }
        None => false,
    }
}

/// The whole history (h). True when an anime was picked to continue.
pub fn history(app: &mut App) -> bool {
    loop {
        let h = state::history();
        screen();
        if h.is_empty() {
            title("History: empty.");
        } else {
            title(&format!("History ({}):", h.len()));
            for (i, e) in h.iter().enumerate() {
                line(&(i + 1).to_string(), &e.label());
            }
        }
        let a = ui::prompt("Number to continue, d+number to delete (d2), Enter goes back: ");
        let a = a.trim();
        if a.is_empty() {
            return false;
        }
        if let Some(n) = delete_number(a) {
            if let Some(e) = h.get(n.wrapping_sub(1)) {
                state::forget(e.id);
                say(&format!("Deleted {} from your history.", e.title));
            }
        } else if let Some(e) = a.parse::<usize>().ok().and_then(|n| h.get(n.wrapping_sub(1))) {
            resume(app, e);
            return true;
        }
    }
}

// ---------- watchlist ----------

pub fn watchlist_add(name: &str) {
    let name = state::clean(name.trim());
    if name.is_empty() {
        return;
    }
    if state::lines("watchlist").iter().any(|l| l.eq_ignore_ascii_case(&name)) {
        say(&format!("\"{name}\" is already in your watchlist."));
    } else {
        state::append("watchlist", &name);
        say(&format!("Added \"{name}\" to your watchlist."));
    }
}

/// True when an anime was picked to watch.
pub fn watchlist(app: &mut App) -> bool {
    loop {
        let list = state::lines("watchlist");
        screen();
        if list.is_empty() {
            title("Watchlist: empty.");
            ui::info("  Type an anime name to add it.");
        } else {
            title(&format!("Watchlist ({}):", list.len()));
            for (i, n) in list.iter().enumerate() {
                line(&(i + 1).to_string(), n);
            }
        }
        let a = ui::prompt("Number to watch, d+number to remove (d2), a name to add (Enter goes back): ");
        let a = a.trim();
        if a.is_empty() {
            return false;
        }
        if let Some(n) = delete_number(a) {
            if let Some(name) = list.get(n.wrapping_sub(1)) {
                let rest: Vec<String> = list.iter().filter(|l| *l != name).cloned().collect();
                state::write("watchlist", &rest);
                say(&format!("Removed \"{name}\"."));
            }
            continue;
        }
        if let Ok(n) = a.parse::<usize>() {
            if let Some(name) = list.get(n.wrapping_sub(1)) {
                if search_and_pick(app, name) && select_episode(app) {
                    app.from_watchlist = Some(name.clone());
                    return true;
                }
                continue;
            }
        }
        watchlist_add(a);
    }
}

/// Once an anime from the watchlist starts playing, it leaves the watchlist.
pub fn watchlist_started(app: &mut App) {
    if let Some(name) = app.from_watchlist.take() {
        let rest: Vec<String> = state::lines("watchlist").into_iter().filter(|l| *l != name).collect();
        state::write("watchlist", &rest);
        ui::info(&format!("Removed \"{name}\" from your watchlist (it's in Continue watching now)."));
    }
}

// ---------- following ----------

fn following_ids() -> Vec<i64> {
    state::lines("following").iter().filter_map(|l| l.split('\t').next()?.parse().ok()).collect()
}

pub fn follow_add(id: i64, name: &str) {
    if following_ids().contains(&id) {
        return;
    }
    state::append("following", &format!("{id}\t{}\t0\t0", state::clean(name)));
    say(&format!("Following {name}. New seasons, movies and episodes show up under News."));
}

/// Search a name, pick the season and follow it (the anime playing now stays).
pub fn follow_search(app: &mut App, name: &str) {
    let keep = app.anime.clone();
    if search_and_pick(app, name) {
        if let Some(a) = app.anime.clone() {
            follow_add(a.id, &a.title);
        }
    }
    app.anime = keep;
}

/// After the last episode out starts, offer once to follow the anime.
pub fn offer_follow(app: &mut App) {
    let Some(a) = app.anime.clone() else { return };
    if a.episodes <= 0 || app.ep < a.episodes || following_ids().contains(&a.id) || !app.asked_follow.insert(a.id) {
        return;
    }
    let r = ui::prompt(&format!("That's the last episode out. Follow {} for news (new seasons, movies, episodes)? [y/N] ", a.title));
    if r.trim().to_ascii_lowercase().starts_with('y') {
        follow_add(a.id, &a.title);
    }
}

pub fn following(app: &mut App) {
    loop {
        let list = state::lines("following");
        screen();
        if list.is_empty() {
            title("Following: nothing yet.");
            ui::info("  maku asks after the last episode, or add one from your history with a.");
        } else {
            title(&format!("Following ({}):", list.len()));
            for (i, l) in list.iter().enumerate() {
                line(&(i + 1).to_string(), l.split('\t').nth(1).unwrap_or("?"));
            }
        }
        let a = ui::prompt("Type a name to search and follow, a to add from history, d+number to stop following (d2), Enter goes back: ");
        let a = a.trim();
        if a.is_empty() {
            return;
        }
        if let Some(n) = delete_number(a) {
            if let Some(l) = list.get(n.wrapping_sub(1)) {
                let rest: Vec<String> = list.iter().filter(|x| *x != l).cloned().collect();
                state::write("following", &rest);
                say(&format!("Stopped following {}.", l.split('\t').nth(1).unwrap_or("?")));
            }
        } else if a.eq_ignore_ascii_case("a") {
            let ids = following_ids();
            let cands: Vec<Entry> = state::history().into_iter().filter(|e| !ids.contains(&e.id)).collect();
            if cands.is_empty() {
                say(if state::history().is_empty() { "No watch history yet." } else { "Everything in your history is followed already." });
                continue;
            }
            let labels: Vec<String> = cands.iter().map(|e| format!("{} - watched ep {}/{}", e.title, e.ep, if e.count > 0 { e.count.to_string() } else { "?".into() })).collect();
            if let Some(i) = ui::menu("Follow which anime? ", &labels) {
                follow_add(cands[i].id, &cands[i].title);
            }
        } else {
            follow_search(app, a);
        }
    }
}

// ---------- news ----------

/// True when something was picked to watch.
pub fn news_menu(app: &mut App) -> bool {
    if state::count("following") == 0 {
        say("You're not following any anime yet (see f).");
        return false;
    }
    if let Err(e) = news::check(&mut app.client) {
        say(&e);
        return false;
    }
    loop {
        let items = news::items();
        if items.is_empty() {
            say("Nothing new.");
            return false;
        }
        let seen: std::collections::HashSet<String> = state::lines("news_seen").into_iter().collect();
        screen();
        title("News");
        for (i, it) in items.iter().enumerate() {
            let mark = if seen.contains(&it.key()) { "" } else { "  \x1b[1;32mnew\x1b[0m" };
            line(&(i + 1).to_string(), &format!("{}{mark}", it.label));
        }
        news::mark_seen();
        let a = ui::prompt("Number to open (Enter goes back): ");
        let a = a.trim();
        if a.is_empty() {
            return false;
        }
        let Some(it) = a.parse::<usize>().ok().and_then(|n| items.get(n.wrapping_sub(1))).cloned() else { continue };
        let opts: Vec<(&str, String)> = match it.kind.as_str() {
            "ep" => vec![("watch", format!("watch from episode {}", it.start_ep)), ("unfollow", format!("stop following {}", it.title))],
            "new" => vec![("watch", format!("watch {}", it.title)), ("list", "add to watchlist".into()), ("dismiss", "dismiss (don't show again)".into())],
            _ => vec![("list", "add to watchlist".into()), ("dismiss", "dismiss (don't show again)".into())],
        };
        let mut labels: Vec<String> = opts.iter().map(|o| o.1.clone()).collect();
        labels.push("back".into());
        let Some(i) = ui::menu(&format!("{}: ", it.title), &labels) else { continue };
        let drop_item = || {
            let rest: Vec<String> = news::items().iter().filter(|x| x.line() != it.line()).map(news::Item::line).collect();
            state::write("news", &rest);
        };
        match opts.get(i).map(|o| o.0) {
            Some("watch") => {
                app.anime = Some(Anime { id: it.id, mal_id: it.mal_id, episodes: it.episodes, title: it.title.clone(), label: it.title.clone() });
                drop_item();
                if it.kind == "ep" {
                    app.ep = it.start_ep;
                    return true;
                }
                if select_episode(app) {
                    return true;
                }
            }
            Some("list") => {
                watchlist_add(&it.title);
                drop_item();
            }
            Some("dismiss") => {
                state::append("news_known", &it.id.to_string());
                drop_item();
            }
            Some("unfollow") => {
                let rest: Vec<String> = state::lines("following").into_iter().filter(|l| l.split('\t').next() != Some(&it.id.to_string())).collect();
                state::write("following", &rest);
                drop_item();
                say(&format!("Stopped following {}.", it.title));
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delete_numbers() {
        assert_eq!(delete_number("d2"), Some(2));
        assert_eq!(delete_number("D 12"), Some(12));
        assert_eq!(delete_number("dandadan"), None);
        assert_eq!(delete_number("d"), None);
    }
}
