<script lang="ts">
  import { env } from '$env/dynamic/public'
  import { t } from '$lib/l10n'
  import NoBibleWarning from '$kit/NoBibleWarning.svelte'
  import { languagesLackingBibleStore, loadNoBibleLanguages } from '$lib/passages/stores/NoBibleStore'

  // Passages: a language with no Bible text is not a block. The document is still made, with empty cells for that language, a note at the top and a warning in the file, so the
  // note is the quiet one (not blocking) and Generate stays enabled.
</script>

<NoBibleWarning
  blocking={false}
  languages={$languagesLackingBibleStore}
  message={(language) => $t('passages_no_bible', { language })}
  load={() => loadNoBibleLanguages(env.PUBLIC_BACKEND_API_URL)}
/>
