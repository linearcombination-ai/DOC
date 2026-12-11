<script lang="ts">
  import { getT } from './l10n/context'
  import {
    groupFindings,
    hasNote,
    isSourceText,
    visibleFindings,
    worstSeverity,
    type DocFinding,
    type FixHint
  } from './findings'
  import FindingItem from './FindingItem.svelte'

  // the headings that are open when the note is open, in the order the person reads them (the source resources follow, folded)
  const OPEN_GROUPS = [
    { key: 'document', title: 'common_findings_group_document' },
    { key: 'input', title: 'common_findings_group_input' },
    { key: 'text', title: 'common_findings_group_text' }
  ] as const

  // The note under the download link, one component for DOC, STET and Passages. Presentational: the app fetches the findings (`findingsLoad.ts`) and hands over the list and
  // the deployment's source-fix-hint setting; the words come from the app's l10n through the kit's context.
  const t = getT()
  /** The findings of the document as the file or the API gave them: the codes the page hides are left out here (`visibleFindings`). */
  export let findings: DocFinding[] = []
  export let fixHint: FixHint = 'neutral'
  $: shown = visibleFindings(findings)

  $: grouped = groupFindings(shown)
  $: worst = worstSeverity(shown)
  // the note under the download link only for a warning or a problem; an info-only document has its findings in the details, behind a quiet link
  $: note = hasNote(shown)
  $: hasSourceText = grouped.source.some(isSourceText)
  // the groups that are open: the source group opens by itself only when there is nothing else
  $: openCount = grouped.document.length + grouped.input.length + grouped.text.length
</script>

<!-- Nothing at all when the document has no findings, when the file is not there (DOC's own stack writes none) or cannot be read: see `fetchFindings`. -->
{#if shown.length > 0}
  <details class="findings-note" data-testid="doc-findings" data-worst={worst} data-note={note}>
    <summary class="findings-summary findings-summary-{note ? worst : 'details'}"
      >{note
        ? $t('common_findings_note', { count: shown.length })
        : $t('common_findings_details_link')}</summary
    >
    <div class="findings-body">
      {#each OPEN_GROUPS as group (group.key)}
        {#if grouped[group.key].length > 0}
          <section data-group={group.key}>
            <h4 class="findings-group-title">{$t(group.title)}</h4>
            <ul>
              {#each grouped[group.key] as finding}
                <FindingItem {finding} />
              {/each}
            </ul>
          </section>
        {/if}
      {/each}
      {#if grouped.source.length > 0}
        <details class="findings-source" data-group="source" open={openCount === 0}>
          <summary class="findings-group-title"
            >{$t('common_findings_group_source')} ({grouped.source.length})</summary
          >
          {#if hasSourceText}
            <p class="findings-hint" data-testid="doc-findings-source-origin">
              {$t('common_findings_source_origin')}
            </p>
            {#if fixHint === 'neutral'}
              <p class="findings-hint" data-testid="doc-findings-source-fix-hint">
                {$t('common_findings_source_fix_hint')}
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
