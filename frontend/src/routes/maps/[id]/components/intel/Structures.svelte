<script lang="ts">
	// Structures: what this map knows about them, whoever owns them, and the ones the viewer
	// has items in, which is how a structure is known to still stand.
	import PlusIcon from '@lucide/svelte/icons/plus';
	import { createQuery } from '@tanstack/svelte-query';

	import { q } from '$lib/api/queries';
	import type { StructureFields } from '$lib/api/types/StructureFields';
	import type { SystemSearchResult } from '$lib/api/types/SystemSearchResult';
	import ClassBadge from '$lib/components/ClassBadge.svelte';
	import EveImage from '$lib/components/EveImage.svelte';
	import FriendlyMark from '$lib/components/FriendlyMark.svelte';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import * as ToggleGroup from '$lib/components/ui/toggle-group';
	import { timeAgoShort } from '$lib/format';
	import {
		canTakeLink,
		matchesStructure,
		missingFacts,
		parseStructureLink,
		sightingStatus,
		structureName,
		structureStatus,
		TONE_CLASS,
		type StructureLink,
		type StructureStatus,
	} from '$lib/map/structure-intel';
	import { toSearchResult } from '$lib/map/system';
	import { tickingMs } from '$lib/now.svelte';
	import { cn } from '$lib/utils';
	import type { StructurePick } from '../../state/intel.svelte';
	import type { MapState } from '../../state/map-state.svelte';
	import AssetReaders from './AssetReaders.svelte';
	import CorporationStructure from './CorporationStructure.svelte';
	import IntelRowMenu from './IntelRowMenu.svelte';
	import KnownStructure from './KnownStructure.svelte';
	import MyStructure from './MyStructure.svelte';
	import SectionLayout from './SectionLayout.svelte';
	import StructureForm from './StructureForm.svelte';

	let { map }: { map: MapState } = $props();

	type Row = {
		pick: Exclude<StructurePick, { kind: 'new' }>;
		typeId: number | null;
		typeName: string | null;
		name: string | null;
		system: SystemSearchResult | null;
		owner: string | null;
		friendly?: boolean;
		status: StructureStatus;
		/** Searched as well, though the row does not show it. */
		more?: string | null;
	};

	const intel = $derived(map.intel);
	const view = $derived(intel.structures.view);
	const term = $derived(intel.structures.term.trim());
	const clock = tickingMs(30_000);
	const now = $derived(new Date(clock.current));

	const known = createQuery(() => q.structureIntel(map.mapId));
	const shared = createQuery(() => q.mapStructures(map.mapId));
	const mine = createQuery(() => q.myAssetStructures(map.mapId));

	const knownRows = $derived<Row[]>(
		(known.data ?? []).map((s) => ({
			pick: { kind: 'known', id: s.id },
			typeId: s.type_id,
			typeName: s.type_name,
			name: structureName(s),
			system: s.system,
			owner: s.owner?.name ?? null,
			friendly: s.friendly,
			status: structureStatus(s, now),
			more: [s.owner?.ticker, s.owner?.alliance, s.friendly && 'friendly', s.fields.notes]
				.filter(Boolean)
				.join(' '),
		})),
	);
	// What members' corporations own is on the list too, without writing it down again.
	const corporationRows = $derived.by<Row[]>(() => {
		const written = new Set((known.data ?? []).map((s) => s.structure_id));
		return (shared.data?.structures ?? [])
			.filter((s) => !written.has(s.structure_id))
			.map((s) => ({
				pick: { kind: 'corporation', id: s.structure_id },
				typeId: s.type_id ?? null,
				typeName: s.type_name ?? null,
				name: s.name ?? null,
				system:
					s.solar_system_id === undefined
						? null
						: toSearchResult({
								id: s.solar_system_id,
								name: s.system_name ?? '',
								security: s.security ?? 0,
								region: s.region ?? '',
								region_id: s.region_id ?? 0,
								constellation_id: s.constellation_id ?? 0,
								wormhole_class_id: s.wormhole_class_id ?? null,
							}),
				owner: s.corporation_name ?? null,
				friendly: true,
				more: 'friendly',
				status: { label: 'Ours', tone: 'good', at: s.updated_at, why: '' },
			}));
	});
	const myRows = $derived<Row[]>(
		(mine.data?.structures ?? []).map((s) => ({
			pick: { kind: 'mine', id: s.structure_id },
			typeId: s.type_id,
			typeName: s.type_name,
			name: s.name,
			system: s.system,
			owner: s.owner,
			status: sightingStatus(s.sighting, now),
			more: `${s.structure_id} ${s.characters.join(' ')}`,
		})),
	);
	const all = $derived(view === 'map' ? [...knownRows, ...corporationRows] : myRows);
	const rows = $derived(
		all.filter((r) =>
			matchesStructure(term, [
				r.name,
				r.typeName,
				r.system?.name,
				r.system?.region,
				r.owner,
				r.status.label,
				r.more,
			]),
		),
	);
	const query = $derived(view === 'map' ? known : mine);

	const picked = $derived(intel.structure);
	const pickedKnown = $derived(
		picked?.kind === 'known' ? known.data?.find((s) => s.id === picked.id) : undefined,
	);
	const pickedCorporation = $derived(
		picked?.kind === 'corporation'
			? shared.data?.structures.find((s) => s.structure_id === picked.id)
			: undefined,
	);
	const pickedMine = $derived(
		picked?.kind === 'mine'
			? mine.data?.structures.find((s) => s.structure_id === picked.id)
			: undefined,
	);
	const showing = $derived(
		picked?.kind === 'new' || !!pickedKnown || !!pickedCorporation || !!pickedMine,
	);

	const isPicked = (pick: Row['pick']) =>
		picked !== null && picked.kind !== 'new' && picked.kind === pick.kind && picked.id === pick.id;

	/** Leaving a form would drop what is in it. */
	function pick(next: StructurePick | null) {
		if (!intel.editing) intel.structure = next;
	}

	/**
	 * A link copied from EVE's chat. Caught on its way down: the signatures panel takes every
	 * other paste. The form takes its own.
	 */
	function onpaste(ev: ClipboardEvent) {
		if (!intel.open || intel.editing) return;
		const link = parseStructureLink(ev.clipboardData?.getData('text/plain') ?? '');
		if (!link) return;
		ev.preventDefault();
		ev.stopPropagation();
		intel.structures = { term: '', view: 'map' };
		// Read before the pick changes.
		const nameless = pickedKnown ? structureName(pickedKnown) === null : pickedMine?.name === null;
		const instead = nameless && !(picked?.kind === 'mine' && picked.id === link.id);
		if (openKnown(link)) return;
		if (pickedKnown && canTakeLink(pickedKnown, link)) intel.relink = link;
		else intel.structure = { kind: 'new', link, instead };
	}

	const isKnown = (link: StructureLink) =>
		known.data?.some((s) => s.structure_id === link.id) ?? false;

	/** Go to the entry the map has for the link, if it has one. */
	function openKnown(link: StructureLink): boolean {
		const entry = known.data?.find((s) => s.structure_id === link.id);
		if (!entry) return false;
		// Only when the link has something to add to it.
		const missing = missingFacts({ ...entry, name: structureName(entry) });
		if (!entry.shared_by_me || missing.length > 0) intel.relink = link;
		intel.structure = { kind: 'known', id: entry.id };
		return true;
	}

	async function add(fields: StructureFields, _expected: string, linked: number | null) {
		const id = await map.structures.add(fields, linked);
		if (id !== null) intel.structure = { kind: 'known', id };
		return id === null ? ('failed' as const) : ('saved' as const);
	}

	/** Saved, the form closes as well, but by then the new structure is what is picked. */
	function closeNew() {
		if (intel.structure?.kind === 'new') intel.structure = null;
	}

	const ROW =
		'grid grid-cols-[1.5rem_minmax(0,1.4fr)_2rem_6rem_minmax(0,1fr)_6rem_2.5rem] items-center gap-x-3 px-2 py-1.5';
</script>

<svelte:window onpastecapture={onpaste} />

<SectionLayout
	{intel}
	listKey={`${view} ${term}`}
	{filters}
	{list}
	detail={showing ? detail : null}
	empty={view === 'map'
		? 'Pick a structure to see what is known about it.'
		: 'Pick one to add it to this map. Only you see this list.'}
/>

{#snippet filters()}
	<div class="flex flex-wrap items-center gap-2">
		<Input
			bind:value={intel.structures.term}
			class="w-64"
			placeholder="Name, system, owner, type or notes"
			aria-label="Search structures"
			data-testid="structures-term"
		/>
		<ToggleGroup.Root
			type="single"
			variant="outline"
			disabled={intel.editing}
			bind:value={
				() => view,
				(value) => {
					if (!value) return;
					intel.structures.view = value as typeof view;
					intel.structure = null;
				}
			}
			aria-label="Which structures"
			data-testid="structures-view"
		>
			<ToggleGroup.Item value="map" class="px-3 text-xs">On this map</ToggleGroup.Item>
			<ToggleGroup.Item value="mine" class="px-3 text-xs">With my items</ToggleGroup.Item>
		</ToggleGroup.Root>
		<span class="ml-auto text-muted-foreground tabular-nums" data-testid="structures-total">
			{#if query.data}{rows.length} {rows.length === 1 ? 'structure' : 'structures'}{/if}
		</span>
		<Button
			variant="outline"
			size="sm"
			disabled={intel.editing}
			data-testid="structures-add"
			onclick={() => {
				intel.structures.view = 'map';
				pick({ kind: 'new' });
			}}
		>
			<PlusIcon />
			Add structure
		</Button>
	</div>
{/snippet}

{#snippet list()}
	{#if view === 'mine' && mine.data}
		<AssetReaders characters={mine.data.characters} mapId={map.mapId} {now} />
	{/if}
	<div class="flex flex-col p-2" data-testid="structures-list">
		{#each rows as row (`${row.pick.kind}${row.pick.id}`)}
			<button
				type="button"
				class={cn(
					'rounded-sm text-left hover:bg-muted/50',
					isPicked(row.pick) && 'bg-accent hover:bg-accent',
				)}
				aria-pressed={isPicked(row.pick)}
				data-testid="structures-row"
				onclick={() => pick(row.pick)}
			>
				{#if row.system}
					<IntelRowMenu {map} system={row.system} class={ROW}>{@render cells(row)}</IntelRowMenu>
				{:else}
					<div class={ROW}>{@render cells(row)}</div>
				{/if}
			</button>
		{:else}
			<p class="p-4 text-center text-muted-foreground">
				{#if query.isPending}
					Loading…
				{:else if query.isError}
					Could not load the structures
				{:else if term}
					No structure matches
				{:else if view === 'map'}
					Nothing written down yet. Add a structure by hand, paste its link from EVE's chat, or look
					under "With my items" for the ones you left something in.
				{:else if mine.data?.characters.some((c) => c.reads_assets)}
					None of your items are in a player structure.
				{:else}
					Leave an item in a structure, an enemy one too, and it shows up here for as long as the
					structure stands.
				{/if}
			</p>
		{/each}
	</div>
{/snippet}

{#snippet cells(row: Row)}
	<!-- A box of its own: an image that fails to load collapses, and would take the column
	     with it. -->
	<span class="flex size-6">
		{#if row.typeId}<EveImage kind="type" id={row.typeId} class="size-6 rounded" />{/if}
	</span>
	<span class="flex min-w-0 flex-col">
		<span class={cn('truncate', row.name ? 'text-foreground' : 'text-muted-foreground')}>
			{row.name ?? (row.typeName ? `Unnamed ${row.typeName}` : 'Unnamed structure')}
		</span>
		{#if row.name && row.typeName}
			<span class="truncate text-[10px] text-muted-foreground">{row.typeName}</span>
		{:else if !row.name}
			<span class="truncate text-[10px] text-muted-foreground">Paste its link to name it</span>
		{/if}
	</span>
	{#if row.system}
		<ClassBadge classId={row.system.wormhole_class_id} security={row.system.security} />
		<span class="truncate text-foreground">{row.system.name}</span>
	{:else}
		<span></span>
		<span class="text-muted-foreground/70">Unknown</span>
	{/if}
	<span class="flex min-w-0 items-center gap-1.5 text-muted-foreground">
		{#if row.friendly}<FriendlyMark />{/if}
		<span class="truncate">{row.owner ?? ''}</span>
	</span>
	<span class={cn('truncate', TONE_CLASS[row.status.tone])} data-testid="structures-status">
		{row.status.label}
	</span>
	<span class="text-right font-mono text-[10px] text-muted-foreground tabular-nums">
		{row.status.at ? timeAgoShort(row.status.at, now) : ''}
	</span>
{/snippet}

{#snippet detail()}
	{#if picked?.kind === 'new'}
		<StructureForm
			{map}
			link={picked.link}
			instead={picked.instead}
			{isKnown}
			{openKnown}
			onsave={add}
			onclose={closeNew}
		/>
	{:else if pickedKnown}
		<!-- Made anew per structure, so a draft never ends up on another one. -->
		{#key pickedKnown.id}
			<KnownStructure {map} structure={pickedKnown} {now} />
		{/key}
	{:else if pickedCorporation}
		<CorporationStructure {map} structure={pickedCorporation} {now} />
	{:else if pickedMine}
		<MyStructure {map} structure={pickedMine} {now} />
	{/if}
{/snippet}
