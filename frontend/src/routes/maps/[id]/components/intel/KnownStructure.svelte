<script lang="ts">
	// A structure the map has written down: what members wrote, what EVE says, and whether it
	// still stands.
	import PencilIcon from '@lucide/svelte/icons/pencil';
	import TrashIcon from '@lucide/svelte/icons/trash-2';

	import type { KnownStructure } from '$lib/api/types/KnownStructure';
	import EveImage from '$lib/components/EveImage.svelte';
	import FriendlyMark from '$lib/components/FriendlyMark.svelte';
	import { Button } from '$lib/components/ui/button';
	import { timeAgo } from '$lib/format';
	import {
		missingFacts,
		structureName,
		structureStatus,
		type StructureLink,
	} from '$lib/map/structure-intel';
	import { renderMarkdown } from '$lib/markdown';
	import type { MapState } from '../../state/map-state.svelte';
	import StructureForm from './StructureForm.svelte';
	import StructureHeader from './StructureHeader.svelte';
	import StructureLinkHint from './StructureLinkHint.svelte';
	import StructureStanding from './StructureStanding.svelte';

	let { map, structure, now }: { map: MapState; structure: KnownStructure; now: Date } = $props();

	let editing = $state(false);
	let link = $state.raw<StructureLink | null>(null);
	// A link to it was pasted: the form says what that does, and saves it.
	$effect(() => {
		if (!map.intel.relink) return;
		link = map.intel.relink;
		editing = true;
		map.intel.relink = null;
	});
	const name = $derived(structureName(structure));
	const facts = $derived(structure.facts);
	const missing = $derived(missingFacts({ ...structure, name }));
</script>

{#if editing}
	<StructureForm
		{map}
		{structure}
		{link}
		onsave={(fields, expected, linked) =>
			map.structures.save(structure.id, fields, expected, linked)}
		onclose={() => {
			editing = false;
			link = null;
		}}
	/>
{:else}
	<div class="flex flex-col gap-5" data-testid="structure-detail">
		<StructureHeader
			{map}
			{name}
			typeId={structure.type_id}
			typeName={structure.type_name}
			system={structure.system}
		>
			<Button
				variant="outline"
				size="sm"
				onclick={() => (editing = true)}
				data-testid="structure-edit"
			>
				<PencilIcon />
				Edit
			</Button>
			<Button
				variant="outline"
				size="sm"
				onclick={() => map.structures.remove(structure.id)}
				data-testid="structure-remove"
			>
				<TrashIcon />
				Remove
			</Button>
		</StructureHeader>

		{#if structure.gone_at === null}
			{#if structure.structure_id === null}
				<StructureLinkHint>
					The map does not know which structure in EVE this is. With its link{name === null
						? ' it gets its name, and'
						: ''} items you leave in it can tell whether it still stands.
				</StructureLinkHint>
			{:else if missing.length > 0}
				<StructureLinkHint>
					EVE does not tell us its {new Intl.ListFormat('en', { type: 'disjunction' }).format(
						missing,
					)}: it only does for pilots who may dock there. Its link fills that in.
				</StructureLinkHint>
			{/if}
		{/if}

		<StructureStanding
			status={structureStatus(structure, now)}
			sighting={structure.sighting}
			{now}
		/>

		<section class="flex flex-col gap-1">
			<h3 class="text-muted-foreground">Owner</h3>
			{#if structure.owner}
				{@const owner = structure.owner}
				<p class="flex flex-wrap items-center gap-2" data-testid="structure-owned-by">
					<EveImage kind={owner.kind} id={owner.id} class="size-5 rounded" />
					<span>{owner.name} <span class="text-muted-foreground">[{owner.ticker}]</span></span>
					{#if structure.friendly}<FriendlyMark />{/if}
					{#if owner.alliance_id !== null}
						<EveImage kind="alliance" id={owner.alliance_id} class="size-5 rounded" />
						<span class="text-muted-foreground">{owner.alliance}</span>
					{/if}
				</p>
				{#if facts.owner_id !== null && structure.fields.owner && facts.owner_id !== owner.id && facts.owner_alliance_id !== owner.id}
					<p class="text-muted-foreground">EVE says {facts.owner}.</p>
				{/if}
			{:else}
				<p class="text-muted-foreground/70">Unknown</p>
			{/if}
		</section>

		<section class="flex flex-col gap-1">
			<h3 class="text-muted-foreground">Notes</h3>
			{#if structure.fields.notes}
				<!-- Anyone with write access to the map writes these, so they are sanitized before
				     they reach `{@html}`. -->
				<div class="prose prose-sm max-w-none text-xs break-words dark:prose-invert">
					{@html renderMarkdown(structure.fields.notes, { breaks: true })}
				</div>
			{:else}
				<p class="text-muted-foreground/70">None</p>
			{/if}
		</section>

		{#if structure.shared_by_me && structure.structure_id !== null}
			{@const id = structure.structure_id}
			<div class="flex items-center justify-between gap-2">
				<p class="text-muted-foreground">Your items tell this map whether it stands.</p>
				<Button
					variant="ghost"
					size="sm"
					onclick={() => map.structures.unshare(id)}
					data-testid="structure-unshare"
				>
					Stop
				</Button>
			</div>
		{/if}

		<p class="text-[10px] text-muted-foreground">
			Added by {structure.created_by ?? 'someone'}
			{timeAgo(structure.created_at, now)}{#if structure.updated_at !== structure.created_at},
				changed by {structure.updated_by ?? 'someone'}
				{timeAgo(structure.updated_at, now)}{/if}.
			{#if facts.read_at}EVE last described it {timeAgo(facts.read_at, now)}.{/if}
		</p>
	</div>
{/if}
