//! On a COPY of a data folder: reclass the first "Spool hears another style" group (its first
//! song left out) and show what became of the songs and of the group.
fn main() {
    let dir = std::env::args().nth(1).expect("data folder");
    let app = app_core::App::open(std::path::Path::new(&dir)).expect("open");
    let r = app.style_review().unwrap();
    eprintln!("sources: {:?}", r.sources);
    for a in &r.aliases {
        eprintln!("alias {}: {:?}", a.style, a.names.iter().map(|n| (&n.name, n.on)).collect::<Vec<_>>());
    }
    if let Ok(name) = std::env::var("SPLIT") {
        let r = app.style_alias(&name, false).unwrap();
        eprintln!("split {name}: {:?}", r.aliases.iter().map(|a| (&a.style, a.names.iter().filter(|n| !n.on).map(|n| &n.name).collect::<Vec<_>>())).collect::<Vec<_>>());
        let r = app.style_alias(&name, true).unwrap();
        eprintln!("joined again: {:?}", r.aliases.iter().map(|a| (&a.style, a.names.iter().filter(|n| !n.on).count())).collect::<Vec<_>>());
        return;
    }
    let Some(g) = r.groups.first().cloned() else { return eprintln!("no group") };
    eprintln!("group: {} songs in {:?}, heard {:?}, ids {:?}", g.n, g.mine, g.heard, g.ids);
    let ids: Vec<i64> = g.ids.iter().skip(1).copied().collect();
    let style = g.heard.to_lowercase();
    let t = std::time::Instant::now();
    let r2 = app.style_reclass(ids.clone(), &g.mine, &style).unwrap();
    eprintln!("reclassed in {} ms", t.elapsed().as_millis());
    let songs = app.songs().unwrap();
    for id in &g.ids {
        let s = songs.iter().find(|s| s.id == *id).unwrap();
        eprintln!("  #{id} {:?}: {:?}", s.title, s.style);
    }
    let still = r2.groups.iter().find(|x| x.mine == g.mine && x.heard == g.heard);
    eprintln!("group after: {:?}", still.map(|x| x.n));
}
