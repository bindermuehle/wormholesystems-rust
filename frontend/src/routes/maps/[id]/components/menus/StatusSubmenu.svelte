<script lang="ts">
	// Setting a system's status, from the menu of its node or of its row in the intel dialog.
	import MapIcon from '@lucide/svelte/icons/map';

	import type { SystemStatus } from '$lib/api/types/SystemStatus';
	import * as DropdownMenu from '$lib/components/ui/dropdown-menu';
	import { STATUS_ICONS, STATUS_OPTIONS, statusColor, statusLabel } from '$lib/map/status';

	let { onpick }: { onpick: (status: SystemStatus) => void } = $props();
</script>

<DropdownMenu.Sub>
	<DropdownMenu.SubTrigger data-testid="status-subtrigger">
		<MapIcon class="size-4" />
		Status
	</DropdownMenu.SubTrigger>
	<DropdownMenu.SubContent class="w-40" data-testid="status-submenu">
		{#each STATUS_OPTIONS as st (st)}
			{@const Icon = STATUS_ICONS[st]}
			<DropdownMenu.Item onSelect={() => onpick(st)}>
				{statusLabel(st)}
				<Icon class="ml-auto size-3.5" style="color: {statusColor(st)}" />
			</DropdownMenu.Item>
		{/each}
	</DropdownMenu.SubContent>
</DropdownMenu.Sub>
