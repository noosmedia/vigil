<script lang="ts">
  import Beacon from '../components/Beacon.svelte'
  import Drift from '../components/Drift.svelte'
  import { fly, fade } from 'svelte/transition'
  import { invoke } from '@tauri-apps/api/core'
  import SceneFeld from '../components/SceneFeld.svelte'
  import SceneOrbit from '../components/SceneOrbit.svelte'
  import SceneTerminal from '../components/SceneTerminal.svelte'
  import SceneBlueprint from '../components/SceneBlueprint.svelte'
  import type { SceneMode } from '../components/scene'
  import Icon from '../components/Icon.svelte'
  import Num from '../components/Num.svelte'
  import { ask } from '../components/Confirm.svelte'
  import { app } from '../lib/store.svelte'
  import { bytes, clock, dateTime, duration, kindLabel, nextRun, relative } from '../lib/format'
  import { i18n, isMac, loc, t, tn } from '../lib/i18n.svelte'
  import { toasts } from '../lib/toast.svelte'
  import { isHint, type HelperResult, type Segment } from '../lib/types'

  const status = $derived(app.status)
  const tone = $derived(status === 'threat' ? 'threat' : status === 'warn' || status === 'paused' ? 'warn' : status === 'setup' || status === 'loading' ? 'neutral' : 'safe')
  const job = $derived(app.job)
  const snap = $derived(app.snap)
  const look = $derived(snap?.settings.look ?? 'feld')
  const scanning = $derived(status === 'scanning' || status === 'counting' || status === 'paused')

  // Fortschritt der laufenden Prüfung
  const progress = $derived(job && job.total > 0 ? Math.min(1, job.scanned / job.total) : 0)
  const percent = $derived(Math.floor(progress * 100))

  let now = $state(Date.now())
  $effect(() => {
    const id = setInterval(() => (now = Date.now()), 1000)
    return () => clearInterval(id)
  })

  // Tempo aus den letzten Sekunden (gleitend), damit die Restzeit ruhig bleibt
  let samples: { at: number; n: number }[] = []
  let rate = $state(0)
  $effect(() => {
    const j = job
    if (!j || j.phase !== 'scanning') {
      samples = []
      if (!j || j.phase !== 'paused') rate = 0
      return
    }
    samples.push({ at: Date.now(), n: j.scanned })
    samples = samples.filter((s) => Date.now() - s.at < 12000)
    if (samples.length > 1) {
      const a = samples[0]
      const b = samples[samples.length - 1]
      rate = b.at > a.at ? ((b.n - a.n) * 1000) / (b.at - a.at) : rate
    }
  })
  const remaining = $derived(rate > 0 && job ? (job.total - job.scanned) / rate : NaN)

  const sceneMode = $derived<SceneMode>(status === 'paused' || status === 'counting' ? status : 'scanning')

  const segments = $derived<Segment[]>(job?.segments ?? [])
  const segLabels = $derived(segments.map((s) => loc(s, 'label')))
  const currentSeg = $derived(segments[job?.segmentIndex ?? 0] ? segLabels[job?.segmentIndex ?? 0] : null)
  // Nur echte Bedrohungen werden in Bildern rot markiert
  const threatPaths = $derived([...app.openThreats.filter((o) => !o.hint).map((o) => o.threat.path), ...(job?.threats ?? []).filter((x) => !isHint(x)).map((x) => x.path)])
  const jobThreats = $derived(job ? job.threats.filter((x) => !isHint(x)).length : 0)

  const word = $derived(
    status === 'threat'
      ? tn('status.threat', app.threatCount)
      : t(`status.${status}`),
  )

  const sentence = $derived.by(() => {
    const kind = job ? kindLabel(job.kind) : ''
    switch (status) {
      case 'loading':
        return app.loadError ? t('overview.loadError', { e: app.loadError }) : t('overview.loading')
      case 'setup':
        return t('overview.setup')
      case 'counting':
        return t('overview.counting', { kind, n: new Intl.NumberFormat(i18n.locale).format(job!.total) })
      case 'scanning':
        return t(job!.trigger === 'schedule' ? 'overview.scanningScheduled' : 'overview.scanning', { kind })
      case 'paused':
        return t('overview.paused', { kind })
      case 'busy':
        return t('overview.busy', { kind })
      case 'threat':
        return t('overview.threat')
      case 'warn':
        return app.problems[0] ?? t('overview.warnFallback')
      default: {
        const last = app.lastScan
        if (!last) return t('overview.noScan')
        // Nur was noch offen ist: erledigte oder gelöschte Funde zählen nicht mehr
        const threats = app.threatCount
        const hints = app.hintCount
        const result = [threats ? tn('overview.findings', threats) : t('overview.noFindings'), hints ? tn('overview.hints', hints) : ''].filter(Boolean).join(', ')
        return t('overview.lastScan', { when: relative(last.finishedAt ?? last.startedAt, now), result })
      }
    }
  })

  const next = $derived.by(() => {
    const c = snap?.config
    if (!c) return null
    const runs = (['quick', 'full'] as const)
      .map((k) => ({ k, at: nextRun(c.schedule[k]) }))
      .filter((r) => r.at)
      .sort((a, b) => a.at!.getTime() - b.at!.getTime())
    return runs[0] ?? null
  })

  const systemWarnings = $derived(snap?.system?.items.filter((i) => i.status === 'warn' || i.status === 'critical').length ?? 0)

  // Terminal-Look: die letzten geprüften Pfade als mitlaufendes Protokoll
  let log = $state<string[]>([])
  $effect(() => {
    const c = job?.current
    if (look === 'terminal' && scanning && c && log[log.length - 1] !== c) log = [...log, c].slice(-7)
    if (!scanning) log = []
  })

  async function cancel() {
    if (await ask(t('overview.cancelTitle'), t('overview.cancelText'), t('overview.cancelConfirm'), true)) app.startJob('cancel')
  }

  // macOS: Helfer, ClamAV und Dienst aus der App heraus einrichten (macOS fragt nach dem Passwort)
  let settingUp = $state(false)
  async function macSetup() {
    settingUp = true
    try {
      const r = await invoke<HelperResult>('mac_setup')
      if (r.ok) toasts.show('success', r.message)
      else if (r.message) toasts.show('error', t('overview.setupFailed'), r.message)
    } catch (e) {
      toasts.show('error', t('overview.setupFailed'), String(e))
    } finally {
      settingUp = false
    }
  }

  async function copySetup() {
    if (!snap?.setupCommand) return
    await navigator.clipboard.writeText(snap.setupCommand)
    toasts.show('success', t('overview.copied'))
  }

  async function pickFolder() {
    try {
      const picked = await invoke<string[] | null>('pick_folders')
      if (picked && picked.length) app.startJob('custom', picked)
    } catch (e) {
      toasts.show('error', t('overview.folderFailed'), String(e))
    }
  }

  function shortPath(p: string) {
    if (!p) return '…'
    return p.length > 96 ? `…${p.slice(-95)}` : p
  }
</script>

<section class="overview {tone}" class:scanning in:fade={{ duration: 180 }}>
  <div class="hero">
    {#if scanning}
      <div class="live" in:fade={{ duration: 300 }}>
        {#if look === 'orbit'}
          <SceneOrbit mode={sceneMode} {progress} {segments} segmentIndex={job?.segmentIndex} scanned={job?.scanned} threats={app.threatCount || jobThreats} pulse={app.pulse} labels={segLabels} />
        {:else if look === 'terminal'}
          <SceneTerminal mode={sceneMode} {progress} {segments} segmentIndex={job?.segmentIndex} scanned={job?.scanned} threats={app.threatCount || jobThreats} pulse={app.pulse} labels={segLabels} />
        {:else if look === 'blaupause'}
          <SceneBlueprint mode={sceneMode} {progress} {segments} segmentIndex={job?.segmentIndex} scanned={job?.scanned} threats={app.threatCount || jobThreats} pulse={app.pulse} labels={segLabels} {threatPaths} />
        {:else}
          <SceneFeld mode={sceneMode} {progress} {segments} segmentIndex={job?.segmentIndex} scanned={job?.scanned} threats={jobThreats} pulse={app.pulse} labels={segLabels} />
        {/if}
      </div>
    {:else}
      <div class="landscape" class:quiet={look !== 'feld'} aria-hidden="true">
        <Drift />
      </div>
      <div class="beacon">
        <Beacon {look} {status} pulse={app.pulse} />
      </div>
    {/if}

    <div class="status">
      <div class="eyebrow"><span></span>{scanning && job ? kindLabel(job.kind) : t('overview.protection')}</div>
      <h1 class="word display" aria-live="polite">
        {#key word}<span>{word}</span>{/key}
      </h1>
      <p class="sentence">{sentence}</p>

      {#if status === 'warn' && app.problems.length > 1}
        <ul class="problems" in:fade>
          {#each app.problems.slice(1, 4) as p}<li>{p}</li>{/each}
        </ul>
      {/if}

      {#if status === 'setup' && isMac}
        <div class="setup" in:fly={{ y: 10, duration: 400, delay: 300 }}>
          <button class="btn primary" class:busy={settingUp} disabled={settingUp} onclick={macSetup}><Icon name="shield" size={16} />{t('overview.setupNow')}</button>
        </div>
      {/if}

      {#if status === 'setup' && snap?.setupCommand}
        <div class="setup" in:fly={{ y: 10, duration: 400, delay: 300 }}>
          <code class="mono">{snap.setupCommand}</code>
          <button class="btn small" onclick={copySetup}><Icon name="copy" size={14} />{t('overview.copy')}</button>
        </div>
      {/if}

      {#if look === 'terminal' && log.length}
        <ol class="log mono">
          {#each log as line, i (line + i)}
            <li in:fly={{ y: 8, duration: 200 }}><span>scan</span> {line}</li>
          {/each}
        </ol>
      {/if}
      <div class="actions">
        {#if scanning}
          {#if status !== 'counting'}
            <button class="btn" class:busy={app.pending['pause']} onclick={() => app.togglePause()}>
              <Icon name={status === 'paused' ? 'play' : 'pause'} size={14} />{status === 'paused' ? t('overview.actions.resume') : t('overview.actions.pause')}
            </button>
          {/if}
          <button class="btn danger" onclick={cancel}><Icon name="stop" size={16} />{t('overview.actions.cancel')}</button>
        {:else if status === 'setup'}
          <span class="hint">{t('overview.actions.afterSetup')}</span>
        {:else}
          {#if status === 'threat'}
            <button class="btn primary" onclick={() => (app.page = 'findings')}><Icon name="alert" size={17} />{t('overview.actions.viewFindings')}</button>
          {:else if status === 'warn'}
            <button class="btn primary" onclick={() => (app.page = 'system')}><Icon name="shield" size={17} />{t('overview.actions.toSystem')}</button>
          {/if}
          <button class="btn" class:primary={status !== 'threat' && status !== 'warn'} class:busy={app.pending['job:quick'] || status === 'busy'} onclick={() => app.startScan('quick')}>
            <Icon name="bolt" size={18} />{t('overview.actions.quick')}
          </button>
          <button class="btn" class:busy={app.pending['job:full']} onclick={() => app.startScan('full')}><Icon name="scan" size={17} />{t('overview.actions.full')}</button>
          <button class="btn" onclick={pickFolder}><Icon name="folder" size={17} />{t('overview.actions.folder')}</button>
        {/if}
      </div>
    </div>
  </div>

  {#if scanning && job}
    <aside class="meter" in:fade={{ duration: 240 }}>
      <div class="pct mono">
        {#if status === 'counting'}··{:else}<Num value={percent} duration={400} />{/if}<small>%</small>
      </div>
      <div class="bar" role="progressbar" aria-label={word} aria-valuenow={status === 'counting' ? undefined : percent} class:counting={status === 'counting'}><span style="transform: scaleX({progress})"></span></div>
      <dl>
        {#if currentSeg}
          <div><dt>{t('overview.meter.area')}</dt>
          <dd class="mono seg" data-tip={segments[job.segmentIndex ?? 0]?.path}>{currentSeg}</dd></div>
        {/if}
        <div><dt>{t('overview.meter.files')}</dt>
        <dd class="mono"><Num value={job.scanned} duration={350} /> <span>/ {job.counted ? new Intl.NumberFormat(i18n.locale).format(job.total) : '…'}</span></dd></div>
        <div><dt>{t('overview.meter.data')}</dt>
        <dd class="mono">{bytes(job.bytes)}</dd></div>
        <div><dt>{t('overview.meter.speed')}</dt>
        <dd class="mono">{rate > 0 ? t('overview.meter.perSecond', { n: new Intl.NumberFormat(i18n.locale).format(Math.round(rate)) }) : '…'}</dd></div>
        <div><dt>{t('overview.meter.remaining')}</dt>
        <dd class="mono">{status === 'paused' ? t('status.paused') : isFinite(remaining) ? t('overview.meter.about', { d: duration(remaining) }) : '…'}</dd></div>
        <div><dt>{t('overview.meter.skipped')}</dt>
        <dd class="mono">{new Intl.NumberFormat(i18n.locale).format(job.skipped)}</dd></div>
        {#if jobThreats}
          <div><dt class="hot">{t('overview.meter.findings')}</dt>
          <dd class="mono hot"><Num value={jobThreats} /></dd></div>
        {/if}
      </dl>
      <div class="ticker mono" data-tip={job.current}>
        <span class="label">{t('overview.now')}</span>
        {#key job.current}<span class="path" in:fade={{ duration: 120 }}>{shortPath(loc(job, 'current') || job.current)}</span>{/key}
      </div>
    </aside>
    <p class="hint">{t('overview.actions.background')}</p>
  {:else}
    <h2>{t('overview.details')}</h2>
    <div class="band stagger">
      {#snippet cardIcon(name: string)}
        <span class="cell-top">
          <span class="glyph"><Icon {name} size={20} /></span>
          <Icon name="diagonal" size={16} />
        </span>
      {/snippet}
      <button type="button" class="cell" style="--i: 0" onclick={() => app.goTo('scan')} data-tip={snap?.signatures ? t('nav.sigTitle', { v: snap.signatures.version, date: snap.signatures.date ? dateTime(snap.signatures.date) : '' }) : t('nav.scan')}>
        {@render cardIcon('database')}
        <span class="caption">{t('overview.band.signatures')}</span>
        <span class="val" class:hot={app.signaturesStale}>{snap?.signatures ? relative(snap.signatures.checkedAt ?? snap.signatures.date, now) : t('time.unknown')}</span>
        <span class="sub">{snap?.signatures ? t('overview.band.sigFrom', { when: relative(snap.signatures.date, now) }) : t('overview.band.noClam')}</span>
      </button>
      <button type="button" class="cell" style="--i: 1" onclick={() => app.goTo('history')} data-tip={t('overview.band.open', { page: t('nav.history') })}>
        {@render cardIcon('history')}
        <span class="caption">{t('overview.band.lastScan')}</span>
        <span class="val">{app.lastScan ? relative(app.lastScan.finishedAt ?? app.lastScan.startedAt, now) : t('time.never')}</span>
        <span class="sub">{app.lastScan ? t('overview.band.lastScanSub', { kind: kindLabel(app.lastScan.kind), n: new Intl.NumberFormat(i18n.locale).format(app.lastScan.scanned) }) : t('overview.band.recommendQuick')}</span>
      </button>
      <button type="button" class="cell" style="--i: 2" onclick={() => app.goTo('settings', 'schedule')} data-tip={t('overview.band.open', { page: t('nav.settings') })}>
        {@render cardIcon('calendar')}
        <span class="caption">{t('overview.band.nextScan')}</span>
        <span class="val">{next ? relative(next.at!.toISOString(), now) : t('overview.band.notPlanned')}</span>
        <span class="sub">{next ? t('overview.band.nextSub', { kind: kindLabel(next.k), time: clock(next.at!.toISOString()) }) : t('overview.band.planHint')}</span>
      </button>
      <button type="button" class="cell" style="--i: 3" onclick={() => app.goTo('settings', 'watcher')} data-tip={t('overview.band.open', { page: t('nav.settings') })}>
        {@render cardIcon('download')}
        <span class="caption">{t('overview.band.watcher')}</span>
        <span class="val">{snap?.watcherActive ? t('overview.band.watching') : t('overview.band.off')}</span>
        <span class="sub file" data-tip={snap?.watcherLast?.path}>
          {#if snap?.watcherLast}{snap.watcherLast.path.split(/[\\/]/).pop()}: {snap.watcherLast.verdict === 'clean' ? t('overview.band.clean') : snap.watcherLast.verdict === 'infected' ? t('overview.band.hit') : t('overview.band.unchecked')}{:else}{t('overview.band.noDownloads')}{/if}
        </span>
      </button>
      <button type="button" class="cell" style="--i: 4" onclick={() => app.goTo('system')} data-tip={t('overview.band.open', { page: t('nav.system') })}>
        {@render cardIcon('system')}
        <span class="caption">{t('overview.band.system')}</span>
        <span class="val" class:warnc={systemWarnings > 0}>{snap?.system ? (systemWarnings ? tn('overview.band.hints', systemWarnings) : t('overview.band.ok')) : t('overview.band.notChecked')}</span>
        <span class="sub">{snap?.system ? (snap.system.hardeningIndex === null ? t('overview.band.hardeningNone') : t('overview.band.hardening', { n: snap.system.hardeningIndex })) : t('overview.band.startCheck')}</span>
      </button>
    </div>
  {/if}

</section>

<style>
  .setup {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 18px 0 0 4px;
    max-width: 760px;
  }
  .setup code {
    flex: 1;
    min-width: 0;
    padding: 9px 12px;
    background: var(--bg-sunk);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    font-size: 12.5px;
    overflow-x: auto;
    white-space: nowrap;
    user-select: text;
  }
  .log {
    list-style: none;
    margin: 16px 0 0 4px;
    height: 7lh;
    overflow: hidden;
    padding: 0;
    font-size: 11.5px;
    color: var(--text-faint);
    max-width: 640px;
  }
  .log li {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .log li:last-child {
    color: var(--text-dim);
  }
  .log span {
    color: var(--safe);
  }
  .overview {
    --accent: var(--safe);
    --haze: var(--glow-rgb, var(--rgb));
    --rgb: var(--safe-rgb);
    height: 100%;
    overflow: auto;
    display: flex;
    flex-direction: column;
    padding: 0 var(--pad) clamp(28px,4.7vh,64px);
  }
  .threat, .warn, .neutral { --haze: var(--rgb); }
  .threat { --accent: var(--threat); --rgb: var(--threat-rgb); }
  .warn { --accent: var(--warn); --rgb: var(--warn-rgb); }
  .neutral { --accent: var(--text-dim); --rgb: var(--field-dot-rgb); }
  .hero {
    position: relative;
    isolation: isolate;
    display: flex;
    align-items: center;
    flex: 1 0 auto;
    min-height: 360px;
    margin-inline: calc(-1 * var(--pad));
    padding: 34px var(--pad);
    overflow: hidden;
  }
  .landscape, .beacon, .live {
    position: absolute;
    z-index: -1;
    color: var(--accent);
    transition: color .45s;
  }
  .landscape {
    inset: 0;
    background:
      radial-gradient(ellipse 30% 63% at 87% 45%, rgba(var(--haze), .24), transparent),
      radial-gradient(ellipse 30% 60% at 67% 67%, rgba(var(--rgb), .13), transparent);
    -webkit-mask-image: linear-gradient(90deg, transparent, #0002 32%, #000 65%);
    mask-image: linear-gradient(90deg, transparent, #0002 32%, #000 65%);
  }
  .landscape::after {
    content: '';
    position: absolute;
    inset: 74% 0 0;
    background: linear-gradient(transparent, var(--bg));
  }
  .landscape.quiet :global(svg) { opacity: .4; }
  .beacon {
    inset: 3% 3% 3% 55%;
    animation: arrive 850ms var(--ease-out);
  }
  @keyframes arrive { from { opacity: 0; transform: scale(.88); } }
  .live {
    inset: 8% var(--pad) 8% 44%;
    background: radial-gradient(ellipse at center, rgba(var(--rgb),.09), transparent 70%);
    overflow: hidden;
  }
  .status { width: 58%; }
  .scanning .status { width: 42%; }
  .scanning .word { font-size: calc(clamp(48px, 6vw, 108px) * var(--display-scale)); }
  .eyebrow {
    display: flex;
    align-items: center;
    gap: 12px;
    color: var(--accent);
    font-weight: 720;
    font-size: 12px;
    letter-spacing: .16em;
    text-transform: uppercase;
  }
  .eyebrow span {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    margin-left: 4px;
    background: currentColor;
    box-shadow: 0 0 0 5px rgba(var(--rgb),.12), 0 0 14px rgba(var(--rgb),.6);
    animation: breathe 3.5s ease-in-out infinite;
  }
  @keyframes breathe { 50% { box-shadow: 0 0 0 3px rgba(var(--rgb),.08), 0 0 6px rgba(var(--rgb),.4); } }
  .word {
    margin: 15px 0 12px;
    font-size: calc(clamp(58px, 7.8vw, 126px) * var(--display-scale));
    line-height: 1.04;
    overflow-wrap: anywhere;
  }
  .word span { display: block; animation: rise .55s var(--ease-out); }
  .warn .word, .threat .word { color: var(--accent); }
  .sentence, .problems {
    margin: 0;
    color: var(--text-dim);
    font-size: clamp(16px,1.44vw,20px);
    overflow-wrap: anywhere;
    max-width: 34em;
  }
  .problems { font-size: 14px; padding-left: 18px; margin-top: 6px; }
  .actions { display: flex; gap: 10px; margin-top: 32px; flex-wrap: wrap; }
  .actions .btn { height: 46px; padding-inline: clamp(14px,1.6vw,26px); font-size: 15px; }
  .actions .primary { background-color: var(--accent); border-color: var(--accent); }
  .threat .actions .primary, .warn .actions .primary { color: var(--bg-sunk); box-shadow: none; }
  .actions:has(> :nth-child(4)) {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    max-width: 424px;
  }
  .actions:has(> :nth-child(4)) .btn { justify-content: center; padding-inline: 8px; }
  .hint { margin: 14px 0 0; color: var(--text-dim); }
  h2 { font-size: 21px; font-weight: 680; letter-spacing: -.025em; margin: 0 0 16px; }
  .band { display: grid; grid-template-columns: repeat(5,minmax(0,1fr)); gap: clamp(10px,1.25vw,24px); }
  .cell {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: clamp(15px,1.6vw,28px);
    border: 1px solid var(--line);
    border-radius: 16px;
    background: linear-gradient(135deg, rgba(var(--glow-rgb, var(--field-dot-rgb)), .045), transparent 80%), var(--bg-raised);
    text-align: left;
    min-width: 0;
    transition: border-color .25s, box-shadow .25s, translate .25s var(--ease-out);
  }
  .cell-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    color: var(--text-faint);
    margin-bottom: clamp(9px,1.7vh,24px);
  }
  .glyph {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 11px;
    background: rgba(var(--safe-rgb), .09);
    color: var(--safe);
  }
  .cell:hover, .cell:focus-visible {
    translate: 0 -3px;
    border-color: rgba(var(--safe-rgb), .5);
    box-shadow: 0 8px 26px rgba(0,0,0,.08);
  }
  .cell-top > :global(svg) { transition: transform .25s, color .25s; }
  .cell:hover .cell-top > :global(svg) { transform: translate(2px,-2px); color: var(--safe); }
  .caption { color: var(--text-dim); font-weight: 550; }
  .val { overflow-wrap: anywhere; font-size: clamp(21px, 1.95vw, 32px); font-weight: 700; line-height: 1.22; letter-spacing: -.03em; }
  .sub {
    font-size: 12.5px;
    color: var(--text-dim);
    overflow-wrap: anywhere;
    text-wrap: balance;
  }
  .file { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .hot { color: var(--threat); }
  .warnc { color: var(--warn); }
  .meter {
    display: grid;
    grid-template-columns: auto minmax(0,1fr);
    gap: 18px 24px;
    align-items: center;
    background: var(--bg-raised);
    border: 1px solid var(--line);
    border-radius: 18px;
    padding: 22px 26px;
  }
  .pct { color: var(--accent); font-size: 36px; line-height: 1; font-weight: 600; letter-spacing: -.055em; }
  .pct small { font-size: 19px; margin-left: 3px; }
  .bar { height: 7px; background: var(--line); border-radius: 8px; overflow: hidden; }
  .bar span {
    display: block;
    height: 100%;
    border-radius: inherit;
    background: var(--accent);
    transform-origin: left;
    transition: transform 450ms var(--ease-out);
  }
  .bar.counting { background: linear-gradient(90deg, var(--line) 30%, var(--accent), var(--line) 70%); background-size: 250% 100%; animation: search 2.4s linear infinite; }
  @keyframes search { from { background-position: 100% 0; } }
  dl { display: flex; grid-column: 1/-1; justify-content: space-between; gap: 18px; margin: 0; flex-wrap: wrap; }
  dt { color: var(--text-dim); font-size: 13px; }
  dd { margin: 5px 0 0; font-size: 15px; }
  dd span { color: var(--text-dim); }
  .seg { max-width: 16vw; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .ticker {
    grid-column: 1/-1;
    display: flex;
    gap: 16px;
    align-items: center;
    padding-top: 15px;
    border-top: 1px solid var(--line);
    font-size: 12px;
    color: var(--text-dim);
  }
  .ticker .label { color: var(--accent); }
  .path { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  @media (max-height: 800px) {
    .scanning .hero { padding-block: 20px; min-height: 310px; }
    .scanning .actions { margin-top: 20px; }
    .meter { gap: 14px 22px; padding: 18px 22px; }
    .log { margin-top: 12px; }
  }
  @media (max-width: 960px) {
    .band { grid-template-columns: repeat(3,minmax(0,1fr)); }
    .word { font-size: calc(6.6vw * var(--display-scale)); }
    .hero { min-height: 330px; }
  }
  @media (max-width: 700px) {
    .band { grid-template-columns: repeat(2,minmax(0,1fr)); }
    .hero { flex-direction: column-reverse; align-items: stretch; }
    .beacon, .live { position: relative; inset: auto; height: 220px; }
    .status, .scanning .status { width: 100%; }
  }
</style>
