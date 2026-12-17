<script lang="ts">
	// A structure the viewer has items in, which nobody else knows of until they add it.
	import PlusIcon from '@lucide/svelte/icons/plus';

	import type { AssetStructure } from '$lib/api/types/AssetStructure';
	import { Button } from '$lib/components/ui/button';
	import { timeAgo } from '$lib/format';
	import { missingFacts, structureStatus } from '$lib/map/structure-intel';
	import type { MapState } from '../../state/map-state.svelte';
	import StructureHeader from './StructureHeader.svelte';
	import StructureLinkHint from './StructureLinkHint.svelte';
	import StructureStanding from './StructureStanding.svelte';

	let { map, structure, now }: { map: MapState; structure: AssetStructure; now: Date } = $props();

	const onMap = $derived(structure.shared);
	const missing = $derived(missingFacts(structure));
	let adding = $state(false);

	/** Without an entry it is there because all of the viewer's are shared. */
	function open(id: number | null) {
		map.intel.structures = { term: '', view: 'map' };
		map.intel.structure =
			id === null ? { kind: 'shared', id: structure.structure_id } : { kind: 'known', id };
	}

	async function add() {
		adding = true;
		const id = await map.structures.share(structure.structure_id);
		adding = false;
		if (id !== null) open(id);
	}
</script>

<div class="flex flex-col gap-5" data-testid="structure-mine">
	<StructureHeader
		{map}
		name={structure.name}
		typeId={structure.type_id}
		typeName={structure.type_name}
		system={structure.system}
	>
		{#if onMap}
			<Button
				variant="outline"
				size="sm"
				onclick={() => open(structure.map_structure_id)}
				data-testid="structure-open"
			>
				Open on this map
			</Button>
		{:else}
			<Button size="sm" disabled={adding} onclick={add} data-testid="structure-share">
				<PlusIcon />
				{structure.map_structure_id === null ? 'Add to this map' : 'Watch it for this map'}
			</Button>
		{/if}
	</StructureHeader>

	{#if missing.length > 0}
		<StructureLinkHint>
			EVE only tells us a structure's {new Intl.ListFormat('en').format(missing)} for pilots who may dock
			there. Its link says it too, and lets you {onMap ? 'fill it in' : 'add it to this map'}. If
			you don't know which one this is, paste the link of any structure you left items in: it finds
			its own entry.
		</StructureLinkHint>
	{/if}

	<StructureStanding
		status={structureStatus({ ...structure, gone_at: null, shared_by_me: true }, now)}
		sighting={structure.sighting}
		{now}
	/>

	<dl class="grid grid-cols-[7rem_minmax(0,1fr)] gap-y-1">
		<dt class="text-muted-foreground">Owner</dt>
		<dd>{structure.owner ?? 'Unknown'}</dd>
		<dt class="text-muted-foreground">Items of</dt>
		<dd>{structure.characters.join(', ')}</dd>
		<dt class="text-muted-foreground">First seen</dt>
		<dd>{timeAgo(structure.first_seen_at, now)}</dd>
		<dt class="text-muted-foreground">EVE's id</dt>
		<dd class="font-mono">{structure.structure_id}</dd>
	</dl>

	<p class="text-muted-foreground">
		{onMap
			? 'Members of this map see whether it is still alive, not whose items say so.'
			: 'Only you see this. Adding it tells the members of this map that it exists and whether it is still alive, not whose items say so.'}
	</p>
</div>
