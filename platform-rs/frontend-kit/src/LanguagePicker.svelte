<script lang="ts">
  // The interface-language picker (props only, like the rest of the kit: the app hands over the stores of its own l10n instance).
  // Shown only when the server offers more than English: with the approval switch `required` and no approved language there is nothing to pick.
  import type { Readable } from 'svelte/store'
  import type { WebLanguage } from './l10n/createL10n'

  export let languages: Readable<WebLanguage[]>
  export let language: Readable<string>
  export let setLanguage: (code: string) => Promise<void>
  export let label = 'Interface language'
</script>

{#if $languages.length > 1}
  <div class="language-picker flex justify-end px-4 pt-2">
    <select
      class="rounded-md border border-[#E5E8EB] bg-white px-2 py-1 text-base text-[#33445c]"
      aria-label={label}
      title={label}
      value={$language}
      on:change={(e) => setLanguage(e.currentTarget.value)}
    >
      {#each $languages as { code, name } (code)}
        <option value={code} selected={code === $language}>{name}</option>
      {/each}
    </select>
  </div>
{/if}
