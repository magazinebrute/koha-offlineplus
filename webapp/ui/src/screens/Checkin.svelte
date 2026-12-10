<script>
  import { app, getLedger, record } from '../lib/store.svelte.js';

  let input = $state('');
  let returned = $state([]);
  let alert = $state(null);

  let mine = $derived.by(() => {
    app.version;
    const s = { checkout: 0, return: 0, renew: 0, payment: 0, cents: 0, overrides: 0 };
    for (const t of getLedger().txs) {
      if (t.workstation?.id !== app.workstation.id) continue;
      s[t.type]++;
      if (t.type === 'payment') s.cents += Math.round(parseFloat(t.amount) * 100);
      if (t.override) s.overrides++;
    }
    return s;
  });

  function nameFor(card) {
    if (!card) return null;
    return getLedger().patron(card)?.display_name || `card ${card}`;
  }

  function checkIn(e) {
    e.preventDefault();
    const b = input.trim();
    if (!b) return;
    input = '';
    const l = getLedger();
    const before = l.item(b);
    record({ type: 'return', barcode: b, warnings: before ? undefined : ['unknown_barcode'] });
    const holdFor = before?.hold_for;
    alert = holdFor ? { title: before.title, who: nameFor(holdFor), card: holdFor } : null;
    returned = [{ barcode: b, title: before?.title || 'Not in the file', was: nameFor(before?.checked_out_to), known: !!before,
      time: new Date().toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' }) }, ...returned];
  }
</script>

<div class="cols">
  <section class="panel wide">
    <h2>Check in</h2>
    <form onsubmit={checkIn}>
      <label class="big" for="ret">Item barcode</label>
      <div class="scan">
        <input id="ret" bind:value={input} placeholder="Scan items as they come back" autocomplete="off" autofocus />
        <button class="btn">Check in</button>
      </div>
    </form>
    {#if alert}
      <div class="note info" role="alert"><strong>Put on the hold shelf.</strong>&nbsp;{alert.title} is waiting for {alert.who}.</div>
    {/if}
    <div class="scroll">
      <table>
        <thead><tr><th>Title</th><th>Barcode</th><th>Was out to</th><th class="r">Time</th></tr></thead>
        <tbody>
          {#each returned as r, i (i + r.barcode)}
            <tr><td><strong>{r.title}</strong></td><td>{r.barcode}</td>
              <td>{#if r.was}{r.was}{:else if !r.known}<span style="color:var(--amber)">Not in this file</span>{:else}<span class="muted">Not checked out</span>{/if}</td>
              <td class="r">{r.time}</td></tr>
          {:else}
            <tr><td colspan="4" class="empty">Returned items appear here.</td></tr>
          {/each}
        </tbody>
      </table>
    </div>
  </section>

  <aside class="panel side">
    <strong>On this workstation</strong>
    <dl class="stats">
      <div><dt>Checked out</dt><dd>{mine.checkout}</dd></div>
      <div><dt>Checked in</dt><dd>{mine.return}</dd></div>
      <div><dt>Payments</dt><dd>${(mine.cents / 100).toFixed(2)}</dd></div>
      <div><dt>Overrides</dt><dd style="color:var(--amber)">{mine.overrides}</dd></div>
    </dl>
    <p class="muted small" style="margin:0">Every scan is saved on this computer as it happens, so closing the browser loses nothing.</p>
  </aside>
</div>
