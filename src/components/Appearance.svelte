<script lang="ts">
  import { app } from '../lib/store.svelte'
  import { t } from '../lib/i18n.svelte'
  import { fonts, looks, palettes, type Settings } from '../lib/types'
  import Beacon from './Beacon.svelte'
  import Icon from './Icon.svelte'

  const id = $props.id()
  const settings = $derived(app.snap?.settings)
  const themes = ['system', 'dark', 'light'] as const
  const motions = ['voll', 'ruhig'] as const
  let open = $state(false)

  function change(patch: Partial<Settings>) {
    if (settings) app.saveSettings({ ...settings, ...patch })
  }
</script>

<button class="appearance" popovertarget={id} disabled={!settings}
  data-tip={open ? undefined : t('nav.appearance')} aria-label={t('nav.appearance')} aria-expanded={open}>
  <Icon name="palette" size={19} />
</button>

<!-- Das native Popover schließt bei Klick außerhalb und mit Escape. -->
<div class="panel" {id} popover="auto" role="group" aria-label={t('nav.appearance')}
  ontoggle={(e) => open = e.currentTarget.matches(':popover-open')}>
  {#if open && settings}
    <div class="heading">
      <strong>{t('nav.appearance')}</strong>
      <button class="close" data-tip={t('common.close')} popovertarget={id} popovertargetaction="hide" aria-label={t('common.close')}>
        <Icon name="x" size={17} />
      </button>
    </div>

    <div class="looks" role="group" aria-label={t('settings.sections.look')}>
      {#each looks as look}
        <button aria-pressed={settings.look === look} onclick={() => change({ look })}>
          <div class="preview"><Beacon {look} /></div>
          {t(`settings.looks.${look}.name`)}
        </button>
      {/each}
    </div>

    <fieldset>
      <legend>{t('settings.sections.palette')}</legend>
      <div class="colours">
        {#each palettes as palette}
          <button aria-pressed={settings.palette === palette} onclick={() => change({ palette })}>
            <span class="swatch" data-palette={palette} data-theme="dark">
              {#if settings.palette === palette}<Icon name="check" size={15} />{/if}
            </span>
            {t(`settings.palettes.${palette}`)}
          </button>
        {/each}
      </div>
    </fieldset>

    <fieldset>
      <legend>{t('settings.sections.font')}
        <span>{fonts.find(f => f.id === settings.font)?.name}</span>
      </legend>
      <div class="fonts">
        {#each fonts as font}
          <button aria-pressed={settings.font === font.id} aria-label={font.name} data-tip={font.name}
            onclick={() => change({ font: font.id })}>
            <span class="display" data-font={font.id}>Vigil</span>
          </button>
        {/each}
      </div>
    </fieldset>

    <div class="controls">
      <div class="segment" role="group" aria-label={t('settings.sections.theme')}>
        {#each themes as theme}
          <button aria-pressed={settings.theme === theme} data-tip={t(`settings.themes.${theme}`)}
            aria-label={t(`settings.themes.${theme}`)} onclick={() => change({ theme })}>
            <Icon name={theme === 'system' ? 'auto' : theme === 'dark' ? 'moon' : 'sun'} size={16} />
          </button>
        {/each}
      </div>
      <div class="segment" role="group" aria-label={t('settings.sections.motion')}>
        {#each motions as motion}
          <button aria-pressed={settings.motion === motion} onclick={() => change({ motion })}>
            {t(`settings.motions.${motion}`)}
          </button>
        {/each}
      </div>
    </div>
  {/if}
</div>

<style>
  button {
    display: grid;
    place-items: center;
    border-radius: 9px;
    background: transparent;
    border: 1px solid transparent;
    color: var(--text-dim);
    padding: 0;
    transition: color .18s, background-color .18s, border-color .18s;
  }
  button:hover { color: var(--text); background-color: rgba(var(--field-dot-rgb), .055); }
  .appearance {
    height: 36px;
    width: 36px;
    border-color: var(--line);
  }
  .appearance:hover { border-color: var(--safe); }
  .appearance :global(svg) { color: var(--safe); }
  .appearance:disabled { opacity: .5; cursor: default; }
  .appearance[aria-expanded='true'], button[aria-pressed='true'] {
    background: rgba(var(--safe-rgb), .09);
    color: var(--safe);
    border-color: rgba(var(--safe-rgb), .5);
  }
  .panel {
    position: fixed;
    inset: 62px var(--pad) auto auto;
    margin: 0;
    width: min(374px, calc(100vw - 24px));
    max-height: calc(100vh - 76px);
    overflow: auto;
    overscroll-behavior: contain;
    padding: 16px 18px 18px;
    background: var(--bg-raised);
    color: var(--text);
    border-radius: 18px;
    border: 1px solid var(--line-strong);
    box-shadow: var(--shadow);
    transform-origin: 80% 0;
  }
  .panel:popover-open { animation: reveal .22s var(--ease-out); }
  @keyframes reveal { from { opacity: 0; transform: translateY(-6px) scale(.97); } }
  .heading, .controls { display: flex; align-items: center; justify-content: space-between; }
  .heading { margin-bottom: 12px; font-size: 18px; letter-spacing: -.025em; }
  .close { width: 28px; height: 28px; }
  .looks, .colours, .fonts { display: grid; gap: 6px; }
  .looks { grid-template-columns: repeat(4, minmax(0, 1fr)); }
  .looks button[aria-pressed='false'], .fonts button[aria-pressed='false'] { background-color: var(--bg-sunk); border-color: var(--line); }
  .looks button:hover, .fonts button:hover { border-color: var(--safe); }
  .looks button { font-size: 12px; font-weight: 600; padding: 6px 0; gap: 3px; }
  .preview { width: 52px; height: 52px; color: var(--safe); }
  fieldset { min-width: 0; padding: 0; margin: 16px 0 0; border: 0; }
  legend { width: 100%; padding: 0; margin-bottom: 8px; font-weight: 660; font-size: 13px; }
  legend span { float: right; color: var(--text-dim); font-weight: 500; }
  .colours { grid-template-columns: repeat(5, minmax(0,1fr)); gap: 4px; }
  .colours button { gap: 4px; font-size: 12px; padding: 5px 0; }
  .colours button[aria-pressed='true'] { background: transparent; border-color: transparent; font-weight: 700; }
  .swatch {
    display: grid;
    place-items: center;
    width: 29px;
    height: 29px;
    border-radius: 50%;
    background: linear-gradient(135deg, var(--safe) 20%, rgb(var(--glow-rgb, var(--safe-rgb))) 95%);
    color: var(--ink-on-safe);
    transition: transform .24s var(--ease-spring);
  }
  button[aria-pressed='true'] .swatch { outline: 1.5px solid var(--safe); outline-offset: 2px; }
  button:hover .swatch { transform: scale(1.09); }
  .fonts { grid-template-columns: repeat(4, minmax(0,1fr)); gap: 5px; }
  .fonts button { height: 38px; }
  .display { font-size: calc(21px * var(--display-scale)); }
  .controls { border-top: 1px solid var(--line); margin-top: 18px; padding-top: 14px; gap: 8px; }
  .segment { display: flex; padding: 3px; border-radius: 10px; background: var(--bg-sunk); }
  .segment button { min-width: 34px; padding: 0 9px; font-size: 12px; font-weight: 580; height: 30px; border-radius: 7px; }
  .segment button[aria-pressed='true'] { border-color: transparent; }
</style>
