<script>
  import { onMount } from 'svelte';
  import { app, start } from './lib/store.svelte.js';
  import { t } from './lib/i18n.svelte.js';
  import Header from './screens/Header.svelte';
  import Load from './screens/Load.svelte';
  import Checkout from './screens/Checkout.svelte';
  import Checkin from './screens/Checkin.svelte';
  import Fines from './screens/Fines.svelte';
  import Finish from './screens/Finish.svelte';

  onMount(start);
</script>

{#if app.phase === 'starting'}
  <main><p class="muted">{t('loading')}</p></main>
{:else if app.phase === 'load'}
  <Load />
{:else}
  <Header />
  <main>
    {#if app.error}<div class="note bad" role="alert" style="margin-bottom: 16px">{app.error}</div>{/if}
    {#if app.tab === 'checkout'}<Checkout />
    {:else if app.tab === 'checkin'}<Checkin />
    {:else if app.tab === 'fines'}<Fines />
    {:else}<Finish />{/if}
  </main>
{/if}
