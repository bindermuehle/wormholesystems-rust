<script lang="ts">
	// Whose items are read, and the permission for the ones that are not. EVE asks per
	// character, and only the one being acted as can be asked for more.
	import { createQuery } from '@tanstack/svelte-query';

	import { q } from '$lib/api/queries';
	import type { AssetReader } from '$lib/api/types/AssetReader';
	import { Button } from '$lib/components/ui/button';
	import { ASSETS_SCOPE, STRUCTURES_SCOPE } from '$lib/esi/scopes';
	import { timeAgo } from '$lib/format';

	let { characters, mapId, now }: { characters: AssetReader[]; mapId: number; now: Date } =
		$props();

	const mine = createQuery(() => q.myCharacters());
	const acting = $derived.by(() => {
		const id = mine.data?.find((c) => c.is_active)?.character_id;
		return characters.find((c) => c.character_id === id) ?? null;
	});
	const reading = $derived(characters.filter((c) => c.reads_assets));
	const others = $derived(characters.filter((c) => !c.reads_assets && c !== acting));
	const grantUrl = $derived(
		`/auth/login?scopes=${encodeURIComponent([ASSETS_SCOPE, STRUCTURES_SCOPE].join(','))}` +
			`&return_to=${encodeURIComponent(`/maps/${mapId}`)}`,
	);
</script>

<div
	class="flex flex-col gap-2 border-b border-border/50 px-4 py-3 text-muted-foreground"
	data-testid="asset-readers"
>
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
					never what is in them, and nobody else sees them until you add one to a map.
				{/if}
			</p>
			<Button
				variant="outline"
				size="sm"
				href={grantUrl}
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
</div>
