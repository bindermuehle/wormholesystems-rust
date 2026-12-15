<script lang="ts">
	// The callout's fields: the one line and how long it stands. Made anew each time it opens,
	// so a refetch of the map while it is open does not take what is being typed.
	import { untrack } from 'svelte';

	import type { Callout } from '$lib/api/types/Callout';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import * as ToggleGroup from '$lib/components/ui/toggle-group';
	import { CALLOUT_LIFETIMES, CALLOUT_MAX, DEFAULT_LIFETIME } from '$lib/map/callout';

	let {
		current,
		onsave,
		onclose,
	}: {
		/** The one standing when the form opens. */
		current: Callout | null;
		/** `null` clears it; `minutes` is how long it stands, `null` until cleared. */
		onsave: (text: string | null, minutes: number | null) => void;
		onclose: () => void;
	} = $props();

	const opened = untrack(() => current);
	let text = $state(opened?.text ?? '');
	// Rewording one starts its time over, so it starts on the same choice a new one would,
	// unless it was set to stand.
	let lifetime = $state<string>(opened && opened.expires_at === null ? 'none' : DEFAULT_LIFETIME);

	function save() {
		const value = text.trim();
		const minutes = CALLOUT_LIFETIMES.find((l) => l.value === lifetime)?.minutes ?? null;
		onsave(value || null, value ? minutes : null);
		onclose();
	}

	function clear() {
		onsave(null, null);
		onclose();
	}
</script>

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

	<div class="flex justify-end gap-2">
		{#if opened}
			<Button
				type="button"
				variant="ghost"
				class="mr-auto"
				onclick={clear}
				data-testid="callout-clear"
			>
				Clear
			</Button>
		{/if}
		<Button type="button" variant="ghost" onclick={onclose}>Cancel</Button>
		<Button type="submit" disabled={!opened && !text.trim()} data-testid="callout-save">Save</Button
		>
	</div>
</form>
