<script>
  import { app } from '../lib/store.svelte.js';
  import { prettyDate } from '../lib/circ.js';
  import Mark from '../lib/Mark.svelte';

  const tabs = [
    ['checkout', 'Check out'],
    ['checkin', 'Check in'],
    ['fines', 'Fines and fees'],
    ['finish', 'Send to Koha'],
  ];
  let status = $derived(
    !app.online ? { dot: '#ff8a7a', text: `Server unreachable · ${app.pending} saved on this computer` }
    : app.pending ? { dot: '#ffb547', text: `Saving ${app.pending}…` }
    : { dot: '#3fd27f', text: `All saved · data kept until ${prettyDate(app.session.expires_at)}` }
  );
</script>

<header>
  <div class="top">
    <div class="brand"><Mark dark /><span class="display">Koha <span style="color:#5fb0ff">Offline</span><span style="color:#3fd27f">Plus</span></span></div>
    <div class="branch">{app.session.branch.name}</div>
    <div class="status" aria-live="polite"><span class="dot" style="background:{status.dot}"></span>{status.text}</div>
  </div>
  <nav aria-label="Sections">
    {#each tabs as [id, label]}
      <button class:on={app.tab === id} aria-current={app.tab === id ? 'page' : undefined} onclick={() => (app.tab = id)}>{label}</button>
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
