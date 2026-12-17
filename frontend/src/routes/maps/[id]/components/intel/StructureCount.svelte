<script lang="ts">
	// Marks a system in an intel list that has structures in it. Keeps its place when it has
	// none, so the columns line up.
	import BuildingIcon from '@lucide/svelte/icons/building-2';

	import Hint from '$lib/components/Hint.svelte';

	let { count }: { count: number } = $props();
</script>

<span class="flex w-3.5 justify-center">
	{#if count > 0}
		<Hint text="{count} {count === 1 ? 'structure' : 'structures'}" label focusable={false}>
			{#snippet child({ props })}
				<span role="img" {...props} data-testid="intel-system-structures">
					<BuildingIcon class="size-3.5 text-muted-foreground" />
				</span>
			{/snippet}
		</Hint>
	{/if}
</span>
