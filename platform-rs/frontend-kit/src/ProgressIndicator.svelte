<script lang="ts">
  import { onMount } from 'svelte'
  import { getT } from './l10n/context'
  const t = getT()
  let text: string = ''
  // the words "Loading" in the reader's language unless the caller gives a text
  export let labelString: string | undefined = undefined
  export let parClass: string = ''

  async function loop() {
    if (text.length === 3) text = ''
    text += '.'
    await new Promise((resolve) => setTimeout(resolve, 300))
    loop()
  }

  onMount(() => {
    loop()
  })
</script>

<p class={parClass}>{labelString ?? $t('common_loading')}{text}</p>
