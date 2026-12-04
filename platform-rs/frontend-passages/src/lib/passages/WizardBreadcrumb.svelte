<script lang="ts">
  import { t } from '$lib/l10n'
  import { goto } from '$app/navigation'
  import { page, navigating } from '$app/stores'
  import { resetStores, langRegExp, passagesRegExp, settingsRegExp } from '$lib/passages/utils'
  import MobileBreadcrumb from '$lib/passages/MobileBreadcrumb.svelte'
  import DesktopBreadcrumb from '$lib/passages/DesktopBreadcrumb.svelte'

  function submitLanguage() {
    resetStores('notifications')
    goto(`/passages/passages`)
  }

  function submitPassages() {
    resetStores('notifications')
    goto('/passages/settings')
  }

  // Turn off and on breadcrumb number circles
  let turnLangStepOn: boolean = false
  let turnPassagesStepOn: boolean = false
  let turnSettingsStepOn: boolean = false
  // Title and label for breadcrumb for mobile (mobile = anything
  // under sm size according to our use of tailwindcss)
  let title: string = $t('passages_language')
  let step: number = 1
  $: {
    if (langRegExp.test($page.url.pathname)) {
      turnLangStepOn = true
      title = $t('passages_language')
      step = 1
    } else if (passagesRegExp.test($page.url.pathname)) {
      turnLangStepOn = true
      turnPassagesStepOn = true
      turnSettingsStepOn = false
      title = $t('passages_passages')
      step = 2
    } else if (settingsRegExp.test($page.url.pathname)) {
      turnLangStepOn = true
      turnPassagesStepOn = true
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
    {turnLangStepOn}
    {turnPassagesStepOn}
    {turnSettingsStepOn}
    {submitLanguage}
    {submitPassages}
  />
  <!-- else -->
  <DesktopBreadcrumb
    {turnLangStepOn}
    {turnPassagesStepOn}
    {turnSettingsStepOn}
    {submitLanguage}
    {submitPassages}
  />
  <!-- end if -->
</div>

<style lang="postcss">
  * :global(.next-button) {
    background:
      linear-gradient(180deg, #1876fd 0%, #015ad9 100%), linear-gradient(0deg, #33445c, #33445c);
  }
  * :global(.next-button:hover) {
    background:
      linear-gradient(180deg, #0765ec 0%, #0149c8 100%), linear-gradient(0deg, #33445c, #33445c);
  }
</style>
