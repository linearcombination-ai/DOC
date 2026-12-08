<script lang="ts">
  import { t } from '$lib/l10n'
  import Modal from '$kit/Modal.svelte'
  import ProgressIndicator from '$kit/ProgressIndicator.svelte'
  import { langCountStore } from '$lib/passages/stores/DocBadgeCountStore'
  import BlueSquareIcon from '$lib/BlueSquareIcon.svelte'
  import BlueSquareWithWhiteFillIcon from '$lib/BlueSquareWithWhiteFillIcon.svelte'
  import CheckIcon from '$kit/CheckIcon.svelte'

  function selectGatewayTab() {
    showGatewayLanguages = true
  }

  function selectHeartTab() {
    showGatewayLanguages = false
  }

  export let langCodeNameAndTypes: Array<[string, string, boolean]>
  export let showGatewayLanguages: boolean
  export let gatewaySearchTerm: string
  export let showFilterMenu: boolean
  export let showWizardBasketModal: boolean
  export let heartSearchTerm: string
</script>

<div class="ms-4 mt-2 flex items-center bg-white px-2 py-2">
  {#if !langCodeNameAndTypes || langCodeNameAndTypes.length === 0}
    <div class="ms-4">
      <ProgressIndicator />
    </div>
  {:else}
    <div class="flex flex-wrap items-center gap-y-2">
      {#if showGatewayLanguages}
        <label id="label-for-filter-gl-langs" for="filter-gl-langs" class="min-w-[17rem] max-w-full">
          <input
            id="filter-gl-langs"
            type="search"
            bind:value={gatewaySearchTerm}
            aria-label={$t('common_search_gateway_languages')}
            placeholder={$t('common_search_by_name_or_code')}
            class="search-style"
          />
        </label>
        <div class="ms-2 hidden auto-cols-fr grid-flow-col sm:grid" role="group">
          <button
            class="tab-btn min-h-[2.5rem] min-w-[9rem] max-w-[11rem] px-3 py-1 text-center rounded-s-md border-x-2 border-b-2
                    border-t-2 border-[#015ad9] bg-[#015ad9] text-xl font-medium leading-tight text-white transition duration-150 ease-in-out hover:bg-[#015ad9] focus:bg-[#015ad9] focus:outline-none focus:ring-0 active:bg-[#015ad9]"
            on:click={selectGatewayTab}
          >
            {$t('common_gateway')}
          </button>
          <button
            class="tab-btn min-h-[2.5rem] min-w-[9rem] max-w-[11rem] px-3 py-1 text-center rounded-e-md border-b-2 border-e-2
                    border-t-2 border-[#015ad9] bg-white text-xl font-medium leading-tight text-[#33445C] transition duration-150 ease-in-out hover:bg-white focus:bg-white focus:outline-none focus:ring-0 active:bg-white"
            on:click={selectHeartTab}
          >
            {$t('common_heart')}
          </button>
        </div>
        <div class="ms-2 flex sm:hidden">
          <button on:click={() => (showFilterMenu = true)}>
            {#if showFilterMenu}
              <BlueSquareWithWhiteFillIcon />
            {:else}
              <BlueSquareIcon />
            {/if}
          </button>
          <button class="ms-2" on:click={() => (showWizardBasketModal = true)}>
            <div class="relative">
              <CheckIcon />
              {#if $langCountStore > 0}
                <!-- badge -->
                <div
                  class="bg-neutral-focus absolute -end-0.5 -top-0.5
                        h-7 w-7
                        rounded-full
                        text-center text-xl text-[#33445C]"
                  style="background: linear-gradient(180deg, #1876FD 0%, #015AD9 100%);"
                >
                  <span class="text-[8px] text-white">{$langCountStore}</span>
                </div>
              {/if}
            </div>
          </button>
        </div>
        {#if showFilterMenu}
          <Modal title={$t('common_filter')} bind:showFilterMenu>
            <svelte:fragment slot="body">
              <label for="show-gateway-radio-button">
                <div
                  class="radio-target flex min-h-[48px]
                          items-center py-2 ps-4 pe-8"
                >
                  <input
                    id="show-gateway-radio-button"
                    type="radio"
                    value={true}
                    bind:group={showGatewayLanguages}
                    class="radio-style"
                  />
                  <span class="ps-1 text-xl text-[#33445C]">{$t('common_gateway_languages')}</span>
                </div>
              </label>
              <label for="show-heart-radio-button">
                <div
                  class="radio-target flex min-h-[48px]
                          items-center py-2 ps-4 pe-8"
                >
                  <input
                    id="show-heart-radio-button"
                    type="radio"
                    value={false}
                    bind:group={showGatewayLanguages}
                    class="radio-style"
                  />
                  <span class="ps-1 text-xl text-[#33445C]">{$t('common_heart_languages')}</span>
                </div>
              </label>
            </svelte:fragment>
          </Modal>
        {/if}
      {:else}
        <label id="label-for-filter-non-gl-langs" for="filter-non-gl-langs" class="min-w-[17rem] max-w-full">
          <input
            id="filter-non-gl-langs"
            type="search"
            bind:value={heartSearchTerm}
            class="search-style"
            aria-label={$t('common_search_heart_languages')}
            placeholder={$t('common_search_by_name_or_code')}
          />
        </label>
        <div class="ms-2 hidden auto-cols-fr grid-flow-col sm:grid" role="group">
          <button
            class="tab-btn min-h-[2.5rem] min-w-[9rem] max-w-[11rem] px-3 py-1 text-center rounded-s-md border-x-2 border-b-2
                    border-t-2 border-[#015ad9] bg-white text-xl font-medium leading-tight text-[#33445c] transition duration-150 ease-in-out hover:bg-white focus:bg-white focus:outline-none focus:ring-0 active:bg-white"
            on:click={selectGatewayTab}
          >
            {$t('common_gateway')}
          </button>
          <button
            class="tab-btn min-h-[2.5rem] min-w-[9rem] max-w-[11rem] px-3 py-1 text-center rounded-e-md border-b-2
                    border-e-2 border-t-2 border-[#015ad9] bg-[#015ad9] text-xl font-medium leading-tight text-white transition duration-150 ease-in-out hover:bg-[#015ad9] focus:bg-[#015ad9] focus:outline-none focus:ring-0 active:bg-[#feeed8]"
            on:click={selectHeartTab}
          >
            {$t('common_heart')}
          </button>
        </div>
        <div class="ms-2 flex sm:hidden">
          <button on:click={() => (showFilterMenu = true)}>
            {#if showFilterMenu}
              <BlueSquareWithWhiteFillIcon />
            {:else}
              <BlueSquareIcon />
            {/if}
          </button>
          <button class="ms-2" on:click={() => (showWizardBasketModal = true)}>
            <div class="relative">
              <CheckIcon />
              {#if $langCountStore > 0}
                <!-- badge -->
                <div
                  class="bg-neutral-focus absolute -end-0.5 -top-0.5
                        h-7 w-7
                        rounded-full
                        text-center text-xl text-[#33445C]"
                  style="background: linear-gradient(180deg, #1876FD 0%, #015AD9 100%);"
                >
                  <span class="text-[8px] text-white">{$langCountStore}</span>
                </div>
              {/if}
            </div>
          </button>
        </div>
        {#if showFilterMenu}
          <Modal title={$t('common_filter')} bind:showFilterMenu>
            <svelte:fragment slot="body">
              <label for="show-gateway-radio-button">
                <div
                  class="radio-target flex min-h-[48px]
                          items-center py-2 ps-4 pe-8"
                >
                  <input
                    id="show-gateway-radio-button"
                    type="radio"
                    value={true}
                    bind:group={showGatewayLanguages}
                    class="radio-style"
                  />
                  <span class="ps-1 text-xl text-[#33445C]">{$t('common_gateway_languages')}</span>
                </div>
              </label>
              <label for="show-heart-radio-button">
                <div
                  class="radio-target flex min-h-[48px]
                          items-center px-4 py-2"
                >
                  <input
                    id="show-heart-radio-button"
                    type="radio"
                    value={false}
                    bind:group={showGatewayLanguages}
                    class="radio-style"
                  />
                  <span class="ps-1 text-xl text-[#33445C]">{$t('common_heart_languages')}</span>
                </div>
              </label>
            </svelte:fragment>
          </Modal>
        {/if}
      {/if}
    </div>
  {/if}
</div>

<style global lang="postcss">
  .search-style {
    @apply h-full w-full rounded-[7px] border border-blue-500 bg-transparent px-3 py-2.5 font-sans text-xl  font-normal text-[#33445c] placeholder:text-base text-ellipsis outline outline-0 transition-all focus:ring focus:ring-indigo-200 focus:border-2 focus:border-indigo-600;
  }

  /* Tab labels differ in length by language (id: "Bahasa gerbang"): the tab grows to its label up to a limit, then the label wraps balanced onto two lines and the tab gets taller. */
  .tab-btn {
    text-wrap: balance;
    overflow-wrap: anywhere;
  }
</style>
