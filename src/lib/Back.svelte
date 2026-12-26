<script lang="ts">
  // The way back to the list you came from. The back button on your mouse does the same.
  let { to = "Back", onclick }: { to?: string; onclick: () => void } = $props();
</script>

<button {onclick}><span><svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d="M10 2.5 4.5 8l5.5 5.5" fill="none" stroke="currentColor" stroke-width="2.25" stroke-linecap="round" stroke-linejoin="round" /></svg></span>{to}</button>

<style>
  button { display: inline-flex; align-items: center; gap: var(--s3); height: 40px; padding: 0 var(--s4) 0 4px; border-radius: 20px; background: var(--scrim); font-weight: 600; white-space: nowrap; transition: background-color var(--fast); }
  button:hover { background: var(--raised); }
  span { display: grid; place-content: center; width: 32px; height: 32px; border-radius: 50%; background: var(--ink); color: var(--bg); }
  svg { transition: transform var(--fast) var(--ease); }
  button:hover svg { transform: translateX(-2px); }
  button:active svg { transform: translateX(-4px); }
</style>
