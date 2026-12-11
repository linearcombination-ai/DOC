<script lang="ts">
  import { env } from '$env/dynamic/public'
  import DocumentFindings from '$kit/DocumentFindings.svelte'
  import { fixHintSetting } from '$kit/findings'
  import { createFindingsLoader } from '$kit/findingsLoad'

  // DOC's side of the findings note (the note itself is the kit's, shared with STET and Passages): where the findings are, and the deployment's setting.
  /** The findings file of the generated document: `<file server>/<key>.findings.json`, next to the document. */
  export let url: string

  const { findings, load } = createFindingsLoader()
  $: load(url)
  // the deployment setting DOC_SOURCE_FIX_HINT (none | neutral, default neutral), handed to this page as PUBLIC_SOURCE_FIX_HINT like the other public settings
  const fixHint = fixHintSetting(env.PUBLIC_SOURCE_FIX_HINT)
</script>

<DocumentFindings findings={$findings} {fixHint} />
