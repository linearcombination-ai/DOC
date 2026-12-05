<script lang="ts">
  import { t } from '$lib/l10n'
  import { goto } from '$app/navigation'
  import { page, navigating } from '$app/stores'
  import { langCodesStore } from '$lib/stores/LanguagesStore'
  import { bookCountStore } from '$lib/stores/BooksStore'
  import { resourceTypesStore, resourceTypesCountStore } from '$lib/stores/ResourceTypesStore'
  import {
    getResourceTypeLangCode,
    resetStores,
    langRegExp,
    bookRegExp,
    resourceTypeRegExp,
    settingsRegExp
  } from '$lib/utils'
  import MobileBreadcrumb from '$lib/MobileBreadcrumb.svelte'
  import DesktopBreadcrumb from '$lib/DesktopBreadcrumb.svelte'

  function submitLanguages() {
    resetStores('notifications')
    goto('/books')
  }

  function submitBooks() {
    resetStores('notifications')
    goto('/resource_types')
  }

  function submitResourceTypes() {
    resetStores('notifications')
    goto('/settings')
  }

  // Turn off and on breadcrumb number circles
  let turnLangStepOn: boolean = false
  let turnBookStepOn: boolean = false
  let turnResourceTypeStepOn: boolean = false
  let turnSettingsStepOn: boolean = false
  // Title and label for breadcrumb for mobile (mobile = anything
  // under sm size according to our use of tailwindcss)
  let titleId: 'doc_step_languages' | 'doc_step_books' | 'doc_step_resource_types' | 'common_review' =
    'doc_step_languages'
  let step: number = 1
  $: title = $t(titleId)
  $: {
    if (langRegExp.test($page.url.pathname)) {
      turnLangStepOn = true
      titleId = 'doc_step_languages'
      step = 1
    } else if (bookRegExp.test($page.url.pathname)) {
      turnLangStepOn = true
      turnBookStepOn = true
      turnResourceTypeStepOn = false
      turnSettingsStepOn = false
      titleId = 'doc_step_books'
      step = 2
    } else if (resourceTypeRegExp.test($page.url.pathname)) {
      turnLangStepOn = true
      turnBookStepOn = true
      turnResourceTypeStepOn = true
      turnSettingsStepOn = false
      titleId = 'doc_step_resource_types'
      step = 3
    } else if (settingsRegExp.test($page.url.pathname)) {
      turnLangStepOn = true
      turnBookStepOn = true
      turnResourceTypeStepOn = true
      turnSettingsStepOn = true
      titleId = 'common_review'
      step = 4
    }
  }

  let numLang0ResourceTypes = 0
  let numLang1ResourceTypes = 0
  $: {
    numLang0ResourceTypes = $resourceTypesStore.filter(
      (item) => $langCodesStore[0] !== getResourceTypeLangCode(item)
    ).length
    numLang1ResourceTypes = $resourceTypesStore.filter(
      (item) => $langCodesStore[1] !== getResourceTypeLangCode(item)
    ).length
  }
</script>

<!-- wizard breadcrumb -->
<div class="border border-[#E5E8EB] p-4">
  <!-- if isMobile -->
  <MobileBreadcrumb
    {title}
    {step}
    {turnLangStepOn}
    {turnBookStepOn}
    {turnResourceTypeStepOn}
    {turnSettingsStepOn}
    {submitLanguages}
    {submitBooks}
    {submitResourceTypes}
    {numLang0ResourceTypes}
    {numLang1ResourceTypes}
  />
  <!-- else -->
  <DesktopBreadcrumb
    {turnLangStepOn}
    {turnBookStepOn}
    {turnResourceTypeStepOn}
    {turnSettingsStepOn}
    {submitLanguages}
    {submitBooks}
    {submitResourceTypes}
    {numLang0ResourceTypes}
    {numLang1ResourceTypes}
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
