<script lang="ts">
  // Kopfleiste mit Navigation, Update-Hinweis und Themenwechsel
  import { fly } from 'svelte/transition'
  import { app, type Page } from '../lib/store.svelte'
  import { t } from '../lib/i18n.svelte'
  import Icon from './Icon.svelte'
  import VigilMark from './VigilMark.svelte'
  import Appearance from './Appearance.svelte'

  const items = $derived<{ id: Page; label: string }[]>([
    { id: 'overview', label: t('nav.overview') },
    { id: 'scan', label: t('nav.scan') },
    { id: 'findings', label: t('nav.findings') },
    { id: 'system', label: t('nav.system') },
    { id: 'history', label: t('nav.history') },
    { id: 'pro', label: t('nav.pro') },
    { id: 'settings', label: t('nav.settings') },
  ])

  const theme = $derived(app.snap?.settings.theme ?? 'system')
  function cycleTheme() {
    if (!app.snap) return
    const next = theme === 'system' ? 'dark' : theme === 'dark' ? 'light' : 'system'
    app.saveSettings({ ...app.snap.settings, theme: next })
  }
  const themeLabel = $derived(t(`nav.theme.${theme}`))
  const updateLabel = $derived(app.update?.available ? t('nav.update') : t('nav.updatePro'))
  // Welche Teile neu sind, steht im Tooltip
  const updateTitle = $derived(
    [app.update?.available ? `Vigil ${app.update.latest ?? ''}` : '', app.proUpdateVersion ? `Vigil Pro ${app.proUpdateVersion}` : '']
      .filter(Boolean)
      .join(' · ') + `\n${t('nav.updateTitle')}`,
  )
</script>

<header class="bar">
  <div class="brand">
    <VigilMark />
    <span class="word display">vigil</span>
    {#if app.license?.active}<span class="pro-tag" in:fly={{ y: -4, duration: 360 }} data-tip="Vigil Pro">Pro</span>{/if}
  </div>

  <nav aria-label={t('nav.areas')}>
    {#each items as it (it.id)}
      <button data-id={it.id} class:active={app.page === it.id} onclick={() => (app.page = it.id)} aria-current={app.page === it.id ? 'page' : undefined}>
        <Icon name={it.id} size={17} />{it.label}
        {#if it.id === 'findings' && app.threatCount > 0}<span class="badge">{app.threatCount}</span>{/if}
      </button>
    {/each}
  </nav>

  <div class="right">
    {#if app.anyUpdate}
      <button class="update" in:fly={{ y: -8, duration: 400 }} onclick={() => app.goTo('settings', 'updates')} aria-label={updateLabel} data-tip={updateTitle}>
        <Icon name="upgrade" size={17} /><span>{updateLabel}</span>
      </button>
    {/if}
    <Appearance />
    <button class="icon-btn" onclick={cycleTheme} data-tip={themeLabel} aria-label={themeLabel}>
      <Icon name={theme === 'system' ? 'auto' : theme === 'dark' ? 'moon' : 'sun'} size={18} />
    </button>
  </div>
</header>

<style>
  .bar {
    position: relative;
    z-index: 5;
    display: flex;
    align-items: center;
    gap: clamp(18px, 3.5vw, 64px);
    height: 72px;
    padding: 0 var(--pad);
    border-bottom: 1px solid var(--line);
    background: var(--bg);
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 9px;
    color: var(--text);
  }
  /* Kleines „Pro“ oben rechts an der Wortmarke, nur bei freigeschalteter Lizenz */
  .pro-tag {
    align-self: flex-start;
    margin: 0 0 0 1px;
    font-family: var(--font-body);
    font-size: 9.5px;
    font-weight: 700;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--safe);
  }
  .word {
    font: 780 29px/1 'Hanken Grotesk Variable', sans-serif;
    letter-spacing: -0.055em;
    line-height: 1;
    margin-top: -2px;
    text-transform: none;
  }
  nav {
    position: relative;
    display: flex;
    align-items: stretch;
    height: 100%;
    flex: 1;
    min-width: 0;
    overflow-x: auto;
    scrollbar-width: none;
  }
  nav::-webkit-scrollbar {
    display: none;
  }
  nav button {
    position: relative;
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 0 clamp(9px, 1.27vw, 24px);
    border: 0;
    background: none;
    color: var(--text-dim);
    font-weight: 590;
    white-space: nowrap;
    transition: color var(--t-fast) ease;
  }
  nav button:hover { color: var(--text); }
  nav button.active { color: var(--safe); }
  nav button::after {
    content: '';
    position: absolute;
    inset: auto 9px 0;
    height: 2px;
    background: var(--safe);
    border-radius: 2px;
    box-shadow: 0 -3px 14px rgba(var(--safe-rgb), .35);
    transform: scaleX(0);
    transition: transform 320ms var(--ease-out);
  }
  nav button.active::after { transform: scaleX(1); }
  nav button:focus-visible { outline-offset: -5px; }
  nav button :global(svg) { transition: transform 240ms var(--ease-out); }
  nav button:hover :global(svg) { transform: translateY(-2px); }
  nav button[data-id='settings']:hover :global(svg) { transform: rotate(35deg); }
  .badge {
    min-width: 18px;
    height: 18px;
    padding: 0 5px;
    border-radius: 9px;
    background: var(--threat);
    color: #fff;
    font-size: 11px;
    font-weight: 700;
    display: inline-grid;
    place-items: center;
    animation: pop 420ms var(--ease-spring);
  }
  @keyframes pop {
    from {
      transform: scale(0.4);
      opacity: 0;
    }
  }
  .right {
    display: flex;
    align-items: center;
    gap: 9px;
  }
  .update {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 32px;
    padding: 0 10px;
    border: 1px solid rgba(var(--safe-rgb), 0.5);
    border-radius: var(--radius);
    background: rgba(var(--safe-rgb), 0.1);
    color: var(--safe);
    font-size: 12px;
    font-weight: 600;
    white-space: nowrap;
    transition: background-color var(--t-fast) ease;
  }
  .update:hover {
    background: rgba(var(--safe-rgb), 0.2);
  }
  .icon-btn {
    width: 36px;
    height: 36px;
    display: grid;
    place-items: center;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: none;
    color: var(--text-dim);
    transition: all var(--t-fast) ease;
  }
  .icon-btn:hover {
    color: var(--text);
    background: var(--bg-raised);
  }
  @media (max-width: 1340px) {
    .bar { gap: clamp(16px, 2vw, 26px); }
    nav button { padding-inline: clamp(7px, calc(4vw - 35px), 15px); }
    .update { width: 36px; height: 36px; padding: 0; justify-content: center; position: relative; }
    .update span { display: none; }
    .update::after {
      content: '';
      position: absolute;
      right: -2px;
      top: -2px;
      width: 8px;
      height: 8px;
      border-radius: 50%;
      background: var(--safe);
      box-shadow: 0 0 0 2px var(--bg);
    }
  }
  @media (max-width: 1020px) {
    nav button :global(svg) { display: none; }
  }
</style>
