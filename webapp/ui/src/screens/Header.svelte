<script>
  import { app } from '../lib/store.svelte.js';
  import { t, prettyDate } from '../lib/i18n.svelte.js';
  import Mark from '../lib/Mark.svelte';
  import LanguagePicker from '../lib/LanguagePicker.svelte';

  const tabs = ['checkout', 'checkin', 'fines', 'finish'];
  let status = $derived(
    !app.online ? { dot: '#ff8a7a', text: t('status_offline', { count: app.pending }) }
    : app.pending ? { dot: '#ffb547', text: t('status_saving', { count: app.pending }) }
    : { dot: '#3fd27f', text: t('status_saved', { date: prettyDate(app.session.expires_at) }) }
  );
</script>

<header>
  <div class="top">
    <div class="brand"><Mark dark /><span class="display">Koha <span style="color:#5fb0ff">Offline</span><span style="color:#3fd27f">Plus</span></span></div>
    <div class="branch">{app.session.branch.name}</div>
    <div class="status" aria-live="polite"><span class="dot" style="background:{status.dot}"></span>{status.text}</div>
    <LanguagePicker dark />
  </div>
  <nav aria-label={t('nav_label')}>
    {#each tabs as id}
      <button class:on={app.tab === id} aria-current={app.tab === id ? 'page' : undefined} onclick={() => (app.tab = id)}>{t(`tab_${id}`)}</button>
    {/each}
  </nav>
</header>

<style>
  header { background: var(--navy); color: #fff; padding: 14px 16px 0; }
  .top, nav { max-width: 1240px; margin: 0 auto; display: flex; flex-wrap: wrap; align-items: center; gap: 10px 20px; }
  .brand { display: flex; align-items: center; gap: 10px; font-weight: 700; font-size: 22px; }
  .branch { color: #d4deeb; }
  .status { margin-left: auto; display: flex; align-items: center; gap: 8px; background: rgba(255,255,255,.1); border-radius: 999px; padding: 6px 14px; font-size: 14px; }
  .dot { width: 8px; height: 8px; border-radius: 50%; }
  nav { margin-top: 14px; gap: 4px; }
  nav button { background: none; border: 0; color: #d4deeb; font-weight: 600; font-size: 15px; padding: 12px 16px; border-radius: 10px 10px 0 0; cursor: pointer; min-height: 44px; }
  nav button.on { background: var(--ground); color: var(--navy); }
  nav button:focus-visible { outline: 3px solid #9cc3f5; }
</style>
