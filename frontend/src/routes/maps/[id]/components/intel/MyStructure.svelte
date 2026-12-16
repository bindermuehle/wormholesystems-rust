<script lang="ts">
	// A structure the viewer has items in, which nobody else knows of until they add it.
	import PlusIcon from '@lucide/svelte/icons/plus';

	import type { AssetStructure } from '$lib/api/types/AssetStructure';
	import { Button } from '$lib/components/ui/button';
	import { timeAgo } from '$lib/format';
	import { sightingStatus } from '$lib/map/structure-intel';
	import type { MapState } from '../../state/map-state.svelte';
	import StructureHeader from './StructureHeader.svelte';
	import StructureStanding from './StructureStanding.svelte';

	let { map, structure, now }: { map: MapState; structure: AssetStructure; now: Date } = $props();

	const onMap = $derived(structure.shared && structure.map_structure_id !== null);
	let adding = $state(false);

	function open(id: number) {
		map.intel.structures = { term: '', view: 'map' };
		map.intel.structure = { kind: 'known', id };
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
		name={structure.facts.name}
		typeId={structure.facts.type_id}
		typeName={structure.type_name}
		system={structure.system}
	>
		{#if onMap}
			<Button
				variant="outline"
				size="sm"
				onclick={() => structure.map_structure_id !== null && open(structure.map_structure_id)}
				data-testid="structure-open"
			>
				Open on this map
			</Button>
		{:else}
			<Button size="sm" disabled={adding} onclick={add} data-testid="structure-share">
				<PlusIcon />
				{structure.map_structure_id === null ? 'Add to this map' : 'Vouch for it on this map'}
			</Button>
		{/if}
	</StructureHeader>

	{#if structure.facts.name === null}
		<p class="text-muted-foreground">
			EVE only names a structure to pilots who may dock there. You can write down what it is once it
			is on the map.
		</p>
	{/if}

	<StructureStanding
		status={sightingStatus(structure.sighting, now)}
		sighting={structure.sighting}
		{now}
	/>

	<dl class="grid grid-cols-[7rem_minmax(0,1fr)] gap-y-1">
		<dt class="text-muted-foreground">Owner</dt>
		<dd>{structure.facts.owner ?? 'Unknown'}</dd>
		<dt class="text-muted-foreground">Items of</dt>
		<dd>{structure.characters.join(', ')}</dd>
		<dt class="text-muted-foreground">First seen</dt>
		<dd>{timeAgo(structure.first_seen_at, now)}</dd>
		<dt class="text-muted-foreground">EVE's id</dt>
		<dd class="font-mono">{structure.structure_id}</dd>
	</dl>

	<p class="text-muted-foreground">
		{onMap
			? 'Members of this map see whether it still stands, not whose items say so.'
			: 'Only you see this. Adding it tells the members of this map that it exists and whether it still stands, not whose items say so.'}
	</p>
</div>
