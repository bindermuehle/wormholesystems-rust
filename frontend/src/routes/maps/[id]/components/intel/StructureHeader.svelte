<script lang="ts">
	// What a structure is and where: the top of every panel about one.
	import CrosshairIcon from '@lucide/svelte/icons/crosshair';
	import type { Snippet } from 'svelte';

	import type { SystemSearchResult } from '$lib/api/types/SystemSearchResult';
	import ClassBadge from '$lib/components/ClassBadge.svelte';
	import EveImage from '$lib/components/EveImage.svelte';
	import Hint from '$lib/components/Hint.svelte';
	import { Button } from '$lib/components/ui/button';
	import { isWormholeClass } from '$lib/map/classes';
	import type { MapState } from '../../state/map-state.svelte';

	let {
		map,
		name,
		typeId,
		typeName,
		system,
		children,
	}: {
		map: MapState;
		name: string | null;
		typeId: number | null;
		typeName: string | null;
		system: SystemSearchResult | null;
		/** More buttons. */
		children?: Snippet;
	} = $props();

	/** Turn the panels to its system, and get out of the way of them. */
	function show(id: number) {
		map.showSystem(id);
		map.intel.open = false;
	}
</script>

<header class="flex flex-col gap-3">
	<div class="flex items-center gap-3">
		{#if typeId}
			<EveImage kind="type" id={typeId} class="size-10 shrink-0 rounded" />
		{/if}
		<div class="min-w-0">
			<h2 class="font-heading text-base font-semibold break-words text-foreground">
				{name ?? 'Unnamed structure'}
			</h2>
			<p class="text-muted-foreground">{typeName ?? 'Type unknown'}</p>
		</div>
	</div>
	{#if system}
		<p class="flex items-center gap-2">
			<ClassBadge classId={system.wormhole_class_id} security={system.security} />
			{#if isWormholeClass(system.wormhole_class_id)}
				<Hint text="Open in wormhole systems">
					{#snippet child({ props })}
						<button
							type="button"
							class="hover:underline"
							{...props}
							data-testid="structure-system"
							onclick={() => map.intel.showSystem(system)}
						>
							{system.name}
						</button>
					{/snippet}
				</Hint>
			{:else}
				<span data-testid="structure-system">{system.name}</span>
			{/if}
			<span class="truncate text-muted-foreground">{system.region}</span>
		</p>
	{/if}
	<div class="flex flex-wrap gap-2">
		{#if system}
			<Button
				variant="outline"
				size="sm"
				onclick={() => show(system.id)}
				data-testid="structure-show"
			>
				<CrosshairIcon />
				Show system
			</Button>
		{/if}
		{@render children?.()}
	</div>
</header>
