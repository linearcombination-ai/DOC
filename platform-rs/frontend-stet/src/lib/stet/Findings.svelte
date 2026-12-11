<script lang="ts">
  import { env } from '$env/dynamic/public'
  import DocumentFindings from '$kit/DocumentFindings.svelte'
  import { fixHintSetting } from '$kit/findings'
  import { createFindingsLoader } from '$kit/findingsLoad'

  // STET's side of the findings note (the note is the kit's, the same as DOC's and the other app's): where the findings are. The API summarises the findings file of the finished
  // document (one entry per code and language, with a count and a few places): `GET /stet/findings/<key>`. No document key, no file or a failed request: nothing is shown.
  export let key: string

  const { findings, load } = createFindingsLoader()
  $: load(key ? `${env.PUBLIC_BACKEND_API_URL}/stet/findings/${key}` : '')
</script>

<DocumentFindings findings={$findings} fixHint={fixHintSetting(env.PUBLIC_SOURCE_FIX_HINT)} />
