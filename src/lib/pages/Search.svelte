<script lang="ts">
  let { value = $bindable(""), go }: { value: string; /** what Enter does */ go?: () => void } = $props();
</script>

<label>
  <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true"><path d="M6 1.5a4.5 4.5 0 1 0 0 9 4.5 4.5 0 0 0 0-9Zm3.3 7.8L12.5 12.5" fill="none" stroke="currentColor" stroke-width="1.5" /></svg>
  <input type="search" placeholder="Find a champion" aria-label="Find a champion" spellcheck="false" autocomplete="off" bind:value onkeydown={(e) => { if (e.key === "Escape") value = ""; else if (e.key === "Enter") go?.(); }} />
</label>

<style>
  label { position: relative; display: block; width: 200px; color: var(--soft); }
  svg { position: absolute; left: 12px; top: 11px; }
  input { width: 100%; height: 36px; padding: 0 var(--s3) 0 34px; border: 0; border-radius: 10px; background: var(--panel); color: var(--ink); font-size: var(--small); font-weight: 600; transition: background-color var(--fast); }
  input:hover, input:focus { background: var(--raised); }
  input::placeholder { color: var(--soft); opacity: 1; }
  input::-webkit-search-cancel-button { appearance: none; }
</style>
