<script lang="ts">
  // One release: its cover, title, kind, date, and the tracklist in order (drag a track to
  // move it, add a song from the field below, play the reference renders one after another). Every
  // change is saved at once and undone by Ctrl+Z.
  import FavStar from "../lib/components/FavStar.svelte";
  import * as api from "../lib/api";
  import type { Release, SongItem } from "../lib/api";
  import { app } from "../lib/state.svelte";
  import { player } from "../lib/player.svelte";
  import { openSong } from "../lib/tabs.svelte";
  import Art from "../lib/components/Art.svelte";
  import Stage from "../lib/components/Stage.svelte";
  import PlayBtn from "../lib/components/PlayBtn.svelte";
  import { KIND_KEYS, kinds, countdown, daysUntil, kindLabel, longDate, minutes, summary } from "../lib/releases";
  import ReleasePack from "../lib/components/ReleasePack.svelte";
  import { dur } from "../lib/format";
  import { t } from "../lib/i18n/index.svelte";
  import BoardFiles from "../lib/components/BoardFiles.svelte";
  import RefList from "../lib/components/RefList.svelte";
  import PicturePicker from "../lib/components/PicturePicker.svelte";
  import Field from "../lib/components/Field.svelte";
  import { ago } from "../lib/format";
  import { dragSource, dropTarget } from "../lib/pdrag.svelte";
  import { dropZone, dropMessage } from "../lib/fileDrop";

  let { id }: { id: string } = $props();
  const r = $derived(app.releases.find((x) => x.id === id) ?? null);
  const s = $derived(r ? summary(r, app.songs) : null);

  async function save(patch: Partial<Release>) {
    if (!r) return;
    try {
      const [, st] = await app.track(api.releaseSave({ ...r, ...patch }));
      app.undo = st;
      if (st.label) app.say(st.label, { undo: true });
    } catch (e) {
      app.say(String(e), { error: true });
    }
  }
  // files dropped from Explorer on the board: a file of the projects or of a library shown
  // where it is, any other copied into Spool's folder
  let boardEl = $state<HTMLElement>();
  let boardOver = $state(false);
  $effect(() =>
    dropZone(() => boardEl, (on) => (boardOver = on), async (paths) => {
      if (!r) return;
      try {
        const [placed, res] = await api.releaseBoardDrop(paths);
        const fresh = placed.filter((p) => !r.board.includes(p));
        if (fresh.length) await save({ board: [...r.board, ...fresh] });
        const m = dropMessage(res);
        if (m.text) app.say(m.text, { error: m.error });
      } catch (e) {
        app.say(String(e), { error: true });
      }
    }),
  );
  // where the release is on the disk: the folder it was made from, else the one its songs share
  const where = $derived.by(() => {
    if (!r || !s) return "";
    if (r.folder) return r.folder;
    const dirs = s.present.map((x) => x.dir.split("/"));
    if (!dirs.length) return "";
    const common: string[] = [];
    for (let i = 0; dirs.every((d) => i < d.length && d[i] === dirs[0][i]); i++) common.push(dirs[0][i]);
    return common.join("/");
  });
  const reveal = () => api.reveal(where).catch((e) => app.say(String(e), { error: true }));
  async function remove() {
    // nothing on disk is touched, and Ctrl+Z gives it back: no question asked
    if (!r) return;
    try {
      app.undo = await api.releaseDelete(r.id);
      if (app.undo.label) app.say(app.undo.label, { undo: true });
      location.hash = "#/releases";
    } catch (e) {
      app.say(String(e), { error: true });
    }
  }

  // drag a track onto another to move it there
  let drag = $state<number | null>(null);
  let over = $state<number | null>(null);
  function drop(to: number) {
    if (!r || drag === null || drag === to) return reset();
    const songs = [...r.songs];
    const [m] = songs.splice(drag, 1);
    songs.splice(to, 0, m);
    reset();
    save({ songs });
  }
  const reset = () => ((drag = null), (over = null));
  const removeAt = (i: number) => r && save({ songs: r.songs.filter((_, j) => j !== i) });

  // add a song: a field that finds it by title, artist or folder
  let q = $state("");
  const norm = (x: string | null | undefined) => (x ?? "").normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();
  const found = $derived.by((): SongItem[] => {
    const n = norm(q.trim());
    if (!n || !r) return [];
    return app.songs.filter((x) => !x.archived && !r.songs.includes(x.id) && [x.title, x.artist, x.dir].some((v) => norm(v).includes(n))).slice(0, 8);
  });
  function add(sid: number) {
    if (!r) return;
    q = "";
    save({ songs: [...r.songs, sid] });
  }

  // play the reference renders one after another, from a track (the player bar then has
  // previous / next, and goes on to the next track by itself)
  function playFrom(i: number) {
    if (!s || !r) return;
    // a track with no render plays its project
    const ok = (x: SongItem | null | undefined): x is SongItem => !!x?.temoin || !!x?.rel;
    const tracks = s.tracks.filter(ok);
    const from = s.tracks.slice(i).find(ok);
    player.playQueue(tracks, Math.max(0, from ? tracks.indexOf(from) : 0), r.title);
  }
  const playable = $derived(s ? s.tracks.filter((x) => x?.temoin || x?.rel).length : 0);

  // "Ranger sur le disque": what would move is shown first, nothing moves before the click
  let arranging = $state(false);
  let parent = $state<string | null>(null);
  let plan = $state<import("../lib/api/bindings/ArrangePlan").ArrangePlan | null>(null);
  let planErr = $state("");
  let moving = $state(false);
  $effect(() => {
    if (!arranging || !app.physical || !r) return;
    void app.version;
    planErr = "";
    api.releaseArrangePlan(r.id, parent).then((p) => (plan = p)).catch((e) => ((plan = null), (planErr = String(e))));
  });
  async function pickParent() {
    const f = await api.pickFolder(t("releases.page.pickParent")).catch(() => null);
    if (f) parent = f;
  }
  async function arrange() {
    if (!r) return;
    moving = true;
    const res = await app.fileAct(api.releaseArrange(r.id, parent));
    moving = false;
    if (res) {
      const left = res.skipped.length;
      if (left)
        app.say(
          t("releases.page.arranged", {
            done: t("releases.page.arrangedDone", { n: res.done.length }),
            left: t("releases.page.arrangedLeft", { n: left }),
            why: res.skipped.map((x) => x.why).join(", "),
          }),
          { undo: true },
        );
      arranging = false;
      parent = null;
    }
  }
  const physOff = $derived(t("releases.page.physOff").split("{link}"));

  // its picture: any the app shows (a track's cover, a picture of its board or of the songs'
  // folders), or one from the disk (copied into Spool's data folder)
  let picking = $state(false);
  const candidates = $derived(
    !r || !s
      ? []
      : [
          ...s.present.filter((x) => x.cover).map((x) => ({ path: x.cover!, label: x.title ?? "" })),
          ...r.board.filter((p) => /\.(png|jpe?g|webp|gif|bmp|avif)$/i.test(p)).map((p) => ({ path: p, label: p.split("/").pop() ?? p })),
        ],
  );
  const setCover = (path: string) => save({ cover: path });
  const uploadCover = async (f: File) => save({ cover: await api.pictureAdd(f) });
  // collaborators for every track at once: the field shows those on all of them; written,
  // the ones added go on every track and the ones taken away leave every track (each track's
  // own others stay). One undo.
  const split = (v: string | null | undefined) => (v ?? "").split(",").map((x) => x.trim()).filter(Boolean);
  const lc = (x: string) => x.toLowerCase();
  const commonFt = $derived.by(() => {
    const ts = s?.present ?? [];
    if (!ts.length) return [];
    const [first, ...rest] = ts.map((x) => split(x.ft));
    return first.filter((n) => rest.every((l) => l.some((m) => lc(m) === lc(n))));
  });
  const ftOpts = $derived(
    [...new Set([...app.songs.map((x) => x.artist), ...app.songs.flatMap((x) => split(x.ft)), ...(app.config?.artists ?? [])].map((x) => (x ?? "").trim()).filter(Boolean))]
      .filter((n) => lc(n) !== lc(r?.artist ?? ""))
      .sort((x, y) => x.localeCompare(y)),
  );
  function setFtAll(v: string) {
    if (!s || !r) return;
    const want = split(v);
    const gone = commonFt.filter((n) => !want.some((m) => lc(m) === lc(n))).map(lc);
    const edits: [number, Record<string, unknown>][] = [];
    for (const tk of s.present) {
      const own = split(tk.ft).filter((n) => !gone.includes(lc(n)));
      for (const n of want) if (!own.some((m) => lc(m) === lc(n))) own.push(n);
      const ft = own.join(", ");
      if (ft !== split(tk.ft).join(", ")) edits.push([tk.id, { ft }]);
    }
    if (!edits.length) return;
    for (const [id, body] of edits) app.showEdit(id, body);
    void app.act(api.songsEdit(edits, t("releases.page.ftUndo", { n: edits.length, title: r.title })));
  }
  // its notes, saved when left
  const saveNotes = (v: string) => r && v.trim() !== r.notes.trim() && save({ notes: v.trim() });
</script>

{#if !r || !s}
  <div class="page"><p class="muted">{t("releases.page.gone")} <a href="#/releases">{t("releases.page.all")}</a></p></div>
{:else}
  <div class="page">
    <a class="back small" href="#/releases">{t("releases.page.back")}</a>
    <header class="hero" data-release={r.id}>
      <button class="cv" data-media={s.cover ?? undefined} data-kind="image" title={t("releases.page.changeCover")} aria-label={t("releases.page.changeCover")} onclick={() => (picking = true)}>
        <Art title={r.title} cover={s.cover} size="100%" radius={12} />
        <span class="edit">{s.cover ? t("releases.page.changeCover") : t("releases.page.addCover")}</span>
      </button>
      <div class="meta">
        <div class="kindrow">
          <select class="kind" value={r.kind} onchange={(e) => save({ kind: e.currentTarget.value })}>
            {#each kinds() as [k, l]}<option value={k}>{l}</option>{/each}
          </select>
          <FavStar kind="release" id={r.id} label={r.title} sub={r.artist ?? ""} size={17} />
          <span class="small muted">{t("releases.nTracks", { n: s.count })}{s.seconds ? ` · ${minutes(s.seconds)}` : ""}</span>
        </div>
        <input class="title" value={r.title} onchange={(e) => save({ title: e.currentTarget.value })} aria-label={t("releases.page.titleLabel")} />
        <input class="artist" value={r.artist} placeholder={t("releases.page.artist")} onchange={(e) => save({ artist: e.currentTarget.value })} aria-label={t("releases.page.artist")} />
        {#if s.present.length}
          <div class="ftrow small" title={t("releases.page.ftTip")}>
            <Field multi value={commonFt.join(", ")} placeholder={t("releases.page.ftPh")} options={ftOpts} save={setFtAll} />
          </div>
        {/if}
        <div class="daterow">
          <label class="small muted dl">{t("releases.page.date")} <input type="date" value={r.date ?? ""} onchange={(e) => save({ date: e.currentTarget.value || null })} /></label>
          {#if r.date}<span class="cd" class:soon={(daysUntil(r.date) ?? 0) > 1 && s.todo.length}>{countdown(r.date)}</span>{/if}
        </div>
        <div class="prog"><b style:width="{Math.round(s.progress * 100)}%" class:warn={s.blocked > 0}></b></div>
        <p class="small" class:muted={!s.todo.length}>
          {#if s.todo.length}{t("releases.page.todo", { list: s.todo.join(", ") })}{:else if s.count}{r.date ? t("releases.page.allReadyFor", { date: longDate(r.date) }) : t("releases.page.allReady")}{:else}{t("releases.page.addBelow")}{/if}
        </p>
        <div class="acts">
          <button class="btn sm primary" disabled={!playable} onclick={() => playFrom(0)}>{KIND_KEYS.includes(r.kind) ? t(`releases.page.listen.${r.kind}`) : t("releases.page.listen.other", { kind: kindLabel(r.kind) })}</button>
          <button class="btn sm" class:on={arranging} onclick={() => (arranging = !arranging)} title={t("releases.page.arrangeTitle")}>{t("releases.page.arrange")}...</button>
          {#if where}<button class="btn sm" onclick={reveal} title={t("releases.page.revealTip", { folder: where })}>{t("releases.page.reveal")}</button>{/if}
          <button class="btn sm" onclick={remove}>{t("releases.page.delete")}</button>
        </div>
        {#if arranging}
          <div class="arr">
            {#if !app.physical}
              <p class="small">{physOff[0]}<a href="#/settings">{t("releases.page.settingsLink")}</a>{physOff[1] ?? ""}</p>
            {:else if planErr}
              <p class="small err">{planErr}</p>
            {:else if plan}
              <p class="small"><b>{t("releases.page.previewNote")}</b></p>
              {#if !plan.moves.length}
                <p class="small">{plan.already ? t("releases.page.nothingAlready", { target: plan.target }) : t("releases.page.nothingCant")}</p>
              {:else}
                <p class="small">{t(plan.exists ? "releases.page.movesExisting" : "releases.page.movesNew", { n: plan.moves.length })}</p>
                <code class="tgt">{plan.target}</code>
                <ul class="mv small muted">{#each plan.moves as m (m)}<li>{m.split("/").pop()}</li>{/each}</ul>
              {/if}
              {#if plan.already && plan.moves.length}<p class="small faint">{t("releases.page.already", { n: plan.already })}</p>{/if}
              {#if plan.skipped.length}<p class="small faint">{t("releases.page.stay", { list: plan.skipped.map((x) => `${x.src.split("/").pop()} (${x.why})`).join(", ") })}</p>{/if}
              {#if plan.moves.length}<p class="small muted">{t("releases.page.whatHappens")}</p>{/if}
              <p class="small faint">{t("releases.page.checked")}</p>
              <div class="acts">
                {#if plan.moves.length}<button class="btn sm primary" disabled={moving} onclick={arrange}>{moving ? t("releases.page.arranging") : t("releases.page.arrangeNowN", { n: plan.moves.length })}</button>{/if}
                <button class="btn sm" onclick={pickParent}>{t("releases.page.otherFolder")}</button>
                {#if parent}<button class="link small" onclick={() => (parent = null)}>{t("releases.page.suggested")}</button>{/if}
              </div>
            {:else}<p class="small faint">{t("releases.page.computing")}</p>{/if}
          </div>
        {/if}
      </div>
    </header>

    {#if picking}
      <PicturePicker title={t("releases.page.coverPick", { title: r.title })} current={s.cover} {candidates} songs={s.present.map((x) => x.id)}
        pick={setCover} upload={uploadCover} reset={r.cover ? { label: t("releases.page.coverBack"), run: () => save({ cover: null }) } : null} close={() => (picking = false)} />
    {/if}

    <div class="body">
    <div class="left">
    <section class="tl" aria-label={t("releases.page.tracks")}>
      <div class="tk th small faint" aria-hidden="true">
        <span></span><span>#</span><span></span><span>{t("releases.page.col.title")}</span><span class="c-style">{t("releases.page.col.style")}</span><span class="c-k">{t("releases.page.col.key")}</span>
        <span class="r c-k">{t("releases.page.col.tempo")}</span><span></span><span>{t("releases.page.col.stage")}</span><span class="c-k"></span><span class="c-mod">{t("releases.page.col.saved")}</span><span class="r">{t("releases.page.col.len")}</span><span></span>
      </div>
      {#each s.tracks as tk, i (i + ":" + (r.songs[i] ?? "x"))}
        <div class="tk" data-release={r.id} data-track={i} class:over={over === i && drag !== i} class:dragging={drag === i} role="listitem"
          use:dragSource={{ kind: "track", data: { release: r.id, i }, label: tk?.title ?? "" }}
          use:dropTarget={{
            accept: (it) => it.kind === "track" && (it.data as { release: string }).release === r!.id,
            over: (it) => { drag = (it.data as { i: number }).i; over = i; },
            leave: () => { if (over === i) over = null; },
            drop: () => drop(i),
          }}>
          <span class="grip" title={t("releases.page.grip")}>⋮⋮</span>
          <span class="n">{i + 1}</span>
          {#if tk}
            <Art title={tk.title} cover={tk.cover} size={36} radius={6} />
            <a class="tt" href="#/song/{tk.id}" onclick={() => openSong(tk.id)}>{tk.title}<span class="small muted">{[tk.artist, tk.ft ? "ft. " + tk.ft : ""].filter(Boolean).join(" ")}</span></a>
            <span class="small muted ell c-style" title={tk.style ?? ""}>{tk.style ?? ""}</span>
            <span class="small c-k">{tk.key ?? ""}</span>
            <span class="small r num c-k">{tk.tempo ? Math.round(tk.tempo) : ""}</span>
            <span class="pb">{#if tk.temoin}<PlayBtn sid={tk.id} title={tk.title ?? ""} size={26} play={() => playFrom(i)} />{:else}<span class="small faint" title={t("releases.page.noRenderTitle")}>{t("releases.page.noRender")}</span>{/if}</span>
            <Stage stage={tk.stage} />
            <span class="sev c-k">{#if tk.sev >= 3}<span class="bad small">{t("releases.page.bad")}</span>{:else if tk.sev === 2}<span class="lost small">{t("releases.page.lost")}</span>{/if}</span>
            <span class="small faint c-mod" title={tk.mtime ? new Date(tk.mtime * 1000).toLocaleString() : ""}>{ago(tk.mtime)}</span>
            <span class="d small muted">{Number(tk.len) ? dur(Number(tk.len)) : ""}</span>
          {:else}
            <span></span><span class="tt faint gone">{t("releases.page.missing")}</span>
          {/if}
          <button class="x" onclick={() => removeAt(i)} title={t("releases.page.removeTitle")} aria-label={t("releases.page.remove")}>✕</button>
        </div>
      {/each}
      <div class="add">
        <input type="text" bind:value={q} placeholder={t("releases.page.addPh")} onkeydown={(e) => e.key === "Enter" && found[0] && add(found[0].id)} />
        {#if found.length}
          <div class="res">
            {#each found as f (f.id)}
              <button onclick={() => add(f.id)}><Art title={f.title} cover={f.cover} size={26} radius={5} /><b>{f.title}</b><span class="small muted">{f.artist ?? ""} · {f.dir.split("/").pop()}</span></button>
            {/each}
          </div>
        {/if}
      </div>
    </section>
    {#if r.folder}<p class="small faint">{t("releases.page.fromFolder", { folder: r.folder })}</p>{/if}
    {#if app.config?.production_chain}<ReleasePack {r} {save} />{/if}
    </div>
    <aside class="side">
      <section class="card">
        <h2>{t("releases.page.notes")}</h2>
        <textarea rows="4" value={r.notes} placeholder={t("releases.page.notesPh")} onblur={(e) => saveNotes(e.currentTarget.value)}></textarea>
      </section>
      <section class="card"><RefList kind="release" key={r.id} /></section>
      <section class="card board" class:over={boardOver} bind:this={boardEl}>
        <h2>{t("releases.page.board")}</h2>
        {#if r.board?.length}
          <BoardFiles files={r.board.map((p) => ({ path: p }))} remove={(p) => save({ board: r.board.filter((x) => x !== p) })} />
        {:else}<p class="small faint">{t("releases.page.boardHint")}</p>{/if}
      </section>
    </aside>
    </div>
  </div>
{/if}

<style>
  .page { padding: 18px 28px 60px; container-type: inline-size; }
  .body { display: grid; grid-template-columns: minmax(0, 1fr) 340px; gap: 22px; align-items: start; }
  .left { min-width: 0; container-type: inline-size; }
  .side { display: flex; flex-direction: column; gap: 14px; min-width: 0; }
  .side h2 { font-size: 14px; margin: 0 0 6px; }
  .side textarea { width: 100%; box-sizing: border-box; resize: vertical; font: inherit; }
  /* the side column only when the tracklist keeps room for every column */
  @container (max-width: 1440px) { .body { grid-template-columns: minmax(0, 1fr); } }
  .back { color: var(--muted); }
  .hero { display: grid; grid-template-columns: 200px minmax(0, 1fr); gap: 24px; margin: 12px 0 22px; align-items: start; }
  .cv { position: relative; display: block; padding: 0; border: 0; background: none; cursor: pointer; border-radius: var(--radius); overflow: hidden; }
  .cv .edit { position: absolute; inset: auto 0 0 0; padding: 8px 0; font-size: 12px; font-weight: 600; color: #fff; text-align: center; background: rgba(0, 0, 0, .55); opacity: 0; transition: opacity .15s; }
  .cv:hover .edit, .cv:focus-visible .edit { opacity: 1; }
  .meta { display: flex; flex-direction: column; gap: 6px; min-width: 0; }
  .kindrow, .daterow { display: flex; gap: 12px; align-items: center; flex-wrap: wrap; }
  .kind { font-size: 12px; padding: 2px 6px; }
  .title { font-size: 28px; font-weight: 700; border: 1px solid transparent; background: none; padding: 2px 6px; margin-left: -7px; border-radius: var(--r); color: var(--ink); }
  .artist { font-size: 15px; border: 1px solid transparent; background: none; padding: 2px 6px; margin-left: -7px; border-radius: var(--r); color: var(--muted); }
  .title:hover, .artist:hover, .title:focus, .artist:focus { border-color: var(--line); background: var(--panel); }
  .ftrow { color: var(--muted); }
  .dl { display: inline-flex; align-items: center; gap: 8px; }
  .cd { font-size: 12px; padding: 2px 9px; border-radius: 4px; background: var(--accent-bg); }
  .cd.soon { background: color-mix(in srgb, var(--lost) 22%, transparent); }
  .prog { height: 6px; border-radius: 6px; background: var(--line); overflow: hidden; max-width: 420px; margin-top: 6px; }
  .prog b { display: block; height: 100%; background: var(--ok); }
  .prog b.warn { background: var(--lost); }
  .meta p { margin: 2px 0 0; }
  .acts { display: flex; gap: 8px; margin-top: 8px; align-items: center; flex-wrap: wrap; }
  .btn.on { border-color: var(--accent); background: var(--accent-bg); }
  .arr { margin-top: 10px; padding: 12px 14px; border-radius: var(--r); border: 1px solid var(--line); background: var(--panel); max-width: 640px; }
  .arr p { margin: 0 0 6px; }
  .tgt { display: block; font-family: ui-monospace, monospace; font-size: 12px; word-break: break-all; margin: 2px 0 6px; }
  .mv { margin: 0 0 6px; padding-left: 18px; max-height: 140px; overflow: auto; }
  .err { color: var(--bad); }
  .link { border: 0; background: none; color: var(--accent); cursor: pointer; padding: 0; }
  .tl { display: flex; flex-direction: column; border-top: 1px solid var(--line); }
  .tk { display: grid; grid-template-columns: 16px 22px 36px minmax(180px, 1fr) minmax(0, 120px) 40px 40px 70px 104px 112px 84px 44px 24px; gap: 10px; align-items: center; padding: 7px 8px; border-bottom: 1px solid var(--line); border-radius: 6px; }
  .th { padding-top: 4px; padding-bottom: 4px; }
  .th:hover { background: none; }
  .r { text-align: right; }
  .num { font-variant-numeric: tabular-nums; }
  .ell { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .tt.gone { grid-column: 4 / -2; font-weight: 400; color: var(--faint); }
  @container (max-width: 1040px) { .tk { grid-template-columns: 16px 22px 36px minmax(160px, 1fr) 40px 40px 70px 104px 112px 44px 24px; } .c-style, .c-mod { display: none; } }
  @container (max-width: 760px) { .tk { grid-template-columns: 16px 22px 36px minmax(0, 1fr) 70px 104px 44px 24px; } .c-style, .c-mod, .c-k { display: none; } }
  .tk:hover { background: color-mix(in srgb, var(--line) 35%, transparent); }
  .tk.over { box-shadow: inset 0 2px 0 var(--accent); }
  .board.over { outline: 2px dashed var(--accent); outline-offset: -2px; }
  .tk.dragging { opacity: .4; }
  .grip { color: var(--faint); cursor: grab; font-size: 11px; letter-spacing: -2px; }
  .n { color: var(--faint); text-align: right; font-variant-numeric: tabular-nums; }
  .tt { display: flex; flex-direction: column; min-width: 0; color: var(--ink); font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .tt span { font-weight: 400; }
  .bad { color: var(--bad); } .lost { color: var(--lost); }
  .d { text-align: right; font-variant-numeric: tabular-nums; }
  .x { border: 0; background: none; color: var(--faint); cursor: pointer; border-radius: 5px; padding: 3px; opacity: 0; }
  .tk:hover .x { opacity: 1; }
  .x:hover { color: var(--ink); background: var(--line); }
  .add { position: relative; margin-top: 10px; max-width: 520px; }
  .add input { width: 100%; }
  .res { position: absolute; top: 40px; left: 0; right: 0; z-index: 20; background: var(--panel); border: 1px solid var(--line); border-radius: var(--r); padding: 4px; box-shadow: 0 14px 30px rgba(0, 0, 0, .3); }
  .res button { display: grid; grid-template-columns: 26px auto minmax(0, 1fr); gap: 10px; align-items: center; width: 100%; border: 0; background: none; padding: 5px 8px; border-radius: var(--r); cursor: pointer; text-align: left; color: var(--ink); }
  .res button:hover { background: var(--accent-bg); }
  .res span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
