<script lang="ts">
	// Wormhole systems by what they are. The server filters: there are some 2,600 of them and
	// only the pages scrolled to are ever here.
	import SkullIcon from '@lucide/svelte/icons/skull';
	import XIcon from '@lucide/svelte/icons/x';
	import { createInfiniteQuery, createQueries, keepPreviousData } from '@tanstack/svelte-query';

	import { q } from '$lib/api/queries';
	import ClassBadge from '$lib/components/ClassBadge.svelte';
	import Hint from '$lib/components/Hint.svelte';
	import LoadMore from '$lib/components/LoadMore.svelte';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import * as Select from '$lib/components/ui/select';
	import { Toggle } from '$lib/components/ui/toggle';
	import { debounced } from '$lib/debounced.svelte';
	import {
		EFFECTS,
		emptyFilter,
		STATIC_CLASSES,
		SYSTEM_CLASSES,
		systemQuery,
		toggled,
	} from '$lib/map/wormhole-space';
	import { STATUS_ICONS, statusColor, statusLabel } from '$lib/map/status';
	import { markdownText } from '$lib/markdown';
	import { cn } from '$lib/utils';
	import { SYSTEM_CELLS_4, SYSTEM_LIST, SYSTEM_LIST_INTEL, SYSTEM_ROW } from '../pickers/columns';
	import SystemRow from '../pickers/SystemRow.svelte';
	import SystemMenu from '../system-menu/SystemMenu.svelte';
	import type { MapState } from '../../state/map-state.svelte';
	import SectionLayout from './SectionLayout.svelte';
	import SystemDetail from './SystemDetail.svelte';

	let { map }: { map: MapState } = $props();

	const intel = $derived(map.intel);
	const filter = $derived(intel.systems);
	const term = debounced(() => intel.systems.term, 150);
	const query = $derived(systemQuery({ ...filter, term: term.current }));
	const filtering = $derived(Object.keys(systemQuery(filter)).length > 0);

	const results = createInfiniteQuery(() => ({
		...q.wormholeSystems(query),
		placeholderData: keepPreviousData,
	}));
	const pages = $derived(results.data?.pages ?? []);
	const rows = $derived(pages.flatMap((page) => page.systems));
	const total = $derived(pages.at(-1)?.total ?? null);

	// What the map knows about the systems in the list, read a page at a time as the list is.
	const known = createQueries(() => ({
		queries: map.canWrite
			? pages
					.filter((page) => page.systems.length > 0)
					.map((page) =>
						q.systemsIntel(
							map.mapId,
							page.systems.map((row) => row.system.id),
						),
					)
			: [],
	}));
	const intelOf = $derived(
		new Map(known.flatMap((read) => read.data ?? []).map((row) => [row.system.id, row])),
	);

	let scroller = $state<HTMLElement | null>(null);
	// Another filter is another list, read from its top.
	$effect(() => {
		void query;
		scroller?.scrollTo({ top: 0 });
	});

	/** Statics asked for by code, which have no button of their own. */
	const codes = $derived(filter.statics.filter((s) => !/^\d+$/.test(s)));
	const THREATS = { '': 'Any threat', high: 'High or worse', critical: 'Critical' } as const;
	const effectLabel = $derived(
		filter.effect === '' ? 'Any effect' : filter.effect === 'none' ? 'No effect' : filter.effect,
	);
</script>

<SectionLayout
	bind:scroller
	{filters}
	{list}
	detail={intel.system ? detail : null}
	empty="Pick a system to see its statics, effect, who is active there and what you know about it."
/>

{#snippet filters()}
	<div class="flex flex-wrap items-center gap-2">
		<Input
			bind:value={intel.systems.term}
			class="w-52"
			placeholder="System, e.g. J122515"
			aria-label="System name"
			data-testid="intel-system-term"
		/>
		<Select.Root type="single" bind:value={intel.systems.effect}>
			<Select.Trigger class="w-40" aria-label="Effect" data-testid="intel-effect">
				{effectLabel}
			</Select.Trigger>
			<Select.Content>
				<Select.Item value="" label="Any effect">Any effect</Select.Item>
				<Select.Item value="none" label="No effect">No effect</Select.Item>
				{#each EFFECTS as effect (effect)}
					<Select.Item value={effect} label={effect}>{effect}</Select.Item>
				{/each}
			</Select.Content>
		</Select.Root>
		<Select.Root type="single" bind:value={intel.systems.threat}>
			<Select.Trigger class="w-32" aria-label="Threat" data-testid="intel-threat">
				{THREATS[filter.threat]}
			</Select.Trigger>
			<Select.Content>
				{#each Object.entries(THREATS) as [value, label] (value)}
					<Select.Item {value} {label}>{label}</Select.Item>
				{/each}
			</Select.Content>
		</Select.Root>
		<Toggle variant="outline" bind:pressed={intel.systems.shattered} data-testid="intel-shattered">
			Shattered
		</Toggle>
		<span class="ml-auto text-muted-foreground tabular-nums" data-testid="intel-total">
			{#if total !== null}{total.toLocaleString('en-US')} {total === 1 ? 'system' : 'systems'}{/if}
		</span>
		{#if filtering}
			<Button
				variant="ghost"
				size="sm"
				data-testid="intel-reset"
				onclick={() => (intel.systems = emptyFilter())}
			>
				Reset
			</Button>
		{/if}
	</div>
	<div class="flex flex-wrap items-center gap-x-5 gap-y-2">
		<div class="flex items-center gap-1" role="group" aria-label="Class">
			<span class="mr-1 text-muted-foreground">Class</span>
			{#each SYSTEM_CLASSES as { label, title } (label)}
				<Hint text={title}>
					{#snippet child({ props })}
						<Toggle
							{...props}
							variant="outline"
							size="sm"
							pressed={filter.classes.includes(label)}
							onPressedChange={() => (intel.systems.classes = toggled(filter.classes, label))}
							data-testid="intel-class-{label}"
						>
							{label}
						</Toggle>
					{/snippet}
				</Hint>
			{/each}
		</div>
		<div class="flex items-center gap-1" role="group" aria-label="Statics">
			<Hint text="A system has to have every static you pick">
				{#snippet child({ props })}
					<span class="mr-1 text-muted-foreground" {...props}>Statics to</span>
				{/snippet}
			</Hint>
			{#each STATIC_CLASSES as id (id)}
				{@const value = String(id)}
				<Toggle
					variant="outline"
					size="sm"
					pressed={filter.statics.includes(value)}
					onPressedChange={() => (intel.systems.statics = toggled(filter.statics, value))}
					data-testid="intel-static-{id}"
				>
					<ClassBadge classId={id} security={null} />
				</Toggle>
			{/each}
			{#each codes as code (code)}
				<Toggle
					variant="outline"
					size="sm"
					class="font-mono"
					pressed
					onPressedChange={() => (intel.systems.statics = toggled(filter.statics, code))}
					aria-label="Stop asking for {code}"
					data-testid="intel-static-code"
				>
					{code}
					<XIcon />
				</Toggle>
			{/each}
		</div>
	</div>
{/snippet}

{#snippet list()}
	<div
		class={cn(map.canWrite ? SYSTEM_LIST_INTEL : SYSTEM_LIST, 'gap-x-4 p-2')}
		data-testid="intel-systems"
	>
		{#each rows as row (row.system.id)}
			<!-- Not a button element: the statics in the row are buttons of their own. -->
			<div
				role="button"
				tabindex="0"
				class={cn(
					SYSTEM_ROW,
					'cursor-pointer gap-x-4 rounded-sm px-2 py-1.5 text-left hover:bg-muted/50',
					intel.system?.id === row.system.id && 'bg-accent hover:bg-accent',
				)}
				aria-pressed={intel.system?.id === row.system.id}
				data-testid="intel-system"
				onclick={() => (intel.system = row.system)}
				onkeydown={(ev) => {
					if (ev.target !== ev.currentTarget || (ev.key !== 'Enter' && ev.key !== ' ')) return;
					ev.preventDefault();
					intel.system = row.system;
				}}
			>
				<SystemMenu system={row.system} class={cn(SYSTEM_CELLS_4, 'gap-x-4')}>
					<SystemRow system={row.system} />
				</SystemMenu>
				{#if map.canWrite}
					{@const written = intelOf.get(row.system.id)}
					<span class="flex min-w-0 items-center gap-2" data-testid="intel-system-known">
						{#if written}
							{@const StatusIcon = STATUS_ICONS[written.status]}
							{#if written.status !== 'unknown'}
								<StatusIcon
									class="size-3.5 shrink-0"
									style="color: {statusColor(written.status)}"
									aria-label={statusLabel(written.status)}
								/>
							{/if}
							{#if written.occupying_group}
								<span class="max-w-[60%] shrink-0 truncate">{written.occupying_group}</span>
							{/if}
							<span class="truncate text-muted-foreground">
								{written.callout?.text ?? markdownText(written.notes ?? '')}
							</span>
						{/if}
					</span>
				{/if}
				<span class="flex w-4 justify-end">
					{#if row.threat_level !== 'unknown'}
						<SkullIcon
							class={cn(
								'size-3.5',
								row.threat_level === 'critical' ? 'text-red-600' : 'text-orange-500',
							)}
							aria-label="{row.threat_level} threat"
						/>
					{/if}
				</span>
			</div>
		{:else}
			<p class="col-span-full p-4 text-center text-muted-foreground">
				{#if results.isPending}
					Loading…
				{:else if results.isError}
					Could not load the systems
				{:else}
					No system is like that
				{/if}
			</p>
		{/each}
		<LoadMore query={results} root={scroller} class="col-span-full" />
	</div>
{/snippet}

{#snippet detail()}
	{#if intel.system}
		<SystemDetail {map} system={intel.system} />
	{/if}
{/snippet}
