<script lang="ts">
  import { t } from '$lib/l10n'
  import { goto } from '$app/navigation'
  import { page } from '$app/stores'
  import {
    langCodesStore,
    langCountStore,
    languagesClickedOrderStore
  } from '$lib/passages/stores/LanguagesStore'
  import { passagesStore, availablePassagesStore } from '$lib/passages/stores/PassagesStore'
  import type { BibleReference } from '$lib/passages/models'
  import { langRegExp, getCode, getName } from '$lib/passages/utils'
  import CloseIcon from '$kit/CloseIcon.svelte'
  import EditIcon from '$kit/EditIcon.svelte'
  import GlobeIcon from '$kit/GlobeIcon.svelte'

  function uncheckLanguage(langCodeAndName: string) {
    $languagesClickedOrderStore = $languagesClickedOrderStore.filter(
      (item) => item != langCodeAndName
    )
    $langCodesStore = $langCodesStore.filter((item) => item != getCode(langCodeAndName))
    $langCountStore = $langCodesStore.length
    // keep only passages whose langCode is still selected
    const allowedLangs = new Set(
      $languagesClickedOrderStore.map((s) => {
        const [langCode] = s.split(',')
        return langCode
      })
    )
    passagesStore.update((passages) =>
      passages.filter((p: BibleReference) => p.langCode !== null && allowedLangs.has(p.langCode))
    )
    availablePassagesStore.update((passages) =>
      passages.filter((p: BibleReference) => p.langCode !== null && allowedLangs.has(p.langCode))
    )
  }
</script>

{#if langRegExp.test($page.url.pathname)}
  <div class="my-2 flex items-center">
    <GlobeIcon />
    <h2 class="ms-2 text-xl font-semibold text-[#33445C]">{$t('passages_language')}</h2>
  </div>
{:else}
  <div class="my-2 flex flex-wrap items-center justify-between">
    <div class="flex items-center justify-between">
      <GlobeIcon />
      <h2 class="ms-2 text-xl font-semibold text-[#33445C]">{$t('passages_language')}</h2>
    </div>
    <button
      class="flex rounded bg-white px-4 py-2 text-xl text-[#33445c] hover:bg-[#efefef]"
      on:click={() => goto('/passages/language')}
    >
      <EditIcon />
      <span class="ms-2"> {$t('common_edit')} </span>
    </button>
  </div>
{/if}

{#if $languagesClickedOrderStore && $languagesClickedOrderStore.length > 0}
  {#each $languagesClickedOrderStore as langCodeAndName}
    {#if langRegExp.test($page.url.pathname)}
      <div
        class="mt-2 flex w-full items-center justify-between
                 rounded-lg bg-white p-4 text-xl text-[#66768B]"
      >
        <div>
          <span dir="auto">{getName(langCodeAndName)}</span><span class="ms-2"
            >({getCode(langCodeAndName)})</span
          >
        </div>
        <button on:click={() => uncheckLanguage(langCodeAndName)}>
          <CloseIcon />
        </button>
      </div>
    {:else}
      <div
        class="mt-2 flex w-full items-center justify-between
                 rounded-lg bg-white p-4 text-xl text-[#66768B]"
      >
        <div>
          <span dir="auto">{getName(langCodeAndName)}</span><span class="ms-2"
            >({getCode(langCodeAndName)})</span
          >
        </div>
      </div>
    {/if}
  {/each}
{:else}
  <div class="rounded-lg bg-[#e5e8eb] p-6 text-xl text-[#66768b]">
    {$t('passages_selections_empty_language')}
  </div>
{/if}
