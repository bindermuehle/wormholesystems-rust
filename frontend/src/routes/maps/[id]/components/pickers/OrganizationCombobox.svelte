<script lang="ts">
	// Picks a corporation or an alliance by name or ticker.
	import XIcon from '@lucide/svelte/icons/x';

	import { q } from '$lib/api/queries';
	import type { Organization } from '$lib/api/types/Organization';
	import EveImage from '$lib/components/EveImage.svelte';
	import EveSearchNote from '$lib/components/EveSearchNote.svelte';
	import * as Command from '$lib/components/ui/command';
	import * as Popover from '$lib/components/ui/popover';
	import { eveSearch } from '$lib/eve-search.svelte';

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

	let open = $state(false);
	let term = $state('');

	const search = eveSearch({
		term: () => term,
		open: () => open,
		known: (settled) => q.searchOrganizations(settled),
		lookup: (settled) => q.lookupOrganizations(settled),
		rows: (answer) => answer.organizations,
	});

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
					{#each search.results as o (o.kind + o.id)}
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
						<p class="py-6 text-center text-muted-foreground">{search.empty}</p>
					{/each}
				</Command.List>
			</Command.Root>
			<EveSearchNote {search} />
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
