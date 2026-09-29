# Screen Reader Integration and Announcement Design: Research Findings

Date: 2026-09-29. Scope: programmatic screen reader integration (speech and braille bridges) and announcement design for the stataccess statistics application. All claims carry a source URL or are explicitly marked as inference/uncertain.

---

## 1. Executive summary

- **Prism (github.com/ethindp/prism) is real, active, and fits this project.** It is a C++23 "universal text-to-speech and screen reader abstraction library" ("Platform-agnostic Reader Interface for Speech and Messages"), MPL-2.0 licensed, with a plain C API and first-party bindings for Python (PyPI: `prismatoid` 0.18.2, published Aug 2026), Rust (crates.io: `prismer` 0.1.3, updated 2026-09-21), .NET (NuGet: `prismatoid`), Godot, and Tauri/TypeScript. It has 20+ backends covering NVDA, JAWS, SAPI, Windows OneCore, a UIA-notification backend (heard by NVDA, JAWS, and Narrator per the author's docs), VoiceOver, AVSpeech, Speech Dispatcher, Orca, Spiel, and several Chinese/Japanese screen readers. There is no Go binding, CLI, or named-pipe/socket server; a Go app would have to call the C API through FFI.
- **Recommended integration:** use Prism through the language binding matching the app's implementation language, with the NVDA controller client (inside Prism's NVDA backend) as the primary speech channel and the UIA Notification event as the framework-free fallback that reaches Narrator, NVDA, and (reported, not changelog-verified) JAWS without shipping any DLL or COM registration.
- **Key cross-screen-reader constraint discovered:** NVDA deliberately ignores UIA notification events raised by non-focused applications (verified in NVDA source). Announcements that must arrive while the app may have lost focus (long analysis completing in the background) should go through the NVDA controller client / Prism NVDA backend, not the UIA notification backend, or through the Orca `PresentMessage` D-Bus API on Linux.
- **Progress reporting defaults:** NVDA's default progress-bar output is beeps, with speech only every 10 percent and background progress bars unreported by default (verified in NVDA's config spec). This confirms the design rule: use a real progress bar widget, never stream per-percent speech, and reserve programmatic speech for milestones and completion.
- **Speech etiquette (binding):** native widgets announce their own role, name, value, state, and focus changes. Programmatic speech is exclusively for events with no native focus change: background progress, completion, result summaries while focus stays put, and result counts. A keyboard-shortcut reference dialog carries instructions instead of spoken ones.

---

## 2. Prism deep-dive

### 2.1 Identity and status

| Attribute | Value | Source |
|---|---|---|
| Name | Prism, "Platform-agnostic Reader Interface for Speech and Messages" | repo description |
| Repo | https://github.com/ethindp/prism (default branch `master`) | GitHub API |
| Author | Ethin Probst (ethindp), with contributors including lilmike, ndarilek, samtupy, trypsynth, qt06, aaronr7734 | releases page |
| License | MPL-2.0 (third-party code in NOTICE) | repo + PyPI |
| Language | C++23 core exposing a plain C API (documented, header-first) | doc/introduction.md, doc/src/api |
| Latest release | v0.18.2, 26 Aug (2026 inferred from context), 20 assets including a ~204 MB SDK | releases page |
| Activity | Last push 2026-09-27; 385 commits on master; 66 stars; 1 open issue; release bot publishes regularly through 2026 | GitHub API, releases |
| Install (native) | CMake + CPM.cmake from source, or `vcpkg install ethindp-prism` | README |
| "prismatoid" | Confirmed: the Python and .NET binding package names for Prism, published from the same repo via trusted publishing | PyPI, README |

Assessment (inference): active and healthy but 0.x-versioned; the Rust binding self-describes as "early draft". API churn is a real risk; pin versions and wrap Prism behind one internal speech module.

### 2.2 Architecture

- Three layers: **context** (root object, `prism_init`/`prism_shutdown`), **backend registry** (per-platform authority, priority-sorted; default global registry of compiled-in backends, custom registries and shared-library plugin backends supported), and **backends** (each a communication path to one screen reader or synthesizer).
- Backend identity: 64-bit compile-time hashed constants, e.g. `PRISM_BACKEND_NVDA`, `PRISM_BACKEND_JAWS`, `PRISM_BACKEND_UIA`, `PRISM_BACKEND_SAPI`, `PRISM_BACKEND_ONE_CORE`, `PRISM_BACKEND_VOICE_OVER`, `PRISM_BACKEND_AV_SPEECH`, `PRISM_BACKEND_SPEECH_DISPATCHER`, `PRISM_BACKEND_ORCA`, `PRISM_BACKEND_SPIEL`, `PRISM_BACKEND_ZDSR`, `PRISM_BACKEND_ZOOM_TEXT`, `PRISM_BACKEND_PC_TALKER`, `PRISM_BACKEND_BOY_PC_READER`, `PRISM_BACKEND_SENSE_READER`, `PRISM_BACKEND_ANDROID_TTS`, `PRISM_BACKEND_ANDROID_SCREEN_READER`, `PRISM_BACKEND_WEB_SPEECH`, plus build-time-opt-in legacy `PRISM_BACKEND_SYSTEM_ACCESS` / `PRISM_BACKEND_WINDOW_EYES`. Presence of a constant does not guarantee runtime availability; check with `prism_registry_exists` / `prism_backend_get_features`.
- Feature bits (e.g. supports stop, pause, braille, voice enumeration) are queried per backend; capabilities vary because backends "decide what functionality to implement".

### 2.3 Core C API (verified from doc/src/api)

```c
PrismContext *prism_init(PrismConfig *cfg);   // cfg may be NULL
void prism_shutdown(PrismContext *ctx);       // NULL-safe no-op

// registry
prism_registry_create / prism_registry_create_best / prism_registry_acquire / prism_registry_acquire_best ...

// backend lifecycle and output
PrismError prism_backend_initialize(PrismBackend *b);
PrismError prism_backend_speak(PrismBackend *b, const char *text, bool interrupt);
PrismError prism_backend_output(PrismBackend *b, const char *text, bool interrupt);
PrismError prism_backend_braille(PrismBackend *b, const char *text);
PrismError prism_backend_stop(PrismBackend *b);       // there is no separate cancel
PrismError prism_backend_pause(PrismBackend *b);
PrismError prism_backend_resume(PrismBackend *b);
PrismError prism_backend_is_speaking(PrismBackend *b, bool *out);
PrismError prism_backend_speak_to_memory(PrismBackend *b, const char *text, PrismAudioCallback cb, void *ud);
uint64_t prism_backend_get_features(PrismBackend *b);
void prism_backend_free(PrismBackend *b);
```

Notes: `interrupt=true` is the interruption mechanism; SSML feature bits exist but are "reserved" (no SSML API yet); voice parameters/selection chapters exist for rate/pitch/volume and voice enumeration.

Thread safety (verified from doc/src/api/thread-safety.md): registry and logging calls are thread-safe; **an individual `PrismBackend` instance is not thread-safe in any direction** (concurrent calls, even get/set of unrelated properties, are undefined behavior). For synthesis from worker threads, create one private backend per thread via `prism_registry_create`/`create_best`, or serialize all speech calls through one thread. `prism_shutdown` must be called exactly once per context with no other thread using it.

### 2.4 Backends and their runtime requirements (verified from doc/src/api/backend-notes.md)

Windows:
- **NVDA**: local RPC endpoint (the NVDA controller client transport), keyed to logon session and desktop; NVDA must run in the same session/desktop. The binding is fixed at init: if NVDA exits, calls return `PRISM_ERROR_INTERNAL` and the app must recreate the backend; there is no auto-reconnect.
- **UIA**: announces via UI Automation notification events ("observed by NVDA, JAWS, and Narrator"). Gating requires `SPI_GETSCREENREADER` set AND `UiaClientsAreListening()` true. Requires the host to own a qualifying visible, non-iconic, non-tool-window, non-console top-level window in the same process; the window is captured at init and never rebound (destroy it and every later call fails). Services/non-interactive desktops cannot use it.
- **JAWS / ZoomText / SenseReader / Window-Eyes**: each talks through a COM interface registered by that product's installer; missing registration yields `PRISM_BACKEND_NOT_AVAILABLE`.
- **SAPI** (`PRISM_BACKEND_SAPI`) and **OneCore** (`PRISM_BACKEND_ONE_CORE`, Windows 10+): synthesizer backends, i.e. speech that bypasses screen readers.
- **PCTalker / ZDSR / BoyPCReader**: client libraries shipped with those products.

Apple: **AVSpeech** (all Apple OSes; must dispatch to the main thread and needs a running main run loop), **VoiceOver macOS** (requires an owned NSWindow, even offscreen; two delivery paths: legacy Apple events needing bundle + user-approved automation, and the standard accessibility-announcement path; no is-speaking/stop advertised on this backend), VoiceOver on iOS/Catalyst/tvOS/visionOS/watchOS.

Linux/BSD: **Speech Dispatcher** (0.11.1+; probe is a non-blocking socket connection), **Orca** (probes `org.gnome.Orca1.Service` then `org.gnome.Orca.Service` on the session bus and verifies the speech-control interface responds; supports current Orca 50+ and legacy remote-control variants; requires a session bus), **Spiel** (D-Bus speech provider API; not yet in release packages or Python wheels).

Android: TTS and screen-reader backends. Web: Web Speech (first call must be in a user-gesture handler).

### 2.5 Language bindings and how each stack integrates

| Language | Package | Version / freshness | How it integrates |
|---|---|---|---|
| Python | PyPI `prismatoid` | 0.18.2, 2026-08-26; requires Python >= 3.10; ~21 wheels per release covering Windows x64/ARM64, macOS 11+, Linux glibc 2.34+/musl 1.2+, Android | Wheels bundle the native library; `pip install prismatoid`. In-repo package source lives at `bindings/py/prism`, so the import name is most likely `prism` (inference; verify after install). API mirrors the C API per the PyPI description. |
| Rust | crates.io `prismer` | 0.1.3, updated 2026-09-21; repo trypsynth/prismer; MIT (Prism itself MPL-2.0); 198 downloads | Two crates: `prism-sys` (raw FFI) + `prismer` (safe wrapper). Build script vendors Prism as a git submodule and builds it (needs C++23 toolchain + CMake 3.24+), or link prebuilt via `PRISM_LIB_DIR`; `static` feature for static linking, with Windows static builds requiring the app's `build.rs` to delay-load backend DLLs (`DEP_PRISMER_DELAY_LOAD_DLLS`). |
| C#/.NET | NuGet `prismatoid` | listed in README; version not verified | Ships as a NuGet package from the same repo. |
| Godot | in-tree GDExtension (`PRISM_ENABLE_GDEXTENSION`) | n/a | Builds with Prism; adds `speak_to_stream`. |
| Tauri | `tauri-plugin-prism` (crates.io + npm `tauri-plugin-prism-api`) | listed in README | Plugin for Tauri apps. |
| Go | none | - | Would require hand-written C FFI to the documented C API. No CLI and no named-pipe/socket server exist either (per README and docs; absence verified by inspection of README/doc tree). |

Verified Rust usage example (from the prismer README):

```rust
let prism = prismer::Prism::new()?;
let backend = prism.create_best()?;          // private, initialized
backend.speak("Hello from Rust!", false)?;
```

`create_best()` picks the highest-priority available backend; `create(id)`/`acquire(id)` select a specific screen reader. Shared (`acquire_*`) handles share voice/rate/pitch state; private (`create_*`) handles do not.

Python integration recommendation (inference from the above): `pip install prismatoid`, create a context, ask the registry for the best backend, check features (stop/braille), speak from a single dedicated thread. If the app is Rust, use `prismer` but expect to ship a C++ toolchain in CI, or build Prism once and link via `PRISM_LIB_DIR`.

### 2.6 Risks and open questions

- 0.x version, single dominant author; bus-factor risk. Mitigation: isolate behind an interface, pin versions, keep the UIA-notification fallback implemented independently (it is ~100 lines of COM).
- Default backend priority order when several screen readers run simultaneously is not documented in the fetched chapters (registry is "priority sorted" but the concrete ordering table was not found). Open question: what `create_best()` picks when both JAWS and NVDA run; we may want explicit backend selection instead.
- Python import name and exact method signatures unverified (no public mdbook URL; docs are in-repo). Verify immediately after `pip install prismatoid`.
- JAWS-side announcement of UIA notifications is asserted by Prism's docs but not verified against an official JAWS changelog (see 3.1.4).

---

## 3. Fallback mechanisms per platform

### 3.1 Windows

#### 3.1.1 NVDA Controller Client DLL (primary NVDA-specific path; also what Prism's NVDA backend wraps)

Verified from the in-tree readme (nvaccess/nvda, `extras/controllerClient/readme.md`):

- A redistributable `nvdaControllerClient.dll` lets any process speak text or show braille through a running NVDA. Callable from any language that loads DLLs (examples ship for Python, C, C#/.NET Standard 2.0, and Rust).
- Exported functions: `nvdaController_speakText`, `nvdaController_brailleMessage`, `nvdaController_cancelSpeech`, `nvdaController_testIfRunning`, plus API 2.0 (NVDA 2024.1+): `nvdaController_getProcessId`, `nvdaController_speakSsml`; API 3.0 (NVDA 2026.3+): `nvdaController_isSpeaking`. Return 0 on success, standard Windows error codes otherwise; new functions return 1717 (`RPC_S_UNKNOWN_IF`) on old NVDA builds.
- Requirements: DLL bitness must match the app (x86/x64/arm64 builds); NVDA must be running, same session/desktop; check for a locked/secure screen before speaking user data (NVDA runs there).
- License: LGPL 2.1. The readme states the library can be used in any application; only modifications to the library itself must be shared under LGPL. Distribution of the unmodified DLL with a proprietary app is therefore permitted (per the license text; not legal advice).
- Behavior note (inference from transport): controller-client speech is NVDA's own speech and is independent of which window has focus, so it is the reliable channel for background completion announcements. It respects NVDA mute and interrupt settings as NVDA speech.

#### 3.1.2 JAWS API (FSAPI / JAWSObject)

- Mechanism: a COM automation object registered by the JAWS installer, ProgID `FreedomSci.JAWSAPI` (class commonly instantiated as `JAWSObject`). Verified from a developer thread: signature `SayString(BStr StringToSpeak[, Bool bFlush = True])`; `bFlush=true` flushes prior speech. Commonly documented companion methods: `StopSpeech`, `SayInteger`, `SayStringUsingSpeechSettings` (method list from secondary sources; exact full set should be taken from the Vispero JAWS SDK, which was not fetchable in this session: support.freedomscientific.com returned HTTP 403).
- Requires JAWS installed, its COM class registered, and JAWS running. Works regardless of keyboard focus. From C#: `Type.GetTypeFromProgID("FreedomSci.JAWSAPI")` + `Activator.CreateInstance`; from Python: `win32com.client.Dispatch("FreedomSci.JAWSAPI")`; from Rust: any COM crate (`windows`/`winapi` `IDispatch`).
- Prism wraps this same COM interface in its JAWS backend, so using Prism makes direct JAWS COM calls unnecessary.

#### 3.1.3 SAPI synthesis

- `ISpVoice::Speak` (SAPI 5.x) synthesizes with installed voices; `SPF_ASYNC` makes the call return immediately, `SPF_PURGEBEFORESPEAK` clears the queue (canonical docs: https://learn.microsoft.com/en-us/previous-versions/windows/desktop/ms723609(v=vs.85)).
- Design caution (inference, standard practice): SAPI output is independent of the screen reader, so speaking through it while a screen reader is running produces double speech. Use only as an explicit user-selectable "no screen reader" output mode, or when no screen reader is detected. Prism exposes it as `PRISM_BACKEND_SAPI`, so the same setting can route through Prism.

#### 3.1.4 UIA Notification event (framework-free fallback)

Verified facts:

- Introduced in Windows 10 version 1709 (build 16299) and Windows Server 2016. Provider side: `UiaRaiseNotificationEvent(IRawElementProviderSimple *provider, NotificationKind, NotificationProcessing, BSTR displayString, BSTR activityId)` in `Uiautomationcore.dll`; client/AT side: `IUIAutomationNotificationEventHandler` subscribed via `IUIAutomation5::AddNotificationEventHandler`.
- Semantics: `NotificationKind` = ItemAdded(0) / ItemRemoved(1) / ActionCompleted(2) / ActionAborted(3) / Other(4). `NotificationProcessing` = ImportantAll(0) / ImportantMostRecent(1) / All(2) / MostRecent(3) / CurrentThenMostRecent(4) / ImportantCurrentThenMostRecent(5, new in build 26100, Windows 11 24H2). Microsoft's own guidance warns against ImportantAll (information flooding) and defines CurrentThenMostRecent as "don't interrupt current speech; keep only the most recent pending".
- Raising it from a normal app: the provider parameter means the raising process must expose a UIA provider node; per the remarks, a WS_POPUP window must implement the Window pattern and handle WM_GETOBJECT. Full server-side provider implementation is not required for simple use; frameworks with UIA support (WPF, WinUI/UWP, WinForms via `AutomationNotificationKind` raise APIs) can raise it from managed code. A plain Win32/custom-framework app raises it through the flat API with an HWND-backed provider. (The exact minimal-provider recipe from a non-UIA framework needs a spike; uncertain.)
- Narrator: announces UIA notification events; this is its designed consumption path (Microsoft documentation + Prism docs).
- NVDA: verified in source (`source/UIAHandler/__init__.py`): registers a notification handler globally on the root element when `IUIAutomation5` is available; queues an internal `UIA_notification` event. In `source/NVDAObjects/UIA/__init__.py` (`event_UIA_notification`): all notification kinds are announced; MostRecent/ImportantMostRecent variants cancel current speech; **and the announcement is dropped unless the notification's application module matches the focused object's ("Do not announce notifications from background apps")**. So NVDA hears UIA notifications only while the raising app is the focused application.
- JAWS: Prism's backend notes state the UIA backend's notifications are "observed by NVDA, JAWS, and Narrator", and community threads corroborate JAWS announcing UIA notification events (e.g., jfw.groups.io discussions). No official JAWS changelog entry was locatable this session (search + site fetches blocked). Mark: **reported, verify empirically against current JAWS 2025/2026.**

#### 3.1.5 UIA LiveSetting (live regions)

- Verified: `LiveSetting` property (Windows 8+), enum Off(0)/Polite(1)/Assertive(2), on provider elements that are part of a live region; paired with UIA property-change/text-change events on that element.
- Narrator: honors LiveSetting; polite/assertive regions announce as their content changes (Microsoft's live-region mechanism in XAML/WPF).
- NVDA: live-region announcements are strongest in browsers/Office via in-process or UIA text-change handling; no source-level evidence was found that NVDA generically honors LiveSetting on arbitrary native Win32 apps. Mark: uncertain, treat as enhancement only.
- JAWS: no reliable evidence found for native (non-web) UIA LiveSetting support. Mark: uncertain.
- Conclusion (inference): use LiveSetting where the framework makes it cheap (WPF/WinUI), but never rely on it as the only channel. Prefer UIA Notification or the controller client for must-arrive messages.

### 3.2 macOS

- Mechanism: `NSAccessibility.post(element:, notification: .announcement, userInfo:)` with `NSAccessibility.AnnouncementKey.argument` (the string) and `AnnouncementKey.priority` (`AnnouncementPriority.high` interrupts current VoiceOver speech, `.default` queues). VoiceOver speaks the string; when no AT runs, posting is a no-op. (Apple developer documentation is client-rendered and would not fetch for this session; the API names above are from the AppKit reference and are stable, long-documented API. Corroborated indirectly by Prism's backend notes, which describe its VoiceOver macOS backend using "a standard accessibility-announcement path" plus a legacy Apple-events path.)
- Constraints verified via Prism backend notes: the calling process must own an NSWindow (offscreen counts), have an NSApplication and a running main run loop; console processes cannot announce this way. The legacy Apple-events path requires the bundle's `NSAppleEventsUsageDescription` and user approval.
- Cross-platform toolkits: Qt 6.8+ exposes `QAccessibleAnnouncementEvent` (mapped per platform; verified as Qt's API in the Orca application-developers doc), GTK 4.14+ has `Gtk.Accessible.announce` with `AccessibleAnnouncementPriority`. wxWidgets has no direct announcement API that I could verify; wx apps would use Prism (VoiceOver backend) or native Objective-C calls.
- Design rule: announcements are for transient, not focus-bound messages; for focus-bound changes post `.layoutChanged` / element notifications instead.

### 3.3 Linux

Verified from Orca's own developer documentation (gitlab.gnome.org/GNOME/orca, docs/application-developers.md, docs/remote-controller.md, NEWS):

- Events Orca depends on from applications: `window:activate`, `object:state-changed:focused`, `object:text-caret-moved`, `object:state-changed:selected`. Standard toolkits emit these automatically; custom toolkits must too, or Orca cannot track location or filter background-app events.
- Announcements: the AT-SPI2/ATK **`announcement`** signal (ATK 2.46+, announced by Orca 45.2+), deprecated in favor of **`notification`** (ATK 2.50) which adds aria-live-style politeness ("assertive"). Toolkit mappings: GTK 3, GTK 4 (4.14+ `Gtk.AccessibleAnnouncementPriority`), Qt 6 (6.8+ `QAccessibleAnnouncementEvent`), and headless D-Bus apps via dasbus.
- Orca **Remote Controller** (D-Bus), introduced 49.alpha (2025-07-01) and stabilized through 49.x: session-bus service `org.gnome.Orca1.Service`, object path `/org/gnome/Orca1/Service`, interface `org.gnome.Orca1.Service`, methods `GetVersion`, `GetAtspiVersion`, **`PresentMessage(message: String) -> Bool`** (speech and/or braille), `ShowPreferences`, `Quit`; plus module commands and properties. This is "a far simpler alternative" for app-driven speech per the docs. Prism's Orca backend probes exactly these names (and the legacy `org.gnome.Orca.Service` variant).
- Non-focusable status text: update the accessible `description` property; Orca speaks `object:property-change:accessible-description` (announced last, after name/role). Set `label-for` relations on real labels to avoid misreading.
- Speaking directly through Speech Dispatcher (or Spiel) works but bypasses the screen reader; it collides with Orca's speech. Reserve for a "no screen reader running" mode. Prism exposes both (`PRISM_BACKEND_SPEECH_DISPATCHER`, `PRISM_BACKEND_SPIEL`, `PRISM_BACKEND_ORCA`).

---

## 4. NVDA guiHelper pattern translation

Verified from `source/gui/guiHelper.py` (nvaccess/nvda, GPL; module docstring: "Utilities to simplify the creation of wx GUIs, including automatic management of spacing"). Note: the brief's `addLabeledControl`/`LabeledControl`/`ButtonHelper` names all check out (`LabeledControlHelper` is the class; `BoxSizerHelper.addLabeledControl` the method). `PathSelectionHelper` (text field + Browse) also exists; there is no EventListCtrlHelper in this file.

Concrete patterns and the framework-agnostic rules they encode:

1. **LabeledControlHelper pairs every control with a StaticText label and keeps the pair in sync.** Subclassed controls fire enable/show events so the label grays out when the control disables and the label text is cleared (with a relayout) when the control hides.
   - Rule: every input control has an explicit programmatic label association (never label-by-position, never placeholder-only). When a control is hidden, its label must disappear from the accessibility tree too; when disabled, label state must not imply the control is active.
2. **`associateElements` picks association layout by control type:** label to the left for TextCtrl/ComboBox/Choice/Slider/SpinCtrl/Button; for CheckBox the text lives in the checkbox itself (checkbox first, label second, i.e. the checkbox is its own accessible name); for ListCtrl/ListBox/TreeCtrl the label goes above and the control expands below.
   - Rule: name complex controls (lists, tables, trees) with a visible heading label placed above them; toggle buttons/checkboxes carry their own names and must not be double-labeled.
3. **`BoxSizerHelper.addItem` inserts uniform 10 px vertical spacing and asserts nothing is added after dismiss buttons.** Tab order in wx follows child creation/sizer order.
   - Rule: build the dialog in reading order so that creation order = visual order = tab order = screen reader reading order. One consistent vertical rhythm; no ad-hoc absolute positioning.
4. **`addLabeledControl` for list/tree controls expands the control (proportion 1)** so lists, not labels, absorb space in resizable dialogs.
   - Rule: data views should grow with the window; fixed-size data views are a navigation hazard for screen reader users.
5. **`addDialogDismissButtons` right-aligns OK/Cancel style buttons, optionally separated by a static line (`separated=True` recommended for non-message dialogs), and must be last.**
   - Rule: standard dismissal layout on every dialog (platform-standard order and labels, e.g. OK before Cancel / default button first), separated visually from form content by a divider, always in the same place; Escape activates Cancel and Enter the default. Same placement every time means muscle memory works.
6. **`ButtonHelper` lays related buttons in one managed row/group** with consistent spacing.
   - Rule: group related actions (Run, Queue, Export...) in one visually and structurally consistent row; don't scatter buttons.
7. **`PathSelectionHelper`: a labeled read-only text field showing the current path plus a Browse button** opening the standard dialog.
   - Rule: file/folder selection always shows the current value in a readable, labelled field with one obvious Browse action; never a bare button.
8. **`wxCallOnMain` / `@alwaysCallAfter` / `autoThaw`:** utilities for marshaling UI updates to the GUI thread and avoiding re-entrancy.
   - Rule: all analysis worker threads post results to the UI thread; speech announcements are queued from the UI thread after state is committed, so the spoken message never precedes or contradicts the visible/accessible state.

Net effect for the app: a `DialogBuilder` abstraction (whatever the GUI framework) that enforces explicit labels, reading-order construction, standard dismissal row, and named data views, so native screen reader announcements are correct by construction and programmatic speech never has to compensate for broken dialog structure.

---

## 5. Announcement design rules for stataccess

### 5.1 Channel selection

- Exactly **one** programmatic speech channel is active at runtime; never double-announce. Order of preference when Prism is available: (1) Prism backend for the running screen reader (NVDA, JAWS, VoiceOver, Orca), (2) UIA Notification (Windows, foreground in-app events), (3) per-screen-reader direct APIs (NVDA controller client, JAWS COM) if Prism is unavailable, (4) SAPI / Speech Dispatcher only in an explicit "no screen reader detected" mode.
- Detect and expose a user setting: speech output follows the screen reader / forces a backend / off. Never auto-speak through SAPI while a screen reader runs.
- Braille: short status messages only (Prism `braille` / `nvdaController_brailleMessage`); never stream data tables to braille.

### 5.2 What native widgets already announce (programmatic speech forbidden here)

Focus movement and tab switches; dialog opening (window focus announcement); checkbox/radio toggle state; combobox and list selection changes; slider/spin value changes on the focused control; button activation feedback; text edit caret and selection changes; standard progress bar updates (NVDA reports these per user settings: default beeps, optional speech every 10%). If a message can be delivered by giving a native widget focus or changing its state, do that instead of speaking.

### 5.3 What programmatic speech is for (no native focus change)

1. **Analysis lifecycle:** "Regression started", stage milestones ("Data loaded: 4,200 rows"), completion, failure.
2. **Result summaries while focus stays in place:** one sentence spoken when results arrive; the user's cursor/selection is not moved and nothing is stolen.
3. **Result counts:** "12 significant results", "3 warnings".
4. **Background completion:** job finished while the user works elsewhere in the app.

Interruption policy: interrupt (`flush`) only for user-initated actions (e.g. cancel confirmation). Completion and progress messages must never interrupt current speech (UIA `NotificationProcessing_CurrentThenMostRecent`; JAWS `SayString(flush=false)`; Prism `speak(interrupt=false)`; Orca `PresentMessage`; macOS `.default` priority).

### 5.4 Analysis results

- Speak a **summary first**, one sentence, rounded values: "ANOVA complete: yield differs by fertilizer, F 2 48 equals 6 point 1, p less than 0 point 001. 3 groups, 96 observations."
- **Never auto-speak walls of numbers.** The full table goes into a focusable, navigable results view (table/grid with named headers, so native navigation announces row/column/cell). Structure is reached by navigation, not by speech.
- Provide a re-speak command (e.g. a shortcut that repeats the summary or reads the current cell/row) via the keyboard reference dialog, not spoken instructions.
- Number formatting: round p-values, spell out critical small values ("p less than 0.001"), use consistent decimal phrasing; avoid reading raw floating point.
- Errors: speak a short one-line reason, full detail in a focusable pane; never bury the error in a wall of log text.

### 5.5 Progress and completion for long analyses

- Use a real progress bar widget (accessible role progressbar with min/max/value) in a **non-modal** status area; no modal progress dialog and no focus stealing. NVDA users hear beeps per their settings; sighted users see the bar; braille users see the percentage in status cells.
- Do not speak per-percent updates. Custom spoken progress is limited to coarse milestones (stages of the pipeline), throttled, non-interrupting.
- Cancel must be reachable by keyboard at all times (native button in the status area).
- Completion announcement content: what finished, headline outcome, result count, and where to go next ("Regression complete: 12 predictors, R-squared 0 point 71. Results ready in Output. Press Control R to review.") -- without moving focus.
- Background completion (app possibly unfocused) channel pick, per the NVDA source finding that NVDA drops UIA notifications from non-focused apps:
  - Windows: NVDA controller client / Prism NVDA backend (focus-independent) as the primary; UIA Notification only as fallback and only reliable while focused. JAWS COM works regardless of focus.
  - macOS: NSAccessibility announcement (VoiceOver speaks it even when the app is not focused, subject to VoiceOver behavior; verify during implementation).
  - Linux: Orca Remote Controller `PresentMessage`.
- Lock/secure screen caution (NVDA readme): suppress user-data-bearing speech when the workstation is locked.

### 5.6 Dialog and control construction (from guiHelper translation)

Explicit labels on everything; reading-order construction so tab order equals visual order; standard dismissal row, same place, every dialog; named data views with a heading label above; all worker-thread UI updates marshaled to the UI thread before any speech is queued.

### 5.7 Instructions policy

No spoken instructions in the UI (no "press tab to move to..." speech). One keyboard-shortcut reference dialog, reachable from Help and from a dedicated shortcut, is the single source of command documentation.

---

## 6. Sources

Prism:
- Repository README: https://github.com/ethindp/prism
- Repo metadata (default branch, last push 2026-09-27): https://api.github.com/repos/ethindp/prism
- Releases (v0.18.2, 2026): https://github.com/ethindp/prism/releases
- Docs TOC: https://raw.githubusercontent.com/ethindp/prism/master/doc/src/SUMMARY.md
- API overview: https://raw.githubusercontent.com/ethindp/prism/master/doc/src/api/overview.md
- Backend functions: https://raw.githubusercontent.com/ethindp/prism/master/doc/src/api/backend-functions.md
- Backend identifiers: https://raw.githubusercontent.com/ethindp/prism/master/doc/src/api/backend-identifiers.md
- Backend-specific notes (backend requirements quoted above): https://raw.githubusercontent.com/ethindp/prism/master/doc/src/api/backend-notes.md
- Context management: https://raw.githubusercontent.com/ethindp/prism/master/doc/src/api/context-management.md
- Thread safety: https://raw.githubusercontent.com/ethindp/prism/master/doc/src/api/thread-safety.md
- Introduction: https://raw.githubusercontent.com/ethindp/prism/master/doc/src/introduction.md
- Python binding (prismatoid, 0.18.2): https://pypi.org/project/prismatoid/
- Rust binding (prismer 0.1.3): https://crates.io/crates/prismer and https://crates.io/api/v1/crates/prismer ; README: https://raw.githubusercontent.com/trypsynth/prismer/main/README.md

NVDA:
- Controller client readme (API, licensing): https://raw.githubusercontent.com/nvaccess/nvda/master/extras/controllerClient/readme.md
- UIA notification registration/filtering: https://raw.githubusercontent.com/nvaccess/nvda/master/source/UIAHandler/__init__.py
- Background-app notification drop: https://raw.githubusercontent.com/nvaccess/nvda/master/source/NVDAObjects/UIA/__init__.py
- Progress bar settings spec (defaults: beep; speech interval 10; background bars off): https://raw.githubusercontent.com/nvaccess/nvda/master/source/config/configSpec.py
- User guide (settings anchors): https://download.nvaccess.org/releases/2026.2/documentation/userGuide.html
- guiHelper source: https://raw.githubusercontent.com/nvaccess/nvda/master/source/gui/guiHelper.py

Microsoft / Windows:
- IUIAutomationNotificationEventHandler (Win10 1709+): https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nn-uiautomationclient-iuiautomationnotificationeventhandler
- UiaRaiseNotificationEvent: https://learn.microsoft.com/en-us/windows/win32/api/uiautomationcoreapi/nf-uiautomationcoreapi-uiaraisenotificationevent
- NotificationKind enum: https://learn.microsoft.com/en-us/windows/win32/api/uiautomationcore/ne-uiautomationcore-notificationkind
- NotificationProcessing enum (incl. ImportantCurrentThenMostRecent, build 26100): https://learn.microsoft.com/en-us/windows/win32/api/uiautomationcore/ne-uiautomationcore-notificationprocessing
- LiveSetting enum (Win8+): https://learn.microsoft.com/en-us/windows/win32/api/uiautomationcore/ne-uiautomationcore-livesetting
- ISpVoice::Speak (SAPI): https://learn.microsoft.com/en-us/previous-versions/windows/desktop/ms723609(v=vs.85)

JAWS API:
- COM ProgID `FreedomSci.JAWSAPI`, `SayString(BStr[, Bool bFlush])`: NFB-CS list, 2018, http://www.nfbnet.org/pipermail/nfbcs_nfbnet.org/2018-September/012321.html (official Vispero JAWS SDK was unreachable this session; re-verify method list there)

macOS:
- NSAccessibility.post / announcement keys: https://developer.apple.com/documentation/appkit/nsaccessibility (Apple docs are client-rendered; API details from the AppKit reference, corroborated by Prism backend notes)

Linux / Orca:
- Application developers guide (events, announcement/notification signal, toolkit mappings, description property): https://gitlab.gnome.org/GNOME/orca/-/raw/main/docs/application-developers.md
- Remote controller (org.gnome.Orca1.Service, PresentMessage): https://gitlab.gnome.org/GNOME/orca/-/raw/main/docs/remote-controller.md
- NEWS (Remote Controller introduced 49.alpha 2025-07-01; Spiel support 46.beta): https://gitlab.gnome.org/GNOME/orca/-/raw/main/NEWS

Marked uncertain: JAWS UIA-notification support version; NVDA/JAWS native UIA LiveSetting support on non-web apps; Prism Python import name and exact binding signatures; Prism default multi-backend priority order; minimal UIA provider recipe for raising notifications from a non-UIA framework; wxWidgets announcement support on macOS.
