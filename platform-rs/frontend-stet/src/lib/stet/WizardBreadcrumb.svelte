<script lang="ts">
  import { t } from '$lib/l10n'
  import { goto } from '$app/navigation'
  import { page, navigating } from '$app/stores'
  import { langCodesStore } from '$lib/stet/stores/LanguagesStore'
  import {
    resetStores,
    sourceLangRegExp,
    targetLangRegExp,
    settingsRegExp
  } from '$lib/stet/utils'
  // import { resetValuesStore } from '$lib/stet/stores/NotificationStore'
  import MobileBreadcrumb from '$lib/stet/MobileBreadcrumb.svelte'
  import DesktopBreadcrumb from '$lib/stet/DesktopBreadcrumb.svelte'

  function submitSourceLanguage() {
    resetStores('notifications')
    goto(`/stet/target_languages/${$langCodesStore[0]}`)
  }

  function submitTargetLanguage() {
    resetStores('notifications')
    goto('/stet/settings')
  }

  // Turn off and on breadcrumb number circles
  let turnSourceLangStepOn: boolean = false
  let turnTargetLangStepOn: boolean = false
  let turnSettingsStepOn: boolean = false
  // Title and label for breadcrumb for mobile (mobile = anything
  // under sm size according to our use of tailwindcss)
  let title: string = $t('stet_source_language')
  let step: number = 1
  $: {
    if (sourceLangRegExp.test($page.url.pathname)) {
      turnSourceLangStepOn = true
      title = $t('stet_source_language')
      step = 1
    } else if (targetLangRegExp.test($page.url.pathname)) {
      turnSourceLangStepOn = true
      turnTargetLangStepOn = true
      turnSettingsStepOn = false
      title = $t('stet_target_language')
      step = 2
    } else if (settingsRegExp.test($page.url.pathname)) {
      turnSourceLangStepOn = true
      turnTargetLangStepOn = true
      turnSettingsStepOn = true
      title = $t('common_review')
      step = 3
    }
  }
</script>

<!-- wizard breadcrumb -->
<div class="border border-[#E5E8EB] p-4">
  <!-- if isMobile -->
  <MobileBreadcrumb
    {title}
    {step}
    {turnSourceLangStepOn}
    {turnTargetLangStepOn}
    {turnSettingsStepOn}
    {submitSourceLanguage}
    {submitTargetLanguage}
  />
  <!-- else -->
  <DesktopBreadcrumb
    {turnSourceLangStepOn}
    {turnTargetLangStepOn}
    {turnSettingsStepOn}
    {submitSourceLanguage}
    {submitTargetLanguage}
  />
  <!-- end if -->
</div>

<style lang="postcss">
  * :global(.next-button) {
    background: linear-gradient(180deg, #1876fd 0%, #015ad9 100%),
      linear-gradient(0deg, #33445c, #33445c);
  }
  * :global(.next-button:hover) {
    background: linear-gradient(180deg, #0765ec 0%, #0149c8 100%),
      linear-gradient(0deg, #33445c, #33445c);
  }
</style>
