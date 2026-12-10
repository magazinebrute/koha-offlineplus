<script>
  import { app, loadFile } from '../lib/store.svelte.js';
  import Mark from '../lib/Mark.svelte';

  let over = $state(false);
  let input;

  function pick(files) {
    if (files?.length) loadFile(files[0]);
  }
</script>

<main class="load">
  <div class="logo"><Mark size={64} /><span class="display">Koha <span style="color:var(--blue)">Offline</span><span style="color:var(--green)">Plus</span></span></div>
  <h1>Keep the desk running while Koha is down</h1>

  <div
    class="drop" class:over role="region" aria-label="Load a KohaPlus file"
    ondragover={(e) => { e.preventDefault(); over = true; }}
    ondragleave={() => (over = false)}
    ondrop={(e) => { e.preventDefault(); over = false; pick(e.dataTransfer.files); }}
  >
    <svg width="44" height="44" viewBox="0 0 24 24" fill="none" stroke="var(--blue)" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 3v12"/><path d="m7 10 5 5 5-5"/><path d="M4 19h16"/></svg>
    <div class="big">Drop your KohaPlus file here</div>
    <div class="muted">The file from the weekly email or the Koha plugin, ending in .kohaplus.json.gz</div>
    <input bind:this={input} type="file" accept=".gz,.json,application/gzip,application/json" hidden onchange={(e) => pick(e.currentTarget.files)} />
    <button class="btn" disabled={app.busy} onclick={() => input.click()}>{app.busy ? 'Loading…' : 'Choose file'}</button>
    {#if app.error}<div class="note bad" role="alert">{app.error}</div>{/if}
  </div>

  <ol class="steps">
    <li><strong>1. Load the file</strong>Each computer at the desk can load the same file.</li>
    <li><strong>2. Circulate</strong>Check out, check in and take payments as usual.</li>
    <li><strong>3. Send to Koha</strong>Download your work and import it with the OfflinePlus plugin within 7 days.</li>
  </ol>
  <p class="muted small">Your library's data is kept on this server for 7 days at most, then deleted.</p>
</main>

<style>
  .load { display: flex; flex-direction: column; align-items: center; gap: 24px; padding-top: 40px; text-align: center; }
  .logo { display: flex; align-items: center; gap: 14px; font-weight: 700; font-size: clamp(28px, 6vw, 40px); color: var(--navy); }
  h1 { margin: 0; font-size: clamp(24px, 4vw, 34px); line-height: 1.1; }
  .drop { width: 100%; max-width: 720px; background: #fff; border: 2px dashed var(--blue); border-radius: 18px; padding: 40px 20px; display: flex; flex-direction: column; align-items: center; gap: 14px; }
  .drop.over { background: #e7f0fc; }
  .big { font-size: 20px; font-weight: 600; }
  .steps { width: 100%; max-width: 720px; margin: 0; padding: 0; list-style: none; display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: 16px; text-align: left; font-size: 15px; color: var(--muted); }
  .steps strong { display: block; color: var(--ink); }
</style>
