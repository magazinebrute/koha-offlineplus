<script>
  import { getLedger } from './store.svelte.js';

  let { id, onpick, inputEl = $bindable() } = $props();
  let value = $state('');
  let matches = $state([]);
  let message = $state('');

  function submit(e) {
    e.preventDefault();
    const r = getLedger().lookup(value);
    message = ''; matches = [];
    if (r.kind === 'card') { value = ''; onpick(r.card); }
    else if (r.kind === 'pick') matches = r.matches;
    else if (r.kind === 'none') message = `No patron in the file matches "${r.query}".`;
  }

  function pick(card) { value = ''; matches = []; onpick(card); }
</script>

<form onsubmit={submit}>
  <div>
    <label class="big" for={id}>Patron</label>
    <div class="scan">
      <input {id} bind:this={inputEl} bind:value placeholder="Scan a card or type a name" autocomplete="off" autofocus />
      <button class="btn">Find</button>
    </div>
  </div>
  {#if message}<div class="note warn" role="alert">{message}</div>{/if}
  {#if matches.length}
    <div class="muted small" style="margin-top:10px">{matches.length === 25 ? 'First 25 matches. Type more of the name to narrow it.' : `${matches.length} matches. Pick one:`}</div>
    <ul class="picks">
      {#each matches as p (p.cardnumber)}
        <li><button type="button" onclick={() => pick(p.cardnumber)}>
          <strong>{p.display_name}</strong>
          <span class="muted small">Card {p.cardnumber} · {p.category}{#if p.blocks?.length} · Blocked{/if}{#if Number(p.fines_total) > 0} · owes ${p.fines_total}{/if}</span>
        </button></li>
      {/each}
    </ul>
  {/if}
</form>
