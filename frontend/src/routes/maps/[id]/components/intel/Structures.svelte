<script lang="ts">
	// Structures: what this map knows about them, whoever owns them, and the ones the viewer
	// has items in, which is how a structure is known to be alive, and the public ones EVE
	// tells everybody about.
	import { untrack } from 'svelte';

	import PlusIcon from '@lucide/svelte/icons/plus';
	import { createQuery } from '@tanstack/svelte-query';

	import { q } from '$lib/api/queries';
	import type { StructureFields } from '$lib/api/types/StructureFields';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import { Toggle } from '$lib/components/ui/toggle';
	import * as ToggleGroup from '$lib/components/ui/toggle-group';
	import {
		canTakeLink,
		matchesStructure,
		missingFacts,
		parseStructureLink,
		sourceLabels,
		structureName,
		type StructureLink,
		type StructureRow,
	} from '$lib/map/structure-intel';
	import { corporationRows, knownPick, knownRow, myRow, publicRow } from '$lib/map/structure-rows';
	import { solarSystemId } from '$lib/map/system';
	import { tickingMs } from '$lib/now.svelte';
	import type { StructurePick } from '../../state/intel.svelte';
	import type { MapState } from '../../state/map-state.svelte';
	import AssetReaders from './AssetReaders.svelte';
	import CorporationStructure from './CorporationStructure.svelte';
	import KnownStructure from './KnownStructure.svelte';
	import MyStructure from './MyStructure.svelte';
	import PublicStructure from './PublicStructure.svelte';
	import SectionLayout from './SectionLayout.svelte';
	import StructureForm from './StructureForm.svelte';
	import StructureTable from './StructureTable.svelte';

	let { map }: { map: MapState } = $props();

	const intel = $derived(map.intel);
	const view = $derived(intel.structures.view);
	const term = $derived(intel.structures.term.trim());
	const clock = tickingMs(30_000);
	const now = $derived(new Date(clock.current));

	const known = createQuery(() => q.structureIntel(map.mapId));
	const shared = createQuery(() => q.mapStructures(map.mapId));
	const mine = createQuery(() => q.myAssetStructures(map.mapId));
	const open = createQuery(() => ({
		...q.publicStructures(map.mapId),
		enabled: view === 'public',
	}));

	const onTab = $derived(new Set(map.systems.all.map(solarSystemId)));
	const all = $derived.by<StructureRow[]>(() => {
		if (view === 'mine') return (mine.data?.structures ?? []).map((s) => myRow(s, now));
		if (view === 'public') {
			return (open.data?.structures ?? [])
				.filter((s) => !intel.structures.nearby || (s.system !== null && onTab.has(s.system.id)))
				.map((s) => publicRow(s, open.data?.listed_at ?? null));
		}
		const written = known.data ?? [];
		return [
			...written.map((s) => knownRow(s, now)),
			...corporationRows(shared.data?.structures ?? [], written),
		];
	});
	const rows = $derived(
		all.filter((r) =>
			matchesStructure(term, [
				r.name,
				r.typeName,
				r.system?.name,
				r.system?.region,
				r.owner,
				r.status.label,
				r.friendly ? 'friendly' : null,
				sourceLabels(r),
				r.characters,
				r.more,
			]),
		),
	);
	const query = $derived({ map: known, mine, public: open }[view]);

	const picked = $derived(intel.structure);
	const pickedKnown = $derived(
		picked?.kind === 'known'
			? known.data?.find((s) => s.id === picked.id)
			: picked?.kind === 'shared'
				? known.data?.find((s) => s.structure_id === picked.id)
				: undefined,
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
	const pickedPublic = $derived(
		picked?.kind === 'public'
			? open.data?.structures.find((s) => s.structure_id === picked.id)
			: undefined,
	);
	const showing = $derived(
		picked?.kind === 'new' ||
			!!pickedKnown ||
			!!pickedCorporation ||
			!!pickedMine ||
			!!pickedPublic,
	);

	function isPicked(pick: StructureRow['pick']) {
		// One that is shared gets an entry of its own once somebody writes about it.
		const at = pickedKnown ? knownPick(pickedKnown) : picked;
		return at !== null && at.kind !== 'new' && at.kind === pick.kind && at.id === pick.id;
	}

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
		take(link);
	}

	// One pasted on the map, before this was open. The lists say whether it is known.
	$effect(() => {
		const link = intel.pasted;
		if (!link || known.isPending) return;
		intel.pasted = null;
		untrack(() => take(link));
	});

	function take(link: StructureLink) {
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
		intel.structure = knownPick(entry);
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

	const EMPTY = {
		map: 'Pick a structure to see what is known about it.',
		mine: 'Pick one to add it to this map. Only you see this list.',
		public: 'Pick one to add it to this map.',
	};
	const listKey = $derived(`${view} ${term} ${intel.structures.nearby ?? false}`);
	let scroller = $state<HTMLElement | null>(null);
</script>

<svelte:window onpastecapture={onpaste} />

<SectionLayout
	{intel}
	{listKey}
	bind:scroller
	{filters}
	{list}
	detail={showing ? detail : null}
	empty={EMPTY[view]}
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
			<ToggleGroup.Item value="map" class="px-3 text-xs">Map intel</ToggleGroup.Item>
			<ToggleGroup.Item value="mine" class="px-3 text-xs">Tracked by me</ToggleGroup.Item>
			<ToggleGroup.Item value="public" class="px-3 text-xs">Public docking</ToggleGroup.Item>
		</ToggleGroup.Root>
		{#if view === 'public'}
			<Toggle
				variant="outline"
				class="px-3 text-xs"
				disabled={intel.editing}
				bind:pressed={
					() => intel.structures.nearby ?? false, (on) => (intel.structures.nearby = on)
				}
				data-testid="structures-nearby"
			>
				In systems on the map
			</Toggle>
		{/if}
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
		<AssetReaders characters={mine.data.characters} {map} {now} />
	{/if}
	<StructureTable {map} {view} {rows} {isPicked} onpick={pick} {now} {scroller} {empty} />
{/snippet}

{#snippet empty()}
	{#if query.isPending}
		Loading…
	{:else if query.isError}
		Could not load the structures
	{:else if term}
		No structure matches
	{:else if view === 'map'}
		Nothing written down yet. Add a structure by hand, paste its link from EVE's chat, pick one
		under "Tracked by me" or "Public docking", or share every structure you have items in.
	{:else if view === 'public'}
		{#if intel.structures.nearby}
			None in a system on this tab.
		{:else}
			EVE's list of public structures has not been read yet. It is once an hour, when somebody has
			granted the Structure names permission.
		{/if}
	{:else if mine.data?.characters.some((c) => c.reads_assets)}
		None of your items are in a player structure.
	{:else}
		Nothing to show until one of your characters grants the Assets permission.
	{/if}
{/snippet}

{#snippet detail()}
	{#if picked?.kind === 'new'}
		<StructureForm
			{map}
			link={picked.link}
			systemId={picked.systemId}
			instead={picked.instead}
			{isKnown}
			{openKnown}
			onsave={add}
			onclose={closeNew}
		/>
	{:else if pickedKnown}
		<!-- Made anew per structure, so a draft never ends up on another one. -->
		{#key `${picked?.kind} ${picked?.id}`}
			<KnownStructure {map} structure={pickedKnown} {now} />
		{/key}
	{:else if pickedCorporation}
		<CorporationStructure {map} structure={pickedCorporation} {now} />
	{:else if pickedMine}
		<MyStructure {map} structure={pickedMine} {now} />
	{:else if pickedPublic}
		<PublicStructure {map} structure={pickedPublic} listedAt={open.data?.listed_at ?? null} {now} />
	{/if}
{/snippet}
