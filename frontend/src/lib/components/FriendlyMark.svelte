<script lang="ts">
	// Next to the name of somebody who is on this map.
	import HandshakeIcon from '@lucide/svelte/icons/handshake';
	import Hint from '$lib/components/Hint.svelte';
</script>

<Hint text="Friendly: they are on this map" focusable={false}>
	{#snippet child({ props })}
		<span
			class="flex shrink-0 text-emerald-600 dark:text-emerald-400"
			role="img"
			aria-label="Friendly"
			{...props}
			data-testid="friendly-mark"
		>
			<HandshakeIcon class="size-3.5" />
		</span>
	{/snippet}
</Hint>
