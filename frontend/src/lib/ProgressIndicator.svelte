<script lang="ts">
  import { t } from '$lib/l10n'
  import { onMount } from 'svelte'
  let text: string = ''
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
