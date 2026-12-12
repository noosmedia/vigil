<script lang="ts">
  // Prüfarten zur Auswahl, mit Dauer der letzten gleichen Prüfung
  import { fade } from 'svelte/transition'
  import { invoke } from '@tauri-apps/api/core'
  import Icon from '../components/Icon.svelte'
  import { app } from '../lib/store.svelte'
  import { duration, relative } from '../lib/format'
  import { i18n, t } from '../lib/i18n.svelte'
  import { toasts } from '../lib/toast.svelte'

  const kinds = $derived([
    { id: 'quick' as const, title: t('kind.quick'), text: t('scan.quickText') },
    { id: 'full' as const, title: t('kind.full'), text: t('scan.fullText') },
    { id: 'custom' as const, title: t('kind.custom'), text: t('scan.customText') },
  ])

  function last(kind: string) {
    return app.reports.find((r) => r.kind === kind && r.phase === 'finished') ?? null
  }

  async function start(kind: 'quick' | 'full' | 'custom') {
    if (kind !== 'custom') return app.startScan(kind)
    try {
      const picked = await invoke<string[] | null>('pick_folders')
      if (picked && picked.length) {
        app.page = 'overview'
        app.startJob('custom', picked)
      }
    } catch (e) {
      toasts.show('error', t('overview.folderFailed'), String(e))
    }
  }
  const nf = $derived(new Intl.NumberFormat(i18n.locale))
</script>

<div class="page" in:fade={{ duration: 220 }}>
  <header class="page-head">
    <div>
      <h1 class="page-title">{t('scan.title')}</h1>
      <p class="page-sub">{t('scan.sub')}</p>
    </div>
  </header>

  <ul class="choices stagger">
    {#each kinds as k, i (k.id)}
      {@const r = last(k.id)}
      <li class="kind" style="--i: {i}">
        <div class="art" aria-hidden="true">
          <span class="orbit"></span>
          <span class="emblem"><Icon name={k.id === 'quick' ? 'bolt' : k.id === 'full' ? 'system' : 'folder'} size={34} /></span>
        </div>
        <div class="main">
          <h2 class="display">{k.title}</h2>
          <p>{k.text}</p>
        </div>
        <div class="meta">
          {#if r}
            <span class="mono">{duration(r.durationSecs)}</span>
            <span>{t('scan.lastRun', { when: relative(r.finishedAt), n: nf.format(r.scanned) })}</span>
          {:else}
            <span class="faint">{t('scan.never')}</span>
          {/if}
        </div>
        <button class="btn {i === 0 ? 'primary' : ''}" class:busy={app.pending[`job:${k.id}`] || app.scanActive} onclick={() => start(k.id)}>
          <Icon name={k.id === 'custom' ? 'folder' : 'play'} size={14} /><span>{k.id === 'custom' ? t('scan.choose') : t('scan.start')}</span>
        </button>
      </li>
    {/each}
  </ul>

  <div class="sig-row">
    <Icon name="database" size={22} />
    <div>
      <span class="label">{t('scan.signatures')}</span>
      <div class="big">{app.snap?.signatures ? t('scan.sigVersion', { v: app.snap.signatures.version }) : t('scan.noSig')}</div>
      <div class="faint">
        {#if app.snap?.signatures}{t('scan.sigText', { when: relative(app.snap.signatures.date), checked: relative(app.snap.signatures.checkedAt ?? app.snap.signatures.date) })}{:else}{t('scan.noClam')}{/if}
      </div>
    </div>
    <button class="btn" class:busy={app.pending['job:update'] || (app.jobActive && app.job?.kind === 'update')} onclick={() => app.startJob('update')}>
      <Icon name="refresh" size={14} /><span>{t('scan.updateNow')}</span>
    </button>
  </div>
</div>

<style>
  .choices {
    margin: 24px 0 18px;
    padding: 0;
    display: grid;
    grid-template-columns: repeat(3,minmax(0,1fr));
    gap: 18px;
    list-style: none;
  }
  .kind {
    display: flex;
    flex-direction: column;
    padding: clamp(18px, 2vw, 32px);
    border-radius: 18px;
    background: radial-gradient(ellipse 75% 160px at 50% 0, rgba(var(--safe-rgb),.095), transparent), var(--bg-raised);
    border: 1px solid var(--line);
    transition: border-color .25s;
  }
  .kind:hover, .kind:focus-within { border-color: rgba(var(--safe-rgb),.45); }
  .art {
    display: grid;
    place-items: center;
    align-self: center;
    margin: 0 0 18px;
    width: clamp(78px,11vh,116px);
    aspect-ratio: 1;
    color: var(--safe);
    border-radius: 50%;
    background: radial-gradient(rgba(var(--safe-rgb),.17), transparent 70%);
  }
  .orbit, .emblem {
    grid-area: 1/1;
    width: 100%;
    height: 100%;
    border: 1px dashed rgba(var(--safe-rgb),.38);
    border-radius: 50%;
  }
  .orbit { animation: rotation 24s linear infinite paused; }
  .orbit::after {
    content: '';
    display: block;
    margin: -3px auto;
    width: 6px;
    height: 6px;
    background: var(--safe);
    border-radius: 50%;
    box-shadow: 0 0 10px var(--safe);
  }
  .emblem {
    display: grid;
    place-items: center;
    width: 76%;
    height: 76%;
    border-style: solid;
    background: rgba(var(--safe-rgb),.055);
    transition: transform .45s var(--ease-spring);
  }
  .kind:hover .orbit, .kind:focus-within .orbit { animation-play-state: running; }
  .kind:hover .emblem { transform: scale(1.09); }
  @keyframes rotation { to { transform: rotate(360deg); } }
  h2 { font-size: calc(23px * var(--display-scale)); margin: 0; line-height: 1.18; letter-spacing: -.025em; }
  .main p { margin: 10px 0 18px; color: var(--text-dim); }
  .meta {
    display: flex;
    align-items: baseline;
    gap: 8px;
    flex-wrap: wrap;
    margin: auto 0 14px;
    color: var(--text-dim);
    font-size: 13px;
  }
  .meta .mono { color: var(--text); }
  .kind .btn { justify-content: center; height: 42px; }
  .sig-row {
    display: flex;
    align-items: center;
    gap: 20px;
    padding: 18px 24px;
    background: var(--bg-raised);
    border-radius: 16px;
    border: 1px solid var(--line);
  }
  .sig-row > :global(svg) { color: var(--safe); flex: none; }
  .sig-row .btn { margin-left: auto; }
  .big { display: inline; margin-left: 8px; font-size: 15px; font-weight: 650; }
  .faint { color: var(--text-dim); }
  @media (max-width: 850px) { .choices { grid-template-columns: 1fr; } }
</style>
