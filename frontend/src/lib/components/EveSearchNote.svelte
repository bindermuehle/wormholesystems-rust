<script lang="ts">
	// Under the results of an `eveSearch`: whether EVE is still being asked, and how to let it
	// search by part of a name.
	import { page } from '$app/state';
	import { SEARCH_SCOPE } from '$lib/esi/scopes';

	let {
		search,
	}: {
		search: { results: unknown[]; asking: boolean; failed: boolean; exactOnly: boolean };
	} = $props();

	const grantUrl = $derived(
		`/auth/login?scopes=${encodeURIComponent(SEARCH_SCOPE)}` +
			`&return_to=${encodeURIComponent(page.url.pathname)}`,
	);
	// With nothing in the list, the list itself says that EVE is being asked.
	const waiting = $derived(search.asking && search.results.length > 0);
</script>

{#if waiting || search.failed || search.exactOnly}
	<p
		class="border-t border-border/50 px-3 py-2 text-[10px] text-muted-foreground"
		data-testid="eve-search-note"
	>
		{#if waiting}
			Asking EVE for more…
		{:else if search.failed}
			Could not ask EVE. These are the ones we know.
		{:else}
			<!-- In a tab of its own: what is written in the form stays. -->
			Not listed? Type the full name, or
			<a
				href={grantUrl}
				target="_blank"
				class="text-foreground underline underline-offset-2"
				data-testid="grant-search-eve">let us search EVE as you</a
			> to find it by part of it.
		{/if}
	</p>
{/if}
