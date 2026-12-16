// What a tab does about a deploy that happened while it was open. Its own files are gone from
// the server by then, so whatever it has not loaded yet no longer will.

/** Text fields hold something once typed in; the rest of an input's kinds do not. */
const FIELDS = 'input:not([type]), input[type="text"], input[type="search"], input[type="number"]';

/** Whether a reload would take something away: a dialog, or text that is being written. */
export function isBusy(root: ParentNode): boolean {
	if (root.querySelector('[role="dialog"], [role="alertdialog"], textarea')) return true;
	return [...root.querySelectorAll<HTMLInputElement>(FIELDS)].some(
		(field) => !field.readOnly && field.value !== '',
	);
}

const KEY = 'reloaded-for-update';
/** Long enough that a server handing out a stale page does not have the tab reload forever. */
const NOT_AGAIN_MS = 10 * 60 * 1000;

/**
 * Reload without being asked, for a tab nobody is looking at. Only once the server can answer
 * for this page: the web server is back before the API is, and a reload then would leave an
 * error page behind. Returns false when it is not the moment.
 */
export async function reloadQuietly(): Promise<boolean> {
	const quiet = () => document.visibilityState === 'hidden' && !isBusy(document);
	const last = Number(sessionStorage.getItem(KEY) ?? 0);
	if (!quiet() || Date.now() - last < NOT_AGAIN_MS) return false;
	const answers = await fetch(location.href).then(
		(res) => res.ok,
		() => false,
	);
	if (!answers || !quiet()) return false;
	sessionStorage.setItem(KEY, String(Date.now()));
	location.reload();
	return true;
}
