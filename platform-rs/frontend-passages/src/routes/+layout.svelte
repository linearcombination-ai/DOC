<script lang="ts">
  import '../app.pcss'
  import { onMount } from 'svelte'
  import { env } from '$env/dynamic/public'
  import LanguagePicker from '$kit/LanguagePicker.svelte'
  import { setL10n } from '$kit/l10n/context'
  import { l10n, t, language, languages, setLanguage, initL10n } from '$lib/l10n'

  // the kit's own components (Back, Next, Close, Loading) read their words from here
  setL10n(l10n)
  // after the first paint (the page is English until a language is chosen, as before): the stored choice, else the browser's language; sets <html lang dir>
  onMount(() => {
    initL10n()
  })
</script>

<LanguagePicker {languages} {language} {setLanguage} label={$t('common_interface_language')} />
<slot />
<div class="footer">
  {$t('common_system_version', { version: String(env.PUBLIC_DOC_VERSION) })}<br />
  {$t('common_released_on', { timestamp: String(env.PUBLIC_DOC_BUILD_TIMESTAMP) })}
</div>

<style lang="postcss">
  .footer {
    margin-top: 12px;
    margin-inline-start: 12px;
    /* daisyUI gives .footer width: 100%, which with the margin made every page 12px wider than the screen */
    width: auto;
  }

  :global(li.target:has(input[type='checkbox']:checked)) {
    background: #e6eefb;
  }
  :global(div.target:has(input[type='checkbox']:checked)) {
    background: #e6eefb;
  }
  :global(div.target:has(input[type='radio']:checked)) {
    background: #e6eefb;
  }
  :global(div.target2:has(input[type='checkbox']:checked) + div) {
    color: #015ad9;
  }
  :global(div.target2:has(input[type='checkbox']:checked) + span) {
    color: #015ad9;
  }
  :global(div.target3:has(input[type='checkbox']:checked) + span) {
    color: #015ad9;
  }
  :global(input.checkbox-target[type='checkbox']:checked + span) {
    color: #015ad9;
  }
  :global(.checkbox-style) {
    @apply h-4 w-4 rounded border-gray-300 bg-gray-100 text-blue-600 focus:ring-2 focus:ring-blue-500 dark:border-gray-600 dark:bg-gray-700 dark:ring-offset-gray-800 dark:focus:ring-blue-600;
  }
</style>
