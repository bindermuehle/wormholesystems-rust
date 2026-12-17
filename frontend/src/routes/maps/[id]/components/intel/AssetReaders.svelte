<script lang="ts">
	// Whose items are read, and the permission for the ones that are not. EVE asks per
	// character, and only the one being acted as can be asked for more.
	import { createQuery } from '@tanstack/svelte-query';

	import { q } from '$lib/api/queries';
	import type { AssetReader } from '$lib/api/types/AssetReader';
	import { Button } from '$lib/components/ui/button';
	import { assetGrantUrl } from '$lib/esi/scopes';
	import { timeAgo } from '$lib/format';
	import type { MapState } from '../../state/map-state.svelte';
	import AssetSharing from './AssetSharing.svelte';

	let { characters, map, now }: { characters: AssetReader[]; map: MapState; now: Date } = $props();

	const mine = createQuery(() => q.myCharacters());
	const acting = $derived.by(() => {
		const id = mine.data?.find((c) => c.is_active)?.character_id;
		return characters.find((c) => c.character_id === id) ?? null;
	});
	const reading = $derived(characters.filter((c) => c.reads_assets));
	const others = $derived(characters.filter((c) => !c.reads_assets && c !== acting));
</script>

<div
	class="flex flex-col gap-2 border-b border-border/50 px-4 py-3 text-muted-foreground"
	data-testid="asset-readers"
>
	<p data-testid="asset-tip">
		To keep an eye on a structure, dock there and leave any item in your hangar. EVE keeps it on
		your asset list for as long as the structure exists, even if you can no longer dock, so it shows
		up here within about an hour and says when the structure is gone.
	</p>
	{#if reading.length > 0}
		<p>
			Reading the items of
			{#each reading as c, i (c.character_id)}
				{i > 0 ? ', ' : ''}<span class="text-foreground">{c.name}</span>
				({c.read_at ? timeAgo(c.read_at, now) : 'in a minute'}){/each}, once an hour.
		</p>
	{/if}
	{#if acting && (!acting.reads_assets || !acting.reads_names)}
		<div class="flex items-center gap-3">
			<p class="flex-1">
				{#if acting.reads_assets}
					Without the structure names permission, {acting.name}'s structures stay unnamed.
				{:else}
					Find the structures {acting.name} has items in, once an hour. Only the structures are kept,
					never what is in them, and nobody else sees them until you share them.
				{/if}
			</p>
			<Button
				variant="outline"
				size="sm"
				href={assetGrantUrl(map.mapId)}
				data-sveltekit-reload
				data-testid="grant-assets"
			>
				Grant for {acting.name}
			</Button>
		</div>
	{/if}
	{#if others.length > 0}
		<p class="text-[10px]">
			Not read: {others.map((c) => c.name).join(', ')}. Act as one of them to grant it.
		</p>
	{/if}
	<div class="border-t border-border/50 pt-2">
		<AssetSharing {map} />
	</div>
</div>
