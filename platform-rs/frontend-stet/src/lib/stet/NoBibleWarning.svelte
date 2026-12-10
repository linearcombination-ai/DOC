<script lang="ts">
  import { env } from '$env/dynamic/public'
  import { t } from '$lib/l10n'
  import NoBibleWarning from '$kit/NoBibleWarning.svelte'
  import { languagesLackingBibleStore, loadNoBibleLanguages } from '$lib/stet/stores/NoBibleStore'

  // STET: a language with no Bible text cannot be used (the job fails with `no_usfm_resource`), so the alert is the blocking one and Generate is disabled (settings page).
</script>

<NoBibleWarning
  languages={$languagesLackingBibleStore}
  message={(language) => $t('stet_no_bible', { language })}
  load={() => loadNoBibleLanguages(env.PUBLIC_BACKEND_API_URL)}
/>
