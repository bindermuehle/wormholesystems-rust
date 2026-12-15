<script lang="ts">
	// Right-clicking a row of the intel dialog: the menu its node has on the map when the tab
	// draws the system, and what can be done without one otherwise.
	import type { Snippet } from 'svelte';

	import type { SystemSearchResult } from '$lib/api/types/SystemSearchResult';
	import * as ContextMenu from '$lib/components/ui/context-menu';
	import { solarSystemId } from '$lib/map/system';
	import NodeMenu from '../menus/NodeMenu.svelte';
	import StatusSubmenu from '../menus/StatusSubmenu.svelte';
	import SystemMenuItems from '../system-menu/SystemMenuItems.svelte';
	import type { MapState } from '../../state/map-state.svelte';

	let {
		map,
		system,
		class: cls,
		children,
	}: {
		map: MapState;
		system: SystemSearchResult;
		class?: string;
		children: Snippet;
	} = $props();

	let open = $state(false);
	// Only looked for while the menu shows: there is one of these on every row.
	const node = $derived(
		open ? (map.systems.all.find((s) => solarSystemId(s) === system.id) ?? null) : null,
	);
</script>

<ContextMenu.Root bind:open>
	<ContextMenu.Trigger class={cls} data-testid="system-menu-trigger" data-system-id={system.id}>
		{@render children()}
	</ContextMenu.Trigger>
	<ContextMenu.Content class="w-52" data-testid="system-menu">
		{#if node}
			<!-- Only this one: a selection on the map behind the dialog is out of sight. -->
			<NodeMenu {map} system={node} onremove={() => map.systems.remove([node.id])} />
		{:else}
			{#if map.canWrite}
				<StatusSubmenu
					onpick={(status) => map.systems.setIntel(system.id, { field: 'status', status })}
				/>
			{/if}
			<SystemMenuItems {map} {system} />
		{/if}
	</ContextMenu.Content>
</ContextMenu.Root>
