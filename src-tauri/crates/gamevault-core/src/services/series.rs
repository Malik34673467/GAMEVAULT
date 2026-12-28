//! Game series ("Spielreihen"): finds games that belong together by their titles – numbers
//! ("Far Cry 3"), subtitles ("Assassin's Creed: Brotherhood") and shared beginnings – and
//! lets the user correct the result.

use std::collections::{BTreeMap, HashMap, HashSet};

use rusqlite::params;
use serde::Serialize;

use crate::db::Database;
use crate::error::{CoreError, CoreResult};
use crate::models::{CompletionStatus, GameQuery, GameSummary};
use crate::services::library;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SeriesGame {
    #[serde(flatten)]
    pub summary: GameSummary,
    pub year: Option<i64>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Series {
    pub name: String,
    /// In playing order.
    pub games: Vec<SeriesGame>,
    pub completed: usize,
    pub playtime_seconds: i64,
}

// ----- Titles ---------------------------------------------------------------------------

/// Endings that only name an edition of the same game.
const EDITIONS: &[&str] = &[
    "game of the year edition",
    "game of the year",
    "directors cut",
    "definitive edition",
    "special edition",
    "legendary edition",
    "enhanced edition",
    "complete edition",
    "ultimate edition",
    "deluxe edition",
    "gold edition",
    "anniversary edition",
    "remastered",
    "remaster",
    "redux",
    "legacy",
    "enhanced",
    "goty",
    "edition",
];
/// Names in front that say who made it, not which series it is.
const OWNERS: &[&str] = &["tom clancys", "sid meiers", "marvels", "american mcgees"];
const SMALL_WORDS: &[&str] = &[
    "the", "a", "an", "of", "and", "is", "in", "to", "for", "on", "at", "no", "my", "with", "der",
    "die", "das", "und", "von",
];
/// Words many unrelated games start with.
const COMMON_WORDS: &[&str] = &[
    "super",
    "world",
    "dead",
    "dark",
    "star",
    "final",
    "total",
    "project",
    "city",
    "space",
    "little",
    "euro",
    "lego",
    "hello",
    "last",
    "lost",
    "black",
    "blood",
    "american",
    "simulator",
];
const NOT_GAMES: &[&str] = &[
    "soundtrack",
    "playtest",
    "test server",
    "public test",
    "benchmark",
    "dedicated server",
    " demo",
];

#[derive(Debug, Clone)]
struct Title {
    id: i64,
    words: Vec<String>,
    tokens: Vec<String>,
    /// Original word each token came from.
    origin: Vec<usize>,
    /// Number of tokens before a subtitle.
    head: usize,
    number: Option<i64>,
    /// Whoever made or published it (lower case).
    makers: Vec<String>,
}

fn roman(s: &str) -> Option<i64> {
    const R: &[&str] = &[
        "i", "ii", "iii", "iv", "v", "vi", "vii", "viii", "ix", "x", "xi", "xii", "xiii", "xiv",
        "xv", "xvi",
    ];
    R.iter().position(|r| *r == s).map(|i| i as i64 + 1)
}

fn parse(id: i64, title: &str, makers: &[Option<String>]) -> Title {
    let words: Vec<String> = title
        .replace(['™', '®', '©'], "")
        .split_whitespace()
        .map(str::to_string)
        .collect();
    let (mut tokens, mut origin): (Vec<String>, Vec<usize>) = (Vec::new(), Vec::new());
    let mut head = None;
    for (i, w) in words.iter().enumerate() {
        if matches!(w.as_str(), "-" | "–" | "—" | ":") {
            head.get_or_insert(tokens.len());
            continue;
        }
        let plain: String = w
            .to_lowercase()
            .chars()
            .filter(|c| !matches!(c, '\'' | '’' | '`' | '´'))
            .collect();
        for part in plain
            .split(|c: char| !c.is_alphanumeric())
            .filter(|p| !p.is_empty())
        {
            tokens.push(part.to_string());
            origin.push(i);
        }
        if w.ends_with(':') {
            head.get_or_insert(tokens.len());
        }
    }
    for o in OWNERS {
        let n = o.split(' ').count();
        if tokens.len() > n && tokens[..n].join(" ") == *o {
            tokens.drain(..n);
            origin.drain(..n);
            head = head.map(|h: usize| h.saturating_sub(n)).filter(|h| *h > 0);
        }
    }
    loop {
        let all = tokens.join(" ");
        let Some(e) = EDITIONS.iter().find(|e| all.ends_with(&format!(" {e}"))) else {
            break;
        };
        let keep = tokens.len() - e.split(' ').count();
        tokens.truncate(keep);
        origin.truncate(keep);
    }
    let head = head
        .unwrap_or(tokens.len())
        .clamp(1.min(tokens.len()), tokens.len());
    Title {
        id,
        words,
        head,
        number: None,
        tokens,
        origin,
        makers: makers
            .iter()
            .flatten()
            .flat_map(|m| m.split([',', ';']))
            .map(|m| m.trim().to_lowercase())
            .filter(|m| m.len() > 1)
            .collect(),
    }
}

impl Title {
    /// Possible names of the series: the part before the subtitle, with and without its number.
    fn bases(&mut self) -> Vec<Vec<String>> {
        let head = &self.tokens[..self.head];
        let mut out = vec![head.to_vec()];
        let numbered = head.iter().enumerate().skip(1).rev().find_map(|(i, t)| {
            let digits = t
                .parse::<i64>()
                .ok()
                .filter(|n| (1..=99).contains(n) || (1900..=2100).contains(n));
            // "I" and "V" alone could be words – only as the last word or after "part".
            let letters = roman(t).filter(|_| {
                t.len() > 1 || i + 1 == head.len() || matches!(head[i - 1].as_str(), "part")
            });
            digits.or(letters).map(|n| (i, n))
        });
        if let Some((i, n)) = numbered {
            self.number = Some(n);
            let mut base = head[..i].to_vec();
            while base.len() > 1
                && matches!(
                    base.last().map(String::as_str),
                    Some("part" | "episode" | "chapter" | "vol" | "volume")
                )
            {
                base.pop();
            }
            out.push(base);
        }
        out
    }

    fn same_maker(&self, other: &Title) -> bool {
        self.makers.iter().any(|m| other.makers.contains(m))
    }

    /// The first `n` tokens, written like in the title.
    fn pretty(&self, n: usize) -> String {
        let (Some(first), Some(last)) = (self.origin.first(), self.origin.get(n.max(1) - 1)) else {
            return self.words.join(" ");
        };
        self.words[*first..=*last]
            .join(" ")
            .trim_end_matches([':', '-', ',', '–', ' '])
            .to_string()
    }
}

fn strong(tokens: &[String]) -> usize {
    tokens
        .iter()
        .filter(|t| !SMALL_WORDS.contains(&t.as_str()))
        .count()
}

fn related(a: &Title, b: &Title) -> bool {
    let (short, long) = if a.tokens.len() <= b.tokens.len() {
        (a, b)
    } else {
        (b, a)
    };
    let n = short.tokens.len();
    if n < long.tokens.len() {
        // "God of War" → "God of War Ragnarök", "Tomb Raider" → "Rise of the Tomb Raider"
        if long.tokens[..n] == short.tokens[..] && (strong(&short.tokens) >= 2 || a.same_maker(b)) {
            return true;
        }
        if long.head > n
            && long.tokens[long.head - n..long.head] == short.tokens[..]
            && n >= 2
            && strong(&short.tokens) >= 1
        {
            return true;
        }
    }
    // "Need for Speed Heat" / "Need for Speed Unbound"
    let common = a
        .tokens
        .iter()
        .zip(&b.tokens)
        .take_while(|(x, y)| x == y)
        .count();
    let start = &a.tokens[..common];
    match strong(start) {
        0 => false,
        1 => {
            a.same_maker(b)
                && start.iter().any(|t| {
                    t.len() >= 4
                        && !SMALL_WORDS.contains(&t.as_str())
                        && !COMMON_WORDS.contains(&t.as_str())
                } || common >= 3)
        }
        _ => common >= 3 || a.same_maker(b),
    }
}

// ----- Groups ------------------------------------------------------------------------------

fn find(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

/// Groups of titles that belong together: (name, ids). Only with at least two different parts.
fn group(mut titles: Vec<Title>) -> Vec<(String, Vec<i64>)> {
    let bases: Vec<Vec<Vec<String>>> = titles.iter_mut().map(Title::bases).collect();
    let mut parent: Vec<usize> = (0..titles.len()).collect();
    let mut by_base: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, list) in bases.iter().enumerate() {
        for b in list {
            if b.len() == 1 && (b[0].len() < 3 || SMALL_WORDS.contains(&b[0].as_str())) {
                continue;
            }
            by_base.entry(b.join(" ")).or_default().push(i);
        }
    }
    for list in by_base.values() {
        for w in list.windows(2) {
            let (a, b) = (find(&mut parent, w[0]), find(&mut parent, w[1]));
            parent[a] = b;
        }
    }
    // A name known from "… II" or "…: Subtitle" also covers "Assassin's Creed Odyssey".
    for (i, list) in bases.iter().enumerate() {
        for b in list
            .iter()
            .filter(|b| b.len() < titles[i].tokens.len() && strong(b) >= 2)
        {
            for (j, t) in titles.iter().enumerate() {
                if t.tokens.starts_with(b) {
                    let (x, y) = (find(&mut parent, i), find(&mut parent, j));
                    parent[x] = y;
                }
            }
        }
    }
    // Only titles that share a word can belong together.
    let mut by_word: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, t) in titles.iter().enumerate() {
        for w in t
            .tokens
            .iter()
            .filter(|w| !SMALL_WORDS.contains(&w.as_str()))
            .collect::<HashSet<_>>()
        {
            by_word.entry(w).or_default().push(i);
        }
    }
    let mut seen: HashSet<(usize, usize)> = HashSet::new();
    for list in by_word.values().filter(|l| l.len() <= 60) {
        for (k, &i) in list.iter().enumerate() {
            for &j in &list[k + 1..] {
                if seen.insert((i.min(j), i.max(j))) && related(&titles[i], &titles[j]) {
                    let (a, b) = (find(&mut parent, i), find(&mut parent, j));
                    parent[a] = b;
                }
            }
        }
    }
    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in 0..titles.len() {
        let root = find(&mut parent, i);
        groups.entry(root).or_default().push(i);
    }
    let mut out = Vec::new();
    for members in groups.into_values() {
        let parts: HashSet<String> = members
            .iter()
            .map(|&i| titles[i].tokens.join(" "))
            .collect();
        if parts.len() < 2 {
            continue;
        }
        out.push((
            name_of(&titles, &bases, &members),
            members.iter().map(|&i| titles[i].id).collect(),
        ));
    }
    out
}

fn name_of(titles: &[Title], bases: &[Vec<Vec<String>>], members: &[usize]) -> String {
    let first = &titles[members[0]];
    let mut common = first.tokens.len();
    for &m in &members[1..] {
        common = common.min(
            first
                .tokens
                .iter()
                .zip(&titles[m].tokens)
                .take_while(|(a, b)| a == b)
                .count(),
        );
    }
    while common > 0
        && (SMALL_WORDS.contains(&first.tokens[common - 1].as_str())
            || first.tokens[common - 1] == "part")
    {
        common -= 1;
    }
    // Prefer a title that is not written in capitals only.
    let nice = |n: usize, ok: &dyn Fn(&Title) -> bool| {
        members
            .iter()
            .map(|&m| &titles[m])
            .filter(|t| ok(t))
            .map(|t| t.pretty(n))
            .min_by_key(|s| (*s == s.to_uppercase(), s.len()))
    };
    if common > 0 {
        return nice(common, &|_| true).unwrap_or_default();
    }
    // No common beginning ("Rise of the Tomb Raider"): the name most of them carry.
    let mut votes: BTreeMap<String, usize> = BTreeMap::new();
    for &m in members {
        for b in &bases[m] {
            let b = b.join(" ");
            let n = members
                .iter()
                .filter(|&&x| {
                    format!(" {} ", titles[x].tokens.join(" ")).contains(&format!(" {b} "))
                })
                .count();
            votes.insert(b, n);
        }
    }
    let best = votes
        .into_iter()
        .max_by_key(|(b, n)| (*n, std::cmp::Reverse(b.len())))
        .map(|(b, _)| b)
        .unwrap_or_default();
    let n = best.split(' ').count();
    nice(n, &|t| t.tokens.join(" ").starts_with(&best)).unwrap_or(best)
}

// ----- Library ---------------------------------------------------------------------------------

fn year_of(date: Option<&str>) -> Option<i64> {
    let s = date?;
    let b = s.as_bytes();
    (0..b.len().saturating_sub(3)).find_map(|i| {
        let y = s.get(i..i + 4)?.parse::<i64>().ok()?;
        (1970..=2100).contains(&y).then_some(y)
    })
}

/// All series in the library, the ones with the most parts first.
pub fn list(db: &Database) -> CoreResult<Vec<Series>> {
    let games = library::query_games(db, &GameQuery::default())?;
    type Extra = (Option<String>, Option<String>, Option<String>);
    type Own = (Option<String>, Option<i64>);
    let (extra, own): (HashMap<i64, Extra>, HashMap<i64, Own>) = {
        let conn = db.conn()?;
        let mut stmt = conn.prepare("SELECT id, developer, publisher, release_date FROM games")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?, r.get(3)?))))?;
        let extra = rows.collect::<Result<_, _>>()?;
        let mut stmt = conn.prepare("SELECT game_id, name, position FROM game_series")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?;
        (extra, rows.collect::<Result<_, _>>()?)
    };
    let mut titles = Vec::new();
    for g in &games {
        let low = g.title.to_lowercase();
        if g.platform_id == "roblox"
            || own.contains_key(&g.id)
            || NOT_GAMES.iter().any(|n| low.contains(n))
        {
            continue;
        }
        let e = extra.get(&g.id);
        titles.push(parse(
            g.id,
            &g.title,
            &[e.and_then(|e| e.0.clone()), e.and_then(|e| e.1.clone())],
        ));
    }
    let numbers: HashMap<i64, i64> = titles
        .iter()
        .cloned()
        .filter_map(|mut t| {
            t.bases();
            Some((t.id, t.number?))
        })
        .collect();
    let mut groups = group(titles);
    // The user's own choices win.
    let mut chosen: Vec<(&i64, &String)> = own
        .iter()
        .filter_map(|(id, (name, _))| Some((id, name.as_ref()?)))
        .collect();
    chosen.sort();
    for (id, name) in chosen {
        match groups
            .iter_mut()
            .find(|g| g.0.to_lowercase() == name.to_lowercase())
        {
            Some(g) => g.1.push(*id),
            None => groups.push((name.clone(), vec![*id])),
        }
    }
    let by_id: HashMap<i64, &GameSummary> = games.iter().map(|g| (g.id, g)).collect();
    let mut out: Vec<Series> = groups
        .into_iter()
        .map(|(name, ids)| {
            let mut list: Vec<SeriesGame> = ids
                .iter()
                .filter_map(|id| {
                    Some(SeriesGame {
                        summary: (*by_id.get(id)?).clone(),
                        year: year_of(extra.get(id).and_then(|e| e.2.as_deref())),
                    })
                })
                .collect();
            let dated = list.iter().all(|g| g.year.is_some());
            list.sort_by_key(|g| {
                let id = g.summary.id;
                (
                    own.get(&id).and_then(|o| o.1).unwrap_or(i64::MAX),
                    if dated { g.year.unwrap_or(0) } else { 0 },
                    numbers.get(&id).copied().unwrap_or(1),
                    g.summary.title.to_lowercase(),
                )
            });
            Series {
                name,
                completed: list
                    .iter()
                    .filter(|g| g.summary.completion_status == CompletionStatus::Completed)
                    .count(),
                playtime_seconds: list.iter().map(|g| g.summary.playtime_seconds).sum(),
                games: list,
            }
        })
        .filter(|s| !s.games.is_empty())
        .collect();
    out.sort_by(|a, b| {
        b.games
            .len()
            .cmp(&a.games.len())
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(out)
}

/// `Some(name)`: the game belongs to this series. `None`: it belongs to none.
pub fn set(db: &Database, game_id: i64, name: Option<&str>) -> CoreResult<()> {
    library::ensure_exists(&*db.conn()?, game_id)?;
    let name = match name.map(str::trim) {
        Some("") | None => None,
        Some(n) if n.chars().count() > 80 => {
            return Err(CoreError::validation("name", "too_long"));
        }
        Some(n) => Some(n.to_string()),
    };
    db.conn()?.execute(
        "INSERT INTO game_series(game_id, name) VALUES (?1, ?2)
         ON CONFLICT(game_id) DO UPDATE SET name = excluded.name",
        params![game_id, name],
    )?;
    Ok(())
}

/// Back to what GAMEVAULT recognises by itself.
pub fn reset(db: &Database, game_id: i64) -> CoreResult<()> {
    db.conn()?
        .execute("DELETE FROM game_series WHERE game_id = ?1", [game_id])?;
    Ok(())
}

/// Renames a series (stored for each of its games).
pub fn rename(db: &Database, game_ids: &[i64], name: &str) -> CoreResult<()> {
    if name.trim().is_empty() {
        return Err(CoreError::validation("name", "empty"));
    }
    for id in game_ids {
        set(db, *id, Some(name))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn groups(list: &[(&str, &str)]) -> Vec<(String, Vec<String>)> {
        let titles = list
            .iter()
            .enumerate()
            .map(|(i, (t, dev))| parse(i as i64, t, &[Some(dev.to_string())]))
            .collect();
        let mut out: Vec<(String, Vec<String>)> = group(titles)
            .into_iter()
            .map(|(n, ids)| {
                let mut m: Vec<String> = ids
                    .into_iter()
                    .map(|i| list[i as usize].0.to_string())
                    .collect();
                m.sort();
                (n, m)
            })
            .collect();
        out.sort();
        out
    }

    fn has(g: &[(String, Vec<String>)], name: &str, n: usize) {
        let s = g.iter().find(|x| x.0 == name);
        assert_eq!(s.map(|s| s.1.len()), Some(n), "{name}: {g:#?}");
    }

    #[test]
    fn finds_series_by_title() {
        let g = groups(&[
            ("Far Cry 3", "Ubisoft Montreal"),
            ("Far Cry® 5", "Ubisoft Montreal"),
            ("Assassin's Creed II", "Ubisoft"),
            ("Assassin’s Creed: Brotherhood", "Ubisoft"),
            ("Assassin's Creed Odyssey", "Ubisoft Quebec"),
            ("The Witcher 2: Assassins of Kings Enhanced Edition", "CDPR"),
            ("The Witcher 3: Wild Hunt", "CDPR"),
            ("Tomb Raider", "Crystal Dynamics"),
            ("Rise of the Tomb Raider", "Crystal Dynamics"),
            ("Shadow of the Tomb Raider: Definitive Edition", "Eidos"),
            (
                "Batman: Arkham City - Game of the Year Edition",
                "Rocksteady",
            ),
            ("Batman™: Arkham Knight", "Rocksteady"),
            ("Left 4 Dead", "Valve"),
            ("Left 4 Dead 2", "Valve"),
            ("Portal", "Valve"),
            ("Portal 2", "Valve"),
            ("The Last of Us™ Part I", "Naughty Dog"),
            ("The Last of Us™ Part II Remastered", "Naughty Dog"),
            ("DOOM", "id Software"),
            ("DOOM Eternal", "id Software"),
            ("Ori and the Blind Forest", "Moon Studios"),
            ("Ori and the Will of the Wisps", "Moon Studios"),
            ("Red Dead Redemption", "Rockstar"),
            ("Red Dead Redemption 2", "Rockstar"),
            ("Wolfenstein: The New Order", "MachineGames"),
            ("Wolfenstein II: The New Colossus", "MachineGames"),
            ("DARK SOULS™: REMASTERED", "FromSoftware"),
            ("Dark Souls III", "FromSoftware"),
            ("Need for Speed™ Heat", "Ghost"),
            ("Need for Speed™ Unbound", "Criterion"),
            ("Horizon Zero Dawn™ Complete Edition", "Guerrilla"),
            ("Horizon Forbidden West™ Complete Edition", "Guerrilla"),
            ("Battlefield 1", "DICE"),
            ("Battlefield V", "DICE"),
            ("Battlefield 2042", "DICE"),
            ("Marvel's Spider-Man Remastered", "Insomniac"),
            ("Marvel's Spider-Man: Miles Morales", "Insomniac"),
        ]);
        has(&g, "Far Cry", 2);
        has(&g, "Assassin's Creed", 3);
        has(&g, "The Witcher", 2);
        has(&g, "Tomb Raider", 3);
        has(&g, "Batman: Arkham", 2);
        has(&g, "Left 4 Dead", 2);
        has(&g, "Portal", 2);
        has(&g, "The Last of Us", 2);
        has(&g, "DOOM", 2);
        has(&g, "Ori", 2);
        has(&g, "Red Dead Redemption", 2);
        has(&g, "Wolfenstein", 2);
        has(&g, "Dark Souls", 2);
        has(&g, "Need for Speed", 2);
        has(&g, "Horizon", 2);
        has(&g, "Battlefield", 3);
        has(&g, "Spider-Man", 2);
        assert_eq!(g.len(), 17, "{g:#?}");
    }

    #[test]
    fn unrelated_games_stay_apart() {
        let g = groups(&[
            ("Journey", "thatgamecompany"),
            ("Journey to the Savage Planet", "Typhoon Studios"),
            ("Dead Cells", "Motion Twin"),
            ("Dead Space", "Motive"),
            ("The Forest", "Endnight"),
            ("The Long Dark", "Hinterland"),
            ("The Last Guardian", "Japan Studio"),
            ("The Last Stand", "Con Artist"),
            ("Tom Clancy's Rainbow Six Siege", "Ubisoft Montreal"),
            ("Tom Clancy's Ghost Recon Wildlands", "Ubisoft Paris"),
            ("Cyberpunk 2077", "CD PROJEKT RED"),
            ("Grand Theft Auto V Legacy", "Rockstar North"),
            ("Grand Theft Auto V Enhanced", "Rockstar North"),
            ("7 Days to Die", "The Fun Pimps"),
            ("Control Ultimate Edition", "Remedy"),
            ("Control", "Remedy"),
        ]);
        assert!(g.is_empty(), "{g:#?}");
    }

    #[test]
    fn library_order_progress_and_own_choices() {
        let db = Database::open_in_memory().unwrap();
        {
            let c = db.conn().unwrap();
            c.execute_batch(
                "INSERT INTO games(id, title, sort_title, platform_id, release_date) VALUES
                   (1, 'Portal 2', 'portal 2', 'steam', '18. Apr. 2011'),
                   (2, 'Portal', 'portal', 'steam', '2007-10-10'),
                   (3, 'Bridge Constructor Portal', 'bridge', 'steam', '2017'),
                   (4, 'Aperture Hand Lab', 'aperture', 'steam', '2019'),
                   (5, 'Portal Roleplay', 'portal rp', 'roblox', NULL);
                 INSERT INTO game_personal(game_id, completion_status) VALUES (2, 'completed');",
            )
            .unwrap();
        }
        let s = list(&db).unwrap();
        assert_eq!(s.len(), 1, "{s:#?}");
        let ids: Vec<i64> = s[0].games.iter().map(|g| g.summary.id).collect();
        assert_eq!(ids, [2, 1], "by release year");
        assert_eq!((s[0].completed, s[0].games[1].year), (1, Some(2011)));

        set(&db, 4, Some("portal")).unwrap();
        assert_eq!(
            list(&db).unwrap()[0].games.len(),
            3,
            "joins the found series"
        );
        rename(&db, &[1, 2, 4], "Aperture Science").unwrap();
        let s = list(&db).unwrap();
        assert_eq!((s.len(), s[0].name.as_str()), (1, "Aperture Science"));
        set(&db, 1, None).unwrap();
        assert_eq!(list(&db).unwrap()[0].games.len(), 2);
        for id in [1, 2, 4] {
            reset(&db, id).unwrap();
        }
        assert_eq!(list(&db).unwrap()[0].name, "Portal");
        assert!(rename(&db, &[1], "  ").is_err());
    }
}
