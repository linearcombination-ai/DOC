<script lang="ts">
  import { t } from '$lib/l10n'
  import { env } from '$env/dynamic/public'
  import DownloadButton from './DownloadButton.svelte'
  import Findings from '$lib/passages/Findings.svelte'
  import { documentReadyStore, errorStore, failureStore } from '$lib/passages/stores/NotificationStore'
  import {
    langCodesStore,
    langCountStore,
    langNamesStore
  } from '$lib/passages/stores/LanguagesStore'
  import { passagesStore, availablePassagesStore } from '$lib/passages/stores/PassagesStore'
  import {
    emailStore,
    documentRequestKeyStore,
    settingsUpdatedStore
  } from '$lib/passages/stores/SettingsStore'
  import { taskStateStore } from '$lib/passages/stores/TaskStore'
  import { isAvailable } from '$lib/passages/utils'
  import LogRocket from 'logrocket'
  import TaskStatus from './TaskStatus.svelte'
  import NoBibleWarning from '$lib/passages/NoBibleWarning.svelte'
  import type { PassagesDocumentRequest } from '$lib/passages/models'
  import { getTaskStatus, postDocumentRequest } from '$lib/api/api'
  import type { PassagesDocumentRequestBody } from '$lib/api/api'
  import { toSnakeCase } from '$lib/camel-to-snake-case-util'
  import ErrorAlertIcon from '$kit/ErrorAlertIcon.svelte'
  import {
    failureWords,
    jobFailure,
    networkFailure,
    requestFailure,
    type Failure
  } from '$kit/failures'
  import { bookCodes } from '$lib/bible-books'
  import type { BibleReference, BibleReferenceWithAvailability } from '$lib/passages/models'

  let apiRootUrl = env.PUBLIC_BACKEND_API_URL
  let fileServerUrl: string = env.PUBLIC_FILE_SERVER_URL

  async function poll(taskId: string): Promise<string | [string, unknown]> {
    console.log(`taskId in poll: ${taskId}`)
    let res = await getTaskStatus(apiRootUrl, taskId)
    if (!res.ok) throw new Error(`task status answered ${res.status}`)
    let json = res.data
    let state = json?.state
    // the result of a finished job: the document's key on success, `{code, message, retryable}` on failure
    if (state === 'SUCCESS' || state === 'FAILURE') {
      return [state, json?.result]
    }
    return state
  }

  // The words of a failure and the request id the person can report (docs/L10N.md, "Plain errors").
  let requestId: string | null = null
  function showFailure(failure: Failure) {
    $failureStore = failure
    $errorStore = failure.code ?? failure.kind
    $taskStateStore = ''
    generatingDocument = false
  }
  $: words = failureWords($failureStore ?? jobFailure(undefined), $t, {
    source: $langCodesStore[0] ? [$langCodesStore[0], $langNamesStore[0]] : undefined,
    target: $langCodesStore[1] ? [$langCodesStore[1], $langNamesStore[1]] : undefined
  })

  $: generatingDocument = false

  $: allPassages = $passagesStore || []
  $: console.log('allPassages:', allPassages)
  $: sortedPassages = allPassages?.slice().sort((a: BibleReference, b: BibleReference) => {
    const indexA = bookCodes.indexOf(a.bookCode)
    const indexB = bookCodes.indexOf(b.bookCode)
    if (indexA !== indexB) return indexA - indexB
    // Compare startChapter
    if (a.startChapter !== b.startChapter) return a.startChapter - b.startChapter
    // Compare start chapter's verse ref
    const startVerseA = parseInt(a.startChapterVerseRef, 10)
    const startVerseB = parseInt(b.startChapterVerseRef, 10)
    if (startVerseA !== startVerseB) return startVerseA - startVerseB
    // Compare endChapter (if present, otherwise use startChapter)
    const endChapterA = a.endChapter ?? a.startChapter
    const endChapterB = b.endChapter ?? b.startChapter
    if (endChapterA !== endChapterB) return endChapterA - endChapterB
    // Compare end chapter's verse ref (if present, otherwise use startChapterVerseRef)
    const endVerseA = parseInt(a.endChapterVerseRef ?? a.startChapterVerseRef, 10)
    const endVerseB = parseInt(b.endChapterVerseRef ?? b.startChapterVerseRef, 10)
    return endVerseA - endVerseB
  })

  async function generateDocument() {
    // Update some UI-related state
    generatingDocument = true
    $settingsUpdatedStore = false
    const documentRequest: PassagesDocumentRequest = {
      lang0Code: $langCodesStore[0],
      lang0Name: $langNamesStore[0],
      lang1Code: $langCountStore > 1 ? $langCodesStore[1] : null,
      lang1Name: $langCountStore > 1 ? $langNamesStore[1] : null,
      bibleReferences: sortedPassages.map(
        (ref) =>
          ({
            reference: ref,
            isAvailable: isAvailable(ref, availablePassages)
          }) as BibleReferenceWithAvailability
      ),
      emailAddress: $emailStore
    }
    console.log('document request: ', JSON.stringify(toSnakeCase(documentRequest), null, 2))
    $errorStore = null
    $failureStore = null
    requestId = null
    $documentReadyStore = false
    $documentRequestKeyStore = ''
    // toSnakeCase for the endpoint (the contract's field names)
    let response: Awaited<ReturnType<typeof postDocumentRequest>>
    try {
      response = await postDocumentRequest(
        apiRootUrl,
        toSnakeCase(documentRequest) as unknown as PassagesDocumentRequestBody
      )
    } catch (err) {
      console.error(err)
      showFailure(networkFailure())
      return
    }
    const data = response.data
    requestId = response.requestId
    if (!response.ok) {
      console.error(`data.detail: ${data.detail}`)
      showFailure(requestFailure(response.status, data, response.requestId))
    } else {
      console.log(`data: ${JSON.stringify(data)}`)
      let failedPolls = 0
      const timerIntervalId = setInterval(async function () {
        // Poll the server for the task state and result
        let results: string | [string, unknown]
        try {
          results = await poll(data.task_id)
          failedPolls = 0
        } catch (err) {
          // no answer: keep asking, and say so in words if none comes for half a minute
          console.error(err)
          failedPolls += 1
          if (failedPolls >= 6) {
            showFailure(networkFailure())
            clearInterval(timerIntervalId)
          }
          return
        }
        console.log(`results: ${results}`)
        $taskStateStore = Array.isArray(results) ? results[0] : results
        console.log(`$taskStateStore: ${$taskStateStore}`)
        if ($taskStateStore === 'SUCCESS' && Array.isArray(results) && results[1]) {
          let finishedDocumentRequestKey = results[1] as string
          console.log(`finishedDocumentReuestKey: ${finishedDocumentRequestKey}`)
          // Update some UI-related state
          $documentReadyStore = true
          $documentRequestKeyStore = finishedDocumentRequestKey
          $errorStore = null
          $taskStateStore = ''
          generatingDocument = false
          clearInterval(timerIntervalId)
        } else if ($taskStateStore === 'FAILURE') {
          console.log("We're sorry, an internal error occurred which we'll investigate.")
          // Update some UI-related state: the failure says why, in words
          showFailure(jobFailure(Array.isArray(results) ? results[1] : undefined, requestId ?? undefined))
          clearInterval(timerIntervalId)
        }
      }, 5000)
    }
  }

  // Reactively set/store email (for this session) and identify session to
  // LogRocket
  $: {
    // Deal with empty string case
    if ($emailStore && $emailStore === '') {
      $emailStore = null
      LogRocket.identify($documentRequestKeyStore)
      // Deal with undefined case
    } else if ($emailStore === undefined) {
      $emailStore = null
      LogRocket.identify($documentRequestKeyStore)
      // Deal with non-empty string
    } else if ($emailStore && $emailStore !== '') {
      $emailStore = $emailStore.trim()
      // The LogRocket init call has been moved to App.svelte to be earlier in
      // the loading process so that hopefully more of the session
      // is recorded.
      // Send email to LogRocket to identify session.
      LogRocket.identify($emailStore)
    }
  }

  // Reactively set download URLs of generated documents
  let docxDownloadUrl: string
  $: docxDownloadUrl = `${fileServerUrl}/passages_${$documentRequestKeyStore}.docx`

  function viewFromUrl(url: string) {
    console.log(`url: ${url}`)
    window.open(url, '_blank')
  }

  // Warn user when they attempt to reload page or close tab
  window.addEventListener('beforeunload', (event) => {
    if (generatingDocument) {
      event.returnValue = `Are you sure you want to leave while your document is being generated?`
    }
  })

  $: availablePassages = $availablePassagesStore

  $: console.log('langNamesStore:', $langNamesStore)
</script>

<div class="bg-white pb-4 pt-12">
  {#if $errorStore}
    <div class="bg-white" role="alert" data-testid="generate-failure">
      <ErrorAlertIcon />
      <div class="m-auto"><h3 class="text-center text-[#B85659]">{$t('common_error_title')}</h3></div>
      <div class="m-auto">
        <p class="text-xl text-[#33445C]" data-testid="failure-text">{words.text}</p>
        {#if words.reference}
          <p class="mt-2 text-sm text-[#6B7685]" data-testid="failure-reference">{words.reference}</p>
        {/if}
      </div>
    </div>
  {:else if (!generatingDocument && !$documentReadyStore) || $settingsUpdatedStore}
    <NoBibleWarning />
    {#if $langCodesStore}
      <div class="pb-4">
        <button
          class="blue-gradient w-1/2 rounded-md p-4 text-center"
          on:click={() => generateDocument()}
        >
          <span class="text-xl text-white">{$t('common_generate_file')}</span>
        </button>
      </div>
    {:else}
      <div class="pb-4">
        <button class="gray-gradiant btn-disabled w-1/2 rounded-md p-4 text-center">
          <span class="text-xl text-[#b3b9c2]" style="color: #140e0866">{$t('common_generate_file')}</span>
        </button>
      </div>
    {/if}
  {:else}
    {#if !$documentReadyStore}
      <TaskStatus />
    {/if}
    {#if $documentReadyStore}
      <div class="bg-white">
        <div class="h-1 w-1/2 bg-[#F2F3F5]">
          <div class="blue-gradient-bar h-1" style="width: 100%" />
        </div>
        <div class="m-auto"><h3 class="text-xl text-[#82A93F]">{$t('common_complete')}</h3></div>
        <div class="m-auto mt-4">
          <DownloadButton buttonText={$t('common_download_docx')} url={docxDownloadUrl} />
        </div>
        <!-- what could not be read or found, in plain words (the kit's note, the same as DOC's); nothing when the document has no findings -->
        <div class="mt-2 text-[#33445C]"><Findings key={$documentRequestKeyStore} /></div>
        <div class="mt-4 text-[#33445C]">
          <p>
            {$t('common_missing_fonts_intro')}
            <span style="text-decoration-line: underline;">
              <a
                href="https://github.com/Bible-Translation-Tools/ScriptureAppBuilder-pipeline/tree/base/ContainerImage/home/fonts"
                target="_blank">{$t('common_fonts_link')}</a
              >
            </span>
          </p>
        </div>
        <div class="mt-4 text-xl text-[#33445C]">
          <p>
            {$t('common_missing_fonts_help')}
          </p>
        </div>
      </div>
    {:else}
      <button
        class="mb-4 mt-2 w-1/2 rounded-md
                    border border-[#E5E8EB] bg-[#F2F3F5] p-4
                    text-center text-xl text-[#B3B9C2] hover:bg-[#efefef]"
        disabled
      >
        {$t('common_download')}
      </button>
      <p class="mt-4 text-xl italic text-[#B3B9C2]">
        {$t('common_patience')}
      </p>
    {/if}
  {/if}
</div>

<style lang="postcss">
  * :global(.gray-gradiant) {
    background:
      linear-gradient(0deg, rgba(20, 14, 8, 0.05), rgba(20, 14, 8, 0.05)),
      linear-gradient(0deg, rgba(20, 14, 8, 0), rgba(20, 14, 8, 0));
  }
  * :global(.gray-gradient:hover) {
    background:
      linear-gradient(0deg, rgba(20, 14, 8, 0.3), rgba(20, 14, 8, 0.3)),
      linear-gradient(0deg, rgba(20, 14, 8, 0.05), rgba(20, 14, 8, 0.05));
  }
  * :global(.blue-gradient) {
    background:
      linear-gradient(180deg, #1876fd 0%, #015ad9 100%), linear-gradient(0deg, #33445c, #33445c);
  }
  * :global(.blue-gradient-bar) {
    background: linear-gradient(180deg, #1876fd 0%, #015ad9 100%);
  }
</style>
