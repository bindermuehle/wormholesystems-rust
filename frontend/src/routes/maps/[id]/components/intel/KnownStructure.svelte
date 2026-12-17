<script lang="ts">
	// A structure on the map's list: what members wrote, what EVE says, and whether it is still
	// alive.
	import PencilIcon from '@lucide/svelte/icons/pencil';
	import TrashIcon from '@lucide/svelte/icons/trash-2';

	import type { KnownStructure } from '$lib/api/types/KnownStructure';
	import { Button } from '$lib/components/ui/button';
	import { timeAgo } from '$lib/format';
	import {
		missingFacts,
		structureName,
		structureSources,
		structureStatus,
		type StructureLink,
	} from '$lib/map/structure-intel';
	import { renderMarkdown } from '$lib/markdown';
	import type { MapState } from '../../state/map-state.svelte';
	import StructureForm from './StructureForm.svelte';
	import StructureHeader from './StructureHeader.svelte';
	import StructureLinkHint from './StructureLinkHint.svelte';
	import StructureOwner from './StructureOwner.svelte';
	import StructureSources from './StructureSources.svelte';
	import StructureStanding from './StructureStanding.svelte';
	import StructureWatchHint from './StructureWatchHint.svelte';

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
	const status = $derived(structureStatus(structure, now));
	/** Nothing says whether it is there, and an item in it would. */
	const unwatched = $derived(
		structure.gone_at === null &&
			status.tone !== 'good' &&
			(structure.sighting === null || structure.sighting.state === 'moved'),
	);
	const sharingAll = $derived(map.userSettings?.asset_structures_shared ?? false);
</script>

{#if editing}
	<StructureForm
		{map}
		{structure}
		{link}
		onsave={(fields, expected, linked) => map.structures.save(structure, fields, expected, linked)}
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
			{#if structure.id !== null}
				{@const id = structure.id}
				<Button
					variant="outline"
					size="sm"
					onclick={() => map.structures.remove(id)}
					data-testid="structure-remove"
				>
					<TrashIcon />
					Remove
				</Button>
			{/if}
		</StructureHeader>

		{#if structure.gone_at === null}
			{#if structure.structure_id === null}
				<StructureLinkHint>
					The map does not know which structure in EVE this is. Its link says so{name === null
						? ', and what it is called'
						: ''}. After that, an item left in it can tell whether it is still alive.
				</StructureLinkHint>
			{:else if missing.length > 0}
				<StructureLinkHint>
					EVE does not tell us its {new Intl.ListFormat('en', { type: 'disjunction' }).format(
						missing,
					)}: it only does for pilots who may dock there. Its link fills that in.
				</StructureLinkHint>
			{/if}
		{/if}

		<StructureStanding {status} sighting={structure.sighting} {now} />
		{#if unwatched}<StructureWatchHint {map} {structure} />{/if}

		<section class="flex flex-col gap-1">
			<h3 class="text-muted-foreground">Owner</h3>
			<StructureOwner owner={structure.owner} friendly={structure.friendly} />
			{#if structure.owner && facts.owner_id !== null && structure.fields.owner && facts.owner_id !== structure.owner.id && facts.owner_alliance_id !== structure.owner.id}
				<p class="text-muted-foreground">EVE says {facts.owner}.</p>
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

		<StructureSources sources={structureSources(structure)} {now} />

		{#if structure.shared_by_me && structure.structure_id !== null}
			{@const id = structure.structure_id}
			<div class="flex items-center justify-between gap-2">
				<p class="text-muted-foreground" data-testid="structure-shared-by-me">
					{sharingAll
						? 'You share every structure you have items in with this map. The switch for that is under "With my items".'
						: 'Your items tell this map whether it is still alive.'}
				</p>
				{#if !sharingAll}
					<Button
						variant="ghost"
						size="sm"
						onclick={() => map.structures.unshare(id)}
						data-testid="structure-unshare"
					>
						Stop
					</Button>
				{/if}
			</div>
		{/if}

		<p class="text-[10px] text-muted-foreground">
			{#if structure.id === null}
				Here because a member shares the structures they have items in. Edit it and it stays on this
				map, whoever shares it.
			{:else}
				Added by {structure.created_by ?? 'someone'}
				{timeAgo(structure.created_at, now)}{#if structure.updated_at !== structure.created_at},
					changed by {structure.updated_by ?? 'someone'}
					{timeAgo(structure.updated_at, now)}{/if}.
			{/if}
			{#if facts.read_at}EVE last described it {timeAgo(facts.read_at, now)}.{/if}
		</p>
	</div>
{/if}
