<script lang="ts">
  import { tick } from 'svelte'
  import { t } from '../lib/i18n.svelte'
  import Icon from './Icon.svelte'

  let { value = $bindable(), disabled, label }: {
    value: string
    disabled: boolean
    label: string
  } = $props()

  const id = $props.id()
  let trigger: HTMLButtonElement
  let panel: HTMLDivElement
  let open = $state(false)
  let parts = $state(['00', '00'])
  const pad = (n: number) => String(n).padStart(2, '0')
  const limit = (i: number) => i === 0 ? 24 : 60

  async function toggle() {
    open = panel.matches(':popover-open')
    if (!open) return
    parts = value.split(':').slice(0, 2)
    const box = trigger.getBoundingClientRect()
    const above = box.bottom + panel.offsetHeight + 16 > innerHeight
    panel.style.top = (above ? box.top - panel.offsetHeight - 8 : box.bottom + 8) + 'px'
    panel.style.left = Math.max(8, box.right - panel.offsetWidth) + 'px'
    await tick()
    if (trigger.matches(':focus-visible')) panel.querySelector('input')?.focus({ preventScroll: true })
  }

  $effect(() => {
    if (!open) return
    const dismiss = () => panel.hidePopover()
    window.addEventListener('resize', dismiss)
    document.addEventListener('scroll', dismiss, true)
    return () => {
      window.removeEventListener('resize', dismiss)
      document.removeEventListener('scroll', dismiss, true)
    }
  })

  const valid = (i: number) => /^\d{1,2}$/.test(parts[i]) && Number(parts[i]) < limit(i)
  const complete = $derived(valid(0) && valid(1))

  function step(i: number, delta: number) {
    parts[i] = pad((Number(parts[i]) + delta + limit(i)) % limit(i))
  }

  function edit(field: HTMLInputElement, i: number) {
    const digits = field.value.replace(/\D/g, '').slice(0, 2)
    field.value = digits
    parts[i] = digits
  }

  function accept() {
    if (!complete) return
    value = parts.map(n => pad(Number(n))).join(':')
    panel.hidePopover()
    trigger.focus({ preventScroll: true })
  }

  function keydown(event: KeyboardEvent, i: number) {
    if (event.key === 'Enter') accept()
    else if (event.key === 'ArrowUp') step(i, 1)
    else if (event.key === 'ArrowDown') step(i, -1)
    else return
    event.preventDefault()
  }
</script>

<button class="time" type="button" bind:this={trigger} {disabled} popovertarget={id}
  aria-label="{label} · {t('settings.time')} {value}" aria-expanded={open}>
  <Icon name="clock" size={16} /><span class="mono">{value}</span><Icon name="chevron" size={13} />
</button>
<div class="picker" {id} bind:this={panel} popover="auto" ontoggle={toggle}
  role="group" aria-label="{label} · {t('settings.time')}" class:open>
  <div class="heading">
    <strong>{t('settings.time')}</strong>
    <button type="button" popovertarget={id} popovertargetaction="hide"
      aria-label={t('common.cancel')} data-tip={t('common.cancel')}><Icon name="x" size={16} /></button>
  </div>
  <div class="digits">
    {#each [t('settings.hours'), t('settings.minutes')] as unit, i}
      {#if i === 1}<span aria-hidden="true">:</span>{/if}
      <div class="part">
        <button type="button" aria-label="{unit} +1" onclick={() => step(i, 1)}><Icon name="chevron" size={17} /></button>
        <input type="text" inputmode="numeric" maxlength="2" autocomplete="off" spellcheck="false"
          aria-label={unit} aria-invalid={!valid(i)} value={parts[i]} onfocus={e => e.currentTarget.select()}
          oninput={e => edit(e.currentTarget, i)} onkeydown={e => keydown(e, i)}
          onblur={() => { if (parts[i]) parts[i] = pad(Number(parts[i])) }} />
        <button type="button" aria-label="{unit} −1" onclick={() => step(i, -1)}><Icon name="chevron" size={17} /></button>
      </div>
    {/each}
  </div>
  <div class="quarters">
    {#each ['00', '15', '30', '45'] as minute}
      <button type="button" aria-pressed={parts[1] === minute} onclick={() => parts[1] = minute}>:{minute}</button>
    {/each}
  </div>
  <button type="button" class="btn primary" disabled={!complete} onclick={accept}>
    <Icon name="check" size={15} />{t('settings.applyTime')}
  </button>
</div>

<style>
  :where(button:not(.btn)) {
    background: transparent;
    border: 0;
    border-radius: 8px;
    color: var(--text-dim);
    padding: 0;
    display: grid;
    place-items: center;
    transition: color var(--t-fast), background-color var(--t-fast), border-color var(--t-fast);
  }
  .time {
    display: flex;
    gap: 9px;
    height: 36px;
    padding: 0 10px;
    border: 1px solid var(--line-strong);
    color: var(--text);
    background: var(--bg-sunk);
  }
  .time :global(svg:first-child) { color: var(--safe); }
  .time :global(svg:last-child) { transform: rotate(90deg); }
  .time:disabled { opacity: .45; cursor: default; }
  button:not(.btn):enabled:hover, button[aria-expanded='true']:not(.btn), button[aria-pressed='true']:not(.btn) {
    background: rgba(var(--safe-rgb), .1);
    color: var(--safe);
    border-color: var(--safe);
  }
  .picker {
    position: fixed;
    inset: auto;
    margin: 0;
    width: 232px;
    border: 1px solid var(--line-strong);
    border-radius: 16px;
    background: var(--bg-raised);
    color: var(--text);
    padding: 14px;
    box-shadow: var(--shadow);
    visibility: hidden;
  }
  .picker.open { visibility: visible; animation: appear .18s var(--ease-out); }
  @keyframes appear { from { opacity: 0; transform: scale(.97); } }
  .heading, .digits, .quarters { display: flex; align-items: center; justify-content: space-between; }
  .heading button { width: 26px; height: 26px; }
  .digits { margin: 8px 0; font: 600 28px var(--font-mono); color: var(--text-dim); }
  .part { width: 86px; }
  .part button { width: 100%; height: 27px; }
  .part button:first-child :global(svg) { transform: rotate(-90deg); }
  .part button:last-child :global(svg) { transform: rotate(90deg); }
  input {
    width: 100%;
    border: 1px solid var(--line);
    border-radius: 10px;
    font: inherit;
    text-align: center;
    background: var(--bg-sunk);
    padding: 6px;
    color: var(--text);
    caret-color: var(--safe);
    user-select: text;
  }
  input:focus { outline: none; border-color: var(--safe); }
  input[aria-invalid='true'] { border-color: var(--threat); color: var(--threat); }
  .quarters { padding: 3px; border-radius: 9px; background: var(--bg-sunk); }
  .quarters button { font: 500 13px var(--font-mono); height: 28px; flex: 1; }
  .picker .btn { margin-top: 14px; height: 34px; width: 100%; }
</style>
