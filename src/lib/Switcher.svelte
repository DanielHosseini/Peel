<script lang="ts">
  let { options, value = $bindable(), label, disabled = false }: { options: [string, string][]; value: string; label: string; disabled?: boolean } = $props();
  const id = $props.id();
</script>

<div class="switch" role="radiogroup" aria-label={label}>
  {#each options as [k, name] (k)}<label><input type="radio" name={id} value={k} {disabled} bind:group={value} /><span>{name}</span></label>{/each}
</div>

<style>
  .switch { position: relative; display: flex; padding: 2px; border-radius: 10px; background: var(--track, var(--panel)); }
  label { cursor: pointer; }
  input { position: absolute; opacity: 0; pointer-events: none; }
  span { display: grid; place-content: center; height: 32px; padding: 0 var(--s3); border-radius: 8px; color: var(--soft); font-size: var(--small); font-weight: 600; white-space: nowrap; transition: background-color var(--fast), color var(--fast); }
  label:hover span, :checked + span { color: var(--ink); }
  :checked + span { background: var(--raised); }
  :disabled + span { opacity: 0.55; cursor: not-allowed; }
  :focus-visible + span { outline: 2px solid var(--ink); outline-offset: 2px; }
</style>
