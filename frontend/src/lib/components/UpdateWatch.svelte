<script lang="ts">
	// Notices a deploy and gets the tab onto it: by itself while nobody is looking, with a
	// button when somebody is, and on the way to the next page either way.
	import { beforeNavigate } from '$app/navigation';
	import { updated } from '$app/state';
	import { toast } from 'svelte-sonner';

	import { apiVersion, reloadQuietly } from '$lib/app-update';

	/** How often a tab in the background tries again, after the first time was not the moment. */
	const RETRY_MS = 60_000;
	/** The web server comes back within this of the API, so that is how long it is asked. */
	const CATCH_UP_MS = 5 * 60_000;
	const ASK_MS = 10_000;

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

	// The API names its version in every answer, which is sooner than the next look for a
	// deploy. Reloading has to wait for the web server though: it is what serves the files.
	$effect(() => {
		let timer: ReturnType<typeof setInterval> | undefined;
		const stop = apiVersion.onChange(() => {
			clearInterval(timer);
			const until = Date.now() + CATCH_UP_MS;
			const ask = async () => {
				if ((await updated.check()) || Date.now() > until) clearInterval(timer);
			};
			timer = setInterval(() => void ask(), ASK_MS);
			void ask();
		});
		return () => {
			stop();
			clearInterval(timer);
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
