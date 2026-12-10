<script lang="ts">
  import { onMount } from 'svelte'
  import ErrorAlertIcon from './ErrorAlertIcon.svelte'

  // The language the person chose has no Bible text in the catalog: say so now, in words, next to the choice. Presentational: the app gives the languages to name, the words
  // (its own message) and what to do when the page opens (ask the API once). `blocking` is STET's look (red, role `alert`: the document cannot be made); without it the note is
  // amber and role `status` (Passages: the document is still made, with empty cells).
  export let languages: Array<[string, string]>
  export let message: (language: string) => string
  export let load: () => void
  export let blocking = true

  onMount(() => load())
</script>

{#each languages as [code, name] (code)}
  <div
    class="mx-4 my-2 flex items-start gap-3 rounded-md border p-3 {blocking ? 'border-[#B85659] bg-[#FBF1F1]' : 'border-[#C9A227] bg-[#FDF8E6]'}"
    role={blocking ? 'alert' : 'status'}
    data-testid="no-bible-warning"
    data-lang={code}
  >
    <span class="mt-1 shrink-0 scale-75"><ErrorAlertIcon color={blocking ? '#B85659' : '#B8860B'} /></span>
    <p class="text-lg text-[#33445C]">{message(name)}</p>
  </div>
{/each}
