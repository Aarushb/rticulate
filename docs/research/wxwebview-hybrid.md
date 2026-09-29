# Feasibility: hybrid "native wx shell + wxWebView results pane" for stataccess

Research date: 2026-09-29. Scope: wxDragon (github.com/AllenDang/wxDragon, v0.9.22, statically bundles wxWidgets 3.3.3), wxWebView on Windows (Edge/WebView2 backend), and the Paperback app (github.com/trypsynth/paperback) as the shipped-proof case. All GitHub claims below were read directly from repository source at those paths; the wxWidgets and Microsoft claims come from the 3.3.1 docs, the wxWidgets master source, and learn.microsoft.com pages current as of September 2026.

---

## 1. Executive summary

**Verdict: implementable as-is, with one mandatory guard and two design accommodations. No wxDragon binding work (no PRs) is required for the core loop.**

- wxDragon's `webview` feature exposes essentially the full wxWebView surface needed by a results pane: HTML loading (`set_page`, `load_url`), Rust-to-page scripting (`run_script`), page-to-Rust messaging (`add_script_message_handler` + `on_script_message_received`), custom-scheme resource serving (`register_handler`), navigation vetoing (`on_navigating`), print, zoom, history, busy state, and an explicit backend availability check. Every capability on the project's wish list is bound.
- The Edge (WebView2/Chromium) backend in wx 3.3.x is the backend to target and is no longer labelled experimental; wx 3.3.0's changelog shows it received a large stabilization pass (queued events, browser accelerator key control, dev tools, proxy, browsing-data clearing), and 3.3.3 (July 2026) added print settings, `PrintToPDF` and GPU-disable switches.
- Paperback verifiably ships this exact pattern in production on wxDragon's webview feature: HTML content into a `WebView` via `set_page` and `file://` temp-file URLs, Escape/interaction back via `window.wx.postMessage` and `on_script_message_received`, external-link interception via `on_navigating` + veto. Its primary reading surface stays a native text control; the web view is the rich-content surface. That is precisely the "native shell + web results pane" split stataccess wants.
- The mandatory guard: wx's default Windows backend silently falls back to IE (Trident) when WebView2 is unavailable (verified in `src/common/webview.cpp`, `FindFactory`). The IE backend emulates IE7, is unsupported by Microsoft, and is unusable for an accessible results pane. The app must call `WebView::is_backend_available(WebViewBackend::Edge)` at startup and fall back to a native rendering path (or refuse) if it fails.
- The two accommodations: (a) while the web pane holds focus, WebView2 consumes wxWidgets accelerators (open wx issue #24786), so global shortcuts must be handled with wxDragon's `on_char_hook` or a focus-aware strategy; (b) huge documents freeze the web engine, so result content must be bounded/incremental (Paperback learned this the hard way and caps web-view content at a window slice).

---

## 2. wxDragon binding coverage (verified from source)

Feature flag: **`webview`** (`rust/wxdragon/Cargo.toml`: `webview = ["wxdragon-sys/webview"]`). Paperback ships with exactly this feature enabled (`crates/paperback/Cargo.toml`: `wxdragon = { version = "0.9.22", default-features = false, features = ["webview"] }`). wxDragon's build downloads wxWidgets 3.3.3 and enables `wxUSE_WEBVIEW_EDGE` on Windows / `wxUSE_WEBVIEW_WEBKIT` on macOS/Linux (`rust/wxdragon-sys/build.rs`, lines 1-2 and 326-334).

Primary source files:
- Safe API: `rust/wxdragon/src/widgets/webview.rs` (~1,278 lines)
- C shim header: `rust/wxdragon-sys/cpp/include/widgets/wxd_webview.h`
- C shim impl: `rust/wxdragon-sys/cpp/src/webview.cpp`
- Events: `rust/wxdragon/src/event/webview_events.rs`
- Example: `examples/rust/webview_test/src/main.rs`

| Capability needed by stataccess | Bound in wxDragon? | API (safe Rust) | Notes |
|---|---|---|---|
| Create with backend selection | Yes | `WebView::builder(parent).with_backend(WebViewBackend::Edge).build()` | `WebViewBackend::{Default, IE, Edge, WebKit}`; panics if creation returns null |
| Backend availability check | Yes | `WebView::is_backend_available(WebViewBackend::Edge)` (static) | Delegates to `wxWebView::IsBackendAvailable` |
| Load HTML string | Yes | `set_page(html, base_url)` | wx `SetPage` |
| Load URL (incl. `file://`, custom scheme) | Yes | `load_url(url)` | |
| Rust -> page scripting | Yes | `run_script(js) -> Option<String>` | Synchronous form only; see section 5 |
| Page -> Rust messaging | Yes | `add_script_message_handler("wx")` + `on_script_message_received`; payload via `event.get_string()` | Verified working in Paperback's `web_view.rs` (`window.wx.postMessage(...)`) |
| Navigation interception / veto | Yes | `on_navigating` (+ `event.event.event.veto()`) | Paperback uses this to divert external links to the default browser |
| Custom scheme / virtual resources | Yes | `register_handler(scheme, closure) -> Option<WebViewHandlerResponse>` | Added in wxDragon #152; C++ bridges a Rust closure into `wxWebViewHandler::GetFile`; documented as fully supported on the Edge backend, ineffective on macOS because handlers must be registered before native control creation (doc comment on `register_handler`) |
| User script injection | Yes | `add_user_script(js, AtDocumentStart/End)`, `remove_all_user_scripts` | |
| Events | Yes | `on_loaded`, `on_navigating`, `on_navigated`, `on_error`, `on_new_window`, `on_new_window_features`, `on_title_changed`, `on_fullscreen_changed`, `on_script_message_received`, `on_script_result`, `on_window_close_requested`, `on_browsing_data_cleared`, `on_created` (`event/webview_events.rs`) | New-window handling present |
| Print | Yes | `print()` | wx 3.3.3 added print settings + `PrintToPDF` upstream; not yet bound in wxDragon |
| Zoom | Yes | `set_zoom`, `set_zoom_type`, `get/set_zoom_factor` | C++ layer disables zoom calls on IE to avoid asserts |
| History | Yes | `go_back/go_forward/can_go_*/clear_history/enable_history` | |
| Busy state | Yes | `is_busy()` | |
| Page text/source readback | Yes | `get_page_text`, `get_page_source`, `get_current_url`, `get_current_title` | |
| Selection/clipboard | Yes | `select_all`, `get_selected_text`, `copy`, etc. | |
| Dev tools | Yes | `enable_access_to_dev_tools`, `show_dev_tools` | Debug aid |
| Browser accelerator keys | Yes | `enable_browser_accelerator_keys(bool)` | wx `AreBrowserAcceleratorKeysEnabled`; disables WebView2's own browser shortcuts (Ctrl+F, Ctrl+P, F3, Ctrl+- ...) while keeping text-editing keys |
| Native backend pointer escape hatch | Yes | `get_native_backend() -> *mut c_void`, `get_backend() -> String` | Returns `ICoreWebView2*` on Edge; usable with the `windows` crate for anything unbound |
| Find in page | Yes | `find(text, flags)` | |
| User agent / proxy | Yes | `set_user_agent`, `set_proxy` | |
| Async `RunScriptAsync` + `ScriptResult` event | Partial | Event type bound; no `run_script_async` method in the safe API | Not needed if sync `run_script` is used off-callback; could be added if ever required |
| `EnablePersistentStorage`, `GetNativeConfiguration`, `ClearBrowsingData` | No | `WebViewBrowsingDataTypes` enum exists but no method/C export | Not required for a local results pane |

Conclusion: **no PRs to wxDragon are needed** for the planned output pane. The one real gap (async script execution) has an event type bound and a raw-pointer escape hatch.

---

## 3. wxWebView on Windows in wx 3.3.x: Edge/WebView2 backend status

Sources: [wxWebView class docs 3.3.1](https://docs.wxwidgets.org/3.3.1/classwx_web_view.html), [wxWidgets changes.txt 3.3.0-3.3.3](https://github.com/wxWidgets/wxWidgets/blob/master/docs/changes.txt), wxWidgets source.

**Status.** No backend is labelled "experimental" in the 3.3.1 docs, and the 3.3.x changelog shows the Edge backend being actively hardened: 3.3.0 queued Edge webview events (#22744/#19075, ending synchronous re-entrancy problems), added `EnableBrowserAcceleratorKeys`, `EnablePersistentStorage`, `ShowDevTools`, `SetProxy`, browsing-data clearing, and a new Chromium CEF backend; 3.3.3 added print settings, `PrintToPDF()`, and `wxWebViewConfiguration::DisableGPUAcceleration()`. A large application (Paperback) ships on it today. Treat it as production-grade but still under active development (bug tracker active, see risks).

**Backend choice on Windows.** Verified in `src/common/webview.cpp` (`FindFactory`): with the default (empty) backend on MSW, wx returns the Edge factory **if** `IsAvailable()`, otherwise it returns the **IE factory**. The IE backend uses the MS WebBrowser control, "emulates Internet Explorer 7 by default", and the docs themselves say IE is unsupported by Microsoft and modern content should use the Edge backend. For a screen-reader-first statistical app the IE backend must be treated as unusable (IE-era MSAA/IA2 exposure, no modern HTML/CSS/ARIA). **Consequence: always request `WebViewBackend::Edge` explicitly and check `is_backend_available(Edge)` first; never accept the silent default fallback.** wxDragon's own example (`webview_test/src/main.rs`) demonstrates exactly this guard.

**Build-time requirements.** The Edge backend requires the WebView2 SDK at build time (docs: NuGet package "1.0.864.35 or newer" extracted to `3rdparty/webview2`) plus `WebView2Loader` (DLL shipped with the app, or statically linked with VS2019+ via `wxUSE_WEBVIEW_EDGE_STATIC`). wxDragon automates this: its CMake/build.rs downloads the WebView2 SDK NuGet package during configuration (build.rs lines 236-244, 635-640) and links it per-architecture; ARM64 Windows linking was fixed in wxDragon #140/#141. Net: **nothing manual for the app developer; `features = ["webview"]` just works on MSVC** (this is how Paperback builds).

**Runtime model.** At first use, WebView2 spins up a `msedgewebview2.exe` process tree (browser + GPU + renderer processes, the standard Chromium multiprocess model). Creation is asynchronous under the wx API: wx explicitly handles "focus arrived before WebView2 finished initializing" (see section 4), which confirms init is deferred. Initialization latency on first creation is typically a fraction of a second to a second on cold start (estimate; no primary source; plan a `wxEVT_WEBVIEW_CREATED`-gated first render - wxDragon binds `on_created`). Subsequent `set_page` loads are faster than first init. Exact numbers should be measured in a spike; treat the first-load figure as unverified.

**Known wx-level bugs / open issues (from the wxWidgets tracker):**
- #24786 (open): "Focused wxWebViewEdge consumes wxWidgets accelerators" - menu accelerators (Alt+F, Ctrl+S, F1) do not fire while the webview has focus. Highest-impact keyboard issue for this project; see section 4.
- #14772 (open): "WebView.New keyboard events/accelerators eaten" (older, same family).
- #19209 (closed): WebView2 fuzzy rendering on 4K at >100% scaling - fixed, but a reminder that DPI handling has had issues.
- #26156 (closed): focus-before-init fix - fixed in the code now shipping.
- Note: the 3.3.1 class docs still say the Edge backend "does not support custom schemes", but the shipped source (`src/msw/webview_edge.cpp`, `wxWebViewEdge::RegisterHandler` at line 1976, `OnWebResourceRequested` at 877, `AddWebResourceRequestedFilter` at 1113) implements scheme handlers via `WebResourceRequested`; the doc line is stale. wxDragon's `register_handler` doc comment states full support on Edge and Paperback's changelog shows relative-resource links working in its web view.

**The IE backend (for completeness):** still compiled in by default (`wxUSE_WEBVIEW_IE`), emulates IE7, no modern JS/CSS/ARIA, and zoom APIs are no-ops (wxDragon's C++ layer disables them to avoid asserts). It exists only as a compatibility fallback and must be excluded by the explicit-Edge guard above.

---

## 4. The Paperback pattern (verified evidence from a shipped wxDragon + wxWebView app)

Paperback (github.com/trypsynth/paperback) is an accessible cross-platform ebook/document reader in Rust on wxDragon, with `webview` as its only non-default wxDragon feature. What its source verifiably does:

**a) The primary reading surface is native; the web view is the rich-content surface.** The main window renders the document into a native wxTextCtrl (with RTF streaming into the Windows RichEdit control for bold/italic/underline: `crates/paperback/src/ui/text_render.rs`). The web view is an opt-in view of the same document (Tools > "Open in Web View", `Ctrl+Shift+V`) and a container for HTML content in dialogs. This is the same division stataccess plans: native shell (menus, dialogs, grid, editor) + web pane for rich results.

**b) Content delivery: temp files + `file://` URLs, plus `set_page` for inline HTML.**
- For EPUB, it extracts the current section *and all its relative resources* to a per-document temp dir, injects a reading-position anchor into the section file, and loads `file:///<path>#<fragment>` (`crates/paperback-core/src/session/export.rs`, `webview_target_path`, line 58; `crates/paperback/src/ui/main_window/menu_tools.rs`, lines 211-235 build the `file:///` URL). Relative links/stylesheets/images then just work - their changelog records fixing "Links in the WebView now take you to the section they point at, rather than failing with File not found".
- For formats with no markup, it renders the document to HTML and writes it to a temp `document.html`, again loaded by path (export.rs lines 102-116).
- The reusable dialog (`crates/paperback/src/ui/dialogs/web_view.rs`) accepts either a URL or an HTML string; strings go through `set_page(&full_html, "")` wrapped in a minimal `<html><head><title>` scaffold.

**c) Interaction back to native: script message handler + navigating veto.** The dialog calls `web_view.add_script_message_handler("wx")`; page JS calls `window.wx.postMessage('close_dialog')`; the Rust side handles it in `on_script_message_received` by comparing `event.get_string()` and calling `dialog.end_modal(...)` (web_view.rs). Escape is wired by injecting a `keydown` listener with `run_script` after each `on_loaded`, with an idempotence guard (`window.__paperbackEscapeHooked`). External links are intercepted in `on_navigating`, compared with `is_external_url`, launched in the default browser, and vetoed (`event.event.event.veto()`), so the embedded pane never becomes a browser.

**d) Content size is bounded.** `MAX_WEBVIEW_DISPLAY_LEN = WINDOW_DISPLAY_LEN` (500,000 display units) with an explanatory comment in export.rs (lines 32-36): "a book of tens of millions of characters locks the machine up while the engine works through all of it". Their changelog: "The web view no longer loads the whole of a huge book at once." For stataccess: **cap any single HTML results document; prefer incremental DOM updates via `run_script` over ever re-`set_page`-ing a giant document.**

**e) Focus division.** The web view sits in a dialog sizer with a native Close button below it; Escape (in-page) and the button both close. The reader's own key handling lives in the native layer; the web layer deliberately handles only in-page navigation and Escape. Their fix "Closing the Web View with Escape no longer throws up a debug alert" shows the seam needed care (double-close guarding, now in web_view.rs via an `Rc<Cell<bool>>`).

**f) The "live region" layer is native, not web.** Paperback depends on the `live-region` crate (0.3.2, same author), whose README states: Windows = native UI Automation notification events with priority mapping; macOS = native accessibility announcements; Linux = native ATK notification/announcement signals. So status announcements ("Document reloaded", etc.) are raised through the OS accessibility APIs from the app process, entirely separate from the web content's own accessibility tree. This is the division stataccess should copy: **web pane content exposes its own semantics via the engine's UIA tree; transient status/speech goes through native UIA notifications**, avoiding any dependence on web-engine live-region timing (their changelog even records fixing an announcement that cut speech off mid-sentence by waiting for the synthesizer).

**g) What Paperback does not do** (relevant to expectations): it does not use `register_handler` (custom schemes) - it chose temp files + `file://`; it has no visible `is_backend_available` guard in the code found (code search returned nothing for it), meaning a machine without WebView2 would silently get the IE backend or a failed creation. **Do not copy that omission.**

---

## 5. Focus and keyboard integration mechanics

**Into the web pane.** wx handles the HWND boundary itself: `wxWebViewEdge` binds `wxEVT_SET_FOCUS` and, in its handler, calls `ICoreWebView2Controller::MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC)` (`src/msw/webview_edge.cpp`, lines 1240-1243). The source comment (lines 958-964) states this exists to move focus into web content after deferred initialization "to help screen readers, since they use the focus" - i.e. `webview.set_focus()` from the native side reliably lands the OS focus inside the web document. Focus-out before init is also handled (issue #26156, fixed).

**Screen reader mechanics at the boundary** (technical note; the sibling report covers the SR experience): when OS focus enters the WebView2 child HWNDs, the screen reader sends `WM_GETOBJECT`; Chromium (via the WebView2 runtime) responds through `UiaReturnRawElementProvider` and exposes the page's full UIA tree (headings, tables with row/column headers, landmarks, live regions). NVDA sees a Chromium document and switches to browse mode; JAWS likewise uses virtual cursor/UIA. The host app (wx) needs to do nothing extra for this - it is the web engine's job - but the wx window itself must not interpose an inaccessible wrapper (wx `wxWebViewEdge` is a plain `wxControl` hosting the WebView2 controller's HWND; no such interposition was found).

**Out of the web pane (the real gap).** WebView2 owns Tab inside the document; there is no automatic "tab out to the next native control" at either end of the page. Additionally, while the webview holds focus, wxWidgets menu/tool accelerators are consumed by WebView2 and do not fire (open issue #24786; family: #14772). Consequences and mitigations for stataccess:
- Design the results pane as a single tab stop entered deliberately (e.g., F6-style pane cycling implemented natively), not as one stage of the natural tab ring.
- Handle the app's global shortcuts via `wxEVT_CHAR_HOOK` - wxDragon added `on_char_hook` for exactly this ("keys a focused control would otherwise swallow", wxDragon #222/#185) - or via a menu-bar accelerator strategy validated in the spike. (Whether CHAR_HOOK sees keys typed into the WebView2 child HWND is threading-dependent on Windows message hooks; verify in the spike. Marked uncertain.)
- Consider `enable_browser_accelerator_keys(false)` to stop WebView2's own browser shortcuts (Ctrl+F, Ctrl+P, F3, Ctrl+Plus/Minus...) from shadowing app commands (wxDragon binds this; the Microsoft shortcut tables in [browser-features docs](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/browser-features) list exactly which keys are affected; F1 and Ctrl+S are already off by default).
- The deep fix (hooking `ICoreWebView2Controller::add_AcceleratorKeyPressed`) is not bound by wxDragon, but `get_native_backend()` returns the `ICoreWebView2*`, and the wx PR discussion (#24786) sketches the approach if it is ever needed. Not required for v1 if the char-hook mitigation works.

---

## 6. The state bridge (patterns and latency)

Verified building blocks: `set_page`, `load_url`, `run_script` (sync), `add_script_message_handler` + `on_script_message_received`, `register_handler` (custom scheme), user scripts, `file://` URLs, and `get_page_source/text` readback.

**Pushing results Rust -> pane.** Options, in the order this research supports:
1. **Render once, mutate after (recommended).** `set_page()` a bounded shell document (CSS/JS inline, or served via `register_handler` so it is not re-sent per update); then push each new result block as serialized JSON through `run_script("window.appendResult(<json>)")`. This is the natural fit for an output pane that grows result-by-result, keeps the engine from re-laying-out a huge document, and matches Paperback's lesson about bounded content. Sync `run_script` is an internal async `ExecuteScript` plus a wait (verified in `src/common/webview.cpp` and `webview_edge.cpp` line 1868); per-call cost is an in-process IPC round trip to the renderer - typically low single-digit milliseconds (estimate, not measured here). Caveat: on Edge, `RunScript` refuses to run *inside* a webview event callback (`wxCHECK_MSG(!m_impl->m_inEventCallback, ...)` at `webview_edge.cpp` line 1870); wx 3.3 queues Edge events, so handlers run from the event loop and Paperback's `run_script` inside `on_loaded` works in production - but keep calls off the callback stack (defer with an idle/CallAfter if in doubt).
2. **Temp files + `file://` (Paperback's path).** Best when results reference external resources (plot PNGs) with relative URLs; heavier (disk I/O, path management, cleanup).
3. **Custom scheme via `register_handler` (e.g. `res://results.css`, `img://plot1.png`).** Verified implemented on Edge via `WebResourceRequested`; cleanest for assets streamed from memory (e.g., plot bytes straight from the stats engine); mind the macOS ordering limitation (must register before build).
4. **data: URLs / base64-in-CSS**: workable for small images, discouraged for anything large.

**Pulling interactions pane -> Rust.** `add_script_message_handler("name")` gives the page `window.name.postMessage(str)`; messages arrive as `on_script_message_received` with `event.get_string()`. Paperback proves the loop end-to-end (Escape-to-close). For richer payloads, JSON-stringify into the message. Latency is one event-loop hop (sub-millisecond to a few ms; estimate). Alternative legacy channel (navigating to fake URLs and parsing in `on_navigating`) is strictly worse; do not use.

**Receiving results state back (if ever needed)**: `run_script("collectState()")` returns a string (bounded by a 4 KB initial buffer with retry in wxDragon); `get_page_text`/`get_page_source` also exist.

---

## 7. Weight and robustness

**WebView2 runtime on end-user machines** ([Microsoft distribution docs](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution)):
- Evergreen runtime ships as part of Windows 11; "the vast majority of Windows 10 devices have the WebView2 Runtime installed already" (delivered via Windows Update/managed channels since 2021-2022). A small number of Win10 devices - including likely candidates such as offline/LTSC-style enterprise images - lack it.
- Detection: `WebView::is_backend_available(WebViewBackend::Edge)` (wraps loader load + runtime check) - already bound. Microsoft's own recommendation is to detect and then either run the small (~2 MB) bootstrapper or the offline standalone installer, or ship the Fixed Version runtime (+250 MB, not recommended for this app).
- Production apps may not use the Edge browser as the backing platform; the runtime is required.
- **Fallback story for stataccess:** if Edge is unavailable, do not accept the IE fallback. Options: (a) render results natively (a simplified wx list/text renderer of the same results JSON - the data model already exists), or (b) prompt-and-install the bootstrapper at first run, with (a) as the offline answer. Building the native fallback renderer is the price of the hybrid; it is also a useful print/export path. (Design decision for the owner; the data-model cost is modest since the HTML pane consumes the same serialized results.)

**Memory/disk overhead.** One WebView2 instance spawns the Chromium process tree (`msedgewebview2.exe`: browser, GPU, renderer, network service). For a simple static document this is typically on the order of 100-200 MB across processes (rough community experience; **not verified here - measure in the spike**). Microsoft notes Evergreen runtime binaries are hard-linked with Edge when versions match, saving disk and some memory. Compared with an all-native wx app this is the single largest cost of the hybrid; it is the same cost every Electron/WebView2-based product pays, incurred once per process since the runtime is shared.

**Updater interaction.** The evergreen runtime updates itself; a running app keeps the loaded version until restart (Microsoft recommends handling `NewBrowserVersionAvailable` for restart hints - not applicable to short sessions; relevant to a long-running stats session only in that rendering should not depend on runtime version specifics).

**Build robustness.** wxDragon's webview feature adds the WebView2 SDK download to the build (network dependency at build time, with `CMAKE_TLS_VERIFY` disabled automatically for that download - a supply-chain smell the owner may want to pin/audit); linking per-architecture including ARM64 is handled (#140/#141). On Linux the feature needs `libwebkit2gtk-4.1-dev` present (wxDragon issue #147).

---

## 8. Risks, ranked

1. **Silent IE fallback / missing WebView2 runtime** (likelihood: low on consumer Win10/11, material on LTSC/offline installs; impact: fatal for accessibility). Mitigation: explicit `is_backend_available(Edge)` check at startup + native fallback renderer or guided runtime install. This is the one non-negotiable guard.
2. **Accelerators eaten while the pane is focused** (wx #24786, open; likelihood: certain without mitigation; impact: breaks keyboard-driven workflows - serious for this audience). Mitigation: `on_char_hook` global shortcut handling and/or pane-cycling design; verify in the spike; deep fix available via native backend pointer if ever required.
3. **Engine lock-up on oversized documents** (Paperback's documented production incident). Mitigation: bounded `set_page` shell + incremental `run_script` appends; never `set_page` an unbounded results document.
4. **Tab-out of the web pane is not automatic**; keyboard traversal design must treat the pane as a single stop with explicit enter/exit commands. Mitigation: interaction design + char-hook shortcuts.
5. **First-pane initialization latency and async creation** (creation is deferred; focus-before-init and wxEVT_WEBVIEW_CREATED exist to manage it). Mitigation: create the pane at startup off the critical path or gate first render on `on_created`. Magnitude unverified - measure.
6. **Backend churn** (active upstream development, e.g. queued events changed re-entrancy semantics in 3.3.0). Mitigation: pin the wxDragon version; Paperback's practice of riding the current release shows it is manageable.
7. **Cross-platform divergence**: custom scheme handlers are order-sensitive/ineffective on macOS in wxDragon today; Linux needs WebKitGTK dev packages at build time. Windows-first plans are unaffected; note for later ports.
8. **Supply-chain/build hygiene**: automatic WebView2 NuGet download with TLS verification disabled inside wxDragon's build script. Mitigation: pin/audit; it happens at build time on the developer machine, not at user install time.

## 9. Cross-platform notes (secondary)

- **macOS**: WKWebView backend, mature; wxDragon enables `wxUSE_WEBVIEW_WEBKIT`. Web content a11y is the platform web engine's job (Chromium->UIA on Windows, WKWebKit->AX on macOS, WebKitGTK->ATK/AT-SPI on Linux). Custom scheme handlers must be registered before widget creation on macOS (wxDragon doc comment) - ineffective if called after `build()` today.
- **Linux**: WebKit2GTK backend ("all features supported except clearing/enabling history" per 3.3.1 docs); requires `libwebkit2gtk-4.1-dev` at build (wxDragon #147). GPU quirks exist upstream (hence 3.3.3's `DisableGPUAcceleration`). Relevant only if/when stataccess ports; a sibling report owns the SR experience there.

## 10. Alternative within the same pattern: pre-rendered accessible SVG plots

Feasibility note only. The Godfrey-lineage approach (DIAGcess-style augmented SVG; see A.J. Godfrey's public artifacts, e.g. [BrailleR](https://github.com/ajrgodfrey/BrailleR) and [InteractiveDiagrams](https://github.com/ajrgodfrey/InteractiveDiagrams), "Interactive SVG diagrams created in R for exploration by print disabled people") embeds the visual plot plus a machine-readable description layer in one SVG/HTML artifact, which a screen reader user explores with explicit keystrokes. Delivered to the same wxWebView pane, this composes cleanly: plots become result blocks like tables (an `<img>` with a long description, or an inline augmented SVG with its exploration script), the pane needs no new bindings, and the same custom-scheme or data channel serves the SVG bytes. The web engine's rendering is required (native wx cannot render SVG), which the hybrid provides; the description/exploration semantics are authored at plot-generation time by the stats engine, not by wx. No wxDragon work needed. A native fallback renderer would degrade plots to their text descriptions - acceptable and consistent with the pane fallback.

## 11. Sources

Primary source code (read via GitHub API, September 2026):
- wxDragon: `rust/wxdragon/src/widgets/webview.rs`; `rust/wxdragon-sys/cpp/include/widgets/wxd_webview.h`; `rust/wxdragon-sys/cpp/src/webview.cpp`; `rust/wxdragon/src/event/webview_events.rs`; `rust/wxdragon-sys/build.rs`; `examples/rust/webview_test/src/main.rs`; `CHANGELOG.md`; issues #53, #140/#141, #147, #152, #185, #222 - https://github.com/AllenDang/wxDragon
- Paperback: `crates/paperback/src/ui/dialogs/web_view.rs`; `crates/paperback/src/ui/main_window/menu_tools.rs`; `crates/paperback/src/ui/text_render.rs`; `crates/paperback-core/src/session/export.rs`; `crates/paperback-core/src/session/window.rs`; `crates/paperback/Cargo.toml`; `doc/readme.md` - https://github.com/trypsynth/paperback
- live-region crate: https://github.com/trypsynth/live-region (README)
- wxWidgets: `src/common/webview.cpp` (FindFactory/RunScript base); `src/msw/webview_edge.cpp` (focus, RunScript, RegisterHandler); `include/wx/webview.h`; `docs/changes.txt`; issues #24786, #26156, #14772, #19209, #14206 - https://github.com/wxWidgets/wxWidgets

Documentation:
- wxWebView class docs (3.3.1): https://docs.wxwidgets.org/3.3.1/classwx_web_view.html
- WebView2 runtime distribution (evergreen, detection, fixed version, loader): https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution
- WebView2 browser features / keyboard shortcuts: https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/browser-features
- WM_GETOBJECT / UIA fundamentals: https://learn.microsoft.com/windows/win32/winauto/wm-getobject
- Accessible statistical graphics ecosystem: https://github.com/ajrgodfrey/BrailleR , https://github.com/ajrgodfrey/InteractiveDiagrams

Explicitly unverified / estimates in this report: WebView2 initialization and run_script latency magnitudes; WebView2 memory overhead figure; whether wxEVT_CHAR_HOOK reliably intercepts keys typed into the WebView2 child HWNDs (spike item); Paperback's behaviour on machines without WebView2.
