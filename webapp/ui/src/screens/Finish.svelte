<script>
  import { app, getLedger, sync, saveWorkstation, saveSettings, forget } from '../lib/store.svelte.js';
  import { transactionsFile, localYMD, addDays } from '../lib/circ.js';
  import { t, prettyDate } from '../lib/i18n.svelte.js';

  let wsName = $state(app.workstation.name);
  let loan = $state(app.settings.loanDays);

  let counts = $derived.by(() => {
    app.version;
    const c = { checkout: 0, return: 0, renew: 0, payment: 0, cents: 0 };
    for (const t of getLedger().txs) {
      if (t.workstation?.id !== app.workstation.id) continue;
      c[t.type]++;
      if (t.type === 'payment') c.cents += Math.round(parseFloat(t.amount) * 100);
    }
    return c;
  });
  let total = $derived(counts.checkout + counts.return + counts.renew + counts.payment);
  let slug = $derived(app.workstation.name.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'workstation');
  let filename = $derived(`${app.session.branch.code}-${slug}-${localYMD()}.kohaplus-tx.json`);

  // Built in the browser from this computer's own record, so it works even if the server can't be reached.
  function download() {
    const doc = transactionsFile(app.session, app.workstation, getLedger().txs);
    const url = URL.createObjectURL(new Blob([JSON.stringify(doc, null, 2)], { type: 'application/json' }));
    const a = Object.assign(document.createElement('a'), { href: url, download: filename });
    document.body.append(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  }

  function saveLoan() {
    const n = Math.max(1, Math.min(365, Math.round(Number(loan) || 14)));
    loan = n;
    saveSettings({ loanDays: n });
  }
</script>

<div class="cols">
  <section class="panel wide">
    <h2>{t('finish_heading')}</h2>
    <dl class="stats">
      <div><dt>{t('stat_checkouts')}</dt><dd>{counts.checkout}</dd></div>
      <div><dt>{t('stat_checkins')}</dt><dd>{counts.return}</dd></div>
      <div><dt>{t('stat_renewals')}</dt><dd>{counts.renew}</dd></div>
      <div><dt>{t('stat_payments')}</dt><dd>${(counts.cents / 100).toFixed(2)}</dd></div>
    </dl>
    <ol style="margin:0; padding-left:22px; display:flex; flex-direction:column; gap:8px">
      <li>{t('finish_step1', { filename })}</li>
      <li>{t('finish_step2', { branch: app.session.branch.name })}</li>
      <li>{t('finish_step3')}</li>
    </ol>
    <div style="display:flex; flex-wrap:wrap; gap:12px; align-items:center">
      <button class="btn go" disabled={!total} onclick={download}>{t('download_mine')}</button>
      <a class="btn quiet" href="api/export?workstation=all" onclick={() => sync()}>{t('download_all')}</a>
    </div>
    <p class="muted small" style="margin:0">{t('import_by', { date: prettyDate(app.session.expires_at) })}
      {#if app.pending} {t('pending_note', { count: app.pending })}{/if}</p>
  </section>

  <aside class="panel side">
    <h2>{t('this_workstation')}</h2>
    <div><label class="big" for="ws">{t('workstation_name')}</label>
      <input id="ws" class="field" maxlength="80" bind:value={wsName} onchange={() => saveWorkstation(wsName)} /></div>
    <div><label class="big" for="loan">{t('loan_period')}</label>
      <div style="display:flex; align-items:center; gap:10px">
        <input id="loan" type="number" min="1" max="365" class="field" style="width:100px; font-size:20px" bind:value={loan} onchange={saveLoan} /><span>{t('days')}</span>
      </div>
      <span class="muted small">{t('due_today', { date: prettyDate(addDays(localYMD(), Number(app.settings.loanDays) || 14)) })}</span></div>
    <div style="display:flex; flex-direction:column; gap:8px">
      <p class="muted small" style="margin:0">{t('remembers', { branch: app.session.branch.name })}</p>
      <button class="btn quiet" onclick={forget}>{t('forget')}</button>
    </div>
  </aside>
</div>
