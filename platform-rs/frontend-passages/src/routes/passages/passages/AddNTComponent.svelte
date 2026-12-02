<script lang="ts">
  import { onMount } from 'svelte'
  import ProgressIndicator from '$kit/ProgressIndicator.svelte'
  import {
    passagesStore,
    addBibleReference,
    addAvailableBibleReference,
    removeBibleReference
  } from '$lib/passages/stores/PassagesStore'
  import { langCodesStore, langCountStore } from '$lib/passages/stores/LanguagesStore'
  import { getSurvey } from '$lib/api/api'
  import { env } from '$env/dynamic/public'
  import type { BibleReference } from '$lib/passages/models'
  import { matches, parseBibleReferences } from '$lib/passages/models'

  export let checkIcon: string
  export let bookCodesAndNamesLang0: [string, string][]
  export let bookCodesAndNamesLang1: [string, string][]
  let ntSurveySuccessMessage: string = ''
  let isLoadingNTSurvey = false
  let lang0NtBibleReferences: Array<BibleReference> = []
  let lang1NtBibleReferences: Array<BibleReference> = []
  let availableLang0NtBibleReferences: Array<BibleReference> = []
  let availableLang1NtBibleReferences: Array<BibleReference> = []
  let showNT: boolean = false
  let checkboxChecked: boolean

  async function handleAddNTSurveyRGPassagesClick() {
    isLoadingNTSurvey = true
    try {
      await addNTSurveyRGPassages()
      ntSurveySuccessMessage = '✔'
    } catch (error) {
      console.error('Error:', error)
    } finally {
      isLoadingNTSurvey = false
    }
  }

  async function handleRemoveNTSurveyRGPassagesClick() {
    isLoadingNTSurvey = true
    try {
      await removeNTSurveyRGPassages()
      ntSurveySuccessMessage = ''
    } catch (error) {
      console.error('Error:', error)
    } finally {
      isLoadingNTSurvey = false
    }
  }

  function handleNTSurveyCheckboxClick(event: Event) {
    const target = event.target as HTMLInputElement
    if (target.checked) {
      handleAddNTSurveyRGPassagesClick()
    } else {
      handleRemoveNTSurveyRGPassagesClick()
    }
  }

  async function getNTSurveyRGPassages(
    langCode: string,
    apiRootUrl = env.PUBLIC_BACKEND_API_URL
  ): Promise<Array<BibleReference>> {
    const response = await getSurvey(apiRootUrl, '/nt_survey_rg_passages', langCode)
    const json = response.data
    if (!response.ok) {
      console.error(response.statusText)
      throw new Error(response.statusText)
    }
    return parseBibleReferences.parse(json)
  }

  onMount(async () => {
    try {
      lang0NtBibleReferences = await getNTSurveyRGPassages($langCodesStore[0])
      // Filter down to the passages available in this language
      availableLang0NtBibleReferences = lang0NtBibleReferences.filter((ref) =>
        bookCodesAndNamesLang0.some(([code]) => code === ref.bookCode)
      )
      if ($langCountStore > 1) {
        lang1NtBibleReferences = await getNTSurveyRGPassages($langCodesStore[1])
        // Filter down to the passages available in this language
        availableLang1NtBibleReferences = lang1NtBibleReferences.filter((ref) =>
          bookCodesAndNamesLang1.some(([code]) => code === ref.bookCode)
        )
      }
      for (const bibleRef of availableLang0NtBibleReferences) {
        addAvailableBibleReference(bibleRef)
      }
      for (const bibleRef of availableLang1NtBibleReferences) {
        addAvailableBibleReference(bibleRef)
      }
    } catch (error) {
      console.error('Failed to load NT Survey RG passages:', error)
    } finally {
      console.log('NT Survey RG passages loaded successfully')
    }
  })

  export async function addNTSurveyRGPassages() {
    try {
      // Add lang0 NT RG passages to the passageStore for reference in
      // PassagesBasket.svelte
      for (const bibleRef of lang0NtBibleReferences) {
        addBibleReference(bibleRef)
      }
      for (const bibleRef of lang1NtBibleReferences) {
        addBibleReference(bibleRef)
      }
    } catch (error) {
      console.error('Failed to add NT Survey RG passages:', error)
    } finally {
      console.log('Passages added successfully')
    }
  }

  export async function removeNTSurveyRGPassages() {
    try {
      // Remove the lang0 NT RG passages from the passageStore
      for (const bibleRef of lang0NtBibleReferences) {
        removeBibleReference(bibleRef)
      }
      // Remove the lang1 NT RG passages from the passageStore
      for (const bibleRef of lang1NtBibleReferences) {
        removeBibleReference(bibleRef)
      }
    } catch (error) {
      console.error('Failed to remove NT Survey RG passages:', error)
    } finally {
      console.log('NT Survey RG Passages removed successfully')
    }
  }
  $: {
    console.log('lang0NtBibleReferences:', lang0NtBibleReferences)
    console.log('lang1NtBibleReferences:', lang1NtBibleReferences)
    console.log('availableLang0NtBibleReferences:', availableLang0NtBibleReferences)
    console.log('availableLang1NtBibleReferences:', availableLang1NtBibleReferences)
  }

  $: checkboxChecked =
    lang0NtBibleReferences.every((ref) =>
      $passagesStore.some((storeRef) => matches(storeRef, ref))
    ) &&
    ($langCountStore > 1
      ? lang1NtBibleReferences.every((ref) =>
          $passagesStore.some((storeRef) => matches(storeRef, ref))
        )
      : true)

  // Show checkbox if passages are done loading
  // NOTE: if one wanted to only show the Add NT checkbox if the
  // language actually provided some passages in the NT passages
  // collection then you would do something like check against
  // availableLang0NtBibleReferences and
  // availableLang1NtBibleReferences lengths instead
  $: showNT =
    ($langCountStore === 1 && lang0NtBibleReferences.length > 0) ||
    ($langCountStore === 2 &&
      lang0NtBibleReferences.length > 0 &&
      lang1NtBibleReferences.length > 0)

  $: labelString = 'Acquiring and loading NT survey RG passages, please be patient'
</script>

{#if showNT}
  <div id="add-nt-passages" class="mb-4 flex items-center">
    <input
      id="add-nt-survey-passages-checkbox"
      type="checkbox"
      class="checkbox-target checkbox-style"
      checked={checkboxChecked}
      on:click={handleNTSurveyCheckboxClick}
    />
    <label
      for="add-nt-survey-passages-checkbox"
      class="pl-1 text-xl font-bold text-[#33445C] {isLoadingNTSurvey || ntSurveySuccessMessage
        ? 'text-gray-400'
        : ''}">Add NT Survey Reviewers' Guide (RG) Passages</label
    >
    <div class="loader-container">
      {#if isLoadingNTSurvey}
        <div class="loader"></div>
      {:else if ntSurveySuccessMessage}
        <div class="success-message ml-2 text-green-500">
          {@html checkIcon}
        </div>
      {/if}
    </div>
  </div>
{:else}
  <ProgressIndicator {labelString} />
{/if}

<style>
  .success-message {
    transition: opacity 1s ease;
    opacity: 1;
  }
  .loader-container {
    display: flex;
    align-items: center;
  }
  .loader {
    border: 4px solid rgba(0, 0, 0, 0.1);
    border-top: 4px solid #4caf50;
    border-radius: 50%;
    width: 20px;
    height: 20px;
    animation: spin 1s linear infinite;
    margin-left: 8px;
  }
  @keyframes spin {
    0% {
      transform: rotate(0deg);
    }
    100% {
      transform: rotate(360deg);
    }
  }
</style>
