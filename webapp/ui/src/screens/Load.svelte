<script>
  import { app, loadFile, downloadLeftover } from '../lib/store.svelte.js';
  import Mark from '../lib/Mark.svelte';
  import LanguagePicker from '../lib/LanguagePicker.svelte';
  import { t, prettyDate } from '../lib/i18n.svelte.js';

  let over = $state(false);
  let input;

  function pick(files) {
    if (files?.length) loadFile(files[0]);
  }
</script>

<main class="load">
  <div class="lang"><LanguagePicker /></div>
  <div class="logo"><Mark size={64} /><span class="display">Koha <span style="color:var(--blue)">Offline</span><span style="color:var(--green)">Plus</span></span></div>
  <h1>{t('load_heading')}</h1>

  <div
    class="drop" class:over role="region" aria-label={t('load_region')}
    ondragover={(e) => { e.preventDefault(); over = true; }}
    ondragleave={() => (over = false)}
    ondrop={(e) => { e.preventDefault(); over = false; pick(e.dataTransfer.files); }}
  >
    <svg width="44" height="44" viewBox="0 0 24 24" fill="none" stroke="var(--blue)" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 3v12"/><path d="m7 10 5 5 5-5"/><path d="M4 19h16"/></svg>
    <div class="big">{t('load_drop')}</div>
    <div class="muted">{t('load_hint')}</div>
    <input bind:this={input} type="file" accept=".gz,.json,application/gzip,application/json" hidden onchange={(e) => pick(e.currentTarget.files)} />
    <button class="btn" disabled={app.busy} onclick={() => input.click()}>{app.busy ? t('loading') : t('load_choose')}</button>
    {#if app.error}<div class="note bad" role="alert">{app.error}</div>{/if}
  </div>

  {#if app.leftovers.length}
    <section class="leftovers" aria-labelledby="leftover-h">
      <h2 id="leftover-h">{t('leftover_heading')}</h2>
      <p class="muted small">{t('leftover_body')}</p>
      {#each app.leftovers as l (l.session.export_id)}
        <div class="leftover">
          <span>{t('leftover_row', { branch: l.session.branch.name, count: l.count, date: prettyDate(l.session.created_at) })}</span>
          <button class="btn go" onclick={() => downloadLeftover(l.session.export_id)}>{t('leftover_download')}</button>
        </div>
      {/each}
    </section>
  {/if}

  <ol class="steps">
    <li><strong>1. {t('step1_title')}</strong>{t('step1_body')}</li>
    <li><strong>2. {t('step2_title')}</strong>{t('step2_body')}</li>
    <li><strong>3. {t('step3_title')}</strong>{t('step3_body')}</li>
  </ol>
  <p class="muted small">{t('load_retention')}</p>
</main>

<style>
  .lang { align-self: flex-end; margin-bottom: -16px; }
  .load { display: flex; flex-direction: column; align-items: center; gap: 24px; padding-top: 40px; text-align: center; }
  .logo { display: flex; align-items: center; gap: 14px; font-weight: 700; font-size: clamp(28px, 6vw, 40px); color: var(--navy); }
  h1 { margin: 0; font-size: clamp(24px, 4vw, 34px); line-height: 1.1; }
  .drop { width: 100%; max-width: 720px; background: #fff; border: 2px dashed var(--blue); border-radius: 18px; padding: 40px 20px; display: flex; flex-direction: column; align-items: center; gap: 14px; }
  .drop.over { background: #e7f0fc; }
  .big { font-size: 20px; font-weight: 600; }
  .leftovers { width: 100%; max-width: 720px; background: #fff7e8; border: 1px solid #ffb547; border-radius: 14px; padding: 16px 20px; text-align: left; }
  .leftovers h2 { margin: 0 0 4px; font-size: 18px; }
  .leftover { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 10px; padding-top: 10px; }
  .steps { width: 100%; max-width: 720px; margin: 0; padding: 0; list-style: none; display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: 16px; text-align: left; font-size: 15px; color: var(--muted); }
  .steps strong { display: block; color: var(--ink); }
</style>
