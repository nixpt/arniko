# ARNIKO-NOONOO-3 — Move arniko's engine from bliss 0.3 to noonoo 0.20 (crates.io)

| Field | Value |
|-------|-------|
| **ID** | ARNIKO-NOONOO-3 |
| **Priority** | P2 |
| **Status** | Backlog (plan only; no code in this PR) |
| **Phase** | Engine migration |
| **Assignee** | — |
| **Dependencies** | ARNIKO-NOONOO-2 (merged: arniko#32, #33); noonoo-side items in §4 |
| **Estimated effort** | L (about 6 phases; two arniko releases) |
| **Sibling** | SURF-NOONOO-PAGES (nixpt/surfer-browser#35) |

Evidence labels: **[V]** verified by reading code, manifests or crates.io on 2026-12-02;
**[A]** assumption or inference, to be checked in the phase named.

## Problem

arniko's `reactive` and `launch` features, and the `gpu` feature through mustang, still run on
the bliss 0.3 engine (stylo, taffy, html5ever, vello fork). noonoo is meant to replace it.
Step 1 of the plan in arniko#32 landed: `arniko-crush`'s `dom.*` caps run on noonoo 0.20.0 from
crates.io (`noonoo-dom`, `-html`, `-query`, `-style`, `-css`, `-caps`; dev: `-layout`, `-paint`,
`-geometry`). No ticket covers the rest of the engine move (steps 2, 4 and the bliss part of 6
of that plan).

## Goal and done-when

**Goal:** arniko's three crates build and run with no `bliss-*`, `arniko-bliss`, `stylo*`
or `taffy` in their dependency graph, and the engine is noonoo from crates.io.

Done when:

- [ ] `cargo tree -p arniko -e normal --all-features` and the same for `exo-bliss-net` (or its
      replacement) and `arniko-crush` show no package named `bliss*`, `arniko-bliss`,
      `bliss-anyrender-vello`, `stylo*` or `taffy`. Checked in CI, not by hand.
- [ ] The reactive tests (`reactive_signals`, `reactive_components`, `dogfood_m4`) and the
      examples build and pass on noonoo.
- [ ] arniko published as one lockstep release of all three crates (`publish.yml` already
      refuses mixed versions [V, ARNIKO-008]).
- [ ] Every dependent in §6 has been moved or told, and `arniko-bliss` / `bliss-*` are no longer
      referenced by an arniko manifest.

## 1. What arniko uses today (verified)

Only three member crates exist [V, `Cargo.toml`]: `arniko`, `exo-bliss-net`, `arniko-crush`.

- `arniko-crush`: **already bliss-free** (arniko with `html` + `components` only, plus noonoo).
- `arniko` features `html`, `components`: **bliss-free**. Bliss is optional and enters only
  through `launch`, `reactive` and (via mustang) `gpu`.
- `crates/arniko/src/css/` (resolver, visitor, metadata; about 1000 lines): no stylo, cssparser
  or selectors dependency in `crates/arniko/Cargo.toml`. It is arniko's own code.
- No source line in arniko imports `accesskit*`, `stylo_taffy`, `bliss_paint`, `bliss_shell`,
  `arboard` or `rfd`. `bliss-shell` is used only through the `bliss::shell` facade
  (`reactive/app.rs`). The workspace `accesskit` dependency is declared and unused.
- The `networking` feature enables `exo-bliss-net`, but no arniko source imports it
  (`grep exo_bliss_net crates/arniko/src` is empty). `config.rs` only has a `networking: bool`.

## 2. Mapping: bliss crate to noonoo replacement

The ten bliss-family packages declared in `[workspace.dependencies]`:

| bliss package (0.3) | noonoo replacement | Status |
|---|---|---|
| `arniko-bliss` (facade: `dom`, `html`, `shell`, `traits`, `launch_static_html`) | `noonoo` facade, plus `noonoo-engine` and `noonoo-winit` | Partial. `launch_static_html` has no equivalent; arniko writes its own small launcher. |
| `bliss-dom` | `noonoo-dom` (tree, checked `Result` mutation) and `noonoo-engine` (style, layout, paint) | Partial. Different API (see §3, §5). |
| `bliss-html` | `noonoo-html` | Equivalent. Parsing is unconditional (no `HtmlProvider` to install). |
| `bliss-net` | `noonoo-net` (`Loader`, `Completions`, file: and data:) | Partial. http(s) is "borrowed, not wired" in noonoo-net's docs [V]. arniko does not use it directly. |
| `bliss-paint` | `noonoo-paint` (command list) | Equivalent in role; different shape. |
| `bliss-shell` | `noonoo-shell` (`Host`, layers) plus `noonoo-winit` (window) | Exists, but `noonoo-winit` is **not on crates.io** (see §4). Clipboard and file dialog: no equivalent. |
| `bliss-traits` | `noonoo-events` (events), `noonoo-net` (net seam), `noonoo-geometry` (viewport) | Partial. `KeyEvent` has `key: String` and modifiers only; no `code`. |
| `bliss-stylo-taffy` | Dissolved: `noonoo-style` to `noonoo-layout` (noonoo `docs/FEATURE-OWNERSHIP.md`) | Equivalent. |
| `bliss-accesskit-xplat` | `noonoo-a11y` (tree) plus `noonoo-accesskit` (bridge) | `noonoo-accesskit` **not on crates.io** (`publish = false`). arniko never wired a11y. |
| `bliss-anyrender-vello` | `noonoo-vello` 0.20.0 (published) plus `noonoo-winit` `FrameHooks` | Partial. See mustang, §4. |

**Headline:** 10 packages. 3 have an equivalent published replacement (`bliss-html`, `bliss-paint`,
`bliss-stylo-taffy`); 5 are partial (`arniko-bliss`, `bliss-dom`, `bliss-net`, `bliss-traits`,
`bliss-anyrender-vello`); 2 map to noonoo crates that are **not on crates.io** (`bliss-shell` to `noonoo-winit`,
`bliss-accesskit-xplat` to `noonoo-accesskit`). No bliss crate is without a noonoo counterpart; the
sub-features with none are in §4 (clipboard, file dialog, http(s) in noonoo-net, `launch_static_html`).

[V] crates.io (2026-12-02): `noonoo`, `-engine`, `-shell`, `-vello`, `-events`, `-net`, `-a11y`,
`-hx`, `-headless`, `-markdown`, `-motion`, `-svg` are at 0.20.0. `noonoo-winit`, `noonoo-accesskit`
and `noonoo-xip` do not exist there. On noonoo `origin/main` the first two have `publish = false`.

## 3. Who uses what inside arniko (counts from `grep`; [V])

| bliss item | Where in arniko | Count | Public API it leaks |
|---|---|---|---|
| `DocumentMutator` (bliss-dom) | 10 files: `reactive/{batch,direct_mut,error_boundary,keyed,reactive_html,reactor,show,view,app}.rs`, `components/toast.rs` | 50 mentions; about 20 distinct methods (`append_children` 16, `create_element` 10, `set_style_property` 6, `remove_and_drop_node` 6, `child_ids` 6, `set_node_text` 4, `set_inner_html` 4, `insert_nodes_before` 4, then single uses) | `View::mount(&self, &mut DocumentMutator, &mut Reactor, usize)`, every `launch_reactive*` setup closure, `ReactiveHtml`, `Show`, `KeyedFor`, `ErrorBoundary`, `batch`, `toast` helpers, `DirectDomMutator` |
| `bliss::dom`, `bliss::html` (`Document`, `DocumentConfig`, `HtmlDocument`, `HtmlProvider`) | `reactive/app.rs` (8 lines), `direct_mut.rs`, `lib.rs` | 14 lines `bliss::` | none (internal to the launcher), except the closure types above |
| `bliss::traits::events` (`BlissKeyEvent`, `DomEvent`, `DomEventData`, `EventPhase`, `EventSink`) | `reactive/sink.rs` | 1 import | `EventRouter::on_keydown(&BlissKeyEvent)`, `on_keydown_node`, `ArnikoEventSink: EventSink` |
| `bliss::shell` (`BlissApplication`, `BlissShellEvent`, `BlissShellProxy`, `WindowConfig`, `create_default_event_loop`) and `winit` | `reactive/app.rs` | 5 `winit` lines, 1 facade import | none directly; `ReactiveApplication` is private |
| `anyrender_vello` (`VelloWindowRenderer`, `VelloScenePainter`) | `reactive/app.rs`, `reactive/mod.rs` | 8 lines incl. examples | **re-exported**: `arniko::reactive::{VelloWindowRenderer, VelloScenePainter}`; `launch_reactive_configured` takes `&mut VelloWindowRenderer` |
| `keyboard_types` | `reactive/mod.rs` | 1 | **re-exported**: `arniko::reactive::keyboard_types` |
| `bliss::launch_static_html` | `lib.rs:172` (`ArnikoApp::launch`, feature `launch`) | 1 | `ArnikoApp::launch()` |
| `bliss_traits::net` (`NetHandler`, `Request`, `NetPolicy`, `NetProvider`, `DefaultNetPolicy`) | `exo-bliss-net/src/{lib,capsule,http,scheme}.rs` | 4 src files, 8 test lines | the whole crate (480 lines) |
| `mustang` (`arniko-mustang` 0.4.0, whose `gpu` feature depends on `bliss-anyrender-vello` 0.3 [V, mustang `origin/main` Cargo.toml]) | `lib.rs` (`pub extern crate mustang; pub use mustang::*`), `css/metadata.rs`, `reactive/{app,batch,direct_mut,mod,reactor}.rs`, examples | 36 lines in 11 files | the whole mustang surface is re-exported from arniko |

Tests: 66 `#[test]` in `crates/arniko/tests` (3 files, all `reactive`-gated) and unit tests in 37
src files. Examples: 12, of which `launch`, `blur_panel`, `advanced`, `phase5_demo`,
`texture_overlay_spike`, `dogfood_m4` need a window or GPU.

## 4. Gaps and what to do about each

Decision key: **BUILD** = noonoo-side follow-up; **KEEP** = keep bliss temporarily; **DROP** = arniko stops offering it.

| Gap | Evidence | Decision |
|---|---|---|
| **Window shell: `noonoo-winit` unpublished.** It is `publish = false` on origin/main; arniko cannot depend on a path or git. It pins `winit =0.31.0-beta.2` and `vello 0.7`/`wgpu 27`, the same as arniko's workspace pins [V]. Its a11y module needs `noonoo-accesskit`, also unpublished. | noonoo manifests | **BUILD (blocker, noonoo-side).** Publish `noonoo-winit` (and `noonoo-accesskit` if the a11y module cannot be feature-gated off). Needs the owner's go; noonoo had a "no publish" policy in `docs/REVIEW-2026-11-07-consumers.md`, since overtaken by the 0.20.0 publish [V]. |
| **Paint / vello.** `noonoo-vello` is published; `bliss-anyrender-vello`'s `SceneOverlay`/`set_scene_effects` is replaced by `FrameHooks::{set_scene_effects, set_overlay_scene, set_overlay_texture}` in `noonoo-winit` (scene-effects hook is `FnMut(&mut vello::Scene, u32, u32)`). arniko's `launch_reactive_configured` hands out `&mut VelloWindowRenderer`; that type disappears. | noonoo-winit `frame.rs` | **BUILD in arniko**: new configure closure type (`FrameHooks`). arniko public break. |
| **mustang couples to the bliss fork.** `arniko-mustang` 0.4.0 `gpu` depends on `bliss-anyrender-vello` so mustang and bliss share one `VelloScenePainter`. A raw-`vello::Scene` entry (`apply_vello_scene_effects`) exists only on a local mustang branch (`altair/vello-scene-entry`), not on origin/main [V]. | mustang repo | **BUILD (mustang-side, own ticket):** publish a mustang release whose `gpu` feature uses plain `vello`/`anyrender`, or a raw-scene entry. Breaking for mustang (0.5). arniko's `gpu` feature cannot leave bliss before this. |
| **Net.** `exo-bliss-net` implements bliss's `NetProvider` for capsule://, data://, file://, http(s)://; arniko never imports it. noonoo-net has the `Loader`/`Completions` seam and file:/data: only; http is not wired [V]. | `exo-bliss-net`, `noonoo-net` | **DECISION (captain, §7).** Recommended: port to a `Loader` implementation (`exo-noonoo-net`, new crate), keep `exo-bliss-net` 0.3.x published but unmaintained, make arniko's `networking` feature point at the new crate. Alternative: DROP (no importer in arniko; only arniko depends on it on crates.io [V]). |
| **Accesskit / a11y.** arniko never wired it (declared, unused). noonoo-winit exposes AT-SPI by default on Linux once published. | arniko source; noonoo `A11Y.md` | **DROP** the unused `accesskit` and `bliss-accesskit-xplat` workspace entries now (zero-risk). a11y becomes a gain after the noonoo-winit publish; no arniko work. |
| **Clipboard and file dialog** (`bliss-shell` features, `arboard`, `rfd`). | none in arniko source [V]; surfer uses them | **DROP from arniko** (not used). If a consumer needs them it is a noonoo-winit follow-up; super-surfer is the one to ask (SURF-NOONOO-PAGES keeps its own frame). |
| **Events.** noonoo bubbles (capture, target, bubble) where bliss called the sink once on the target; arniko's `ArnikoEventSink` matches `current_target` exactly, so on noonoo ancestor handlers would also fire. `KeyEvent` has no `code` and is not `keyboard_types`. | `noonoo-events`; `reactive/sink.rs:117-153` | **BUILD in arniko:** own `KeyEvent` type; decide whether handlers stop propagation. **[A]** whether noonoo needs `code`; ask noonoo owner rather than patch in arniko. |
| **`<input>` editing.** arniko's `on_input` needs an input event with the value. `Event::Input { value }` exists in noonoo-events and the Host has `dispatch_key`; whether the Host edits a text field and emits it for real typing is not verified. | `noonoo-events`; noonoo `SHELL.md` | **[A]** verify in phase 2 (headless typing test). If missing: BUILD noonoo-side. |
| **Node ids.** arniko ids are `usize` slab indices from bliss. `NodeId(u32)` in noonoo-dom has `index()` but no way back. | `noonoo-dom/src/tree/mod.rs` | **BUILD noonoo-side, shared with SURF-NOONOO-PAGES:** `Tree::node_at(index)`. Otherwise an arniko-side map. One decision for both tickets. |
| **Mutation vocabulary.** noonoo-dom mutation is checked (`Result`), has `append_child`, `insert_before`, `remove`, `replace_children`, `set_attribute`, `remove_attribute`, `clone_node`. No `set_inner_html` in noonoo-dom; fragment parse is `noonoo-html`. `set_style_property` exists in `noonoo-style` (used by arniko-crush). | noonoo-dom, arniko-crush | Covered by the seam trait in phase 1. Nothing to build; arniko must decide whether a failed op panics, logs or returns. |
| **Layout reads.** `DirectDomMutator` reads `get_client_bounding_rect` to report dirty regions to mustang. noonoo-layout has `bounding_client_rect(NodeId)`. | `direct_mut.rs:87`; `noonoo-layout` | Equivalent; needs a laid-out `Engine`. |
| **Stylo-only CSS.** arniko's own stylesheets (1119 lines of css in `components/styles`) use `var()` x163, `@keyframes` x5, `animation:` x5, `transition:` x15, `backdrop-filter` x2, `filter:` x4, `box-shadow` x9, `position: fixed` x3, `::before`/`::after` x11, `:hover` x13, `:focus` x8. `box-shadow` is in noonoo-style; no implementation of `@keyframes`, `animation`, `transition`, `backdrop-filter` or `filter` was found in `noonoo-style`/`-css` `src` (`noonoo-motion` is a spring primitive, not CSS animation). `noonoo-engine` already tests an `arniko_styles.css` fixture for generated content and `set_style_property`, and arniko#33's golden proves parse + layout + paint without panic, not visual parity. | grep; noonoo origin/main | **[A]** Whether bliss ran these either is unmeasured. Phase 2 measures with `tools/bliss-diff` and `tools/chromium-diff`. Anything noonoo lacks and bliss had: BUILD noonoo-side. `backdrop-filter`/`filter` stay mustang's job (its "synthetic features") on both engines. |
| **`CustomPaintSource` / texture overlay** (`examples/texture_overlay_spike.rs`). | example only | `FrameHooks::set_overlay_texture` is the counterpart. Port the example in phase 4; DROP if it cannot be ported cheaply. |
| **`ArnikoApp::launch` (`launch_static_html`).** | `lib.rs:172` | BUILD in arniko on `noonoo-winit` (about 30 lines), or DROP (consumers: nexus-gui, exo-bliss-demo, §6). |

## 5. Phases and gates

The seam approach follows SURF-NOONOO-PAGES: both backends side by side behind a feature, then delete bliss.
Heavy builds (wgpu, vello) use the heavy slot; no local `--workspace` builds for crush-ast, and arniko CI is the
gate. `df` before each build; stop at 10 GiB free.

**Phase 0. Noonoo-side prerequisites (tracked in noonoo/mustang, not here).**
Publish `noonoo-winit` (and `noonoo-accesskit`); `Tree::node_at`; confirm `KeyEvent.code` and `<input>` editing answers.
*Gate:* `cargo info noonoo-winit@0.20.x` resolves; a throwaway crate with `noonoo-winit` + `arniko` (no bliss) locks.

**Phase 1. Seam, bliss only.**
Add arniko-owned `DomWrite` (the roughly 20 mutator methods in §3, `usize` ids), `KeyEvent`, and a `Backend`
trait for launch. `View::mount` takes `&mut dyn DomWrite`. Bliss implements them. No behaviour change.
*Gate:* arniko CI as today (fmt, clippy, `check --workspace`, `test --workspace --lib`, platform-gated `check`);
`cargo test -p arniko --features reactive` passes unchanged in assertions; a public-API diff (`api-drift`, from noonoo's
tooling) is attached to the PR and lists every intentional break. Not released.

**Phase 2. Noonoo backend, headless.**
Feature `noonoo` (name TBD): `DomWrite` for `noonoo_dom::Document` (or the `Engine`), events through
`noonoo_events::dispatch`, reactor flush after dispatch. Run the three reactive test files generically over both backends.
*Gate:* the same tests green on both backends; a new bubbling test; a headless typing test for `on_input` (settles the §4
assumption); layout parity for `direct_mut` dirty regions; `tools/bliss-diff` and `tools/chromium-diff` on a gallery page
of every component with `ARNIKO_STYLES`, with the mismatch counts recorded in the PR (noonoo must be no worse than bliss
per component). This is where the CSS-feature gap becomes a measured list.

**Phase 3. Window launch on noonoo.**
`launch_reactive*` on `noonoo_winit::App`/`View` with `Host` layers; `FrameHooks` replaces `VelloWindowRenderer`
configuration; `ArnikoApp::launch` ported.
*Gate:* examples `reactive_counter`, `computed_counter`, `todo_list`, `dogfood_m4`, `launch` compile in CI under the
`noonoo` feature (CI has no GPU); `noonoo-headless` renders `dogfood_m4` to PNG and the PNG is attached for a human
look; one windowed run by a person on a box with a GPU, reported in the PR. Not a CI claim.

**Phase 4. mustang / `gpu` (depends on the mustang ticket, §4).**
Move scene effects onto `FrameHooks::set_scene_effects` and mustang's bliss-free release. Port `blur_panel`, `advanced`,
`phase5_demo`, `texture_overlay_spike`.
*Gate:* `cargo tree -p arniko --features gpu,noonoo` shows no bliss; mustang's own gates; effect examples compile in CI;
one windowed run by a person.

**Phase 5. Net.**
Per captain decision: new `exo-noonoo-net` on `noonoo-net::Loader`, or drop the `networking` feature's dependency.
*Gate:* the existing `scheme_handler_tests` ported to the new crate pass; or the feature is removed and noted.

**Phase 6. Release A (arniko 0.4.0, lockstep), noonoo default.**
`noonoo` is the default engine; `bliss` stays as a deprecated opt-in backend for one release so consumers can move one at
a time (§6). Public API changes of §6 take effect here.
*Gate:* `cargo publish --dry-run` for all three crates in `publish.yml` order; a throwaway consumer for each of
`reactive`, `launch`, `gpu` locks from the registry only.

**Phase 7. Delete bliss (arniko 0.5.0, lockstep).**
Remove the `bliss` backend, `bliss-*` workspace entries, the unused `accesskit`, `stylo` and `taffy` pins; keep the feature
names (`reactive`, `launch`, `gpu`) so consumers do not rename.
*Gate:* the `cargo tree` check in "Done when" is a required CI step.

## 6. Public API and release impact

[V] crates.io: `arniko` 0.3.2, `exo-bliss-net` 0.3.2, `arniko-crush` 0.3.2 (0.3.0 yanked). crates.io's reverse-dependency list for `arniko` has one entry (`arniko-crush`) and for
`exo-bliss-net` one (`arniko`): no outside crate is published against them; the consumers below are in-workspace repos.

**Breaking in `arniko`** (so a minor bump on 0.x: **0.4.0**, then **0.5.0** when bliss goes):

- `View::mount` and every `launch_reactive*` setup closure: `&mut DocumentMutator` becomes arniko's `DomWrite`.
- `launch_reactive_configured` / `_scheduled`: the renderer closure no longer receives `&mut VelloWindowRenderer`.
- `EventRouter::on_keydown*`: `&BlissKeyEvent` becomes arniko's `KeyEvent`.
- Removed re-exports: `reactive::{VelloWindowRenderer, VelloScenePainter, keyboard_types}`.
- `pub use mustang::*` follows the mustang major (0.5).
- Not breaking: `html`, `components`, `ARNIKO_STYLES`, `ThemeMode`/`ThemeManager`, `escape_html`, and `arniko-crush`'s `arniko.*` and `dom.*` caps.

`arniko-crush` has no API change but must be re-released with the others (lockstep). A caret requirement `^0.3` does
**not** pick up 0.4, so no consumer breaks silently; consumers that stay on 0.3.x stay on bliss. A 0.3 maintenance branch is
needed while any consumer remains there. **[A]** how long; ask the consumers' owners.

Dependents found by grepping `Cargo.toml` under `/workspace/projects` (excluding worktree copies and archives):

| Dependent | How it uses arniko | Effect |
|---|---|---|
| `surfer-browser` (`super-surfer`, `surfer`, `surfer-core`) | `arniko = "0.3"`, features `gpu, html, components`; also its own direct `arniko-bliss`/`bliss-*` deps | `arniko` 0.3.2 in its lock depends only on `arniko-mustang`; `arniko-mustang` pulls `bliss-anyrender-vello`; `arniko-bliss` comes from surfer's own manifest [V, `Cargo.lock`]. Uses `ARNIKO_STYLES`, `ThemeManager`, mustang types. Unaffected by `reactive` changes; affected by the mustang step. |
| `crush-ast/crates/crush-gui` | `arniko =0.3.1` (`reactive`, `components`) plus direct `arniko-bliss` 0.3.1 | Uses `launch_reactive` x3, `EventRouter` x7, `BlissKeyEvent` x3, `DocumentMutator` x1. Needs a code change at 0.4. Pinned exactly. Crush lane. |
| `crush-workspace/khukuri/crates/khukuri-desktop` | path dep, `launch`, `reactive` | Heaviest user: `DocumentMutator` x16, `EventRouter` x8, `ReactiveHtml`, `Signal`, `launch_reactive` x2. Code change at 0.4. |
| `games-workspace/nexus/crates/nexus-gui` | path dep `launch`, direct `arniko-bliss` | `launch_static_html` x1. Small. |
| `nakshatra/tools/exo-bliss-demo` | path dep `launch` | `.launch()` x1. Small. |
| `cece-workspace/cece-code` | path dep `gpu`, direct `arniko-bliss` (`net`) | `VelloWindowRenderer` x5. Code change at 0.4 (renderer hook). |
| `bro-desktop` | path dep, `html` + `components` only | **Unaffected**: no bliss in its graph; it is already on noonoo-engine/-shell/-winit. It is the reference wiring [V]. |
| `bro-cli` copies under `cece-workspace` (`bro-cli-*`) | `arniko = "0.3"`, `reactive`, in manifests that look like old worktree copies | **[A]** stale copies; `bro-cli` main has no arniko dependency [V, grep]. Confirm with bigbro. |
| `exo-workspace/exosphere`, `exosphere-apps` | path deps to `platform/sdk/arniko` (an in-tree copy) and a vendored bliss | Out of scope here (noonoo `CONSUMERS.md` §4); they have their own tickets. |

Plan step 3 of arniko#32 (point the arniko-only apps at the new arniko) maps to these rows; each needs its own small ticket
in its repo's lane. Several are path deps to `/workspace/projects/arniko/...` that no longer exist (ARNIKO-006); they also
need to move to registry versions first.

## 7. Order with SURF-NOONOO-PAGES

[V] by lockfile and manifests; the plan in `docs/SURF-NOONOO-PAGES.md` was read as written.

- The two tickets are **independent until the end**. surfer's `reactive`/`launch` use of arniko is nil; its bliss graph
  mostly comes from its own `arniko-bliss` dependency. SURF phases 1-5 and the bliss deletion in surfer's own manifest
  (its phase 6) do **not** wait for arniko phases 1-3.
- The one shared edge is **mustang**. As long as `arniko` (`gpu`) pulls `arniko-mustang` 0.4.0, `bliss-anyrender-vello` stays in
  super-surfer's tree. So "no bliss in surfer's tree" needs this ticket's phase 4 (the mustang release), not the whole of it.
  Recommendation: start the mustang ticket now and treat it as the shared first step for both.
- Also shared: `Tree::node_at` in noonoo-dom (one decision for both), and the `noonoo-winit` publish if super-surfer ever
  consumes it from the registry (it currently takes it by path [V, `Cargo.toml` `noonoo-frame` feature]).
- Because super-surfer takes `arniko` with `gpu`, it will be asked to bump to arniko 0.4/0.5 only for the mustang change.

## 8. Risks

1. **`noonoo-winit` publish is on the critical path** and is not ours (noonoo owner). Without it phases 3-4 cannot be released.
2. **Visual regressions in CSS that arniko relies on** (`@keyframes`, transitions, `backdrop-filter`, `filter`): noonoo-style
   has none that was found; baseline on bliss is unmeasured. Spinner, skeleton and splash components animate via CSS. Measured in phase 2.
3. **Public API break across at least six consumers**, two of them pinned (`=0.3.1`), and path deps that are already stale.
4. **Event semantics change** (bubbling): handlers on an ancestor now fire; a click handler on both a button and its card
   would run twice. Needs an explicit stop rule.
5. **Two releases** and a 0.3 maintenance window; the lockstep rule forces `arniko-crush` and the net crate along each time.
6. **Heavy builds** (wgpu, vello) on a box that sits near its disk limit; CI is the gate, and no local crush builds.
7. **Hidden bliss in `gpu`:** a consumer on `gpu` stays on bliss until mustang moves, even after arniko's own code is clean.
8. **Windowed behaviour is not CI-testable** (no GPU in CI); phases 3-4 gates need a person on a GPU box.
9. **winit pin** `=0.31.0-beta.2` is shared by arniko, noonoo-winit and bro-desktop today; a bump must be coordinated or the
   graph gets two winit versions.

## 9. Captain decisions needed

1. **Go** on this plan and its two-release shape (0.4.0 both engines, 0.5.0 bliss deleted).
2. **Publish `noonoo-winit`** (and `noonoo-accesskit`, or gate the a11y module) to crates.io: yes or no, and who.
3. **`Tree::node_at` in noonoo-dom**: one go for this ticket and SURF-NOONOO-PAGES.
4. **mustang**: authorize a breaking mustang release (0.5) with a bliss-free `gpu` feature, as the shared first step for both
   tickets.
5. **`exo-bliss-net`**: port to noonoo-net (`exo-noonoo-net`), or drop the `networking` dependency. Recommended: port.
6. **Owner for each consumer migration** (crush-gui, khukuri-desktop, nexus-gui, exo-bliss-demo, cece-code) and how long a 0.3
   maintenance branch is kept.
7. **Drop** `ArnikoApp::launch` and the texture-overlay example if porting them is not worth it.

## Not verified

- No build or `cargo tree` was run for this plan (a lockfile read and manifest reads only).
- Whether `noonoo-winit` builds against crates.io-only noonoo crates (it is path-wired in noonoo's tree).
- noonoo's real `<input>` editing, `KeyEvent.code`, and CSS animation/transition support (absent in `src` by grep).
- bliss's own runtime support for the same CSS features.
- Which `cece-workspace/bro-cli-*` directories are live.
