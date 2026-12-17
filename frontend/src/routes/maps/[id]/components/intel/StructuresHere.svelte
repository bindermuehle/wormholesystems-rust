<script lang="ts">
	// The structures in the picked system, each a link to what is known about it.
	import EveImage from '$lib/components/EveImage.svelte';
	import FriendlyMark from '$lib/components/FriendlyMark.svelte';
	import Hint from '$lib/components/Hint.svelte';
	import { shortName, TONE_CLASS, type StructureRow } from '$lib/map/structure-intel';
	import { placeOf } from '$lib/map/structure-rows';
	import type { MapState } from '../../state/map-state.svelte';

	let { map, rows }: { map: MapState; rows: StructureRow[] } = $props();

	const nameOf = (row: StructureRow) =>
		row.name ? shortName(row.name, row.system?.name) : 'Unnamed';
	/** Why one is here that the map does not have. */
	const ELSEWHERE: Partial<Record<StructureRow['pick']['kind'], string>> = {
		mine: 'Only you',
		public: 'Public',
	};
</script>

{#each rows as row (`${row.pick.kind}${row.pick.id}`)}
	{@const about = [row.typeName, row.owner].filter(Boolean).join(' · ')}
	<!-- Leaving would drop what is being written. -->
	<button
		type="button"
		class="grid grid-cols-[1.5rem_minmax(0,1fr)_auto] items-center gap-x-2 rounded-sm text-left enabled:hover:bg-muted/50"
		disabled={map.intel.editing}
		data-testid="intel-detail-structure"
		onclick={() => map.intel.showStructure(row.pick, placeOf(row))}
	>
		<span class="flex size-6">
			{#if row.typeId}<EveImage kind="type" id={row.typeId} class="size-6 rounded" />{/if}
		</span>
		<span class="flex min-w-0 flex-col">
			<span class="flex min-w-0 items-center gap-1.5">
				<Hint text={nameOf(row)} clippedOnly focusable={false}>
					{#snippet child({ props })}
						<span class="truncate" {...props}>{nameOf(row)}</span>
					{/snippet}
				</Hint>
				{#if row.friendly}<FriendlyMark />{/if}
			</span>
			<Hint text={about} clippedOnly focusable={false}>
				{#snippet child({ props })}
					<span class="truncate text-[10px] text-muted-foreground" {...props}>{about}</span>
				{/snippet}
			</Hint>
		</span>
		<span class="flex flex-col text-right">
			<Hint text={row.status.why} focusable={false}>
				{#snippet child({ props })}
					<span class={TONE_CLASS[row.status.tone]} {...props}>{row.status.label}</span>
				{/snippet}
			</Hint>
			{#if !row.onMap}
				<span class="text-[10px] text-muted-foreground">{ELSEWHERE[row.pick.kind]}</span>
			{/if}
		</span>
	</button>
{/each}
