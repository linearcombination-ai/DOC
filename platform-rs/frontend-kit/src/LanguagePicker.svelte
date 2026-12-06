<script lang="ts">
  // The interface-language picker: a type-to-search combobox (props only, like the rest of the kit: the app hands over the stores of its own l10n instance).
  // It renders nothing unless the server offers at least two languages (with the approval switch `required` and no approved language there is only English, so there is nothing to pick).
  // ARIA: an editable combobox with a listbox popup (WAI-ARIA Authoring Practices, "combobox with list autocomplete"); focus stays in the input and
  // `aria-activedescendant` names the highlighted option. Keys: ArrowDown/ArrowUp (open, move), Home/End (first/last), Enter (choose), Escape (close, then restore), Tab (leave).
  import type { Readable } from 'svelte/store'
  import type { WebLanguage } from './l10n/createL10n'
  import { filterLanguages } from './l10n/filterLanguages'
  import { directionOf } from './l10n/messages'

  export let languages: Readable<WebLanguage[]>
  export let language: Readable<string>
  export let setLanguage: (code: string) => Promise<void>
  export let label = 'Interface language'

  const id = `language-picker-${Math.random().toString(36).slice(2, 8)}`
  let open = false
  let typed: string | null = null // what the reader has typed; null: show the name of the language the page is in
  let active = 0

  $: current = $languages.find((l) => l.code === $language)?.name ?? $language
  $: matches = filterLanguages($languages, typed ?? '')
  $: if (active >= matches.length) active = Math.max(0, matches.length - 1)
  $: shown = typed ?? current
  $: listed = open && matches.length > 0 // nothing matches: no empty box, the reader sees that nothing is offered

  function show() {
    open = true
    const at = matches.findIndex((l) => l.code === $language)
    active = at >= 0 ? at : 0
  }

  function close() {
    open = false
    typed = null
  }

  function choose(code: string) {
    close()
    if (code !== $language) void setLanguage(code)
  }

  function onInput(e: Event) {
    typed = (e.currentTarget as HTMLInputElement).value
    open = true
    active = 0
  }

  function onKeydown(e: KeyboardEvent) {
    switch (e.key) {
      case 'ArrowDown':
        e.preventDefault()
        if (!open) show()
        else active = Math.min(active + 1, matches.length - 1)
        break
      case 'ArrowUp':
        e.preventDefault()
        if (!open) show()
        else active = Math.max(active - 1, 0)
        break
      case 'Home':
        if (open) {
          e.preventDefault()
          active = 0
        }
        break
      case 'End':
        if (open) {
          e.preventDefault()
          active = Math.max(0, matches.length - 1)
        }
        break
      case 'Enter':
        if (open) {
          e.preventDefault()
          if (matches[active]) choose(matches[active].code)
        }
        break
      case 'Escape':
        if (open) {
          e.preventDefault()
          close()
        }
        break
    }
  }

  function scrollIntoView(node: HTMLElement, isActive: boolean) {
    if (isActive) node.scrollIntoView?.({ block: 'nearest' })
    return { update: (now: boolean) => now && node.scrollIntoView?.({ block: 'nearest' }) }
  }
</script>

{#if $languages.length > 1}
  <div class="language-picker flex justify-end px-4 pt-2">
    <div class="picker-box relative">
      <input
        type="text"
        role="combobox"
        class="picker-input rounded-md border border-[#E5E8EB] bg-white px-2 py-1 text-base text-[#33445c]"
        aria-label={label}
        title={label}
        dir="auto"
        aria-expanded={listed}
        aria-controls="{id}-list"
        aria-autocomplete="list"
        aria-activedescendant={listed && matches[active] ? `${id}-${matches[active].code}` : undefined}
        autocomplete="off"
        autocapitalize="off"
        spellcheck="false"
        value={shown}
        on:focus={(e) => {
          show()
          e.currentTarget.select()
        }}
        on:click={() => !open && show()}
        on:input={onInput}
        on:keydown={onKeydown}
        on:blur={close}
      />
      {#if listed}
        <!-- mousedown is held back so the input keeps its focus (and its blur does not close the list) before the click lands -->
        <ul id="{id}-list" role="listbox" aria-label={label} class="picker-list rounded-md border border-[#E5E8EB] bg-white py-1 shadow-md" on:mousedown|preventDefault>
          {#each matches as { code, name }, i (code)}
            <li
              id="{id}-{code}"
              role="option"
              aria-selected={code === $language}
              class="picker-option cursor-pointer px-2 py-1 text-base text-[#33445c]"
              class:active={i === active}
              lang={code}
              dir={directionOf(code)}
              on:click={() => choose(code)}
              on:mousemove={() => (active = i)}
              use:scrollIntoView={i === active}
            >
              {name}
            </li>
          {/each}
        </ul>
      {/if}
    </div>
  </div>
{/if}

<style>
  .picker-input {
    inline-size: 12rem;
    max-inline-size: calc(100vw - 2rem); /* a phone: never wider than the screen */
    box-sizing: border-box;
  }
  .picker-list {
    position: absolute;
    inset-inline-end: 0;
    inset-block-start: 100%;
    margin-block-start: 0.125rem;
    z-index: 20;
    min-inline-size: 100%;
    inline-size: max-content;
    max-inline-size: calc(100vw - 2rem);
    max-block-size: min(20rem, 60vh); /* a long list scrolls; a short one is only as tall as it is */
    overflow-y: auto;
    list-style: none;
    margin-inline: 0;
    padding-inline: 0;
  }
  .picker-option {
    min-block-size: 2.25rem; /* a finger */
  }
  .picker-option.active {
    background: #eef3fb;
  }
  .picker-option[aria-selected='true'] {
    font-weight: 600;
  }
</style>
