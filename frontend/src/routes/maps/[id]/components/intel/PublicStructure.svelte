<script lang="ts">
	// A structure from EVE's public list, and a button to keep an eye on it.
	import PlusIcon from '@lucide/svelte/icons/plus';

	import type { PublicStructure } from '$lib/api/types/PublicStructure';
	import { Button } from '$lib/components/ui/button';
	import { timeAgo } from '$lib/format';
	import type { MapState } from '../../state/map-state.svelte';
	import StructureHeader from './StructureHeader.svelte';
	import StructureOwner from './StructureOwner.svelte';

	let {
		map,
		structure,
		listedAt,
		now,
	}: { map: MapState; structure: PublicStructure; listedAt: string | null; now: Date } = $props();

	let adding = $state(false);

	function open(id: number) {
		map.intel.structures = { term: '', view: 'map' };
		map.intel.structure = { kind: 'known', id };
	}

	async function add() {
		adding = true;
		const id = await map.structures.addPublic(structure.structure_id);
		adding = false;
		if (id !== null) open(id);
	}
</script>

<div class="flex flex-col gap-5" data-testid="structure-public">
	<StructureHeader
		{map}
		name={structure.name}
		typeId={structure.type_id}
		typeName={structure.type_name}
		system={structure.system}
	>
		{#if structure.map_structure_id !== null}
			{@const id = structure.map_structure_id}
			<Button variant="outline" size="sm" onclick={() => open(id)} data-testid="structure-open">
				Open on this map
			</Button>
		{:else}
			<Button size="sm" disabled={adding} onclick={add} data-testid="structure-add-public">
				<PlusIcon />
				Add to this map
			</Button>
		{/if}
	</StructureHeader>

	<section class="flex flex-col gap-1">
		<h3 class="text-muted-foreground">Owner</h3>
		<StructureOwner owner={structure.owner} friendly={structure.friendly} />
	</section>

	<p class="text-muted-foreground">
		EVE lists it as open to anyone{#if listedAt}, {timeAgo(listedAt, now)}{/if}. On the map you can
		write notes about it, and it says when it drops off that list.
	</p>
	{#if structure.read_at}
		<p class="text-[10px] text-muted-foreground">
			EVE last described it {timeAgo(structure.read_at, now)}, and is asked again once a week.
		</p>
	{/if}
</div>
