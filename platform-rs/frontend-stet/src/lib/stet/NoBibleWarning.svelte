<script lang="ts">
  import { onMount } from 'svelte'
  import { env } from '$env/dynamic/public'
  import { t } from '$lib/l10n'
  import ErrorAlertIcon from '$kit/ErrorAlertIcon.svelte'
  import { languagesLackingBibleStore, loadNoBibleLanguages } from '$lib/stet/stores/NoBibleStore'

  // The language the person chose has no Bible text in the catalog: say so now, in words, next to the choice.
  onMount(() => loadNoBibleLanguages(env.PUBLIC_BACKEND_API_URL))
</script>

{#each $languagesLackingBibleStore as [code, name] (code)}
  <div
    class="mx-4 my-2 flex items-start gap-3 rounded-md border border-[#B85659] bg-[#FBF1F1] p-3"
    role="alert"
    data-testid="no-bible-warning"
    data-lang={code}
  >
    <span class="mt-1 shrink-0 scale-75"><ErrorAlertIcon /></span>
    <p class="text-lg text-[#33445C]">{$t('stet_no_bible', { language: name })}</p>
  </div>
{/each}
