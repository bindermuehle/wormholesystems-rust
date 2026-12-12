<script lang="ts">
	// Writing a system's callout: the one line the node shows everyone, and how long it
	// stands. Saving over one that is there replaces it, under the name of whoever saves.
	import { untrack } from 'svelte';

	import { Button } from '$lib/components/ui/button';
	import * as Dialog from '$lib/components/ui/dialog';
	import { Input } from '$lib/components/ui/input';
	import * as ToggleGroup from '$lib/components/ui/toggle-group';
	import {
		CALLOUT_LIFETIMES,
		CALLOUT_MAX,
		DEFAULT_LIFETIME,
		standingCallout,
	} from '$lib/map/callout';
	import type { MapState } from '../../state/map-state.svelte';

	let { map }: { map: MapState } = $props();

	const system = $derived(
		map.calloutFor === null ? null : (map.systems.byId.get(map.calloutFor) ?? null),
	);
	const mapped = $derived(system?.kind === 'system' ? system : null);

	let text = $state('');
	let lifetime = $state<string>(DEFAULT_LIFETIME);
	// Whether one stood when the dialog opened: what "Clear" is offered for.
	let standing = $state(false);

	$effect(() => {
		// Once per system the dialog opens on: a refetch of the map while it is open must not
		// take what is being typed, so the system is read without being tracked.
		const id = map.calloutFor;
		if (id === null) return;
		untrack(() => {
			const node = map.systems.byId.get(id);
			const current = node ? standingCallout(node, Date.now()) : null;
			text = current?.text ?? '';
			// Rewording one starts its time over, so it starts on the same choice a new one
			// would, unless it was set to stand.
			lifetime = current && current.expires_at === null ? 'none' : DEFAULT_LIFETIME;
			standing = current !== null;
		});
	});

	function close() {
		map.calloutFor = null;
	}

	function save() {
		if (map.calloutFor === null) return;
		const value = text.trim();
		const minutes = CALLOUT_LIFETIMES.find((l) => l.value === lifetime)?.minutes ?? null;
		map.systems.setCallout(map.calloutFor, value || null, minutes);
		close();
	}

	function clear() {
		if (map.calloutFor === null) return;
		map.systems.setCallout(map.calloutFor, null, null);
		close();
	}
</script>

<Dialog.Root
	bind:open={() => map.calloutFor !== null && mapped !== null, (open) => !open && close()}
>
	<Dialog.Content class="sm:max-w-md" data-testid="callout-dialog">
		<Dialog.Header>
			<Dialog.Title>
				Callout on {mapped?.alias ? `${mapped.alias} (${mapped.name})` : (mapped?.name ?? '')}
			</Dialog.Title>
			<Dialog.Description>
				One line on the node for everyone on the map: what is true there right now. The notes are
				for what stays true.
			</Dialog.Description>
		</Dialog.Header>

		<form
			class="flex flex-col gap-3"
			onsubmit={(ev) => {
				ev.preventDefault();
				save();
			}}
		>
			<div class="flex flex-col gap-1">
				<Input
					bind:value={text}
					maxlength={CALLOUT_MAX}
					placeholder="9 docked, 1 scout"
					aria-label="Callout"
					data-testid="callout-text"
				/>
				<span class="self-end text-[10px] text-muted-foreground tabular-nums">
					{text.length}/{CALLOUT_MAX}
				</span>
			</div>

			<div class="flex flex-col gap-1.5">
				<span class="text-[10px] tracking-wider text-muted-foreground uppercase">Stands for</span>
				<ToggleGroup.Root
					type="single"
					variant="outline"
					size="sm"
					bind:value={() => lifetime, (value) => value && (lifetime = value)}
					data-testid="callout-lifetime"
				>
					{#each CALLOUT_LIFETIMES as option (option.value)}
						<ToggleGroup.Item value={option.value} class="px-3 text-xs">
							{option.label}
						</ToggleGroup.Item>
					{/each}
				</ToggleGroup.Root>
			</div>

			<Dialog.Footer>
				{#if standing}
					<Button
						type="button"
						variant="ghost"
						class="sm:mr-auto"
						onclick={clear}
						data-testid="callout-clear"
					>
						Clear
					</Button>
				{/if}
				<Button type="button" variant="ghost" onclick={close}>Cancel</Button>
				<Button type="submit" disabled={!standing && !text.trim()} data-testid="callout-save">
					Save
				</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>
