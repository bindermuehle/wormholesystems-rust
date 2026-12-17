<script lang="ts">
	// How to find out whether a structure is still alive: leave an item in it, which works from
	// space and without docking rights. Says only the steps the viewer has not done.
	import HelpIcon from '@lucide/svelte/icons/circle-question-mark';
	import { createQuery } from '@tanstack/svelte-query';

	import { q } from '$lib/api/queries';
	import type { KnownStructure } from '$lib/api/types/KnownStructure';
	import { Button } from '$lib/components/ui/button';
	import * as Popover from '$lib/components/ui/popover';
	import { assetGrantUrl } from '$lib/esi/scopes';
	import type { MapState } from '../../state/map-state.svelte';
	import AssetSharing from './AssetSharing.svelte';

	/** `structure` is the one it is about. Left out where it is about any. */
	let { map, structure = null }: { map: MapState; structure?: KnownStructure | null } = $props();

	const mine = createQuery(() => q.myAssetStructures(map.mapId));
	const sharingAll = $derived(map.userSettings?.asset_structures_shared ?? false);
	const reads = $derived(mine.data?.characters.some((c) => c.reads_assets) ?? true);
</script>

<Popover.Root>
	<Popover.Trigger>
		{#snippet child({ props })}
			<Button
				{...props}
				variant="outline"
				size="sm"
				class="w-fit"
				data-testid="structure-tracking-tip"
			>
				<HelpIcon />
				How to track enemy structures
			</Button>
		{/snippet}
	</Popover.Trigger>
	<Popover.Content class="w-80 text-xs" align="start" collisionPadding={16}>
		<div class="flex flex-col gap-2.5" data-testid="structure-tracking-steps">
			<p>
				Leave an item in it. You don't need docking rights: every Upwell structure takes items from
				space.
			</p>
			<ol class="flex list-decimal flex-col gap-1.5 pl-4 text-muted-foreground">
				{#if structure?.structure_id === null}
					<li>
						Paste the structure's link from EVE's chat here, so the map knows which one it is.
					</li>
				{/if}
				<li>
					Fly within 10 km of the structure, right-click it and open its cargo deposit. That does
					not work while you are cloaked or have a weapons timer.
				</li>
				<li>
					Drag any item in and press Transfer. Take something worthless: without docking rights you
					can't just pick it up again.
				</li>
				{#if !reads}
					<li>
						<a
							href={assetGrantUrl(map.mapId)}
							data-sveltekit-reload
							class="text-foreground underline"
							data-testid="structure-tracking-grant">Grant the Assets permission</a
						>, so we can see the item.
					</li>
				{/if}
				{#if !sharingAll && !structure?.shared_by_me}
					<li>
						Let this map know of it:
						<div class="mt-1.5">
							<AssetSharing {map} testid="structure-tracking-share" />
						</div>
					</li>
				{/if}
			</ol>
			<p class="text-muted-foreground">
				EVE keeps the item on your asset list for as long as the structure exists, and we check that
				list once an hour. While the item is there, the structure is alive. When it goes to asset
				safety or disappears, the structure is most likely gone.
			</p>
		</div>
	</Popover.Content>
</Popover.Root>
