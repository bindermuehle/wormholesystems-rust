<script lang="ts">
	// Picks a corporation or an alliance by name or ticker. What the app knows answers on every
	// keystroke; EVE is asked as well once the typing pauses, and what it adds comes in below
	// the cursor without another key.
	import XIcon from '@lucide/svelte/icons/x';
	import { createQuery } from '@tanstack/svelte-query';

	import { page } from '$app/state';
	import { q } from '$lib/api/queries';
	import type { Organization } from '$lib/api/types/Organization';
	import EveImage from '$lib/components/EveImage.svelte';
	import * as Command from '$lib/components/ui/command';
	import * as Popover from '$lib/components/ui/popover';
	import { debounced } from '$lib/debounced.svelte';
	import { SEARCH_SCOPE } from '$lib/esi/scopes';
	import { searchQuery } from '$lib/search-query.svelte';

	let {
		value,
		placeholder,
		label,
		onpick,
		testid,
	}: {
		value: Organization | null;
		placeholder: string;
		/** What is being picked, for a screen reader. */
		label: string;
		onpick: (organization: Organization | null) => void;
		testid: string;
	} = $props();

	/** EVE searches for no fewer. */
	const EVE_MIN = 3;

	let open = $state(false);
	let term = $state('');

	const known = searchQuery({
		term: () => term,
		query: (settled) => q.searchOrganizations(settled),
		enabled: () => open,
		debounceMs: 40,
	});
	const settled = debounced(() => term.trim(), 300);
	const eve = createQuery(() => ({
		...q.lookupOrganizations(settled.current),
		enabled: open && settled.current.length >= EVE_MIN,
	}));
	/** EVE's answer, unless the typing has gone on since. It has everything `known` has. */
	const answer = $derived(
		open && settled.current === term.trim() && term.trim().length >= EVE_MIN ? eve.data : undefined,
	);
	const results = $derived(answer?.organizations ?? known.results);
	const asking = $derived(term.trim().length >= EVE_MIN && !answer && !eve.isError);
	const grantUrl = $derived(
		`/auth/login?scopes=${encodeURIComponent(SEARCH_SCOPE)}` +
			`&return_to=${encodeURIComponent(page.url.pathname)}`,
	);

	$effect(() => {
		if (open) term = '';
	});

	function choose(organization: Organization) {
		onpick(organization);
		open = false;
	}
</script>

<div class="relative flex min-w-0 items-center">
	<Popover.Root bind:open>
		<Popover.Trigger
			class="flex min-w-0 flex-1 items-center gap-2 border border-input bg-input/20 py-1 pr-6 pl-2 text-left text-xs {value
				? ''
				: 'text-muted-foreground'}"
			aria-label={label}
			data-testid={testid}
		>
			{#if value}
				<EveImage kind={value.kind} id={value.id} class="size-4 rounded-sm" />
				<span class="truncate">{value.name}</span>
				<span class="text-muted-foreground">[{value.ticker}]</span>
			{:else}
				<span class="block truncate">{placeholder}</span>
			{/if}
		</Popover.Trigger>
		<Popover.Content class="w-96 p-0" align="end">
			<Command.Root shouldFilter={false}>
				<Command.Input
					placeholder="Name or ticker…"
					bind:value={term}
					data-testid="{testid}-search"
				/>
				<Command.List class="max-h-64 p-1">
					{#each results as o (o.kind + o.id)}
						<Command.Item
							value={`${o.kind}-${o.id}`}
							onSelect={() => choose(o)}
							class="text-xs"
							data-testid="organization-result"
						>
							<EveImage kind={o.kind} id={o.id} class="size-6 rounded-sm" />
							<span class="flex min-w-0 flex-1 flex-col">
								<span class="truncate">{o.name}</span>
								<span class="truncate text-[10px] text-muted-foreground">
									{o.kind === 'alliance' ? 'Alliance' : (o.alliance ?? 'No alliance')}
								</span>
							</span>
							<span class="text-muted-foreground">[{o.ticker}]</span>
						</Command.Item>
					{:else}
						<p class="py-6 text-center text-muted-foreground">
							{#if !known.searching}
								Type at least two characters.
							{:else if asking}
								Asking EVE…
							{:else if term.trim().length < EVE_MIN}
								None we know of. Type one more character to ask EVE.
							{:else}
								Nothing found.
							{/if}
						</p>
					{/each}
				</Command.List>
			</Command.Root>
			{#if known.searching && (asking || eve.isError || answer?.by_part === false)}
				<p
					class="border-t border-border/50 px-3 py-2 text-[10px] text-muted-foreground"
					data-testid="organization-eve"
				>
					{#if asking}
						{results.length > 0 ? 'Asking EVE for more…' : ''}
					{:else if eve.isError}
						Could not ask EVE. These are the ones we know.
					{:else}
						<!-- In a tab of its own: what is written in the form stays. -->
						Not listed? Type its full name, or
						<a
							href={grantUrl}
							target="_blank"
							class="text-foreground underline underline-offset-2"
							data-testid="grant-search-eve">let us search EVE as you</a
						> to find it by part of it.
					{/if}
				</p>
			{/if}
		</Popover.Content>
	</Popover.Root>
	{#if value}
		<button
			type="button"
			class="absolute right-1 text-muted-foreground/60 hover:text-foreground"
			aria-label="Clear {label.toLowerCase()}"
			data-testid="{testid}-clear"
			onclick={() => onpick(null)}
		>
			<XIcon class="size-3" />
		</button>
	{/if}
</div>
