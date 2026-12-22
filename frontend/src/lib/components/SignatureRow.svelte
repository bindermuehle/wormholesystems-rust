<script lang="ts">
	// One signature row. Paste-diff status tints ride on data attributes.
	import CopyIcon from '@lucide/svelte/icons/copy';
	import CornerDownLeftIcon from '@lucide/svelte/icons/corner-down-left';
	import MoreVerticalIcon from '@lucide/svelte/icons/more-vertical';
	import TrashIcon from '@lucide/svelte/icons/trash-2';

	import { toast } from 'svelte-sonner';
	import { copyPending } from '$lib/clipboard';

	import type { MappedSystem } from '$lib/map/system';
	import type { MassStatus } from '$lib/api/types/MassStatus';
	import type { Signature } from '$lib/api/types/Signature';
	import type { TimeStatus } from '$lib/api/types/TimeStatus';
	import type { SignatureCatalog } from '$lib/api/types/SignatureCatalog';
	import type { SignatureGroup } from '$lib/api/types/SignatureGroup';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import * as DropdownMenu from '$lib/components/ui/dropdown-menu';
	import * as Select from '$lib/components/ui/select';
	import * as Tooltip from '$lib/components/ui/tooltip';
	import { mergeProps } from 'bits-ui';
	import { LIFETIME_OPTIONS, SIGNATURE_MASS_OPTIONS } from '$lib/map/connection-status';
	import { CATEGORIES, categoryMeta, typeById } from '$lib/map/signatures';
	import type { SignatureContext, SignaturePatch } from '$lib/map/signature-context';
	import { isLoose, openHoles, type OpenHole } from '$lib/signatures/open-holes';
	import ConnectionInput from './signature-row/ConnectionInput.svelte';
	import TimeDetails from './signature-row/TimeDetails.svelte';
	import TypeInput from './signature-row/TypeInput.svelte';

	let {
		ctx,
		system,
		sig,
		catalog,
		compact,
		canWrite,
		showStaticsFirst,
		returnColumn = false,
		status,
		now,
	}: {
		ctx: SignatureContext;
		system: MappedSystem;
		sig: Signature;
		catalog: SignatureCatalog;
		compact: boolean;
		canWrite: boolean;
		showStaticsFirst: boolean;
		/** Some row of this list has a return button, so every row keeps a slot for it. */
		returnColumn?: boolean;
		status: 'new' | 'updated' | 'deleted' | null;
		/** Epoch ms from the panel's shared clock. */
		now: number;
	} = $props();

	const isWormhole = $derived(sig.group === 'wormhole');
	const cat = $derived(categoryMeta(sig.group));

	const connection = $derived(
		sig.connection_id === null ? null : (ctx.connectionById.get(sig.connection_id) ?? null),
	);
	// The linked connection's far end, for type narrowing and the bookmark class.
	const linkedTarget = $derived.by(() => {
		if (!connection) return null;
		const otherPid =
			connection.from_system === system.id ? connection.to_system : connection.from_system;
		return ctx.systemById.get(otherPid) ?? null;
	});
	/** The far end once it is a system: a hole nobody has been through has none of this. */
	const linkedSystem = $derived(linkedTarget?.kind === 'system' ? linkedTarget : null);

	// The holes this signature could be the near end of: the one just flown through has an
	// edge and no signature on this side. Picking one links it, which makes an unclassified
	// signature a wormhole and, where the far end is named, a K162. A signature drawn as an
	// unmapped hole is still nobody's: saying where it leads takes it off that node.
	const holes = $derived(
		isLoose(sig, system, ctx.connectionById, ctx.systemById)
			? openHoles(system, ctx.connections, ctx.systemById, ctx.sigs)
			: [],
	);

	/** The signature at a hole's other end, as its id and wormhole code: `ABC-123 H296`. */
	function otherEnd(hole: OpenHole): string {
		const far = hole.farSignature;
		if (!far) return '';
		const code = typeById(catalog, far.signature_type_id)?.signature;
		return code ? `${far.signature_id} ${code}` : far.signature_id;
	}

	// Every action button is the same size and sits in a slot of that size.
	const button = $derived(compact ? 'size-5' : 'size-6');
	const slot = $derived(`flex items-center justify-center ${button}`);

	// Inline ID editing: alphanumerics only, uppercased, dash after 3 characters.
	let editingId = $state(false);
	let idDraft = $state('');
	let idInput = $state<HTMLInputElement | null>(null);

	function startEditId() {
		if (!canWrite) return;
		idDraft = sig.signature_id;
		editingId = true;
		setTimeout(() => {
			idInput?.focus();
			idInput?.select();
		});
	}

	function formatId(raw: string): string {
		const clean = raw.replace(/[^a-zA-Z0-9]/g, '').toUpperCase();
		return clean.length >= 4 ? `${clean.slice(0, 3)}-${clean.slice(3, 6)}` : clean;
	}

	function saveId() {
		const value = idDraft.trim();
		editingId = false;
		if (value.length === 7 && value !== sig.signature_id) {
			update({ signature_id: value });
		}
	}

	function update(patch: SignaturePatch) {
		ctx.actions?.update(sig.id, patch);
	}

	function pickCategory(value: string) {
		const group = value as SignatureGroup;
		if (group === sig.group) return;
		update({ group });
	}

	// The bookmark names the far end of the hole ("where this leads"), not where you are
	// standing; the map's naming strategy decides what it says. A scanner bookmarks every
	// hole before opening any, so a hole with no name yet takes the next one in the chain,
	// and the server writes it onto the ghost in the same step so the next row sees it
	// taken. A hole with no placement at all gets the name on the clipboard only.
	function copyBookmark() {
		const nameBookmark = ctx.nameBookmark;
		if (!nameBookmark) return;
		const named = nameBookmark({
			near: system.id,
			destination: linkedTarget?.id,
			suggest_alias: true,
			claim_alias: canWrite,
			signature_id: sig.signature_id,
			signature_type_id: sig.signature_type_id ?? undefined,
			size: sig.size ?? undefined,
			mass_status: sig.mass_status ?? undefined,
			time_status: sig.time_status ?? undefined,
		});
		void copyPending(
			named.then((n) => n.text),
			{ failed: 'Could not name the bookmark' },
		).then((text) => {
			if (text !== null) toast.success('Bookmark copied', { description: text });
		});
	}

	function remove() {
		ctx.actions?.remove(sig.id);
	}

	function togglePreserveMass() {
		if (!connection) return;
		ctx.actions?.setPreserveMass(connection.id, !connection.preserve_mass);
	}

	/** The widget's value as a mass status. Its own "fresh" choice means no status at all. */
	function massFrom(value: string): MassStatus | null {
		return value === 'reduced' || value === 'critical' ? value : null;
	}

	/** The same for lifetime, where "healthy" means no status. */
	function timeFrom(value: string): TimeStatus | null {
		return value === 'eol' || value === 'critical' || value === 'expired' ? value : null;
	}
</script>

{#snippet holeItems()}
	{#each holes as hole (hole.connection.id)}
		<DropdownMenu.Item
			class="text-xs"
			data-testid="sig-return-hole"
			onclick={() => ctx.actions?.link(sig.id, hole.connection.id)}
		>
			<CornerDownLeftIcon class="mr-2 size-3.5 shrink-0" />
			<span class="truncate">
				{#if hole.far.alias}
					<span class="font-medium">{hole.far.alias}</span>
				{/if}
				<span class={hole.far.alias ? 'text-muted-foreground' : ''}>
					{hole.far.name}
				</span>
			</span>
			{#if hole.farSignature}
				<span class="ml-auto shrink-0 pl-2 font-mono text-muted-foreground">
					{otherEnd(hole)}
				</span>
			{/if}
		</DropdownMenu.Item>
	{/each}
{/snippet}

<div
	class="flex items-center gap-2 border-b border-border/30 px-3 hover:bg-muted/30 data-[status=deleted]:bg-red-500/10 data-[status=new]:bg-green-500/10 data-[status=updated]:bg-amber-500/15 {compact
		? 'py-0.5'
		: 'py-1.5'}"
	data-testid="sig-row"
	data-sig={sig.signature_id}
	data-status={status}
>
	<div class="w-16 shrink-0">
		{#if editingId}
			<Input
				bind:ref={idInput}
				value={idDraft}
				oninput={(e) => (idDraft = formatId(e.currentTarget.value))}
				onblur={saveId}
				onkeydown={(e) => {
					if (e.key === 'Enter') saveId();
					if (e.key === 'Escape') editingId = false;
				}}
				class="w-full rounded-none border-border/50 bg-background/50 px-1.5 font-mono text-xs uppercase {compact
					? 'h-5'
					: 'h-6'}"
				maxlength={7}
				placeholder="XXX-XXX"
			/>
		{:else}
			<button
				class="flex items-center font-mono text-xs hover:text-amber-400 {canWrite
					? 'cursor-pointer'
					: 'cursor-default'} {compact ? 'h-5' : 'h-6'}"
				onclick={startEditId}
			>
				{sig.signature_id || '---'}
			</button>
		{/if}
	</div>

	<div class="w-26 shrink-0">
		<Select.Root
			type="single"
			value={sig.group === 'unknown' ? '' : sig.group}
			onValueChange={pickCategory}
			disabled={!canWrite}
		>
			<Select.Trigger
				class="w-full min-w-0 overflow-hidden text-xs {compact ? '!h-5 !py-0' : ''}"
				data-testid="sig-category"
			>
				{#if sig.group === 'unknown'}
					<span class="text-muted-foreground">Category</span>
				{:else}
					<span class="flex min-w-0 items-center gap-1">
						<cat.icon class="size-3 shrink-0 {cat.color}" />
						<span class="truncate">{cat.abbrev}</span>
					</span>
				{/if}
			</Select.Trigger>
			<Select.Content>
				<Select.Group>
					{#each CATEGORIES as c (c.group)}
						{@const label = c.categoryId === null ? 'Unknown' : c.label}
						<Select.Item value={c.group} class="text-xs" {label}>
							<span class="flex items-center gap-1.5">
								<c.icon class="size-3 shrink-0 {c.color}" />
								{label}
							</span>
						</Select.Item>
					{/each}
				</Select.Group>
			</Select.Content>
		</Select.Root>
	</div>

	<div class="min-w-0 flex-1 {isWormhole ? 'max-w-44' : ''}">
		<TypeInput
			{system}
			{sig}
			{catalog}
			{compact}
			{canWrite}
			{showStaticsFirst}
			linkedClass={linkedSystem?.wormhole_class_id ?? null}
			onpick={(typeId) => update({ signature_type_id: typeId })}
		/>
	</div>

	<!-- Wormhole rows only; on a site the type cell absorbs the column. -->
	{#if isWormhole}
		<div class="min-w-0 flex-1">
			<ConnectionInput {ctx} {system} {sig} {catalog} {compact} {canWrite} />
		</div>
	{/if}

	<div class="w-10 shrink-0 text-right">
		<TimeDetails {sig} {connection} {compact} {now} />
	</div>

	<!-- A slot per button, each always in its own, so the icons line up down the list
	     whichever of them a row has. The return slot is only there while some row uses it. -->
	<div
		class="grid shrink-0 items-center justify-items-center {returnColumn
			? 'w-18 grid-cols-3'
			: 'w-12 grid-cols-2'}"
	>
		{#if returnColumn}
			<span class={slot}>
				<!-- The hole just flown is usually the only one without a signature here: one press
		     says this is it. With several to choose from, the button lists them. -->
				{#if canWrite && holes.length === 1}
					{@const hole = holes[0]}
					{@const label = `This is the hole to ${hole.far.alias ?? hole.far.name}`}
					<Tooltip.Root>
						<Tooltip.Trigger>
							{#snippet child({ props })}
								<Button
									{...props}
									variant="ghost"
									size="icon"
									class="{button} text-muted-foreground hover:text-foreground"
									aria-label={label}
									data-testid="sig-return"
									onclick={() => ctx.actions?.link(sig.id, hole.connection.id)}
								>
									<CornerDownLeftIcon class="size-3.5" />
								</Button>
							{/snippet}
						</Tooltip.Trigger>
						<Tooltip.Content>
							<div>
								<p class="font-medium">{label}</p>
								<p class="text-xs text-muted-foreground">
									{hole.farSignature
										? `The other end is ${otherEnd(hole)}`
										: 'Links this signature to that connection'}
								</p>
							</div>
						</Tooltip.Content>
					</Tooltip.Root>
				{:else if canWrite && holes.length > 1}
					<DropdownMenu.Root>
						<Tooltip.Root>
							<Tooltip.Trigger>
								{#snippet child({ props: tip })}
									<DropdownMenu.Trigger>
										{#snippet child({ props })}
											<Button
												{...mergeProps(tip, props)}
												variant="ghost"
												size="icon"
												class="{button} text-muted-foreground hover:text-foreground"
												aria-label="This is the hole to"
												data-testid="sig-return"
											>
												<CornerDownLeftIcon class="size-3.5" />
											</Button>
										{/snippet}
									</DropdownMenu.Trigger>
								{/snippet}
							</Tooltip.Trigger>
							<Tooltip.Content>
								<div>
									<p class="font-medium">This is the hole to…</p>
									<p class="text-xs text-muted-foreground">
										{holes.length} connections here have no signature yet
									</p>
								</div>
							</Tooltip.Content>
						</Tooltip.Root>
						<DropdownMenu.Content align="end" class="w-60">
							{@render holeItems()}
						</DropdownMenu.Content>
					</DropdownMenu.Root>
				{/if}
			</span>
		{/if}
		<span class={slot}>
			<!-- A bookmark is named from the node, which a system that is not on the map lacks. -->
			{#if isWormhole && ctx.nameBookmark && system.id !== 0}
				<Button
					variant="ghost"
					size="icon"
					class="{button} text-muted-foreground hover:text-foreground"
					aria-label="Copy bookmark"
					onclick={copyBookmark}
				>
					<CopyIcon class="size-3.5" />
				</Button>
			{/if}
		</span>
		<span class={slot}>
			{#if canWrite}
				<DropdownMenu.Root>
					<DropdownMenu.Trigger>
						{#snippet child({ props })}
							<Button
								{...props}
								variant="ghost"
								size="icon"
								class="{button} text-muted-foreground hover:text-foreground"
								aria-label="Signature menu"
							>
								<MoreVerticalIcon class="size-3.5" />
							</Button>
						{/snippet}
					</DropdownMenu.Trigger>
					<DropdownMenu.Content align="end" class={holes.length > 0 ? 'w-60' : 'w-44'}>
						{#if isWormhole}
							<DropdownMenu.RadioGroup
								value={sig.mass_status ?? 'unknown'}
								onValueChange={(v) => update({ mass_status: massFrom(v) })}
							>
								{#each SIGNATURE_MASS_OPTIONS as opt (opt.value)}
									<DropdownMenu.RadioItem value={opt.value} class="text-xs">
										<span class="flex items-center gap-2">
											<span class="inline-block size-2 rounded-full {opt.dot}"></span>
											{opt.label}
										</span>
									</DropdownMenu.RadioItem>
								{/each}
							</DropdownMenu.RadioGroup>
							<DropdownMenu.Separator />
							<DropdownMenu.RadioGroup
								value={sig.time_status ?? 'stable'}
								onValueChange={(v) => update({ time_status: timeFrom(v) })}
							>
								{#each LIFETIME_OPTIONS as opt (opt.value)}
									<DropdownMenu.RadioItem value={opt.value} class="text-xs">
										<span class="flex items-center gap-2">
											<span class="inline-block size-2 rounded-full {opt.dot}"></span>
											{opt.label}
										</span>
									</DropdownMenu.RadioItem>
								{/each}
							</DropdownMenu.RadioGroup>
							<DropdownMenu.Separator />
							{#if connection}
								<DropdownMenu.CheckboxItem
									checked={connection.preserve_mass}
									onCheckedChange={togglePreserveMass}
									class="text-xs"
								>
									Preserve mass
								</DropdownMenu.CheckboxItem>
								<DropdownMenu.Separator />
							{/if}
						{/if}
						{#if holes.length > 0}
							<DropdownMenu.Group>
								<DropdownMenu.GroupHeading class="text-xs text-muted-foreground">
									This is the hole to
								</DropdownMenu.GroupHeading>
								{@render holeItems()}
							</DropdownMenu.Group>
							<DropdownMenu.Separator />
						{/if}
						<DropdownMenu.Item
							class="text-xs text-destructive focus:text-destructive"
							onclick={remove}
						>
							<TrashIcon class="mr-2 size-3.5" />
							Delete Signature
						</DropdownMenu.Item>
					</DropdownMenu.Content>
				</DropdownMenu.Root>
			{/if}
		</span>
	</div>
</div>
