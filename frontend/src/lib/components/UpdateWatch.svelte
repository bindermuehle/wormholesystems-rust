<script lang="ts">
	// Notices a deploy and gets the tab onto it: by itself while nobody is looking, with a
	// button when somebody is, and on the way to the next page either way.
	import { beforeNavigate } from '$app/navigation';
	import { updated } from '$app/state';
	import { toast } from 'svelte-sonner';

	import { reloadQuietly } from '$lib/app-update';

	/** How often a tab in the background tries again, after the first time was not the moment. */
	const RETRY_MS = 60_000;

	$effect(() => {
		if (!updated.current) return;
		toast.info('A new version is out', {
			id: 'app-update',
			description: 'Reload to get it. Until then some things here may not work.',
			duration: Infinity,
			action: { label: 'Reload', onClick: () => location.reload() },
		});
		const tryReload = () => void reloadQuietly();
		tryReload();
		const timer = setInterval(tryReload, RETRY_MS);
		document.addEventListener('visibilitychange', tryReload);
		return () => {
			clearInterval(timer);
			document.removeEventListener('visibilitychange', tryReload);
		};
	});

	// Only to another page: picking a system changes the address as well.
	beforeNavigate(({ willUnload, from, to }) => {
		if (!updated.current || willUnload || !to?.url) return;
		if (to.url.pathname !== from?.url.pathname) location.href = to.url.href;
	});

	// A file that will not load is most likely from before a deploy, so find out right away.
	$effect(() => {
		const check = () => void updated.check();
		window.addEventListener('vite:preloadError', check);
		return () => window.removeEventListener('vite:preloadError', check);
	});
</script>
