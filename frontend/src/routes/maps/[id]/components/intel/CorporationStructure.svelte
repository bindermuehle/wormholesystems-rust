<script lang="ts">
	// A structure a member's corporation owns, as they share it with the map. EVE keeps it up
	// to date, so there is nothing to write down.
	import type { MapStructure } from '$lib/api/types/MapStructure';
	import EveImage from '$lib/components/EveImage.svelte';
	import { utcShort } from '$lib/format';
	import { CORPORATION_SOURCE } from '$lib/map/structure-intel';
	import { toSearchResult } from '$lib/map/system';
	import type { MapState } from '../../state/map-state.svelte';
	import StructureHeader from './StructureHeader.svelte';
	import StructureSources from './StructureSources.svelte';

	let { map, structure, now }: { map: MapState; structure: MapStructure; now: Date } = $props();

	const system = $derived(
		structure.solar_system_id === undefined
			? null
			: toSearchResult({
					id: structure.solar_system_id,
					name: structure.system_name ?? '',
					security: structure.security ?? 0,
					region: structure.region ?? '',
					region_id: structure.region_id ?? 0,
					constellation_id: structure.constellation_id ?? 0,
					wormhole_class_id: structure.wormhole_class_id ?? null,
				}),
	);
	const facts = $derived(
		[
			{ label: 'State', value: structure.state.replaceAll('_', ' ') },
			{ label: 'Timer ends', value: structure.state_timer_end },
			{ label: 'Fuel until', value: structure.fuel_expires },
			{ label: 'Unanchored at', value: structure.unanchors_at },
		].filter((fact) => fact.value),
	);
</script>

<div class="flex flex-col gap-5" data-testid="structure-corporation">
	<StructureHeader
		{map}
		name={structure.name ?? null}
		typeId={structure.type_id ?? null}
		typeName={structure.type_name ?? null}
		{system}
	/>
	<p class="flex items-center gap-2">
		<EveImage kind="corporation" id={structure.corporation_id} class="size-5 rounded" />
		{structure.corporation_name ?? 'Unknown corporation'}
	</p>
	<dl class="grid grid-cols-[7rem_minmax(0,1fr)] gap-y-1">
		{#each facts as { label, value } (label)}
			<dt class="text-muted-foreground">{label}</dt>
			<dd>{label === 'State' ? value : utcShort(value ?? '')}</dd>
		{/each}
	</dl>
	<StructureSources sources={[{ ...CORPORATION_SOURCE, at: structure.updated_at }]} {now} />
</div>
