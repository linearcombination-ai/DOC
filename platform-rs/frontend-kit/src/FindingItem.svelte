<script lang="ts">
  import { getT } from './l10n/context'
  import {
    examplesLine,
    messageIds,
    placesLine,
    severityMessageId,
    subjectOf,
    type DocFinding
  } from './findings'

  const t = getT()

  export let finding: DocFinding

  $: ids = messageIds(finding)
  $: subject = subjectOf(finding)
  $: severityId = severityMessageId(finding.severity)
  $: places = placesLine(finding)
  // a summary entry of STET and Passages: how many times in the document and where (`Luke 3:16 · Luke 3:18`)
  $: examples = examplesLine(finding)
</script>

<!-- One finding: the plain-language title and one line in the page language; the machine fields (language, book, chapter, resource, repository) and the backend's own English
     text, which carries the verse, the counts and the samples, under "Technical detail". Errors are prominent, warnings quiet, info quieter still. -->
<li
  class="finding finding-{finding.severity}"
  data-severity={finding.severity}
  data-code={finding.code}
>
  <p class="finding-title">
    <span class="finding-badge">{$t(severityId)}</span>
    {$t(ids.title)}
  </p>
  <p class="finding-explain">{$t(ids.explain)}</p>
  {#if places !== ''}
    <!-- the places (book chapter:verse) are Latin text and stay left to right; the count phrase is the page's own language -->
    <p class="finding-places" data-testid="finding-places">
      <bdi dir="ltr">{places}</bdi>{#if finding.count !== undefined && finding.count > 1}{' · '}{$t(
          'common_findings_in_book',
          {
            count: finding.count
          }
        )}{/if}
    </p>
  {/if}
  {#if finding.examples !== undefined && finding.count !== undefined}
    <!-- the places are references and file rows (Latin text): left to right; the count phrase is the page's own language -->
    <p class="finding-places" data-testid="finding-examples">
      {#if examples !== ''}<bdi dir="ltr">{examples}</bdi>{' · '}{/if}{$t('common_findings_in_document', {
        count: finding.count
      })}
    </p>
  {/if}
  {#if subject.length > 0}
    <p class="finding-subject" dir="ltr">{subject.join(' · ')}</p>
  {/if}
  <details class="finding-technical">
    <summary>{$t('common_findings_technical')}</summary>
    <p dir="ltr" lang="en"><code>{finding.code}</code>{finding.text ? ` — ${finding.text}` : ''}</p>
  </details>
</li>

<style lang="postcss">
  .finding {
    margin-block: 0.5rem;
    padding-inline-start: 0.75rem;
    border-inline-start: 2px solid #e5e8eb;
    color: #5b6677;
  }
  .finding-error {
    border-inline-start: 4px solid #b85659;
    color: #33445c;
  }
  .finding-info {
    border-inline-start-color: transparent;
    color: #7b8696;
  }
  .finding-title {
    font-weight: 500;
  }
  .finding-error .finding-title {
    font-weight: 600;
    color: #b85659;
  }
  .finding-badge {
    display: inline-block;
    margin-inline-end: 0.35rem;
    padding: 0 0.4rem;
    border-radius: 0.25rem;
    background: #f2f3f5;
    font-size: 0.75rem;
    font-weight: 500;
  }
  .finding-error .finding-badge {
    background: #b85659;
    color: #fff;
  }
  .finding-explain {
    margin-block-start: 0.1rem;
  }
  .finding-places {
    margin-block-start: 0.1rem;
    font-size: 0.8125rem;
    font-variant-numeric: tabular-nums;
  }
  .finding-subject {
    margin-block-start: 0.1rem;
    font-size: 0.75rem;
    color: #8a94a3;
  }
  .finding-technical {
    margin-block-start: 0.2rem;
    font-size: 0.75rem;
    color: #7b8696;
  }
  .finding-technical summary {
    cursor: pointer;
  }
  .finding-technical p {
    margin-block-start: 0.2rem;
    overflow-wrap: anywhere;
  }
</style>
