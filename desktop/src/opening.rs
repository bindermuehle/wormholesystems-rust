//! Opening a window takes a turn of the event loop, and which kind there is to open
//! depends on the desktop: a layer surface where the compositor has a layer shell, a plain
//! window where it has none. So a window is asked for as a list of tries, and what comes
//! back is the first of them that opened, a moment later.

use gpui_kit::{AnyWindowHandle, App, Entity, Render, Task, Window, WindowOptions};

/// A window on its way: its handle once it is open.
pub(crate) type Opens = Task<anyhow::Result<AnyWindowHandle>>;

/// One way to open it.
pub(crate) type Try = Box<dyn FnOnce(&mut App) -> Opens>;

/// A window with the kit's root under the view, which is what dialogs, sheets and
/// notifications are drawn on.
pub(crate) fn rooted<V: Render>(
    options: WindowOptions,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
) -> Try {
    Box::new(move |cx| {
        let opens = gpui_kit::open_window(options, cx, build);
        cx.spawn(async move |_| Ok(opens.await?.0))
    })
}

/// A window with nothing under the view: the kit's root paints all of it, and would make
/// a layer surface bigger than the screen.
pub(crate) fn bare<V: Render>(
    options: WindowOptions,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
) -> Try {
    Box::new(move |cx| {
        let opens = cx.open_window(options, build);
        cx.spawn(async move |_| Ok(opens.await?.into()))
    })
}

/// Open the first of `tries` that the desktop takes. What the last one failed with is
/// what is told when none does.
pub(crate) fn first(tries: Vec<Try>, cx: &mut App) -> Opens {
    cx.spawn(async move |cx| {
        let mut failed = anyhow::anyhow!("no window to open");
        for open in tries {
            match cx.update(open).await {
                Ok(handle) => return Ok(handle),
                Err(err) => failed = err,
            }
        }
        Err(failed)
    })
}
