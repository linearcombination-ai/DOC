<script lang="ts">
  import { t } from '$lib/l10n'
  import { PUBLIC_MAX_LANGUAGES } from '$env/static/public'
  import { page, navigating } from '$app/stores'
  import BackButton from '$kit/BackButton.svelte'
  import NextButton from '$kit/NextButton.svelte'
  import {
    lang0CodeAndNameStore,
    langCodesStore,
    langCountStore
  } from '$lib/stet/stores/LanguagesStore'
  import { getCode, sourceLangRegExp, targetLangRegExp, settingsRegExp } from '$lib/stet/utils'
  import LeftArrowIcon from '$kit/LeftArrowIcon.svelte'
  import RightArrowIcon from '$kit/RightArrowIcon.svelte'

  export let title: string
  export let step: number
  export let turnSourceLangStepOn: boolean
  export let turnTargetLangStepOn: boolean
  export let turnSettingsStepOn: boolean
  export let submitSourceLanguage: Function
  export let submitTargetLanguage: Function

  let MAX_LANGUAGES = PUBLIC_MAX_LANGUAGES as unknown as number
</script>

<div
  class="flex items-center justify-between text-xl text-xl
         font-semibold leading-8 text-[#B3B9C2] sm:hidden"
>
  <!-- mobile only page title -->
  <div>
    <h3 class="text-xl text-[#015AD9]">{title}</h3>
    <h4 class="text-xl text-[#33445C]">{$t('common_step_of', { current: step, total: 3 })}</h4>
  </div>
  <div class="flex items-center">
    <!-- back button logic -->
    {#if targetLangRegExp.test($page.url.pathname)}
      <BackButton url="/stet/source_languages" />
    {:else if settingsRegExp.test($page.url.pathname)}
      <BackButton url={`/stet/target_languages/${getCode($lang0CodeAndNameStore)}`} />
    {:else}
      <button
        class="flex cursor-not-allowed items-center rounded-md border
                 border-[#E5E8EB] bg-white px-4 py-2
                 text-xl text-[#33445c]"
        disabled
      >
        <LeftArrowIcon />
      </button>
    {/if}
    <!-- next button logic -->
    {#if sourceLangRegExp.test($page.url.pathname) && $langCountStore > 0 && $langCountStore <= MAX_LANGUAGES}
      <NextButton func={submitSourceLanguage} />
    {:else if targetLangRegExp.test($page.url.pathname) && $langCountStore == 2}
      <NextButton func={submitTargetLanguage} />
    {:else}
      <button
        class="ml-2 flex cursor-not-allowed items-center rounded-md
                 border border-[#E5E8EB] bg-white px-4 py-2 text-xl text-[#33445c]"
        disabled
      >
        <RightArrowIcon />
      </button>
    {/if}
  </div>
</div>

{#if turnSourceLangStepOn && !turnTargetLangStepOn && !turnSettingsStepOn}
  <div class="w-1/4 border border-[#015ad9] sm:hidden" />
{:else if turnTargetLangStepOn && !turnSettingsStepOn}
  <div class="w-1/2 border border-[#015ad9] sm:hidden" />
{:else if turnSettingsStepOn}
  <div class="w-full border border-[#015ad9] sm:hidden" />
{/if}
