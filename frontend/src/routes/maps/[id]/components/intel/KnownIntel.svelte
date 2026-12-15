<script lang="ts">
	// What the map has written down about one system, each part of it edited in place. Works
	// the same for a system that is not on the map. Made anew per system, so a draft never
	// ends up on another one.
	import PencilIcon from '@lucide/svelte/icons/pencil';
	import { untrack } from 'svelte';

	import type { SystemIntel } from '$lib/api/types/SystemIntel';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import * as Select from '$lib/components/ui/select';
	import { Textarea } from '$lib/components/ui/textarea';
	import { timeAgo } from '$lib/format';
	import { STATUS_ICONS, STATUS_OPTIONS, statusColor, statusLabel } from '$lib/map/status';
	import type { SystemStatus } from '$lib/api/types/SystemStatus';
	import { renderMarkdown } from '$lib/markdown';
	import { tickingMs } from '$lib/now.svelte';
	import CalloutForm from '../overlays/CalloutForm.svelte';
	import NotesConflict from '../panels/NotesConflict.svelte';
	import type { MapState } from '../../state/map-state.svelte';
	import { NotesDraft } from '../../state/notes-draft.svelte';

	let {
		map,
		solarSystemId,
		intel,
		reading,
	}: {
		map: MapState;
		solarSystemId: number;
		/** `null` while nothing is written down. */
		intel: SystemIntel | null;
		/** It is being read again. */
		reading: boolean;
	} = $props();

	const clock = tickingMs(30_000);
	const now = $derived(new Date(clock.current));

	const status = $derived(intel?.status ?? 'unknown');

	let occupier = $state(untrack(() => intel?.occupying_group ?? ''));
	let typing = $state(false);
	const storedOccupier = $derived(intel?.occupying_group ?? '');
	// Someone else's change shows up here too, but not under the cursor.
	$effect(() => {
		const stored = storedOccupier;
		if (!untrack(() => typing)) occupier = stored;
	});

	function saveOccupier() {
		typing = false;
		const value = occupier.trim();
		if (value !== storedOccupier) {
			map.systems.setIntel(solarSystemId, { field: 'occupier', occupier: value || null });
		}
	}

	let callingOut = $state(false);
	const callout = $derived.by(() => {
		const current = intel?.callout ?? null;
		const lapsed =
			current?.expires_at != null && new Date(current.expires_at).getTime() <= clock.current;
		return lapsed ? null : current;
	});

	const notes = new NotesDraft({
		stored: () => intel?.notes || null,
		save: (text, expected) => map.systems.saveIntelNotes(solarSystemId, text, expected),
	});

	$effect(() => {
		map.intel.editing = notes.editing || callingOut;
		return () => (map.intel.editing = false);
	});
</script>

{#snippet edit(label: string, testid: string, onclick: () => void)}
	<Button
		variant="ghost"
		size="icon"
		class="-my-0.5 ml-auto size-5 text-muted-foreground hover:text-foreground"
		aria-label={label}
		data-testid={testid}
		{onclick}
	>
		<PencilIcon class="size-3" />
	</Button>
{/snippet}

<div class="flex flex-col gap-3" data-testid="intel-known">
	<div class="grid grid-cols-[4.5rem_minmax(0,1fr)] items-center gap-y-2">
		<span class="text-muted-foreground">Status</span>
		<Select.Root
			type="single"
			bind:value={
				() => status,
				(value) =>
					value !== status &&
					map.systems.setIntel(solarSystemId, { field: 'status', status: value as SystemStatus })
			}
		>
			<Select.Trigger class="w-full" aria-label="Status" data-testid="intel-set-status">
				{@render statusOption(status)}
			</Select.Trigger>
			<Select.Content>
				{#each STATUS_OPTIONS as option (option)}
					<Select.Item value={option} label={statusLabel(option)}>
						{@render statusOption(option)}
					</Select.Item>
				{/each}
			</Select.Content>
		</Select.Root>

		<label class="text-muted-foreground" for="intel-occupier">Occupier</label>
		<Input
			id="intel-occupier"
			bind:value={occupier}
			placeholder="Nobody known"
			data-testid="intel-set-occupier"
			onfocus={() => (typing = true)}
			onblur={saveOccupier}
			onkeydown={(ev) => {
				if (ev.key === 'Enter') ev.currentTarget.blur();
			}}
		/>
	</div>

	<div class="flex flex-col gap-1">
		<div class="flex items-center text-muted-foreground">
			Callout
			{#if !callingOut}
				{@render edit('Edit callout', 'intel-edit-callout', () => (callingOut = true))}
			{/if}
		</div>
		{#if callingOut}
			<CalloutForm
				current={callout}
				onsave={(text, minutes) =>
					map.systems.setIntel(solarSystemId, {
						field: 'callout',
						callout: text,
						expires_in_minutes: minutes,
					})}
				onclose={() => (callingOut = false)}
			/>
		{:else if callout}
			<p data-testid="intel-callout">
				{callout.text}
				<span class="text-muted-foreground">
					{callout.set_by ?? ''}
					{timeAgo(callout.set_at, now)}
				</span>
			</p>
		{:else}
			<p class="text-muted-foreground/70">None</p>
		{/if}
	</div>

	<div class="flex flex-col gap-1">
		<div class="flex items-center text-muted-foreground">
			Notes
			{#if !notes.editing}
				{@render edit('Edit notes', 'intel-edit-notes', () => notes.start())}
			{/if}
		</div>
		{#if notes.editing}
			{#if notes.conflict}
				<NotesConflict {notes} {reading} />
			{/if}
			<Textarea
				class="min-h-40 font-mono text-xs"
				bind:value={notes.text}
				placeholder="Add notes..."
				aria-label="Notes"
				data-testid="intel-notes-text"
			/>
			<div class="flex justify-end gap-2">
				<Button variant="ghost" size="sm" onclick={() => notes.close()}>Cancel</Button>
				<Button size="sm" data-testid="intel-notes-save" onclick={() => void notes.save()}>
					Save
				</Button>
			</div>
		{:else if intel?.notes}
			<!-- Anyone with write access to the map writes these, so they are sanitized before
			     they reach `{@html}`. -->
			<div
				class="prose prose-sm max-w-none text-xs break-words dark:prose-invert"
				data-testid="intel-notes"
			>
				{@html renderMarkdown(intel.notes, { breaks: true })}
			</div>
			{#if intel.notes_edited}
				<p class="text-[10px] text-muted-foreground">
					{intel.notes_edited.by ?? 'Edited'}
					{timeAgo(intel.notes_edited.at, now)}
				</p>
			{/if}
		{:else}
			<p class="text-muted-foreground/70">None</p>
		{/if}
	</div>
</div>

{#snippet statusOption(option: SystemStatus)}
	{@const Icon = STATUS_ICONS[option]}
	<span class="flex items-center gap-1.5">
		<Icon class="size-3.5" style="color: {statusColor(option)}" />
		{statusLabel(option)}
	</span>
{/snippet}
