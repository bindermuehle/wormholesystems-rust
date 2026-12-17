<script lang="ts">
	// The structures in the selected system, from every list there is: the map's, the
	// members' corporations', the viewer's items and EVE's public ones. What the map does not
	// have yet is one click away from being on it.
	import PlusIcon from '@lucide/svelte/icons/plus';
	import { createQuery } from '@tanstack/svelte-query';

	import { q } from '$lib/api/queries';
	import type { KnownStructure } from '$lib/api/types/KnownStructure';
	import EveImage from '$lib/components/EveImage.svelte';
	import FriendlyMark from '$lib/components/FriendlyMark.svelte';
	import Hint from '$lib/components/Hint.svelte';
	import { Button } from '$lib/components/ui/button';
	import * as ContextMenu from '$lib/components/ui/context-menu';
	import { timeAgoShort } from '$lib/format';
	import {
		shortName,
		sourceLabels,
		STRUCTURE_ORDER,
		TONE_CLASS,
		type StructureRow,
	} from '$lib/map/structure-intel';
	import { knownPick, rowsInSystem } from '$lib/map/structure-rows';
	import { isGone } from '$lib/map/structures';
	import { ticking } from '$lib/now.svelte';
	import { cn } from '$lib/utils';
	import type { MapState } from '../../state/map-state.svelte';
	import SystemMenuButton from '../system-menu/SystemMenuButton.svelte';

	let { map, systemId }: { map: MapState; systemId: number } = $props();

	const clock = ticking(30_000);
	const now = $derived(clock.current);

	const known = createQuery(() => q.structureIntel(map.mapId));
	const mine = createQuery(() => q.myAssetStructures(map.mapId));
	const open = createQuery(() => q.publicStructures(map.mapId, systemId));

	const rows = $derived(
		rowsInSystem(
			systemId,
			{
				known: known.data ?? [],
				shared: (map.queries.structures.data?.structures ?? []).filter((s) => !isGone(s, now)),
				mine: mine.data?.structures ?? [],
				open: open.data ?? null,
			},
			now,
		).sort((a, b) => Number(b.onMap) - Number(a.onMap) || STRUCTURE_ORDER.name(a, b)),
	);
	const loading = $derived(known.isPending || mine.isPending || open.isPending);
	const failed = $derived(known.isError || mine.isError || open.isError);

	const SOURCE: Record<StructureRow['pick']['kind'], { label: string; hint: string }> = {
		known: { label: '', hint: '' },
		shared: { label: '', hint: '' },
		corporation: { label: '', hint: '' },
		mine: {
			label: 'Only you',
			hint:
				'You have items in it. Add it, and members see that it exists and whether it is ' +
				'still alive, not whose items say so.',
		},
		public: {
			label: 'Public',
			hint: "On EVE's list of public structures. Add it to write notes on and keep an eye on it.",
		},
	};
	const sourceOf = (row: StructureRow) =>
		row.sources.length > 0
			? { label: sourceLabels(row), hint: row.sources.map((s) => s.says).join(' ') }
			: SOURCE[row.pick.kind];

	const entryOf = (row: StructureRow) =>
		known.data?.find((s) => {
			const pick = knownPick(s);
			return pick.kind === row.pick.kind && pick.id === row.pick.id;
		});

	/** Where the viewer has items in one the map has, but has not told it so. */
	const watchable = (entry: KnownStructure) =>
		!entry.shared_by_me && mine.data?.structures.some((s) => s.structure_id === entry.structure_id);

	/** Read about it, and edit it, in the intel dialog. */
	function read(row: StructureRow) {
		const { kind } = row.pick;
		map.intel.openStructure(row.pick, {
			view: kind === 'mine' || kind === 'public' ? kind : 'map',
			// The public ones are many, and this one may be far down.
			term: kind === 'public' ? (row.name ?? '') : '',
		});
	}

	const keyOf = (row: StructureRow) => `${row.pick.kind}${row.pick.id}`;
	/** The row being added, so a second click does not add it again. */
	let adding = $state<string | null>(null);
	async function add(row: StructureRow) {
		if (adding !== null) return;
		adding = keyOf(row);
		if (row.pick.kind === 'mine') await map.structures.share(row.pick.id);
		else await map.structures.addPublic(row.pick.id);
		adding = null;
	}

	/** Somebody saw that it is gone, or that it is not. */
	function setGone(row: StructureRow, gone: boolean) {
		const entry = entryOf(row);
		if (entry) {
			void map.structures.save(entry, { ...entry.fields, gone }, entry.updated_at, null);
		}
	}
</script>

{#if rows.length > 0}
	<div class="flex flex-col" data-testid="system-structures">
		{#each rows as row (keyOf(row))}
			{@const entry = entryOf(row)}
			{@const addable = row.pick.kind === 'mine' || row.pick.kind === 'public'}
			{@const source = sourceOf(row)}
			<ContextMenu.Root>
				<ContextMenu.Trigger>
					<!-- Not a button element: it has buttons of its own. -->
					<div
						role="button"
						tabindex="0"
						class={cn(
							'grid cursor-pointer grid-cols-[1.5rem_minmax(0,1.6fr)_minmax(0,1fr)_5.5rem_1.25rem_0.875rem] items-center gap-x-2 border-b border-border/30 px-3 py-1 text-xs hover:bg-muted/30',
							!row.onMap && 'text-muted-foreground',
						)}
						data-testid="system-structure"
						data-kind={row.pick.kind}
						onclick={() => read(row)}
						onkeydown={(ev) => {
							if (ev.target !== ev.currentTarget || (ev.key !== 'Enter' && ev.key !== ' ')) return;
							ev.preventDefault();
							read(row);
						}}
					>
						<span class="flex size-6">
							{#if row.typeId}<EveImage kind="type" id={row.typeId} class="size-6 rounded" />{/if}
						</span>
						<span class="flex min-w-0 flex-col">
							<Hint text={row.name} clippedOnly focusable={false}>
								{#snippet child({ props })}
									<span class="truncate" {...props}>
										{row.name ? shortName(row.name, row.system?.name) : 'Unnamed'}
									</span>
								{/snippet}
							</Hint>
							<span class="truncate text-[10px] text-muted-foreground">{row.typeName ?? ''}</span>
						</span>
						<span class="flex min-w-0 items-center gap-1.5 text-muted-foreground">
							{#if row.friendly}<FriendlyMark />{/if}
							<Hint text={row.owner} clippedOnly focusable={false}>
								{#snippet child({ props })}
									<span class="truncate" {...props}>{row.owner ?? ''}</span>
								{/snippet}
							</Hint>
						</span>
						<span class="flex min-w-0 flex-col text-right">
							<Hint text={row.status.why} focusable={false}>
								{#snippet child({ props })}
									<span class="truncate" {...props} data-testid="system-structure-status">
										<span class={TONE_CLASS[row.status.tone]}>{row.status.label}</span>
										{#if row.status.at}
											<span class="font-mono text-[10px] text-muted-foreground">
												{timeAgoShort(row.status.at, now)}
											</span>
										{/if}
									</span>
								{/snippet}
							</Hint>
							<Hint text={source.hint} focusable={false}>
								{#snippet child({ props })}
									<span class="truncate text-[10px] text-muted-foreground" {...props}>
										{source.label}
									</span>
								{/snippet}
							</Hint>
						</span>
						{#if addable}
							<Hint text="Add to this map" label>
								{#snippet child({ props })}
									<Button
										{...props}
										variant="ghost"
										size="icon"
										class="size-5"
										disabled={adding !== null}
										data-testid="system-structure-add"
										onclick={(ev: MouseEvent) => {
											ev.stopPropagation();
											void add(row);
										}}
									>
										<PlusIcon />
									</Button>
								{/snippet}
							</Hint>
						{:else}
							<span></span>
						{/if}
						<SystemMenuButton name={row.name ?? 'the structure'} />
					</div>
				</ContextMenu.Trigger>
				<ContextMenu.Content class="w-48" data-testid="structure-menu">
					<ContextMenu.Item onSelect={() => read(row)} data-testid="structure-menu-open">
						Open in Intel
					</ContextMenu.Item>
					{#if addable}
						<ContextMenu.Item onSelect={() => void add(row)} data-testid="structure-menu-add">
							Add to this map
						</ContextMenu.Item>
					{/if}
					{#if entry}
						{#if entry.structure_id !== null && watchable(entry)}
							{@const id = entry.structure_id}
							<ContextMenu.Item
								onSelect={() => void map.structures.share(id)}
								data-testid="structure-menu-watch"
							>
								Watch with my items
							</ContextMenu.Item>
						{/if}
						<ContextMenu.Item
							onSelect={() => setGone(row, !entry.fields.gone)}
							data-testid="structure-menu-gone"
						>
							{entry.fields.gone ? 'Still there' : 'Mark as gone'}
						</ContextMenu.Item>
						{#if entry.id !== null}
							{@const id = entry.id}
							<ContextMenu.Separator />
							<ContextMenu.Item
								variant="destructive"
								onSelect={() => map.structures.remove(id)}
								data-testid="structure-menu-remove"
							>
								Remove from this map
							</ContextMenu.Item>
						{/if}
					{/if}
				</ContextMenu.Content>
			</ContextMenu.Root>
		{/each}
	</div>
{/if}
{#if rows.length === 0 || loading || failed}
	<p class="px-3 py-4 text-xs text-muted-foreground" data-testid="system-structures-empty">
		{#if failed}
			Could not load every structure in this system.
		{:else if loading}
			Loading…
		{:else}
			No structure is known here. Add one with the button above, or copy its link from EVE's chat
			and paste it on the map.
		{/if}
	</p>
{/if}
