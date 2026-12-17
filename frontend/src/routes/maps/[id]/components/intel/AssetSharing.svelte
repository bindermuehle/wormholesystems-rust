<script lang="ts">
	// The viewer's own switch: this map knows of every structure they have items in.
	import { Switch } from '$lib/components/ui/switch';
	import type { MapState } from '../../state/map-state.svelte';

	let { map, testid = 'setting-asset_structures_shared' }: { map: MapState; testid?: string } =
		$props();
</script>

<label class="flex items-start justify-between gap-3">
	<span class="flex flex-col gap-0.5">
		<span class="text-xs font-medium text-foreground">Share the structures I have items in</span>
		<span class="text-[11px] text-muted-foreground">
			Members of this map see every structure you have something in, also ones you only just docked
			a ship in, and whether it is still alive. Never whose items they are, or what. Off by default,
			per map.
		</span>
	</span>
	<Switch
		checked={map.userSettings?.asset_structures_shared ?? false}
		onCheckedChange={(v) => map.patchUserSettings({ asset_structures_shared: v })}
		data-testid={testid}
	/>
</label>
