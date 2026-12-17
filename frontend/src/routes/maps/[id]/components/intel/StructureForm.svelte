<script lang="ts">
	// Writing a structure down, or changing what is written. What EVE already says about it is
	// offered as the blank field's placeholder, so only what is missing needs typing.
	import { untrack } from 'svelte';

	import { api } from '$lib/api/client';
	import type { KnownStructure } from '$lib/api/types/KnownStructure';
	import type { Organization } from '$lib/api/types/Organization';
	import type { StructureFields } from '$lib/api/types/StructureFields';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import * as Select from '$lib/components/ui/select';
	import { Switch } from '$lib/components/ui/switch';
	import { Textarea } from '$lib/components/ui/textarea';
	import {
		missingFacts,
		parseStructureLink,
		STRUCTURE_TYPES,
		structureName,
		type StructureLink,
	} from '$lib/map/structure-intel';
	import type { MapState } from '../../state/map-state.svelte';
	import type { StructureSave } from '../../state/structure-intel';
	import { pickerSuggestions } from '../panels/navigation/suggestions';
	import OrganizationCombobox from '../pickers/OrganizationCombobox.svelte';
	import SystemCombobox from '../pickers/SystemCombobox.svelte';

	let {
		map,
		structure = null,
		link = null,
		instead = false,
		systemId = null,
		isKnown,
		openKnown,
		onsave,
		onclose,
	}: {
		map: MapState;
		/** What is being changed. Left out for a new one. */
		structure?: KnownStructure | null;
		/** A link from EVE to start from. */
		link?: StructureLink | null;
		/** The link turned out to be to another structure than the one it was pasted on. */
		instead?: boolean;
		/** For a new one: the system it is in, until said otherwise. */
		systemId?: number | null;
		/** For a new one: whether the map has the link's structure already, and going there. */
		isKnown?: (link: StructureLink) => boolean;
		openKnown?: (link: StructureLink) => void;
		/** `linked` is EVE's id when a link was pasted, which also shares the viewer's items. */
		onsave: (
			fields: StructureFields,
			expected: string,
			linked: number | null,
		) => Promise<StructureSave>;
		onclose: () => void;
	} = $props();

	const EMPTY: StructureFields = {
		solar_system_id: null,
		type_id: null,
		name: null,
		owner: null,
		notes: null,
		gone: false,
	};
	const stored = () => ({ ...(structure?.fields ?? { ...EMPTY, solar_system_id: systemId }) });
	let fields = $state<StructureFields>(untrack(stored));
	/** `fields.owner` with its name. */
	const storedOwner = () => (structure?.fields.owner ? structure.owner : null);
	let owner = $state.raw<Organization | null>(untrack(storedOwner));
	// Sent along with the save, which the server refuses when someone else has saved since.
	let base = $state(untrack(() => structure?.updated_at ?? ''));
	let conflict = $state(false);
	let saving = $state(false);

	/** EVE's id from a pasted link. Not set by an ordinary edit, which shares no items. */
	let linked = $state<number | null>(null);
	let linkedName = $state('');
	let linkText = $state('');
	let linkProblem = $state<string | null>(null);

	/** Fill in what the link says. On one already written down, only what is blank. */
	async function fill(from: StructureLink) {
		if (structure && structure.structure_id !== null && structure.structure_id !== from.id) {
			linkProblem = 'That link is to another structure.';
			return;
		}
		linkProblem = null;
		linked = from.id;
		linkedName = from.name;
		const blank = (field: 'name' | 'type_id' | 'solar_system_id') =>
			!structure || (fields[field] === null && structure.facts[field] === null);
		if (blank('name')) fields.name = from.name.slice(0, 100) || null;
		if (blank('type_id') && STRUCTURE_TYPES.some((t) => t.id === from.typeId)) {
			fields.type_id = from.typeId;
		}
		if (from.system === null || !blank('solar_system_id')) return;
		const wanted = from.system.toLowerCase();
		const hits = await api.searchSystems(from.system).catch(() => []);
		const system = hits.find((s) => s.name.toLowerCase() === wanted);
		// Unless another link was pasted meanwhile.
		if (system && linked === from.id) fields.solar_system_id = system.id;
	}
	untrack(() => {
		if (link) void fill(link);
	});

	/** A link pasted into any of the fields is for the form, not for the field. */
	function onpaste(ev: ClipboardEvent) {
		const pasted = parseStructureLink(ev.clipboardData?.getData('text/plain') ?? '');
		if (!pasted) return;
		ev.preventDefault();
		ev.stopPropagation();
		if (!isKnown?.(pasted)) void fill(pasted);
		// Going there would drop what is written here.
		else if (fields.owner || fields.notes) linkProblem = 'This map already has that structure.';
		else openKnown?.(pasted);
	}

	const facts = $derived(structure?.facts ?? null);
	/** Whether a link has anything to add. */
	const wantsLink = $derived(
		!structure ||
			structure.structure_id === null ||
			missingFacts({ ...structure, name: structureName(structure) }).length > 0,
	);
	const suggestions = $derived(pickerSuggestions(map));
	const typeName = (id: number | null) =>
		STRUCTURE_TYPES.find((t) => t.id === id)?.name ?? structure?.type_name ?? null;
	const placed = $derived(
		fields.solar_system_id !== null ||
			linked !== null ||
			(structure?.structure_id ?? null) !== null,
	);

	$effect(() => {
		map.intel.editing = true;
		return () => (map.intel.editing = false);
	});

	async function save() {
		saving = true;
		const outcome = await onsave($state.snapshot(fields), base, linked);
		saving = false;
		if (outcome === 'saved') onclose();
		conflict = outcome === 'conflict';
	}

	function loadTheirs() {
		fields = stored();
		owner = storedOwner();
		base = structure?.updated_at ?? '';
		conflict = false;
	}

	function overwrite() {
		base = structure?.updated_at ?? '';
		void save();
	}
</script>

<form
	class="flex flex-col gap-3"
	data-testid="structure-form"
	onpastecapture={onpaste}
	onsubmit={(ev) => {
		ev.preventDefault();
		if (placed && !saving) void save();
	}}
>
	<h2 class="font-heading text-base font-semibold text-foreground">
		{structure ? 'Edit structure' : 'Add a structure'}
	</h2>
	{#if conflict}
		<div
			class="flex flex-wrap items-center gap-2 border border-amber-500/30 bg-amber-500/10 px-3 py-1.5 text-[11px]"
			role="alert"
			data-testid="structure-conflict"
		>
			<span class="grow text-amber-700 dark:text-amber-200">
				Someone else edited this structure while you were.
			</span>
			<Button variant="ghost" size="sm" onclick={loadTheirs}>Load theirs</Button>
			<Button variant="ghost" size="sm" onclick={overwrite}>Overwrite</Button>
		</div>
	{/if}

	{#if linked !== null}
		<p class="text-muted-foreground" data-testid="structure-linked">
			Linked to <span class="text-foreground">{linkedName || 'the structure'}</span>.
			{#if instead}
				That is not the one you had open, so it gets an entry of its own.
			{/if}
			{#if structure?.shared_by_me}
				Check what it filled in, then save.
			{:else}
				Once you save, this map sees whether items you have in it are still there, which is how it
				knows the structure is still alive. If you have none in it, put one in through its cargo
				deposit, which works without docking rights.
			{/if}
		</p>
	{:else if wantsLink}
		<label class="flex flex-col gap-1">
			<span class="text-muted-foreground">Link from EVE</span>
			<Input
				bind:value={
					() => linkText,
					(value) => {
						linkText = value;
						linkProblem = value ? 'That is not a link to a structure.' : null;
					}
				}
				placeholder="Paste it here"
				data-testid="structure-link"
			/>
			<span class="text-[10px] text-muted-foreground">
				Drag the structure into chat, send it and copy the line.
			</span>
		</label>
	{/if}
	{#if linkProblem}
		<p class="text-destructive" role="alert" data-testid="structure-link-problem">{linkProblem}</p>
	{/if}

	<div class="flex flex-col gap-1">
		<span class="text-muted-foreground">System</span>
		<SystemCombobox
			placeholder={structure?.facts.solar_system_id
				? (structure.system?.name ?? 'System')
				: 'System'}
			value={fields.solar_system_id}
			{suggestions}
			onpick={(id) => (fields.solar_system_id = id)}
		/>
	</div>

	<div class="flex flex-col gap-1">
		<span class="text-muted-foreground">Type</span>
		<Select.Root
			type="single"
			bind:value={
				() => String(fields.type_id ?? ''),
				(value) => (fields.type_id = value ? Number(value) : null)
			}
		>
			<Select.Trigger class="w-full" aria-label="Type" data-testid="structure-type">
				{typeName(fields.type_id ?? facts?.type_id ?? null) ?? 'Unknown'}
			</Select.Trigger>
			<Select.Content class="max-h-72">
				<Select.Item value="" label={facts?.type_id ? 'As EVE says' : 'Unknown'} />
				{#each STRUCTURE_TYPES as type (type.id)}
					<Select.Item value={String(type.id)} label={type.name} />
				{/each}
			</Select.Content>
		</Select.Root>
	</div>

	<label class="flex flex-col gap-1">
		<span class="text-muted-foreground">Name</span>
		<Input
			bind:value={() => fields.name ?? '', (value) => (fields.name = value || null)}
			maxlength={100}
			placeholder={facts?.name ?? 'Unknown'}
			data-testid="structure-name"
		/>
	</label>

	<div class="flex flex-col gap-1">
		<span class="text-muted-foreground">Owner</span>
		<OrganizationCombobox
			label="Owner"
			placeholder={facts?.owner ?? 'Corporation or alliance'}
			value={owner}
			onpick={(picked) => {
				owner = picked;
				fields.owner = picked && { kind: picked.kind, id: picked.id };
			}}
			testid="structure-owner"
		/>
	</div>

	<label class="flex flex-col gap-1">
		<span class="text-muted-foreground">Notes</span>
		<Textarea
			class="min-h-32 font-mono text-xs"
			bind:value={() => fields.notes ?? '', (value) => (fields.notes = value || null)}
			placeholder="Timers, fittings, who is in it..."
			data-testid="structure-notes"
		/>
	</label>

	<label class="flex items-center justify-between gap-2">
		<span class="text-muted-foreground">It is gone</span>
		<Switch bind:checked={fields.gone} data-testid="structure-gone" />
	</label>

	<div class="flex items-center justify-end gap-2">
		{#if !placed}
			<span class="mr-auto text-muted-foreground">Pick the system it is in.</span>
		{/if}
		<Button variant="ghost" size="sm" onclick={onclose}>Cancel</Button>
		<Button size="sm" type="submit" disabled={!placed || saving} data-testid="structure-save">
			Save
		</Button>
	</div>
</form>
