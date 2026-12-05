<script lang="ts">
  import { t } from '$lib/l10n'
  import LanguageBasket from './LanguageBasket.svelte'
  import BookBasket from './BookBasket.svelte'
  import ResourceTypeBasket from './ResourceTypeBasket.svelte'
</script>

<div class="w-full flex-shrink-0 overflow-y-auto bg-[#f2f3f5] p-4">
  <h1 class="hidden py-4 pl-0 text-xl font-semibold text-[#33445C] sm:block">{$t('common_your_selections_heading')}</h1>
  <LanguageBasket />
  <BookBasket />
  <ResourceTypeBasket />
</div>
