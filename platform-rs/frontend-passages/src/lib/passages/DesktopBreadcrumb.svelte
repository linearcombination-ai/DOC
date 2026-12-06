<script lang="ts">
  import { t } from '$lib/l10n'
  import { PUBLIC_MAX_LANGUAGES } from '$env/static/public'
  import { page, navigating } from '$app/stores'
  import BackButton from '$kit/BackButton.svelte'
  import NextButton from '$kit/NextButton.svelte'
  import { langCodesStore } from '$lib/passages/stores/LanguagesStore'
  import { passagesStore } from '$lib/passages/stores/PassagesStore'
  import { getCode, langRegExp, passagesRegExp, settingsRegExp } from '$lib/passages/utils'
  import LeftArrowIcon from '$kit/LeftArrowIcon.svelte'
  import RightArrowIcon from '$kit/RightArrowIcon.svelte'

  export let turnLangStepOn: boolean
  export let turnPassagesStepOn: boolean
  export let turnSettingsStepOn: boolean
  export let submitLanguage: Function
  export let submitPassages: Function
</script>

<div
  class="hidden items-center justify-between text-xl font-semibold leading-8 text-[#B3B9C2] sm:flex"
>
  <!-- back button logic -->
  {#if passagesRegExp.test($page.url.pathname)}
    <BackButton url="/passages/language" />
  {:else if settingsRegExp.test($page.url.pathname)}
    <BackButton url={`/passages/passages`} />
  {:else}
    <button
      class="flex cursor-not-allowed items-center rounded-md border
             border-[#E5E8EB] bg-white px-4 py-2
             text-xl text-[#33445c]"
      disabled
    >
      <LeftArrowIcon />
      <span class="hidden sm:inline">{$t('common_back')}</span>
    </button>
  {/if}
  <!-- breadcrumb link logic -->
  <div class="hidden items-center sm:inline-flex">
    {#if turnLangStepOn}
      <div
        class="flex w-8 items-center justify-center rounded-full text-[#33445C]"
        style="background: linear-gradient(180deg, #1876fd 0%, #015ad9 100%)"
      >
        <span class="text-xl text-white">1</span>
      </div>
    {:else}
      <div class="flex w-8 items-center justify-center rounded-full bg-[#b3b9c2] text-[#33445C]">
        <span class="text-xl text-white">1</span>
      </div>
    {/if}
    {#if turnLangStepOn}
      <span
        class="sr-only lg:not-sr-only lg:ml-2 text-xl
                   text-[#015ad9]"><a href="/passages/language">{$t('passages_language')}</a></span
      >
    {:else}
      <span class="sr-only lg:not-sr-only lg:ml-2 text-xl text-[#b3b9c2]">{$t('passages_language')}</span>
    {/if}
  </div>
  <div class="hidden items-center sm:inline-flex">
    {#if turnPassagesStepOn}
      <div
        class="flex w-8 items-center justify-center rounded-full text-[#33445C]"
        style="background: linear-gradient(180deg, #1876fd 0%, #015ad9 100%)"
      >
        <span class="text-xl text-white">2</span>
      </div>
    {:else}
      <div class="flex w-8 items-center justify-center rounded-full bg-[#b3b9c2] text-[#33445C]">
        <span class="text-xl text-white">2</span>
      </div>
    {/if}
    {#if turnPassagesStepOn}
      <span
        class="sr-only lg:not-sr-only lg:ml-2 text-xl
                   text-[#015ad9]"><a href={`/passages/passages`}>{$t('passages_passages')}</a></span
      >
    {:else}
      <span class="sr-only lg:not-sr-only lg:ml-2 text-xl text-[#b3b9c2]">{$t('passages_passages')}</span>
    {/if}
  </div>
  <div class="hidden items-center sm:inline-flex">
    {#if turnSettingsStepOn}
      <div
        class="flex w-8 items-center justify-center rounded-full text-[#33445C]"
        style="background: linear-gradient(180deg, #1876fd 0%, #015ad9 100%)"
      >
        <span class="text-xl text-white">3</span>
      </div>
    {:else}
      <div class="flex w-8 items-center justify-center rounded-full bg-[#b3b9c2] text-[#33445C]">
        <span class="text-xl text-white">3</span>
      </div>
    {/if}
    {#if turnSettingsStepOn}
      <span class="sr-only lg:not-sr-only lg:ml-2 text-xl text-[#015ad9]">{$t('common_review')}</span>
    {:else}
      <span class="sr-only lg:not-sr-only lg:ml-2 text-xl text-[#b3b9c2]">{$t('common_review')}</span>
    {/if}
  </div>
  <!-- next button logic -->
  {#if langRegExp.test($page.url.pathname) && $langCodesStore}
    <NextButton func={submitLanguage} />
  {:else if passagesRegExp.test($page.url.pathname) && $passagesStore}
    <NextButton func={submitPassages} />
  {:else}
    <button
      class="flex cursor-not-allowed items-center rounded-md border
               border-[#E5E8EB] bg-white px-4 py-2
               text-xl text-[#33445c]"
      disabled
    >
      <span class="hidden sm:inline">{$t('common_next')}</span>
      <RightArrowIcon />
    </button>
  {/if}
</div>
