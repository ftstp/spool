//! Releases: a single, an EP, an LP... an ordered list of songs with a title, a date and a
//! cover. Kept in the setting "releases" (so in choices.json, restored with the rest), each
//! track named by its song's folder and key, not its id: a rebuilt base gives songs new ids,
//! never new folders. Nothing on disk is touched: a release lives in the app only.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use store::rusqlite::{self, Connection};
use ts_rs::TS;

/// What is kept for a track.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TrackRef {
    pub dir: String,
    pub vkey: String,
}

/// What is kept for a release.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Stored {
    pub id: String,
    pub title: String,
    /// single / ep / lp / compil
    pub kind: String,
    #[serde(default)]
    pub artist: String,
    /// "2026-11-25"
    #[serde(default)]
    pub date: Option<String>,
    /// The song whose artwork is the release's (its position in the tracklist does not matter).
    #[serde(default)]
    pub cover_song: Option<TrackRef>,
    /// A picture chosen for it (a file the app shows: in the projects, a library, Spool's
    /// pictures folder); wins over the song's artwork.
    #[serde(default)]
    pub cover: Option<String>,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub tracks: Vec<TrackRef>,
    /// The folder it was made from, when it was ("- LP - Paper Tides").
    #[serde(default)]
    pub folder: Option<String>,
    #[serde(default)]
    pub created: f64,
    /// Its mood board: files shown where they are (a sample, a MIDI file, a picture, a
    /// render), by their path (relative to the projects, or absolute in a library). Nothing
    /// is copied or moved.
    #[serde(default)]
    pub board: Vec<String>,
    /// The release's barcode (UPC / EAN), often given by the distributor: may stay empty.
    #[serde(default)]
    pub upc: String,
    /// The day the package was sent to the distributor ("2026-12-08"); None: not yet.
    #[serde(default)]
    pub delivered: Option<String>,
    /// What the distributor asks per track (ISRC, SACEM...), by the track's song.
    #[serde(default)]
    pub pack: Vec<TrackPack>,
}

/// What is kept of a track's package: the song's folder and key, and what the distributor asks.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct TrackPack {
    pub dir: String,
    pub vkey: String,
    /// "FRAB12600001" (kept without dashes).
    #[serde(default)]
    pub isrc: String,
    /// The work is declared to the SACEM.
    #[serde(default)]
    pub sacem: bool,
    /// The track has vocals (most are instrumental): an instrumental version is then asked.
    #[serde(default)]
    pub vocals: bool,
}

/// A track's package as the screens show it.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, TS)]
#[ts(export)]
pub struct PackItem {
    #[ts(type = "number")]
    pub song: i64,
    pub isrc: String,
    pub sacem: bool,
    pub vocals: bool,
}

/// A release as the screens show it: its tracks as song ids (None: the song is gone).
#[derive(Debug, Clone, Serialize, Deserialize, Default, TS)]
#[ts(export)]
pub struct Release {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub artist: String,
    pub date: Option<String>,
    #[ts(type = "number | null")]
    pub cover_song: Option<i64>,
    #[serde(default)]
    pub cover: Option<String>,
    pub notes: String,
    #[ts(type = "Array<number | null>")]
    pub songs: Vec<Option<i64>>,
    pub folder: Option<String>,
    pub created: f64,
    #[serde(default)]
    pub board: Vec<String>,
    #[serde(default)]
    #[ts(optional = nullable)]
    pub upc: Option<String>,
    #[serde(default)]
    #[ts(optional = nullable)]
    pub delivered: Option<String>,
    /// Only the tracks whose song is present (a gone track's package is kept aside).
    #[serde(default)]
    #[ts(optional = nullable)]
    pub pack: Option<Vec<PackItem>>,
}

/// A folder that looks like a release ("- LP - Paper Tides"), not made one yet.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct ReleaseHint {
    pub folder: String,
    pub title: String,
    pub kind: String,
    pub artist: String,
    #[ts(type = "Array<number>")]
    pub songs: Vec<i64>,
}

static KIND: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    regex::Regex::new(r"(?i)(^|[^a-z])(ep|lp|album|mixtape|compil\w*|single)([^a-z]|$)").unwrap()
});

pub fn kind_of(word: &str) -> &'static str {
    match word.to_lowercase().as_str() {
        "ep" => "ep",
        "single" => "single",
        "lp" | "album" => "lp",
        _ => "compil",
    }
}

/// "- LP - Paper Tides" -> "Paper Tides"; "LP - LUNA PIKE - HALCYON" keeps the rest.
pub fn title_of(folder_name: &str) -> String {
    let t = KIND.replace(folder_name, " ");
    let t: String = t.trim_matches(|c: char| c == '-' || c == '_' || c.is_whitespace()).to_string();
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    let t = t.trim_start_matches(['-', ' ']).to_string();
    if t.is_empty() { folder_name.trim().to_string() } else { t }
}

pub fn load(con: &Connection) -> Vec<Stored> {
    let v: Option<String> = con.query_row("select v from settings where k='releases'", [], |r| r.get(0)).ok();
    v.and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default()
}

/// (dir, vkey) -> song id, and back, for the songs present.
fn index(con: &Connection) -> rusqlite::Result<(HashMap<(String, String), i64>, HashMap<i64, TrackRef>)> {
    let mut s = con.prepare("select id, coalesce(song_dir,''), coalesce(vkey,'') from songs where gone = 0")?;
    let rows: Vec<(i64, String, String)> = s.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.flatten().collect();
    let mut by_key = HashMap::new();
    let mut by_id = HashMap::new();
    for (id, d, k) in rows {
        by_key.insert((d.clone(), k.clone()), id);
        by_id.insert(id, TrackRef { dir: d, vkey: k });
    }
    Ok((by_key, by_id))
}

/// A release's tracks as song ids, in order: (index in the stored list, the song). A track
/// whose song is no longer known by its project's name (renamed: "ideaz courcoury" became
/// "ideaz") is the one song left in its folder, if there is one; a track that is then a song
/// already in the release is the same track twice, left out. None: the song is gone.
fn resolve(tracks: &[TrackRef], by_key: &HashMap<(String, String), i64>, by_dir: &HashMap<String, Vec<i64>>) -> Vec<(usize, Option<i64>)> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for (i, t) in tracks.iter().enumerate() {
        let id = by_key
            .get(&(t.dir.clone(), t.vkey.clone()))
            .copied()
            .or_else(|| by_dir.get(&t.dir).filter(|v| v.len() == 1).map(|v| v[0]));
        if let Some(id) = id
            && !seen.insert(id)
        {
            continue;
        }
        out.push((i, id));
    }
    out
}

fn dirs(by_key: &HashMap<(String, String), i64>) -> HashMap<String, Vec<i64>> {
    let mut m: HashMap<String, Vec<i64>> = HashMap::new();
    for ((d, _), id) in by_key {
        m.entry(d.clone()).or_default().push(*id);
    }
    m
}

pub fn list(con: &Connection) -> rusqlite::Result<Vec<Release>> {
    let (by_key, _) = index(con)?;
    let by_dir = dirs(&by_key);
    let id_of = |t: &TrackRef| by_key.get(&(t.dir.clone(), t.vkey.clone())).copied();
    let mut v: Vec<Release> = load(con)
        .into_iter()
        .map(|r| Release {
            songs: resolve(&r.tracks, &by_key, &by_dir).into_iter().map(|x| x.1).collect(),
            cover_song: r.cover_song.as_ref().and_then(id_of),
            cover: r.cover,
            id: r.id,
            title: r.title,
            kind: r.kind,
            artist: r.artist,
            date: r.date,
            notes: r.notes,
            folder: r.folder,
            created: r.created,
            board: r.board,
            upc: Some(r.upc).filter(|u| !u.is_empty()),
            delivered: r.delivered,
            pack: Some(
                r.pack
                    .iter()
                    .filter_map(|p| {
                        id_of(&TrackRef { dir: p.dir.clone(), vkey: p.vkey.clone() })
                            .map(|song| PackItem { song, isrc: p.isrc.clone(), sacem: p.sacem, vocals: p.vocals })
                    })
                    .collect(),
            ),
        })
        .collect();
    // the next to come out first, then the undated by newest
    v.sort_by(|a, b| match (&a.date, &b.date) {
        (Some(x), Some(y)) => x.cmp(y),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => b.created.total_cmp(&a.created),
    });
    Ok(v)
}

/// The stored form of a release edited on screen (its song ids turned back into folders; a
/// track whose song is gone keeps its old reference).
pub fn to_stored(con: &Connection, r: &Release, old: Option<&Stored>) -> rusqlite::Result<Stored> {
    let (by_key, by_id) = index(con)?;
    // the screen's gone tracks are the stored ones still gone, in the same order
    let mut gone = old
        .map(|o| resolve(&o.tracks, &by_key, &dirs(&by_key)).into_iter().filter(|x| x.1.is_none()).filter_map(|x| o.tracks.get(x.0).cloned()).collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter();
    let tracks = r
        .songs
        .iter()
        .filter_map(|s| match s {
            Some(id) => by_id.get(id).cloned(),
            None => gone.next(),
        })
        .collect();
    // the package: the screen's (None: an older screen that does not know it, the stored one
    // stays), and the stored entries of songs no longer present, kept for when they come back
    let pack = match &r.pack {
        None => old.map(|o| o.pack.clone()).unwrap_or_default(),
        Some(items) => {
            let mut v: Vec<TrackPack> = items
                .iter()
                .filter_map(|p| {
                    by_id.get(&p.song).map(|t| TrackPack {
                        dir: t.dir.clone(),
                        vkey: t.vkey.clone(),
                        isrc: norm_isrc(&p.isrc),
                        sacem: p.sacem,
                        vocals: p.vocals,
                    })
                })
                .filter(|p| p != &TrackPack { dir: p.dir.clone(), vkey: p.vkey.clone(), ..Default::default() })
                .collect();
            for o in old.map(|o| o.pack.as_slice()).unwrap_or_default() {
                if !by_key.contains_key(&(o.dir.clone(), o.vkey.clone())) && !v.iter().any(|x| x.dir == o.dir && x.vkey == o.vkey) {
                    v.push(o.clone());
                }
            }
            v
        }
    };
    Ok(Stored {
        id: r.id.clone(),
        title: r.title.trim().to_string(),
        kind: r.kind.clone(),
        artist: r.artist.trim().to_string(),
        date: r.date.clone().filter(|d| !d.is_empty()),
        cover_song: r.cover_song.and_then(|id| by_id.get(&id).cloned()),
        cover: r.cover.clone().filter(|c| !c.is_empty()),
        notes: r.notes.clone(),
        tracks,
        folder: r.folder.clone(),
        created: if r.created > 0.0 { r.created } else { old.map(|o| o.created).unwrap_or(0.0) },
        board: r.board.clone(),
        upc: match &r.upc {
            None => old.map(|o| o.upc.clone()).unwrap_or_default(),
            Some(u) => u.chars().filter(|c| c.is_ascii_digit()).collect(),
        },
        delivered: r.delivered.clone().filter(|d| !d.is_empty()),
        pack,
    })
}

/// "fr-ab1-26-00001" -> "FRAB12600001": letters and digits only, in capitals.
pub fn norm_isrc(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_uppercase()).collect()
}

/// An ISRC as it is usually written: "FR-AB1-26-00001" (left as typed when it is not 12 long).
pub fn show_isrc(s: &str) -> String {
    let n = norm_isrc(s);
    if n.len() != 12 {
        return s.to_string();
    }
    format!("{}-{}-{}-{}", &n[..2], &n[2..5], &n[5..7], &n[7..])
}

/// Folders whose name says EP / LP / album / mixtape and that hold 2 songs or more, not made a
/// release yet. Their songs are those in the folder or under it.
pub fn hints(con: &Connection) -> rusqlite::Result<Vec<ReleaseHint>> {
    let made: Vec<String> = load(con).into_iter().filter_map(|r| r.folder).collect();
    let mut s = con.prepare(
        "select id, coalesce(song_dir,''), coalesce(artist,''), coalesce(updated, created, 0) from songs where gone = 0 and archived = 0",
    )?;
    let rows: Vec<(i64, String, String, f64)> =
        s.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.flatten().collect();
    let mut groups: HashMap<String, Vec<(i64, String)>> = HashMap::new();
    for (id, dir, artist, _) in &rows {
        let parts: Vec<&str> = dir.split('/').collect();
        // the deepest folder of its path that names a release
        if let Some(i) = (0..parts.len()).rev().find(|i| KIND.is_match(parts[*i])) {
            groups.entry(parts[..=i].join("/")).or_default().push((*id, artist.clone()));
        }
    }
    let mut out: Vec<ReleaseHint> = groups
        .into_iter()
        .filter(|(f, s)| s.len() >= 2 && !made.contains(f))
        .map(|(folder, songs)| {
            let name = folder.rsplit('/').next().unwrap_or(&folder).to_string();
            let word = KIND.captures(&name).and_then(|c| c.get(2)).map(|m| m.as_str()).unwrap_or("lp");
            let mut by: HashMap<&str, usize> = HashMap::new();
            for (_, a) in songs.iter().filter(|(_, a)| !a.is_empty()) {
                *by.entry(a.as_str()).or_default() += 1;
            }
            let artist = by.into_iter().max_by_key(|(_, n)| *n).map(|(a, _)| a.to_string()).unwrap_or_default();
            ReleaseHint { title: title_of(&name), kind: kind_of(word).into(), artist, songs: songs.iter().map(|s| s.0).collect(), folder }
        })
        .collect();
    out.sort_by(|a, b| b.songs.len().cmp(&a.songs.len()).then(a.folder.cmp(&b.folder)));
    Ok(out)
}

/// What "Ranger sur le disque" would do: the folder, the song folders that would move into
/// it, those left (shared with other songs), how many are there already.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct ArrangePlan {
    pub target: String,
    /// The folder is there already (else it is made).
    pub exists: bool,
    pub moves: Vec<String>,
    pub skipped: Vec<crate::fsops::Skipped>,
    #[ts(type = "number")]
    pub already: i64,
}

/// The whole list, to keep before a change (undo puts it back).
pub fn snapshot(con: &Connection) -> Value {
    let v: Option<String> = con.query_row("select v from settings where k='releases'", [], |r| r.get(0)).ok();
    serde_json::json!({"kind": "setting", "k": "releases", "v": v, "at": crate::actions::now()})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn titles() {
        assert_eq!(title_of("- LP - Paper Tides"), "Paper Tides");
        assert_eq!(title_of("LP - LUNA PIKE & TOVEN - HALCYON"), "LUNA PIKE & TOVEN - HALCYON");
        assert_eq!(title_of("Ember EP"), "Ember");
        assert_eq!(kind_of("Album"), "lp");
        assert!(KIND.is_match("- LP - Ember"));
        assert!(!KIND.is_match("Help me"));
        assert!(!KIND.is_match("Lipstick"));
    }

    #[test]
    fn isrcs_are_kept_plain_and_shown_with_dashes() {
        assert_eq!(norm_isrc("fr-ab1-26-00007"), "FRAB12600007");
        assert_eq!(show_isrc("FRAB12600007"), "FR-AB1-26-00007");
        assert_eq!(show_isrc("abc"), "abc");
    }

    #[test]
    fn a_package_follows_its_songs_and_an_older_screen_keeps_it() {
        let con = Connection::open_in_memory().unwrap();
        con.execute_batch(
            "create table songs (id integer primary key, song_dir text, vkey text, gone integer default 0);
             insert into songs(id, song_dir, vkey) values (1, 'A', 'a'), (2, 'B', 'b');",
        )
        .unwrap();
        let gone = TrackPack { dir: "C".into(), vkey: "c".into(), isrc: "FRAB12600003".into(), sacem: true, vocals: false };
        let old = Stored { id: "r1".into(), title: "T".into(), pack: vec![gone.clone()], ..Default::default() };
        let screen = Release {
            id: "r1".into(),
            title: "T".into(),
            songs: vec![Some(1), Some(2)],
            upc: Some("0 123-456".into()),
            pack: Some(vec![
                PackItem { song: 1, isrc: "fr-ab1-26-00001".into(), sacem: true, vocals: false },
                PackItem { song: 2, ..Default::default() },
            ]),
            ..Default::default()
        };
        let s = to_stored(&con, &screen, Some(&old)).unwrap();
        assert_eq!(s.upc, "0123456");
        // an empty entry is not kept; the gone song's stays
        assert_eq!(s.pack.len(), 2);
        assert_eq!(s.pack[0].isrc, "FRAB12600001");
        assert_eq!(s.pack[1], gone);
        // a screen that sends no package keeps the stored one
        let older = Release { pack: None, upc: None, ..screen.clone() };
        let s2 = to_stored(&con, &older, Some(&s)).unwrap();
        assert_eq!(s2.pack, s.pack);
        assert_eq!(s2.upc, "0123456");
    }

    #[test]
    fn a_renamed_project_is_its_folders_song_and_never_twice() {
        let t = |d: &str, k: &str| TrackRef { dir: d.into(), vkey: k.into() };
        let by_key: HashMap<(String, String), i64> =
            [(("LP/Abeille".into(), "ideaz".into()), 1), (("LP/Fourmis".into(), "fourmis".into()), 2)].into_iter().collect();
        let by_dir = dirs(&by_key);
        // "ideaz courcoury" was renamed "ideaz": already in the release, left out
        let r = resolve(&[t("LP/Abeille", "ideaz"), t("LP/Fourmis", "fourmis"), t("LP/Abeille", "ideaz courcoury"), t("LP/Gone", "x")], &by_key, &by_dir);
        assert_eq!(r, vec![(0, Some(1)), (1, Some(2)), (3, None)]);
        // alone, it is that song
        assert_eq!(resolve(&[t("LP/Abeille", "ideaz courcoury")], &by_key, &by_dir), vec![(0, Some(1))]);
    }
}
