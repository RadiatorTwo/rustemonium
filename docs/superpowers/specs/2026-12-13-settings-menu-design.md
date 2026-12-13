# The port's settings menu (F10) — short design

**Intent.** Start the modernisation with the port's own settings menu (recomp_kit GUIDE 8f):
an overlay over the game on F10, saved in the registry, also shown as tabs in the launcher.
Resolution, widescreen and other settings become rows of this menu later.

**Goals.** A "Display" page with the kit's ready rows: `fullscreen`, `window_size`,
`anti_aliasing`, `textures`, `frame_rate_display`. `vsync` and `max_fps` only if the game's
logic takes its time step from the clock (GUIDE 8b), then with `frame_limit::pace` at the swap.

**Non-goals.** Widescreen (GUIDE 8c), gamepad page, launcher look: later steps.

**Constraints.** No environment variables. Settings only through the menu (registry).

**Approaches.**
- Kit menu via `Game::options` (chosen): everything exists, only the pages are missing.
- Own menu or game-side hook into the game's Windows menu bar: more work, not the kit's way,
  not in the launcher.

**Facts.** Glide already renders at the window's render size (`display::render_size`), so
`window_size` gives high resolution. F10 is taken by the kit; the game does not see it.

**Done when.** F10 opens and closes the menu in the main menu and in a level (screenshot);
changing the window size gives a sharp picture; the launcher shows the page; the game clock
does not jump after the menu; PLAN.md updated.

**Left to the builder.** How to tell the game's timing (fixed per frame or clock-based).
