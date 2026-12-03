<script lang="ts">
  import { isFav, favsOf } from "../lib/favorites.svelte";
  import FavStar from "../lib/components/FavStar.svelte";
  import { heightOf } from "../lib/size";
  import { app } from "../lib/state.svelte";
  import Splitter from "../lib/components/Splitter.svelte";
  import MultiPick from "../lib/components/MultiPick.svelte";
  // the list's width beside a song (list view), the view's width beside it (board, calendar, folders)
  let listW = $state(400);
  // a tab being moved by hand, and where it would land
  let dragTab = $state<number | null>(null);
  let dropAt = $state<{ id: number; after: boolean } | null>(null);
  let viewW = $state(560);
  import Stage from "../lib/components/Stage.svelte";
  import { STAGES, ago, bpm, dur, stageLabel } from "../lib/format";
  import type { SongItem } from "../lib/api";
  import { f, setView, presets, savePreset, applyPreset, removePreset, setDefaultPreset, currentPreset } from "../lib/filters.svelte";
  import { parse, matches, releasesBySong } from "../lib/songQuery";
  import { songDrag } from "../lib/releaseSuggest.svelte";
  import { dragSource, dropTarget } from "../lib/pdrag.svelte";
  import Board from "../lib/views/Board.svelte";
  import Calendar from "../lib/views/Calendar.svelte";
  import Folders from "../lib/views/Folders.svelte";
  import Projects from "../lib/views/Projects.svelte";
  import PlayBtn from "../lib/components/PlayBtn.svelte";
  import Stars from "../lib/components/Stars.svelte";
  import Song from "./Song.svelte";
  import Art from "../lib/components/Art.svelte";
  import ListOverview from "../lib/components/ListOverview.svelte";
  import { tabs, tabMode, openSong, closeSong, closeAll, prune, ordered, editGroup, moveTab } from "../lib/tabs.svelte";
  import { t, compare } from "../lib/i18n/index.svelte";
  import { refine, askRefine } from "../lib/styleRefine.svelte";
  $effect(() => askRefine(app.version));

  const VIEWS = ["list", "folders", "board", "cal", "projects"] as const;

  const all = $derived(app.songs);
  const noArtist = $derived(t("songs.noArtist"));
  const artists = $derived([...new Set(all.map((s) => s.artist || noArtist))].sort());
  const styles = $derived([...new Set(all.flatMap((s) => (s.style || "").toLowerCase().split(/\s*,\s*/).filter(Boolean)))].sort());
  const kinds = $derived([...new Set(all.flatMap((s) => s.kinds))].sort(compare));
  const keys = $derived([...new Set(all.map((s) => s.key).filter(Boolean) as string[])].sort());
  const counts = $derived(
    Object.fromEntries(["none", ...STAGES].map((k) => [k, all.filter((s) => (s.stage || "none") === k && !s.archived).length])),
  );

  // each sort in its natural order, and which songs have no value for it (they stay last,
  // whichever way the sort goes); the direction button turns the order round
  const sorts: Record<string, { cmp: (a: SongItem, b: SongItem) => number; none?: (s: SongItem) => boolean }> = {
    recent: { cmp: (a, b) => b.mtime - a.mtime },
    created: { cmp: (a, b) => b.created - a.created },
    title: { cmp: (a, b) => compare(a.title || "", b.title || "") },
    artist: { cmp: (a, b) => compare(a.artist || "", b.artist || "") || compare(a.title || "", b.title || ""), none: (s) => !s.artist },
    tempo: { cmp: (a, b) => (a.tempo ?? 0) - (b.tempo ?? 0), none: (s) => !s.tempo },
    stage: { cmp: (a, b) => STAGES.indexOf(b.stage as never) - STAGES.indexOf(a.stage as never), none: (s) => !s.stage },
    key: { cmp: (a, b) => compare(a.key || "", b.key || ""), none: (s) => !s.key },
    style: { cmp: (a, b) => compare((a.style || "").toLowerCase(), (b.style || "").toLowerCase()), none: (s) => !s.style },
    audio: { cmp: (a, b) => Number(b.temoin) - Number(a.temoin) },
    rating: { cmp: (a, b) => (b.rating ?? 0) - (a.rating ?? 0), none: (s) => !s.rating },
    length: { cmp: (a, b) => (b.len ?? 0) - (a.len ?? 0), none: (s) => !s.len },
  };
  function sortBy(name: string, rev: boolean) {
    const s = sorts[name] ?? sorts.recent;
    const dir = rev ? -1 : 1;
    return (a: SongItem, b: SongItem) => {
      const na = !!s.none?.(a), nb = !!s.none?.(b);
      if (na !== nb) return na ? 1 : -1;
      return dir * s.cmp(a, b) || b.mtime - a.mtime;
    };
  }
  const SEVK = ["ok", "fix", "lost", "bad"];
  const now = Date.now() / 1000;
  const DAY = 86400;

  // the list drawn in a window: the rows' height is fixed (one line of title, one of details)
  let listEl = $state<HTMLDivElement>();
  let listTop = $state(0);
  let listH = $state(900);
  const rowH = 57;
  const from = $derived(Math.max(0, Math.floor(listTop / rowH) - 12));
  const to = $derived(Math.min(list.length, Math.ceil((listTop + listH) / rowH) + 12));
  // a new filter shows the top of the list
  $effect(() => {
    void list;
    if (listEl && listEl.scrollTop > list.length * rowH) listEl.scrollTop = 0;
  });

  // the starred songs alone (not kept in the presets: a view of the moment)
  let favOnly = $state(false);
  const list = $derived.by(() => {
    const words = parse(app.query);
    const onRel = words.length ? releasesBySong(app.releases) : null;
    const inR = (x: number) => (f.bmin == null || x >= f.bmin) && (f.bmax == null || x <= f.bmax);
    return all
      .filter(
        (s) =>
          (f.onlyArchived ? s.archived : f.archived || !s.archived) &&
          (!f.plugins.length || f.plugins.includes(SEVK[Math.min(3, s.sev)])) &&
          (!f.activity || (f.activity === "recent" ? now - s.mtime < 183 * DAY : now - s.mtime > (f.activity === "asleep" ? 90 : 365) * DAY)) &&
          (!f.audio || (f.audio === "yes") === s.temoin) &&
          (!f.rating || (s.rating ?? 0) >= f.rating) &&
          (!favOnly || isFav("song", String(s.id))) &&
          (!f.kind.length || s.kinds.some((k) => f.kind.includes(k))) &&
          matches(s, words, onRel) &&
          (!f.stages.length || f.stages.includes(s.stage || "none")) &&
          (!f.artist.length || f.artist.includes(s.artist || noArtist)) &&
          (!f.style.length || (s.style || "").toLowerCase().split(/\s*,\s*/).some((x) => f.style.includes(x))) &&
          (!f.key.length || (!!s.key && f.key.includes(s.key))) &&
          ((f.bmin == null && f.bmax == null) || (!!s.tempo && (inR(s.tempo) || (f.half && (inR(s.tempo * 2) || inR(s.tempo / 2)))))),
      )
      .sort(sortBy(f.sort, f.rev));
  });
  // tabs of songs that no longer exist go away
  $effect(() => {
    const have = new Set(app.songs.map((s) => s.id));
    if (app.loaded) prune((id) => have.has(id));
  });
  const titleOf = (id: number) => all.find((s) => s.id === id)?.title ?? t("songs.song");
  const anyFilter = $derived(
    !!(f.stages.length || f.artist.length || f.style.length || f.key.length || f.bmin != null || f.bmax != null || f.plugins.length || f.activity || f.audio || f.onlyArchived || f.rating || f.kind.length),
  );
  function reset() {
    Object.assign(f, { stages: [], artist: [], style: [], key: [], bmin: null, bmax: null, half: false, plugins: [], activity: "", audio: "", onlyArchived: false, rating: 0, kind: [] });
  }
  // in a small folder split into several songs: the ones that are not the newest, and the
  // title of the newest (where the latest work is)
  const newerOf = $derived.by(() => {
    const by = new Map<string, SongItem[]>();
    for (const s of all) if (s.dir && !s.archived) by.set(s.dir, [...(by.get(s.dir) ?? []), s]);
    const m = new Map<number, string>();
    for (const g of by.values()) {
      if (g.length < 2 || g.length > 6) continue;
      const newest = g.reduce((a, b) => (b.mtime > a.mtime ? b : a));
      for (const s of g) if (s !== newest) m.set(s.id, newest.title ?? "");
    }
    return m;
  });
  // the filters set, one label each (a click removes it)
  let panel = $state(false);
  const active = $derived.by(() => {
    const out: { key: string; label: string; clear: () => void }[] = [];
    for (const k of f.stages) out.push({ key: "st" + k, label: stageLabel(k === "none" ? null : k), clear: () => toggle(k) });
    // one label per value chosen: a click takes that one away
    for (const v of f.artist) out.push({ key: "a" + v, label: v, clear: () => (f.artist = f.artist.filter((x) => x !== v)) });
    for (const v of f.style) out.push({ key: "s" + v, label: v, clear: () => (f.style = f.style.filter((x) => x !== v)) });
    for (const v of f.key) out.push({ key: "k" + v, label: v, clear: () => (f.key = f.key.filter((x) => x !== v)) });
    if (f.bmin != null || f.bmax != null)
      out.push({ key: "b", label: `${f.bmin ?? "…"}-${f.bmax ?? "…"} bpm${f.half ? " ½×2" : ""}`, clear: () => ((f.bmin = null), (f.bmax = null)) });
    if (f.rating) out.push({ key: "r", label: "★".repeat(f.rating) + (f.rating < 5 ? "+" : ""), clear: () => (f.rating = 0) });
    if (f.audio) out.push({ key: "au", label: t(f.audio === "yes" ? "songs.filter.audioYes" : "songs.filter.audioNo"), clear: () => (f.audio = "") });
    if (f.activity) out.push({ key: "ac", label: t(`songs.filter.${f.activity}`), clear: () => (f.activity = "") });
    for (const v of f.kind) out.push({ key: "kd" + v, label: v, clear: () => (f.kind = f.kind.filter((x) => x !== v)) });
    for (const v of f.plugins) out.push({ key: "p" + v, label: t(`songs.sev.${v}`), clear: () => (f.plugins = f.plugins.filter((x) => x !== v)) });
    if (f.onlyArchived) out.push({ key: "oa", label: t("songs.filter.onlyArchived"), clear: () => (f.onlyArchived = false) });
    else if (f.archived) out.push({ key: "ar", label: t("songs.filter.archived"), clear: () => (f.archived = false) });
    return out;
  });
  // the panel closes on a click outside it or Escape
  function outside(e: MouseEvent) {
    if (panel && !(e.target as HTMLElement).closest(".panel, .fbtn")) panel = false;
  }
  // presets: the filters, sort and view saved under a name (the default one at launch)
  let presetName = $state("");
  const cur = $derived.by(() => {
    void [f.view, f.stages, f.artist, f.style, f.key, f.bmin, f.bmax, f.half, f.sort, f.archived, f.plugins, f.activity, f.audio, f.rating, f.kind, f.onlyArchived];
    return currentPreset();
  });
  function pickPreset(name: string) {
    const p = presets.list.find((x) => x.name === name);
    if (p) applyPreset(p);
  }
  function keepPreset() {
    savePreset(presetName);
    presetName = "";
  }
  const toggle = (k: string) => (f.stages = f.stages.includes(k) ? f.stages.filter((x) => x !== k) : [...f.stages, k]);
  const meta = (s: SongItem) =>
    [s.artist, s.style, bpm(s.tempo), s.key, dur(Number(s.len))]
      .filter(Boolean)
      .join(" · ");
</script>

<svelte:window onclick={outside} onkeydown={(e) => e.key === "Escape" && (panel = false)} />

<div class="songs">
  <!-- one line: the filters behind one button (shown as labels once set), the sort, the
       views. The search field at the top filters this list too. -->
  <header class="bar" class:slim={tabs.active !== null}>
    <div class="row1">
      <h1>{t("songs.title")}</h1>
      <span class="small muted">{t("songs.count", { n: list.length, total: all.filter((s) => !s.archived).length })}</span>
      <button class="btn sm fbtn" class:on={panel} aria-expanded={panel} onclick={() => (panel = !panel)}>
        <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2"><path d="M3 5h18l-7 8v6l-4 2v-8z" /></svg>
        {t("songs.filter.button")}{#if active.length}<span class="n">{active.length}</span>{/if}
      </button>
      {#if presets.list.length}
        <select class="presel" value={cur?.name ?? ""} aria-label={t("songs.presets.pick")} onchange={(e) => pickPreset(e.currentTarget.value)}>
          <option value="" disabled>{t("songs.presets.pick")}</option>
          {#each presets.list as p (p.name)}<option value={p.name}>{p.def ? "★ " : ""}{p.name}</option>{/each}
        </select>
      {/if}
      <span class="grow"></span>
      <label class="small muted sort">
        <select bind:value={f.sort} aria-label={t("songs.sort.label")}>
          {#each ["recent", "created", "rating", "tempo", "key", "length", "stage", "audio", "style", "title", "artist"] as k}<option value={k}>{t(`songs.sort.${k}`)}</option>{/each}
        </select>
        <button class="dir" onclick={() => (f.rev = !f.rev)} title={t(f.rev ? "songs.sort.revOn" : "songs.sort.revOff")} aria-label={t(f.rev ? "songs.sort.revOn" : "songs.sort.revOff")} aria-pressed={f.rev}>
          <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" style:transform={f.rev ? "scaleY(-1)" : ""}><path d="M7 4v16M3 16l4 4 4-4M14 6h7M14 11h5M14 16h3" /></svg>
        </button>
      </label>
      <div class="seg" role="tablist" aria-label={t("songs.views.label")}>
        <button class="favb" class:on={favOnly} aria-pressed={favOnly} title={t("common.fav.only")} onclick={() => (favOnly = !favOnly)}>★ {favsOf("song").length || ""}</button>
        {#each VIEWS as k}<button role="tab" aria-selected={f.view === k} class:on={f.view === k} onclick={() => setView(k)}>{t(`songs.views.${k}`)}</button>{/each}
      </div>
    </div>
    {#if refine.n && !refine.off}
      <div class="refine small">
        <span class="muted">{t("styles.banner", { n: refine.n })}</span>
        <a href="#/styles">{t("styles.bannerGo")}</a>
        <button class="link" aria-label={t("common.close")} title={t("common.close")} onclick={() => (refine.off = true)}>×</button>
      </div>
    {/if}
    {#if active.length || app.query}
      <div class="active">
        {#if app.query}<button class="tag" title={t("songs.filter.removeTip")} onclick={() => (app.query = "")}>« {app.query} » <span class="x">×</span></button>{/if}
        {#each active as a (a.key)}<button class="tag" title={t("songs.filter.removeTip")} onclick={a.clear}>{a.label} <span class="x">×</span></button>{/each}
        <button class="link small" onclick={() => { reset(); app.query = ""; }}>{t("songs.filter.reset")}</button>
      </div>
    {/if}
    {#if panel}
      <div class="panel card" role="dialog" aria-label={t("songs.filter.button")}>
        <section>
          <h3>{t("songs.filter.group.music")}</h3>
          <div class="lbl"><span>{t("songs.filter.artist")}</span><MultiPick options={artists} bind:value={f.artist} all={t("songs.filter.artistAll")} /></div>
          <div class="lbl"><span>{t("songs.filter.style")}</span><MultiPick options={styles} bind:value={f.style} all={t("songs.filter.styleAll")} /></div>
          <div class="lbl"><span>{t("songs.filter.key")}</span><MultiPick options={keys} bind:value={f.key} all={t("songs.filter.keyAll")} /></div>
          <div class="lbl"><span>{t("songs.filter.tempo")}</span>
            <span class="range"><input type="number" placeholder={t("songs.filter.bpm")} bind:value={f.bmin} /> {t("songs.filter.to")} <input type="number" placeholder={t("songs.filter.bpm")} bind:value={f.bmax} />
              <label class="inline" title={t("songs.filter.half")}><input type="checkbox" bind:checked={f.half} /> ½×2</label></span></div>
        </section>
        <section>
          <h3>{t("songs.filter.group.progress")}</h3>
          <div class="chips">
            {#each ["none", ...STAGES] as k}
              {#if counts[k] || f.stages.includes(k)}
                <button class="chip" class:on={f.stages.includes(k)} onclick={() => toggle(k)}><Stage stage={k === "none" ? null : k} /> <span class="faint">{counts[k]}</span></button>
              {/if}
            {/each}
          </div>
          <label><span>{t("songs.filter.rating")}</span><select bind:value={f.rating}><option value={0}>{t("songs.filter.ratingAll")}</option>{#each [5, 4, 3, 2, 1] as n}<option value={n}>{"★".repeat(n)}{n < 5 ? t("songs.filter.andUp") : ""}</option>{/each}</select></label>
          <label><span>{t("songs.filter.audio")}</span><select bind:value={f.audio}><option value="">{t("songs.filter.audioAll")}</option><option value="yes">{t("songs.filter.audioYes")}</option><option value="no">{t("songs.filter.audioNo")}</option></select></label>
          <label><span>{t("songs.filter.activity")}</span><select bind:value={f.activity}><option value="">{t("songs.filter.activityAll")}</option><option value="recent">{t("songs.filter.recent")}</option><option value="asleep">{t("songs.filter.asleep")}</option><option value="idle">{t("songs.filter.idle")}</option></select></label>
          {#if kinds.length}<div class="lbl"><span>{t("songs.filter.kind")}</span><MultiPick options={kinds} bind:value={f.kind} all={t("songs.filter.kindAll")} /></div>{/if}
        </section>
        <section>
          <h3>{t("songs.filter.group.tech")}</h3>
          <div class="lbl"><span>{t("songs.filter.plugins")}</span><MultiPick options={["ok", "fix", "lost", "bad"]} bind:value={f.plugins} all={t("songs.filter.pluginsAll")} label={(o) => t(`songs.sev.${o}`)} /></div>
          <label class="inline small"><input type="checkbox" bind:checked={f.archived} disabled={f.onlyArchived} /> {t("songs.filter.archived")}</label>
          <label class="inline small"><input type="checkbox" bind:checked={f.onlyArchived} /> {t("songs.filter.onlyArchived")}</label>
          <button class="btn sm close" onclick={() => (panel = false)}>{t("songs.filter.done")}</button>
        </section>
        <section class="presets">
          <h3>{t("songs.presets.title")}</h3>
          {#if presets.list.length}
            <div class="plist">
              {#each presets.list as p (p.name)}
                <div class="prow" class:on={cur?.name === p.name}>
                  <button class="pname" onclick={() => applyPreset(p)}>{p.name}</button>
                  <button class="icon star" class:def={p.def} aria-pressed={!!p.def} title={p.def ? t("songs.presets.undefault") : t("songs.presets.default")} onclick={() => setDefaultPreset(p.def ? null : p.name)}>★</button>
                  <button class="icon" title={t("songs.presets.remove", { name: p.name })} onclick={() => removePreset(p.name)}>×</button>
                </div>
              {/each}
            </div>
          {:else}<p class="small faint">{t("songs.presets.none")}</p>{/if}
          <form class="psave" onsubmit={(e) => { e.preventDefault(); keepPreset(); }}>
            <input bind:value={presetName} placeholder={t("songs.presets.name")} aria-label={t("songs.presets.name")} />
            <button class="btn sm" disabled={!presetName.trim()}>{t("songs.presets.save")}</button>
          </form>
          <p class="small faint">{t("songs.presets.hint")}</p>
        </section>
      </div>
    {/if}
  </header>
  <!-- the list always keeps its narrow column: beside it the song open, else an overview -->
  <div class="split" class:open={tabs.active !== null || f.view === "list"} class:sheet={tabs.active !== null} class:over={tabs.active === null && f.view === "list"} style:--lw="{f.view === "list" ? listW : viewW}px">
  <div class="viewcol">
  {#if f.view === "projects"}<Projects />
  {:else if f.view === "board"}<Board {list} />
  {:else if f.view === "cal"}<Calendar {list} />
  {:else if f.view === "folders"}<Folders {list} />
  {:else}
  <div class="list" bind:this={listEl} use:heightOf={(x) => (listH = x)} onscroll={() => (listTop = listEl?.scrollTop ?? 0)}>
    <!-- only the rows in sight exist (and a few around): 400 rows drawn in full made every
         scroll of the sheet beside them repaint thousands of elements -->
    <div style:height="{from * rowH}px" aria-hidden="true"></div>
    {#each list.slice(from, to) as s (s.id)}
      <a class="item" class:sel={tabs.active === s.id} href="#/song/{s.id}" use:dragSource={songDrag(s.id, s.title)} title={t("songs.item.dragTip")}>
        <div class="pic"><Art title={s.title} cover={s.cover} size={40} radius={7} />{#if s.temoin || s.rel}<span class="pb"><PlayBtn sid={s.id} title={s.title ?? ""} size={26} queue={{ songs: list, name: t("songs.title") }} project={s.temoin ? "" : s.rel} /></span>{/if}</div>
        <div class="t">{s.title}{#if s.archived} <span class="faint small">{t("songs.item.archived")}</span>{/if}</div>
        <div class="r"><Stars value={s.rating} small /><Stage stage={s.stage} /></div>
        <div class="m">{meta(s)}</div>
        <div class="r small">
          <FavStar kind="song" id={String(s.id)} label={s.title ?? ""} size={13} />
          <span class="faint" title={t("songs.checks")}>{s.check}/{s.checks}</span>
          {#if newerOf.get(s.id)}<span class="pill nw" title={t("songs.item.newerTip", { title: newerOf.get(s.id) ?? "" })}>{t("songs.item.newer")}</span>{/if}
          {#if s.copies?.length}<span class="pill cp" title={t("songs.item.copyTip", { n: s.copies.length })}>{t("songs.item.copy")}</span>{/if}
          {#if s.sev >= 2}<span class="pill p{s.sev}">{s.sev === 3 ? t("songs.item.blocked") : t("songs.item.settings")}</span>{/if}
          <span class="faint">{ago(s.mtime)}</span>
        </div>
      </a>
    {:else}
      <p class="empty muted">{t("songs.empty")}</p>
    {/each}
    <div style:height="{Math.max(0, list.length - to) * rowH}px" aria-hidden="true"></div>
  </div>
  {/if}
  </div>
  {#if tabs.active !== null || f.view === "list"}
    {#if f.view === "list"}<Splitter bind:width={listW} key="songs-list" min={280} max={760} label={t("songs.resize")} />
    {:else}<Splitter bind:width={viewW} key="songs-view" min={320} max={1100} label={t("songs.resize")} />{/if}
  {/if}
  {#if tabs.active === null && f.view === "list"}
    <section class="pane"><div class="sheet"><ListOverview {list} /></div></section>
  {:else if tabs.active !== null}
    <section class="pane" aria-label={t("songs.tabs.label")}>
      {#if tabMode.off}
        <!-- no tabs: the sheet alone, with what closes it -->
        <div class="solo"><button class="closeall" title={t("songs.tabs.closeSheet")} aria-label={t("songs.tabs.closeSheet")} onclick={closeAll}>
          <svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2"><path d="M6 6l12 12M18 6L6 18" /></svg></button></div>
      {:else}
      <div class="tabbar" role="tablist">
        {#each ordered() as part, pi (part.group ? "g" + part.group.id : "n" + pi)}
          {#if part.group}
            {@const g = part.group}
            <button class="gchip" style:--gc={g.color} data-group={g.id} title={t(g.folded ? "songs.tabs.groupUnfold" : "songs.tabs.groupFold", { name: g.name })}
              onclick={() => editGroup(g.id, { folded: !g.folded })}>{g.name}{#if g.folded} <span class="gn">{g.ids.length}</span>{/if}</button>
          {/if}
          {#if !part.group?.folded}
            {#each part.ids as id (id)}
              <div class="tab" class:on={tabs.active === id} class:grouped={!!part.group} style:--gc={part.group?.color} role="tab" aria-selected={tabs.active === id} tabindex="0" data-tab={id}
                class:dropl={dropAt?.id === id && !dropAt.after} class:dropr={dropAt?.id === id && dropAt.after}
                use:dragSource={{ kind: "tab", data: id, label: titleOf(id) }}
                use:dropTarget={{
                  accept: (it) => it.kind === "tab" && it.data !== id,
                  over: (_, e, el) => { const r = el.getBoundingClientRect(); dropAt = { id, after: e.clientX > r.left + r.width / 2 }; },
                  leave: () => { if (dropAt?.id === id) dropAt = null; },
                  // the side from where it is let go (the drag says "leave" just before the drop,
                  // which cleared the marker: the tab never moved)
                  drop: (it, e, el) => { const r = el.getBoundingClientRect(); moveTab(it.data as number, id, e.clientX > r.left + r.width / 2); dropAt = null; },
                }}
                onclick={() => openSong(id)} onkeydown={(e) => e.key === "Enter" && openSong(id)}
                onauxclick={(e) => { if (e.button === 1) { e.preventDefault(); closeSong(id); } }} title={t("songs.tabs.tab", { title: titleOf(id) })}>
                <span class="tt">{titleOf(id)}</span>
                <button class="tx" aria-label={t("songs.tabs.close", { title: titleOf(id) })} onclick={(e) => { e.stopPropagation(); closeSong(id); }}>✕</button>
              </div>
            {/each}
          {/if}
        {/each}
        <button class="closeall" title={t("songs.tabs.closeAllTitle")} aria-label={t("songs.tabs.closeAll")} onclick={closeAll}>
          <svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2"><path d="M6 6l12 12M18 6L6 18" /></svg></button>
      </div>
      {/if}
      <div class="sheet">{#key tabs.active}<Song id={tabs.active} embedded />{/key}</div>
    </section>
  {/if}
  </div>
</div>

<style>
  .songs { display: flex; flex-direction: column; height: 100%; container-type: inline-size; }
  /* the same margins as every other page's title (24px above, 28px aside) */
  .bar { position: relative; padding: 24px 28px 10px; border-bottom: 1px solid var(--line); display: flex; flex-direction: column; gap: 8px; }
  .bar.slim { padding: 10px 20px 8px; }
  .bar.slim h1 { font-size: 20px; }
  .row1 { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; }
  .row1 h1 { margin: 0; }
  .grow { flex: 1; }
  .fbtn { display: inline-flex; align-items: center; gap: 6px; }
  .fbtn.on { border-color: var(--accent); }
  .fbtn .n { background: var(--accent); color: var(--on-accent); border-radius: 4px; font-size: 11px; padding: 0 6px; font-weight: 600; font-family: var(--mono); }
  .sort { display: inline-flex; align-items: center; gap: 6px; }
  .dir { display: grid; place-items: center; width: 28px; height: 28px; border: 1px solid var(--line); border-radius: var(--r); background: var(--panel); color: var(--muted); cursor: pointer; transition: color .15s, border-color .15s; }
  .dir:hover, .dir[aria-pressed="true"] { color: var(--ink); border-color: var(--accent); }
  .dir svg { transition: transform .2s; }
  .active { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; }
  .tag { display: inline-flex; align-items: center; gap: 4px; padding: 2px 6px 2px 10px; border-radius: 4px; border: 1px solid transparent; background: color-mix(in srgb, var(--ink) 8%, transparent); color: var(--ink); font: inherit; font-size: 12px; cursor: pointer; }
  .tag .x { color: var(--muted); padding: 0 3px; }
  .tag:hover .x { color: var(--bad); }
  .panel { position: absolute; top: calc(100% - 4px); left: 20px; z-index: 60; display: grid; grid-template-columns: repeat(3, minmax(220px, 1fr)); gap: 18px; max-width: 920px; box-shadow: 0 18px 40px rgba(0, 0, 0, .35); }
  .panel section { display: flex; flex-direction: column; gap: 8px; min-width: 0; }
  .panel .presets { grid-column: 1 / -1; border-top: 1px solid var(--line); padding-top: 12px; }
  .plist { display: flex; flex-wrap: wrap; gap: 6px; }
  .prow { display: inline-flex; align-items: center; border: 1px solid var(--line); border-radius: 4px; padding: 1px 4px 1px 2px; background: var(--panel2); }
  .prow.on { border-color: var(--accent); background: var(--accent-bg); }
  .pname { border: 0; background: none; color: var(--ink); font: inherit; font-size: 12.5px; padding: 3px 8px; cursor: pointer; }
  .prow .icon { border: 0; background: none; color: var(--faint); cursor: pointer; font-size: 13px; padding: 2px 5px; border-radius: 4px; }
  .prow .icon:hover { color: var(--ink); }
  .prow .star.def { color: var(--accent); }
  .psave { display: flex; gap: 6px; max-width: 420px; }
  .psave input { flex: 1; min-width: 0; border: 1px solid var(--line); background: var(--panel); color: var(--ink); border-radius: var(--r); padding: 5px 9px; font: inherit; font-size: 13px; }
  .presel { border: 1px solid var(--line); background: var(--panel); color: var(--ink); border-radius: var(--r); padding: 4px 8px; font: inherit; font-size: 12.5px; max-width: 200px; }
  .panel h3 { margin: 0 0 2px; font-size: 12px; color: var(--muted); font-weight: 600; }
  .panel label:not(.inline), .panel .lbl { display: flex; flex-direction: column; gap: 3px; font-size: 12px; color: var(--muted); }
  .panel select { width: 100%; }
  .panel .inline { display: inline-flex; align-items: center; gap: 6px; color: var(--ink); }
  .panel .close { align-self: flex-start; margin-top: auto; }
  @media (max-width: 900px) { .panel { grid-template-columns: 1fr; right: 20px; } }
  .seg { display: inline-flex; padding: 2px; border-radius: var(--r); background: color-mix(in srgb, var(--ink) 5%, transparent); border: 0; margin-top: 6px; width: fit-content; }
  .seg button { border: 0; background: none; padding: 3px 10px; border-radius: var(--r); cursor: pointer; color: var(--muted); font-size: 12.5px; }
  .seg button:hover { color: var(--ink); }
  .seg button.on { background: var(--panel); color: var(--ink); font-weight: 600; }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; flex-basis: 100%; }
  .chip { display: inline-flex; gap: 6px; align-items: center; padding: 3px 10px; border-radius: 4px; border: 1px solid var(--line); background: var(--panel); cursor: pointer; }
  .chip.on { background: var(--accent-bg); border-color: transparent; }
  .range { display: inline-flex; gap: 6px; align-items: center; font-size: 12px; color: var(--muted); }
  .range input[type="number"] { width: 72px; }
  .split { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 1fr); }
  /* the list (or the view) at the width set with the bar between them */
  /* never more than 42% of the page: in a narrow window the open song keeps the room */
  .split.open { grid-template-columns: minmax(0, min(var(--lw), 42%)) auto minmax(0, 1fr); }
  /* a narrow window: one at a time, the song open over the whole width (closing it brings the
     list back), or the list alone without the overview beside it */
  @container (max-width: 980px) {
    .split.open { grid-template-columns: minmax(0, 1fr); }
    .split.sheet > :global(:not(.pane)) { display: none; }
    .split.over > :global(:not(.viewcol)) { display: none; }
    .split.sheet > .pane { border-left: 0; }
  }
  .viewcol { min-width: 0; min-height: 0; display: flex; flex-direction: column; overflow: hidden; container-type: inline-size; }
  .pane { min-width: 0; min-height: 0; display: flex; flex-direction: column; border-left: 1px solid var(--line); background: var(--bg); }
  .solo { display: flex; justify-content: flex-end; padding: 4px 8px 0; flex: none; }
  .tabbar { display: flex; align-items: flex-end; gap: 2px; padding: 6px 8px 0; border-bottom: 1px solid var(--line); background: var(--panel2); overflow-x: auto; flex: none; }
  /* where a dragged tab will land */
  .tab.dropl { box-shadow: inset 2px 0 0 var(--ink); }
  .tab.dropr { box-shadow: inset -2px 0 0 var(--ink); }
  .tab { display: flex; align-items: center; gap: 6px; max-width: 200px; min-width: 90px; padding: 6px 6px 6px 12px; border-radius: 8px 8px 0 0; color: var(--muted); cursor: pointer; font-size: 12.5px; border: 1px solid transparent; border-bottom: 0; }
  .tab:hover { color: var(--ink); background: color-mix(in srgb, var(--line) 40%, transparent); }
  .tab.on { background: var(--bg); color: var(--ink); border-color: var(--line); font-weight: 600; margin-bottom: -1px; }
  .tt { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; flex: 1; }
  .tx { border: 0; background: none; color: var(--faint); cursor: pointer; font-size: 10px; padding: 2px 5px; border-radius: 5px; }
  .tx:hover { color: var(--ink); background: var(--line); }
  .tab.grouped { box-shadow: inset 0 2px 0 var(--gc); }
  .gchip { align-self: center; margin: 0 2px 4px 6px; border: 0; border-radius: 6px; padding: 2px 8px; font-size: 11.5px; font-weight: 600; cursor: pointer; white-space: nowrap;
    color: #fff; background: var(--gc); }
  .gchip:hover { filter: brightness(1.1); }
  .gn { opacity: .8; font-weight: 500; }
  .closeall { margin-left: auto; border: 0; background: none; color: var(--muted); cursor: pointer; padding: 6px 8px; white-space: nowrap; }
  .closeall:hover { color: var(--ink); }
  .sheet { flex: 1; min-height: 0; overflow: auto; }
  .item.sel { background: color-mix(in srgb, var(--ink) 8%, transparent); }
  .link { border: 0; background: none; color: var(--accent); cursor: pointer; padding: 0; }
  .list { overflow: auto; flex: 1; min-height: 0; padding: 6px 12px 40px; }
  .item { height: 57px; box-sizing: border-box; color: inherit; display: grid; grid-template-columns: auto minmax(0, 1fr) auto; align-items: center; gap: 2px 12px; padding: 8px 12px; border-bottom: 1px solid color-mix(in srgb, var(--line) 55%, transparent); border-radius: var(--r); }
  .item:hover { background: color-mix(in srgb, var(--ink) 4%, transparent); }
  .pb { position: absolute; inset: 0; display: grid; place-items: center; opacity: 0; transition: opacity .15s; }
  .item:hover .pb, .pb:focus-within, .pb:has(:global(.play.on)) { opacity: 1; }
  .pic { grid-row: span 2; position: relative; }
  .t { font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .m { font-size: 12px; color: var(--muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .r { text-align: right; display: flex; gap: 8px; justify-content: flex-end; align-items: center; }
  /* a row's flags: a coloured word, no fill (repeated on many rows, a filled tag shouted) */
  .pill { font-size: 11px; font-weight: 500; }
  .pill.nw { color: var(--muted); }
  .pill.cp { color: var(--fix); }
  .p2 { color: var(--lost); }
  .p3 { color: var(--bad); }
  .empty { padding: 40px; text-align: center; }
  .favb { border: 1px solid var(--line); background: var(--panel); color: var(--muted); border-radius: var(--r); padding: 3px 9px; cursor: pointer; font: inherit; font-size: 12.5px; margin-right: 6px; }
  .favb.on { color: #e0a526; border-color: #e0a526; background: color-mix(in srgb, #e0a526 12%, transparent); }
  .refine { display: flex; align-items: center; gap: 10px; padding: 6px 2px 0; }
  .refine a { font-weight: 600; }
</style>
