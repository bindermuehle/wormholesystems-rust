<script lang="ts">
	// Writing a structure down, or changing what is written. What EVE already says about it is
	// offered as the blank field's placeholder, so only what is missing needs typing.
	import { untrack } from 'svelte';

	import type { KnownStructure } from '$lib/api/types/KnownStructure';
	import type { StructureFields } from '$lib/api/types/StructureFields';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import * as Select from '$lib/components/ui/select';
	import { Switch } from '$lib/components/ui/switch';
	import { Textarea } from '$lib/components/ui/textarea';
	import { STRUCTURE_TYPES } from '$lib/map/structure-intel';
	import type { MapState } from '../../state/map-state.svelte';
	import type { StructureSave } from '../../state/structure-intel';
	import { pickerSuggestions } from '../panels/navigation/suggestions';
	import SystemCombobox from '../pickers/SystemCombobox.svelte';

	let {
		map,
		structure = null,
		onsave,
		onclose,
	}: {
		map: MapState;
		/** What is being changed. Left out for a new one. */
		structure?: KnownStructure | null;
		onsave: (fields: StructureFields, expected: string) => Promise<StructureSave>;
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
	const stored = () => ({ ...(structure?.fields ?? EMPTY) });
	let fields = $state<StructureFields>(untrack(stored));
	// Sent along with the save, which the server refuses when someone else has saved since.
	let base = $state(untrack(() => structure?.updated_at ?? ''));
	let conflict = $state(false);
	let saving = $state(false);

	const facts = $derived(structure?.facts ?? null);
	const suggestions = $derived(pickerSuggestions(map));
	const typeName = (id: number | null) =>
		STRUCTURE_TYPES.find((t) => t.id === id)?.name ?? structure?.type_name ?? null;
	const placed = $derived(
		fields.solar_system_id !== null || (structure !== null && structure.structure_id !== null),
	);

	$effect(() => {
		map.intel.editing = true;
		return () => (map.intel.editing = false);
	});

	async function save() {
		saving = true;
		const outcome = await onsave($state.snapshot(fields), base);
		saving = false;
		if (outcome === 'saved') onclose();
		conflict = outcome === 'conflict';
	}

	function loadTheirs() {
		fields = stored();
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

	<label class="flex flex-col gap-1">
		<span class="text-muted-foreground">Owner</span>
		<Input
			bind:value={() => fields.owner ?? '', (value) => (fields.owner = value || null)}
			maxlength={100}
			placeholder={facts?.owner ?? 'Corporation or alliance'}
			data-testid="structure-owner"
		/>
	</label>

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
