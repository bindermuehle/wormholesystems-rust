<script lang="ts">
	// How to find out whether a structure is still alive: leave an item in it. Says only the
	// steps the viewer has not done.
	import { createQuery } from '@tanstack/svelte-query';

	import { q } from '$lib/api/queries';
	import type { KnownStructure } from '$lib/api/types/KnownStructure';
	import { assetGrantUrl } from '$lib/esi/scopes';
	import type { MapState } from '../../state/map-state.svelte';
	import AssetSharing from './AssetSharing.svelte';

	let { map, structure }: { map: MapState; structure: KnownStructure } = $props();

	const mine = createQuery(() => q.myAssetStructures(map.mapId));
	const sharingAll = $derived(map.userSettings?.asset_structures_shared ?? false);
	const reads = $derived(mine.data?.characters.some((c) => c.reads_assets) ?? true);
</script>

<section
	class="flex flex-col gap-2 rounded-sm border border-border bg-muted/40 px-3 py-2.5"
	data-testid="structure-watch-hint"
>
	<h3 class="font-medium">Find out whether it is alive</h3>
	<ol class="flex list-decimal flex-col gap-1 pl-4 text-muted-foreground">
		{#if structure.structure_id === null}
			<li>Paste its link, as above, so the map knows which structure it is.</li>
		{/if}
		<li>
			Dock there and leave an item in your hangar. The cheapest thing you have will do, as long as
			you leave it.
		</li>
		{#if !reads}
			<li>
				<a
					href={assetGrantUrl(map.mapId)}
					data-sveltekit-reload
					class="text-foreground underline"
					data-testid="structure-watch-grant">Grant the Assets permission</a
				>, so we can see the item.
			</li>
		{/if}
		{#if sharingAll}
			<li>
				That is all: you share the structures you have items in, so this map hears of it by itself.
			</li>
		{:else if !structure.shared_by_me}
			<li>
				Let this map know of it, with this switch:
				<div class="mt-1.5">
					<AssetSharing {map} testid="structure-watch-share" />
				</div>
			</li>
		{/if}
	</ol>
	<p class="text-muted-foreground">
		EVE keeps the item on your asset list for as long as the structure exists, even if you can no
		longer dock. We check that list once an hour. Once the item has gone to asset safety or is no
		longer there, the structure is most likely gone.
	</p>
</section>
