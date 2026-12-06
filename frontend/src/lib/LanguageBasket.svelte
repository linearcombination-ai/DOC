<script lang="ts">
  import { t } from '$lib/l10n'
  import { goto } from '$app/navigation'
  import { page } from '$app/stores'
  import {
    langCodesStore,
    langCountStore,
    languagesClickedOrderStore
  } from '$lib/stores/LanguagesStore'
  import { resourceTypesStore } from '$lib/stores/ResourceTypesStore'
  import { langRegExp, getCode, getName } from '$lib/utils'
  import GlobeIcon from '$lib/GlobeIcon.svelte'
  import EditIcon from '$lib/EditIcon.svelte'
  import CloseIcon from '$lib/CloseIcon.svelte'

  function uncheckLanguage(langCodeAndName: string) {
    $languagesClickedOrderStore = $languagesClickedOrderStore.filter(
      (item) => item != langCodeAndName
    )
    $langCodesStore = $langCodesStore.filter((item) => item != getCode(langCodeAndName))
    $langCountStore = $langCodesStore.length
    if ($resourceTypesStore.length > 0) {
      $resourceTypesStore = $resourceTypesStore.filter((item) => {
        return getCode(item) != getCode(langCodeAndName)
      })
    }
  }
</script>

{#if langRegExp.test($page.url.pathname)}
  <div class="my-2 flex items-center">
    <GlobeIcon />
    <h2 class="ms-2 text-xl font-semibold text-[#33445C]">{$t('doc_basket_language')}</h2>
  </div>
{:else}
  <div class="my-2 flex flex-wrap items-center justify-between">
    <div class="flex items-center justify-between">
      <GlobeIcon />
      <h2 class="ms-2 text-xl font-semibold text-[#33445C]">{$t('doc_basket_language')}</h2>
    </div>
    <button
      class="flex rounded bg-white px-4 py-2 text-xl text-[#33445c] hover:bg-[#efefef]"
      on:click={() => goto('/languages')}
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
    {$t('doc_basket_empty_language')}
  </div>
{/if}
