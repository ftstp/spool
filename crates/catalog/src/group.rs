//! From the list of project files to songs: song folder, variants, versions, and the
//! names read from the folders. Pure: the caller keeps song ids and the user's edits.
use crate::names::{
    FolderName, Rules, artist_for, ascii_low, is_project_dir, is_version_dir, parse_folder_name, similarity,
    split_processed, status_hint, strip_project_suffix,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Deserialize)]
pub struct FileIn {
    pub rel: String,
    pub size: i64,
    pub mtime: f64,
}

/// Where one file goes.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Placed {
    pub rel: String,
    pub song_dir: String,
    pub vkey: String,
    /// A superseded version (old folder, or replaced by a repaired copy).
    pub in_version: bool,
    /// The newest old version standing in for a folder with no active file.
    pub promoted: bool,
}

/// What the folders and file names say about one song (the user's edits win over these).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Derived {
    pub song_dir: String,
    pub vkey: String,
    /// The variant was merged by the user into this other song (song_dir, vkey): its files
    /// go there and nothing is derived for it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub merged_into: Option<(String, String)>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub style: Option<String>,
    pub key: Option<String>,
    pub catalog: Option<String>,
    pub ft: Option<String>,
    pub folder_date: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Grouping {
    pub files: Vec<Placed>,
    pub songs: Vec<Derived>,
}

struct F {
    rel: String,
    mtime: f64,
    song_dir: String,
    stem: String,
    key: String,
    in_version_dir: bool,
    promoted: bool,
    /// The Live "... Project" folder right under the song folder the file sits in, if any.
    proj: Option<String>,
    /// The user made this file a song of its own: it never joins another file's song.
    own: bool,
}

/// Python's `Path(name).stem`.
fn stem(name: &str) -> &str {
    match name.rfind('.') {
        Some(i) if i > 0 && i < name.len() - 1 => &name[..i],
        _ => name,
    }
}

fn place(rel: &str, rules: &Rules) -> F {
    let rel_n = rel.replace('\\', "/");
    let parts: Vec<&str> = rel_n.split('/').filter(|p| !p.is_empty()).collect();
    let (folders, file) = parts.split_at(parts.len().saturating_sub(1));
    let st = stem(file.first().copied().unwrap_or(""));
    // the song folder: the deepest folder that is neither a version folder nor an Ableton
    // "... Project" folder
    let mut i = folders.len() as isize - 1;
    let mut in_version = false;
    while i >= 0 && (is_version_dir(folders[i as usize]) || is_project_dir(folders[i as usize])) {
        in_version = in_version || is_version_dir(folders[i as usize]);
        i -= 1;
    }
    let song_dir = if i >= 0 { folders[..=i as usize].join("/") } else { String::new() };
    let proj = folders.get((i + 1) as usize).filter(|f| is_project_dir(f)).map(|f| f.to_string());
    let key = match rules.variant_key(st) {
        k if k.is_empty() => ascii_low(st),
        k => k,
    };
    F {
        rel: rel.to_string(),
        mtime: 0.0,
        song_dir,
        stem: st.to_string(),
        key,
        in_version_dir: in_version,
        promoted: false,
        proj,
        own: false,
    }
}

/// `song_dir_of` against the song folders the grouping found: a file inside a Live project
/// folder that is a song of its own (see `group`) belongs to that folder.
pub fn song_dir_known(rel: &str, rules: &Rules, known: &HashSet<String>) -> String {
    let p = place(rel, rules);
    match &p.proj {
        Some(pr) => {
            let own = if p.song_dir.is_empty() { pr.clone() } else { format!("{}/{pr}", p.song_dir) };
            if known.contains(&own) { own } else { p.song_dir }
        }
        None => p.song_dir,
    }
}

/// The song an audio file belongs to. As `song_dir_known`, and also: an export kept in any
/// sub-folder of a song folder ("MIX FOR MASTER & STEMS/LAST NOVEMBER", whatever its name)
/// belongs to that song, when it looks like a whole export (its size: see `looks_like_export`)
/// and the way down holds no Live project folder, no other song and no folder of stems,
/// freezes or samples. Impulse responses, one-shots and other songs' files stay apart.
pub fn audio_song_dir(rel: &str, size: i64, rules: &Rules, known: &HashSet<String>) -> String {
    let d = song_dir_known(rel, rules, known);
    if d.is_empty() || known.contains(&d) || !looks_like_export(rel, size) {
        return d;
    }
    let mut up = d.as_str();
    while let Some((parent, name)) = up.rsplit_once('/') {
        // a folder on the way down that is a Live project, a stems / samples folder, or that
        // holds songs of its own: the file is not this song's export
        let prefix = format!("{up}/");
        if crate::is_project_dir(name) || NOT_EXPORTS_DIR.is_match(name.trim()) || known.iter().any(|k| k.starts_with(&prefix)) {
            return d;
        }
        if known.contains(parent) {
            return parent.to_string();
        }
        up = parent;
    }
    d
}

/// Long enough to be a whole track: about 45 s of 16-bit stereo for an uncompressed file,
/// about a minute for a compressed one. The base keeps sizes, not durations.
pub fn looks_like_export(rel: &str, size: i64) -> bool {
    let ext = rel.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "wav" | "aif" | "aiff" => size >= 8_000_000,
        "mp3" | "m4a" | "aac" | "ogg" | "flac" | "opus" => size >= 1_500_000,
        _ => false,
    }
}

/// Folders whose audio is no export of the song: stems and multitracks, freezes, samples,
/// impulse responses, other artists' music kept as references (".REF 2024").
static NOT_EXPORTS_DIR: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    regex::Regex::new(r"(?i)^[^a-z0-9]*(stems?|multi|multis|multitracks?|multipistes?|pistes?|tracks?|freezes?|samples?|ir|irs|impulses?|refs?|r[eé]f[eé]rences?)(\s|\d|$)").unwrap()
});

/// The song folder a file (a .als, or an audio file) sits in.
pub fn song_dir_of(rel: &str, rules: &Rules) -> String {
    place(rel, rules).song_dir
}

/// First maximum, like Python's `max`.
fn first_max<T>(items: impl IntoIterator<Item = T>, key: impl Fn(&T) -> f64) -> Option<T> {
    let mut best: Option<(T, f64)> = None;
    for it in items {
        let k = key(&it);
        if best.as_ref().is_none_or(|(_, b)| k > *b) {
            best = Some((it, k));
        }
    }
    best.map(|b| b.0)
}

/// Files of one song folder -> variant key -> files. Active files with distinct keys make
/// distinct variants; versions attach to the most similar variant. A folder with no active
/// file: its newest version becomes the active one.
fn group_files(fs: &mut [F], idx: &[usize]) -> Vec<(String, Vec<usize>)> {
    let mut active: Vec<usize> = idx.iter().copied().filter(|&i| !fs[i].in_version_dir).collect();
    let mut versions: Vec<usize> = idx.iter().copied().filter(|&i| fs[i].in_version_dir).collect();
    if active.is_empty() && !versions.is_empty() {
        let newest = first_max(versions.iter().copied(), |&i| fs[i].mtime).unwrap();
        fs[newest].promoted = true;
        active = vec![newest];
        versions.retain(|&i| i != newest);
    }
    let mut groups: Vec<(String, Vec<usize>, bool)> = Vec::new();
    for i in active {
        // a file made a song of its own: its own group, under a key of its own (its whole
        // name), that no other file joins
        if fs[i].own {
            groups.push((format!("{} #{}", fs[i].key, ascii_low(&fs[i].stem)), vec![i], true));
            continue;
        }
        // Only near-identical spellings merge ("noisia style" / "noisia style 2"):
        // "glass hour dub" must stay apart from "glass hour".
        let k = &fs[i].key;
        match groups.iter_mut().find(|(g, _, own)| !own && similarity(g, k, 0.0) >= 0.95) {
            Some((_, v, _)) => v.push(i),
            None => groups.push((k.clone(), vec![i], false)),
        }
    }
    for i in versions {
        let k = fs[i].key.clone();
        let best = first_max(0..groups.len(), |&g| if groups[g].2 { -1.0 } else { similarity(&groups[g].0, &k, 0.0) }).unwrap();
        groups[best].1.push(i);
    }
    groups.into_iter().map(|(k, v, _)| (k, v)).collect()
}

/// A folder's groups made one: the files made songs of their own stay apart; the rest join
/// the group of the newest active file, under its key.
fn one_song(fs: &[F], gs: Vec<(String, Vec<usize>)>) -> Vec<(String, Vec<usize>)> {
    let (own, rest): (Vec<_>, Vec<_>) = gs.into_iter().partition(|(_, g)| g.iter().all(|&i| fs[i].own));
    if rest.len() <= 1 {
        return own.into_iter().chain(rest).collect();
    }
    let newest = |g: &Vec<usize>| g.iter().filter(|&&i| !fs[i].in_version_dir || fs[i].promoted).map(|&i| fs[i].mtime).fold(f64::MIN, f64::max);
    let lead = (0..rest.len()).max_by(|&a, &b| newest(&rest[a].1).total_cmp(&newest(&rest[b].1))).unwrap_or(0);
    let key = rest[lead].0.clone();
    let mut all: Vec<usize> = Vec::new();
    for (_, g) in &rest {
        all.extend(g);
    }
    let mut out = own;
    out.push((key, all));
    out
}

/// Groups every project file into songs. `files` in a stable order (it decides ties);
/// `merges`: "<song_dir>|<variant key>" -> the song it was merged into, as (song_dir, vkey),
/// when that song still exists.
pub fn group(files: &[FileIn], rules: &Rules, merges: &HashMap<String, Option<(String, String)>>) -> Grouping {
    group_with(files, rules, merges, &HashSet::new())
}

/// Song folders read as ONE song whatever their files are named: every one (`all`, the
/// folders holding other songs' folders excepted), or the ones listed (`dirs`, song folders
/// as the grouping names them). For a library where a song is a folder first ("352/1 v2.als",
/// "352/1 v7.als", "352/intro idea.als": one song, 352).
#[derive(Debug, Clone, Default)]
pub struct OneSong {
    pub all: bool,
    pub dirs: HashSet<String>,
    /// Where a song's title comes from: None, as the app judges (the folder when it is the
    /// song, else the file); Some(false), always the newest project's name; Some(true), the
    /// folder's name whenever the folder holds that one song.
    pub title_from_folder: Option<bool>,
}

/// `group`, with the files the user made songs of their own (`own`: their rel paths).
pub fn group_with(files: &[FileIn], rules: &Rules, merges: &HashMap<String, Option<(String, String)>>, own: &HashSet<String>) -> Grouping {
    group_opts(files, rules, merges, own, &OneSong::default())
}

/// `group_with`, with the folders read as one song (`one`).
pub fn group_opts(files: &[FileIn], rules: &Rules, merges: &HashMap<String, Option<(String, String)>>, own: &HashSet<String>, one: &OneSong) -> Grouping {
    let mut fs: Vec<F> = files
        .iter()
        .map(|f| {
            let mut p = place(&f.rel, rules);
            p.mtime = f.mtime;
            p.own = own.contains(&f.rel);
            p
        })
        .collect();
    // A processed copy "<name> [RCN].als" (or "<name> - fixed.als") next to "<name>.als"
    // replaces it: the original becomes a version, and so do older copies of it.
    let mut chains: Vec<(String, Vec<(bool, usize)>)> = Vec::new();
    let mut chain_at: HashMap<String, usize> = HashMap::new();
    for (i, f) in fs.iter().enumerate() {
        let full = &f.rel[..f.rel.len().saturating_sub(4)];
        let (base, codes) = split_processed(full);
        let b = base.to_lowercase();
        let at = *chain_at.entry(b.clone()).or_insert_with(|| {
            chains.push((b, Vec::new()));
            chains.len() - 1
        });
        chains[at].1.push((codes.is_some(), i));
    }
    for (_, chain) in &chains {
        let copies: Vec<usize> = chain.iter().filter(|(p, _)| *p).map(|(_, i)| *i).collect();
        let Some(newest) = first_max(copies.iter().copied(), |&i| fs[i].mtime) else { continue };
        for &(_, i) in chain {
            if i != newest {
                fs[i].in_version_dir = true;
            }
        }
    }
    // "Projets/ID 04.11.2026 Project/ID 04.11.2026.als", "Projets/ID 27.09.2023 Project/...":
    // a folder holding Live project folders of different names is a folder of songs, each
    // project folder is one (stripping it would leave "ID" twice, the dates being dropped
    // from the variant key). One project folder ("Song/Song Project", or "Song Project 2"
    // beside it) stays part of the song folder around it.
    let mut bases: HashMap<String, HashSet<String>> = HashMap::new();
    for f in &fs {
        if let Some(p) = &f.proj {
            bases.entry(f.song_dir.clone()).or_default().insert(ascii_low(strip_project_suffix(p)));
        }
    }
    for f in fs.iter_mut() {
        if let Some(p) = &f.proj
            && bases.get(&f.song_dir).is_some_and(|b| b.len() >= 2)
        {
            f.song_dir = if f.song_dir.is_empty() { p.clone() } else { format!("{}/{p}", f.song_dir) };
        }
    }
    let mut by_dir: Vec<(String, Vec<usize>)> = Vec::new();
    let mut dir_at: HashMap<String, usize> = HashMap::new();
    for (i, f) in fs.iter().enumerate() {
        let at = *dir_at.entry(f.song_dir.clone()).or_insert_with(|| {
            by_dir.push((f.song_dir.clone(), Vec::new()));
            by_dir.len() - 1
        });
        by_dir[at].1.push(i);
    }
    let mut groups: Vec<(String, String, Vec<usize>)> = Vec::new();
    // a folder holding other song folders is a category: never one song by the "all" rule
    let dir_names: Vec<String> = by_dir.iter().map(|(d, _)| d.clone()).collect();
    let is_container = |d: &str| d.is_empty() || dir_names.iter().any(|o| o.starts_with(&format!("{d}/")));
    for (sd, idx) in &by_dir {
        let mut gs = group_files(&mut fs, idx);
        let whole = one.dirs.contains(sd) || (one.all && !is_container(sd));
        if whole && gs.len() > 1 {
            gs = one_song(&fs, gs);
        }
        for (k, g) in gs {
            groups.push((sd.clone(), k, g));
        }
    }
    let present: HashSet<(String, String)> = groups.iter().map(|(sd, k, _)| (sd.clone(), k.clone())).collect();
    // A folder holding other songs' folders is a category ("- ARCHIVE"): a .als lying in
    // it is named after the file, never after the category.
    let dirs: HashSet<&str> = groups.iter().map(|(sd, _, _)| sd.as_str()).collect();
    let containers: HashSet<&str> = dirs
        .iter()
        .copied()
        .filter(|d| d.is_empty() || dirs.iter().any(|o| *o != *d && o.starts_with(&format!("{d}/"))))
        .collect();

    let mut out = Grouping { files: Vec::new(), songs: Vec::new() };
    for (sd, k, g) in &groups {
        let target = merges.get(&format!("{sd}|{k}")).cloned().flatten();
        let merged_into = target.filter(|t| present.contains(t) && *t != (sd.clone(), k.clone()));
        // the files keep their own folder and key in the base; only their song changes
        for &i in g {
            let f = &fs[i];
            out.files.push(Placed {
                rel: f.rel.clone(),
                song_dir: sd.clone(),
                vkey: k.clone(),
                in_version: f.in_version_dir && !f.promoted,
                promoted: f.promoted,
            });
        }
        if merged_into.is_some() {
            out.songs.push(Derived {
                song_dir: sd.clone(),
                vkey: k.clone(),
                merged_into,
                title: None,
                artist: None,
                style: None,
                key: None,
                catalog: None,
                ft: None,
                folder_date: None,
            });
            continue;
        }
        out.songs.push(derive(&fs, sd, k, g, &groups, merges, rules, containers.contains(sd.as_str()), one.title_from_folder));
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn derive(
    fs: &[F],
    sd: &str,
    k: &str,
    g: &[usize],
    groups: &[(String, String, Vec<usize>)],
    merges: &HashMap<String, Option<(String, String)>>,
    rules: &Rules,
    container: bool,
    title_from_folder: Option<bool>,
) -> Derived {
    let parts: Vec<&str> = if sd.is_empty() { Vec::new() } else { sd.split('/').collect() };
    let folder: FolderName = parse_folder_name(strip_project_suffix(parts.last().copied().unwrap_or("")), &rules.artists);
    let variants = groups.iter().filter(|(d, key, _)| d == sd && !merges.contains_key(&format!("{d}|{key}"))).count();
    let active: Vec<usize> = g.iter().copied().filter(|&i| !fs[i].in_version_dir || fs[i].promoted).collect();
    let pool = if active.is_empty() { g.to_vec() } else { active };
    let newest = first_max(pool, |&i| fs[i].mtime).unwrap();
    // Folder title when the folder IS this song; the file name when the folder holds
    // several songs (variants, or a loose "category" folder).
    // "Lea/solitaire Project/solitaire.als": the folder is not the song (a collaborator, a
    // category), the Live project inside it is, named after its set
    let named_by_project = |t: &str| {
        fs[newest].proj.as_deref().is_some_and(|p| {
            let base = ascii_low(strip_project_suffix(p));
            similarity(&base, &ascii_low(&fs[newest].stem), 0.0) >= 0.8 && similarity(&ascii_low(t), &base, 0.0) < 0.5
        })
    };
    // a file name that says nothing ("1", "02", "Untitled", "Sans titre 3", "New Project"):
    // the folder's name is the song's, whatever else the folder holds
    let says_nothing = |stem: &str| {
        let w: String = ascii_low(stem).chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
        let w: Vec<&str> = w.split_whitespace().filter(|x| {
            let ver = x.strip_prefix('v').is_some_and(|r| !r.is_empty() && r.chars().all(|c| c.is_ascii_digit()));
            !x.chars().all(|c| c.is_ascii_digit()) && !ver && !matches!(*x, "v" | "version" | "copy" | "copie")
        }).collect();
        w.is_empty() || matches!(w.join(" ").as_str(), "untitled" | "sans titre" | "new project" | "nouveau projet" | "project" | "projet" | "new" | "nouveau" | "set" | "live set")
    };
    let title = match (&folder.title, title_from_folder) {
        (_, Some(false)) => Some(rules.pretty_stem(&fs[newest].stem)),
        (Some(t), None) if !container && says_nothing(&fs[newest].stem) => Some(t.clone()),
        // a folder named by a number ("352") reads as no title, yet it names the song better
        // than "1.als" inside it does
        (None, None) if !container && says_nothing(&fs[newest].stem) && !parts.is_empty() => {
            Some(strip_project_suffix(parts[parts.len() - 1]).trim().to_string()).filter(|x| !x.is_empty()).or_else(|| Some(rules.pretty_stem(&fs[newest].stem)))
        }
        (Some(t), Some(true)) if variants == 1 && !container => Some(t.clone()),
        (Some(t), None) if variants == 1 && !container && status_hint(&[parts[parts.len() - 1]]).is_none() && !named_by_project(t) => Some(t.clone()),
        _ => Some(rules.pretty_stem(&fs[newest].stem)),
    };
    Derived {
        song_dir: sd.to_string(),
        vkey: k.to_string(),
        merged_into: None,
        title,
        artist: folder.artist.clone().or_else(|| artist_for(&parts, &rules.artists)),
        style: folder.style,
        key: folder.key,
        catalog: folder.catalog,
        ft: folder.ft,
        folder_date: folder.date,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(rels: &[&str]) -> Grouping {
        let files: Vec<FileIn> =
            rels.iter().enumerate().map(|(i, r)| FileIn { rel: r.to_string(), size: 1, mtime: i as f64 }).collect();
        group(&files, &Rules::new(&[], &[]), &HashMap::new())
    }
    fn dir_of<'a>(g: &'a Grouping, rel: &str) -> &'a str {
        &g.files.iter().find(|f| f.rel == rel).unwrap().song_dir
    }

    #[test]
    fn a_file_named_1_takes_its_folders_name() {
        let g = run(&["Midnight Run/1.als", "Midnight Run/2.als", "Other Song/Untitled 3.als", "Kept/Lead idea.als", "Kept/Bass idea.als"]);
        let title = |rel: &str| g.songs.iter().find(|s| s.song_dir == dir_of(&g, rel)).and_then(|s| s.title.clone()).unwrap_or_default();
        assert_eq!(title("Midnight Run/2.als"), "Midnight Run");
        assert_eq!(title("Other Song/Untitled 3.als"), "Other Song");
        assert_ne!(title("Kept/Lead idea.als"), "Kept");
    }

    #[test]
    fn a_file_made_a_song_of_its_own_stays_apart() {
        let files: Vec<FileIn> = ["Song/Glass Hour.als", "Song/Glass Hour 2.als", "Song/Glass Hour 3.als"]
            .iter()
            .enumerate()
            .map(|(i, r)| FileIn { rel: r.to_string(), size: 1, mtime: i as f64 })
            .collect();
        let rules = Rules::new(&[], &[]);
        assert_eq!(group(&files, &rules, &HashMap::new()).songs.len(), 1, "near-identical names: one song");
        let own: HashSet<String> = ["Song/Glass Hour 2.als".to_string()].into();
        let g = group_with(&files, &rules, &HashMap::new(), &own);
        assert_eq!(g.songs.len(), 2);
        let key = |rel: &str| g.files.iter().find(|f| f.rel == rel).unwrap().vkey.clone();
        assert_ne!(key("Song/Glass Hour 2.als"), key("Song/Glass Hour.als"));
        assert_eq!(key("Song/Glass Hour 3.als"), key("Song/Glass Hour.als"), "the others stay together");
    }

    #[test]
    fn a_folder_can_be_read_as_one_song() {
        // an older habit: the folder first, then sets of any name saved in it
        let files: Vec<FileIn> = ["352/1 Project/1.als", "352/1 Project/1 v7.als", "352/1 Project/intro idea.als", "Loose/Glass Hour.als", "Loose/Mirador.als"]
            .iter()
            .enumerate()
            .map(|(i, r)| FileIn { rel: r.to_string(), size: 1, mtime: i as f64 })
            .collect();
        let rules = Rules::new(&[], &[]);
        let none = HashSet::new();
        let auto = group_opts(&files, &rules, &HashMap::new(), &none, &OneSong::default());
        assert_eq!(auto.songs.iter().filter(|s| s.song_dir == "352").count(), 2, "by name: 1, intro idea");
        let one = OneSong { all: false, dirs: ["352".to_string()].into(), title_from_folder: None };
        let g = group_opts(&files, &rules, &HashMap::new(), &none, &one);
        assert_eq!(g.songs.iter().filter(|s| s.song_dir == "352").count(), 1, "{:?}", g.songs);
        assert_eq!(g.songs.iter().filter(|s| s.song_dir == "Loose").count(), 2, "a folder not listed is read by name: {:?}", g.songs);
        let all = group_opts(&files, &rules, &HashMap::new(), &none, &OneSong { all: true, ..Default::default() });
        assert_eq!(all.songs.len(), 2, "every song folder one song: {:?}", all.songs);
    }

    #[test]
    fn project_folders_side_by_side_are_songs() {
        // a common layout: every song a Live project folder in one "Projets" folder,
        // named "ID <date>": the dates are not part of the variant key
        let g = run(&[
            "Projets/ID 04.11.2026 Project/ID 04.11.2026.als",
            "Projets/ID 04.11.2026 Project/Backup/ID 04.11.2026 [2026-11-04 120000].als",
            "Projets/ID 27.09.2023 Project/ID 27.09.2023 v2.0.als",
            "Projets/ID 03.05.2025 Project/ID 03.05.2025 v2.0.als",
        ]);
        assert_eq!(g.songs.len(), 3, "{:?}", g.songs);
        assert_eq!(dir_of(&g, "Projets/ID 04.11.2026 Project/Backup/ID 04.11.2026 [2026-11-04 120000].als"), "Projets/ID 04.11.2026 Project");
        assert!(g.songs.iter().all(|s| !s.title.as_deref().unwrap_or("").to_lowercase().contains("project")), "{:?}", g.songs);
        // the same at the very root
        let g = run(&["A Project/A.als", "B Project/B.als"]);
        assert_eq!(dir_of(&g, "A Project/A.als"), "A Project");
    }

    #[test]
    fn a_project_named_otherwise_than_its_folder_names_the_song() {
        let g = run(&["Remix & Collab/Lea/solitaire Project/solitaire.als"]);
        assert_eq!(g.songs[0].title.as_deref().map(str::to_lowercase).as_deref(), Some("solitaire"), "{:?}", g.songs);
        // the usual layout keeps the folder's title
        let g = run(&["Artist - Song/Song Project/Song v2.als"]);
        assert_eq!(g.songs[0].title.as_deref(), Some("Artist - Song"), "{:?}", g.songs);
    }

    #[test]
    fn one_project_folder_stays_in_its_song_folder() {
        let g = run(&[
            "Artist - Song/Song Project/Song.als",
            "Artist - Song/Song Project 2/Song v2.als",
            "Artist - Song/Song v3.als",
        ]);
        assert!(g.files.iter().all(|f| f.song_dir == "Artist - Song"), "{:?}", g.files);
        let known: HashSet<String> = g.songs.iter().map(|s| s.song_dir.clone()).collect();
        assert_eq!(song_dir_known("Artist - Song/Song Project/Song.wav", &Rules::default(), &known), "Artist - Song");
        let known: HashSet<String> = ["Projets/ID 1 Project".to_string()].into();
        assert_eq!(song_dir_known("Projets/ID 1 Project/ID 1.wav", &Rules::default(), &known), "Projets/ID 1 Project");
    }

    #[test]
    fn an_export_in_any_sub_folder_belongs_to_the_song_above() {
        let known: HashSet<String> = ["Collab/Jive".to_string(), "Collab/Jive/Other song".to_string()].into();
        let r = Rules::default();
        let f = |rel: &str, size: i64| audio_song_dir(rel, size, &r, &known);
        const WAV: i64 = 46_000_000;
        // whatever the folder's name, at any depth below the song folder
        assert_eq!(f("Collab/Jive/MIX FOR MASTER & STEMS/LAST NOVEMBER/Jive.wav", WAV), "Collab/Jive");
        assert_eq!(f("Collab/Jive/kaf collab/take.mp3", 3_900_000), "Collab/Jive");
        assert_eq!(f("Collab/Jive/Jive.wav", WAV), "Collab/Jive");
        // too short to be an export: stays apart (impulse responses, one-shots)
        assert_eq!(f("Collab/Jive/IRs2/Hall.wav", 1_600_000), "Collab/Jive/IRs2");
        // stems, samples, impulse responses: stay apart whatever their length
        assert_eq!(f("Collab/Jive/STEMS/Bass.wav", WAV), "Collab/Jive/STEMS");
        assert_eq!(f("Collab/Jive/Multi/Gtr.wav", WAV), "Collab/Jive/Multi");
        // other artists' music kept as a reference
        assert_eq!(f("Collab/Jive/.REF 2024/Alibi.mp3", 5_000_000), "Collab/Jive/.REF 2024");
        assert_eq!(f("Collab/Jive/IRs/01 Real Places/Nave.wav", WAV), "Collab/Jive/IRs/01 Real Places");
        // inside another song's folder, or a folder holding one: that song's, not this one's
        assert_eq!(f("Collab/Jive/Other song/mp3/x.mp3", 5_000_000), "Collab/Jive/Other song");
        // no song above: as before, its own folder
        assert_eq!(f("Elsewhere/Mixes/x.wav", WAV), "Elsewhere/Mixes");
        // a Live project folder on the way: another song's place
        let known: HashSet<String> = ["Soon".to_string()].into();
        assert_eq!(audio_song_dir("Soon/Masters Project/later/Way/x.mp3", 5_000_000, &r, &known), "Soon/Masters Project/later/Way");
    }
}

