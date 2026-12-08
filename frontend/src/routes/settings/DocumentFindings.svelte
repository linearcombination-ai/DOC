<script lang="ts">
  import { t } from '$lib/l10n'
  import { env } from '$env/dynamic/public'
  import {
    fetchFindings,
    fixHintSetting,
    groupFindings,
    hasNote,
    isSourceText,
    worstSeverity,
    type DocFinding
  } from '$lib/findings'
  import FindingItem from './FindingItem.svelte'

  /** The findings file of the generated document: `<file server>/<key>.findings.json`, next to the document. */
  export let url: string

  let findings: DocFinding[] = []
  // a document generated again changes `url`; the answer of an earlier fetch must not replace the answer of the later one
  let latest = 0

  async function load(from: string) {
    const mine = ++latest
    findings = []
    if (from === '') return
    const found = await fetchFindings(from)
    if (mine === latest) findings = found
  }
  $: load(url)

  $: grouped = groupFindings(findings)
  $: worst = worstSeverity(findings)
  // the note under the download link only for a warning or a problem; an info-only document has its findings in the details, behind a quiet link
  $: note = hasNote(findings)
  $: hasSourceText = grouped.source.some(isSourceText)
  // the deployment setting DOC_SOURCE_FIX_HINT (none | neutral, default neutral), handed to this page as PUBLIC_SOURCE_FIX_HINT like the other public settings
  const fixHint = fixHintSetting(env.PUBLIC_SOURCE_FIX_HINT)
</script>

<!-- Nothing at all when the document has no findings, when the file is not there (DOC's own stack writes none) or cannot be read: see `fetchFindings`. -->
{#if findings.length > 0}
  <details class="findings-note" data-testid="doc-findings" data-worst={worst} data-note={note}>
    <summary class="findings-summary findings-summary-{note ? worst : 'details'}"
      >{note
        ? $t('doc_findings_note', { count: findings.length })
        : $t('doc_findings_details_link')}</summary
    >
    <div class="findings-body">
      {#if grouped.document.length > 0}
        <section data-group="document">
          <h4 class="findings-group-title">{$t('doc_findings_group_document')}</h4>
          <ul>
            {#each grouped.document as finding}
              <FindingItem {finding} />
            {/each}
          </ul>
        </section>
      {/if}
      {#if grouped.source.length > 0}
        <details class="findings-source" data-group="source" open={grouped.document.length === 0}>
          <summary class="findings-group-title"
            >{$t('doc_findings_group_source')} ({grouped.source.length})</summary
          >
          <p class="findings-hint">{$t('doc_findings_source_hint')}</p>
          {#if hasSourceText}
            <p class="findings-hint" data-testid="doc-findings-source-origin">
              {$t('doc_findings_source_origin')}
            </p>
            {#if fixHint === 'neutral'}
              <p class="findings-hint" data-testid="doc-findings-source-fix-hint">
                {$t('doc_findings_source_fix_hint')}
              </p>
            {/if}
          {/if}
          <ul>
            {#each grouped.source as finding}
              <FindingItem {finding} />
            {/each}
          </ul>
        </details>
      {/if}
    </div>
  </details>
{/if}

<style lang="postcss">
  .findings-note {
    margin-block-start: 1rem;
    font-size: 0.875rem;
    text-align: start;
  }
  .findings-summary {
    cursor: pointer;
    color: #7b8696;
  }
  .findings-summary-details {
    color: #8a94a3;
    font-size: 0.8125rem;
  }
  .findings-summary-warning {
    color: #5b6677;
  }
  .findings-summary-error {
    color: #b85659;
    font-weight: 600;
  }
  .findings-body {
    margin-block-start: 0.5rem;
    padding: 0.5rem 0.75rem;
    border: 1px solid #e5e8eb;
    border-radius: 0.375rem;
    background: #fafbfc;
  }
  .findings-group-title {
    font-weight: 600;
    color: #33445c;
  }
  .findings-source {
    margin-block-start: 0.75rem;
  }
  .findings-source > summary {
    cursor: pointer;
  }
  .findings-hint {
    margin-block-start: 0.25rem;
    font-size: 0.75rem;
    color: #7b8696;
  }
</style>
