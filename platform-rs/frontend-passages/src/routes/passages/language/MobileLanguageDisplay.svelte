<script lang="ts">
  import { PUBLIC_MAX_LANGUAGES } from '$env/static/public'
  import { getCode, getName } from '$lib/utils'
  import {
    langCountStore,
    langCodesStore,
    languagesClickedOrderStore
  } from '$lib/passages/stores/LanguagesStore'

  export let handleLangChange: (e: Event, lang: string) => void
  export let showGatewayLanguages: boolean
  export let gatewayCodesAndNames: Array<string>
  export let heartCodesAndNames: Array<string>
  export let filteredGatewayCodeAndNames: Array<string>
  export let filteredHeartCodeAndNames: Array<string>
  let maxLanguages: number = PUBLIC_MAX_LANGUAGES as unknown as number
</script>

<main class="flex-1 overflow-y-auto p-4">
  {#if showGatewayLanguages}
    {#each gatewayCodesAndNames as langCodeAndName, index}
      <label for="lang-code-{index}">
        <div
          class="target py-2 ps-4"
          style={filteredGatewayCodeAndNames.includes(langCodeAndName) ? '' : 'display: none'}
        >
          <div class="target2 flex min-w-0 items-center justify-between">
            <div class="target3 flex min-w-0 items-center">
              <input
                id="lang-code-{index}"
                type="checkbox"
                value={langCodeAndName}
                checked={$languagesClickedOrderStore.includes(langCodeAndName)}
                on:change={(e) => handleLangChange(e, langCodeAndName)}
                class="checkbox-target checkbox-style"
                disabled={$langCountStore == maxLanguages &&
                  !$langCodesStore.includes(getCode(langCodeAndName))}
              />
              <span class="ps-1 min-w-0 truncate text-xl text-[#33445C]" dir="auto">{getName(langCodeAndName)}</span>
              <bdi dir="ltr" class="ms-1 shrink-0 whitespace-nowrap text-xl text-[#33445C]">({getCode(langCodeAndName)})</bdi>
            </div>
          </div>
        </div>
      </label>
    {/each}
  {:else}
    {#each heartCodesAndNames as langCodeAndName, index}
      <label for="lang-code-{index}">
        <div
          class="target py-2 ps-4"
          style={filteredHeartCodeAndNames.includes(langCodeAndName) ? '' : 'display: none'}
        >
          <div class="target2 flex min-w-0 items-center justify-between">
            <div class="target3 flex min-w-0 items-center">
              <input
                id="lang-code-{index}"
                type="checkbox"
                value={langCodeAndName}
                checked={$languagesClickedOrderStore.includes(langCodeAndName)}
                on:change={(e) => handleLangChange(e, langCodeAndName)}
                class="checkbox-target checkbox-style"
                disabled={$langCountStore == maxLanguages &&
                  !$langCodesStore.includes(getCode(langCodeAndName))}
              />
              <span class="ps-1 min-w-0 truncate text-xl text-[#33445C]" dir="auto">{getName(langCodeAndName)}</span>
              <bdi dir="ltr" class="ms-1 shrink-0 whitespace-nowrap text-xl text-[#33445C]">({getCode(langCodeAndName)})</bdi>
            </div>
          </div>
        </div>
      </label>
    {/each}
  {/if}
</main>
