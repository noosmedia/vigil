<script lang="ts">
  // Zahl, die weich auf den neuen Wert zählt
  import { motionReduced } from './scene'
  import { Tween } from 'svelte/motion'
  import { cubicOut } from 'svelte/easing'
  import { i18n } from '../lib/i18n.svelte'

  interface Props {
    value: number
    duration?: number
    format?: (n: number) => string
  }
  let { value, duration = 700, format }: Props = $props()

  const tween = new Tween(0, { duration: 0, easing: cubicOut })
  $effect(() => {
    tween.set(value, { duration: motionReduced() ? 0 : duration })
  })

  const text = $derived(format ? format(tween.current) : new Intl.NumberFormat(i18n.locale === 'de' ? 'de-DE' : 'en-GB').format(Math.round(tween.current)))
</script>

<span class="num">{text}</span>

<style>
  .num {
    font-variant-numeric: tabular-nums;
  }
</style>
