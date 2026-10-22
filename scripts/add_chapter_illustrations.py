#!/usr/bin/env python3
"""
Insert chapter illustrations, creative stories, and engineering reality connections into all 41 chapters of The Native Contract.
"""

import os
import re

CHAPTER_DATA = {
    1: {
        "file": "book/part-1-foundations/ch-01-why-native.md",
        "img": "ch01-1792458868306-5258fd32.jpg",
        "title": "The Awakening at the Threshold",
        "story": "In the quiet dawn of an old cobblestone city, a wanderer pushes open a weathered green wooden door marked simply \"1\". Upon his shoulder perches a steadfast black cat, whiskers twitching in the cool morning air. Scattered at his feet on the worn stones lie the remnants of yesterday's rushed journey—a crumpled transit ticket, a ticking brass pocket watch, a dropped quill, and an open notebook with unfinished thoughts. Behind him lies the cozy warmth of familiar rooms; ahead stretches an empty alleyway bathed in pastel sunrise, flanked by leaning chimney tops and lantern light. He pauses on the doorstep, one boot firmly planted on the ancient paving stones, stepping out into the crisp, unadorned reality of the new day.",
        "engineering": "In desktop software, developers often remain trapped in the cluttered baggage of web runtimes—carrying hundred-megabyte runtimes, IPC bridges, and ticking timers just to show a window. Stepping through the green door into Native GUI means stripping away that excess weight. With a single boot on the host platform's native ground, your Rust application awakens instantly, binding directly to operating system controls with zero browser bloat, sub-millisecond startup, and the timeless reliability of the OS itself."
    },
    2: {
        "file": "book/part-1-foundations/ch-02-rust-gui-landscape.md",
        "img": "ch02-1792459109610-3dccb418.jpg",
        "title": "The Threshold of Echoes",
        "story": "Before venturing into the whispering forest of ancient trees, the traveler in coat and fedora heeds the warning etched into stone and leaf: \"Listen before you speak.\" Strange echoes reverberate among the glowing boughs—some clear, some deceptive, some calling out with the siren songs of bygone expeditions. A brass pocket watch rests beside fallen autumn leaves on the stone path, measuring the passing moments while ravens watch silently from moss-covered branches.",
        "engineering": "The Rust GUI ecosystem is a vast wilderness of competing philosophies—immediate-mode toolkits (egui), custom retained renderers (iced), webview shells (Tauri), and C/C++ FFI wrappers (gtk-rs, slint). Before declaring an architecture or writing a line of code, an engineer must listen carefully to each approach's real tradeoffs: memory consumption, accessibility support, DPI handling, and native OS integration."
    },
    3: {
        "file": "book/part-1-foundations/ch-03-hello-window.md",
        "img": "ch03-1792459156660-d071a418.jpg",
        "title": "The Veiled Threshold",
        "story": "Parting the heavy velvet drapes, a seeker finds a celestial portal carved with crescent moon phases unlocked by an antique brass key. Beyond the threshold, space itself swirls in a luminous cosmic vortex of violet mist and distant stars. On the checkerboard floor below, an open grimoire filled with geometric diagrams and train ticket #3 marks where the known rules of space begin to bend, beckoning the traveler into the unknown.",
        "engineering": "Creating the very first native window is the fundamental rite of passage in desktop software. Calling `Window::new()` bridges the application across the threshold of the operating system's window manager, requesting an HWND, GtkWindow, or NSWindow. Across that threshold, the event loop awakens, turning raw system events into a living, responsive viewport."
    },
    4: {
        "file": "book/part-1-foundations/ch-04-architecture.md",
        "img": "ch04-1792459228775-14ae3eea.jpg",
        "title": "When the Known Becomes the Doorway",
        "story": "A wanderer steps out through a high arched four-pane window toward a stormy parapet and distant castle tower, leaving behind a study where an enchanted mirror reflects not the room, but a sinister birch wood with glowing yellow eyes. The manuscripts on the desk warn of false reflections—mirrors that lie about what lies ahead—while a green oil lamp illuminates the threshold between safety and tempest.",
        "engineering": "Cross-platform toolkits often present a \"mirror that lies\": an emulated canvas claiming identical look-and-feel across operating systems, only to stumble over system fonts, IME keyboards, and platform conventions. Native GUI divides its architecture into four distinct window panes: Win32, GTK4, Cocoa, and Mock. A single pure state model sits on the desk, crossing over cleanly into each host OS lane without emulation or illusion."
    },
    5: {
        "file": "book/part-1-foundations/ch-05-widget-model.md",
        "img": "ch05-1792459251537-eab7efa9.jpg",
        "title": "The Shadow Archives",
        "story": "Under the flickering light of a single tallow candle, an investigator pieces together an intricate cartography of clues across a massive parchment map. Every photograph, classified file card, and architectural blueprint is pinned at an exact coordinate, forming a rigorous taxonomy of evidence where nothing is left to chance and every missing record is methodically tracked.",
        "engineering": "In Native GUI, widgets are not loose, untyped DOM nodes or dynamic objects scattered across memory. They are governed by a closed-world taxonomy: `WidgetKind`, `WidgetSpec`, and strongly typed `WidgetId`s. Every button, label, container, and text field has an exact address and invariant in the widget tree, allowing declarative specification and zero-cost dispatching."
    },
    6: {
        "file": "book/part-2-building-applications/ch-06-notepad-walkthrough.md",
        "img": "ch06-1792459650949-c8fa3756.jpg",
        "title": "The Letters That Would Not Stay Buried",
        "story": "In the quiet seclusion of a dusty attic lit by a solitary candle and a rainy skylight, a young woman unties a black ribbon to read forgotten correspondence. Beside her sits a spiral notebook cataloging every revelation, surrounded by vintage portrait photographs and a pinned map. On the roof beams above, a silent black cat keeps vigil over the unburied words.",
        "engineering": "A real-world desktop text editor—like the classic Notepad—is at its core a custodian of human words. Chapter 6 walks through building a complete, production-ready Notepad application in Native GUI: managing a multiline `TextArea`, wiring file opening and saving dialogs, tracking dirty document state, handling keyboard shortcuts (`Ctrl+S`, `Ctrl+O`), and updating the window title with uncompromising native responsiveness."
    },
    7: {
        "file": "book/part-2-building-applications/ch-07-app-bootstrap-and-routing.md",
        "img": "ch07-1792459702858-0e04dbcc.jpg",
        "title": "The Hollow Bell",
        "story": "High in a stone belfry under a pale moon, a woman kneels upon the cold flagstones to unlock a weathered metal dispatch box. An immense cracked bronze bell looms in silence overhead. Behind her, phantom sketches of railroad tracks and paper boats evoke journeys planned and pathways charted, waiting for the bell to toll and set the station into motion.",
        "engineering": "An application does not simply appear on screen; it must wake from slumber through a deterministic bootstrap lifecycle. Chapter 7 covers application initialization, parsing command-line route parameters (the instructions in the lockbox), setting up dependency injection, and navigating along typed routing tracks between distinct views without tearing down the native event loop."
    },
    8: {
        "file": "book/part-2-building-applications/ch-08-state-lifecycle-layout.md",
        "img": "ch08-1792459925283-d5aa2ae8.jpg",
        "title": "The Hidden Map",
        "story": "Hands rest upon an open cartographer's parchment charting a jagged coastline and forbidding interior wastes. Every headland, forest boundary, and watchtower is marked with measured precision under the banker's green lamp. Beside the map, a compass and pocket watch track bearing and time, guiding the traveler through treacherous terrain toward the red crosses of destination.",
        "engineering": "GUI layout is applied cartography. Every widget must be measured, positioned, and assigned its bounding box across dynamic screen dimensions. Chapter 8 explores Native GUI's owned flexbox and grid layout algorithms: propagating constraints from root to leaf, executing measurement passes, and dirtying layout nodes efficiently without thrashing the host window server."
    },
    9: {
        "file": "book/part-2-building-applications/ch-09-events-and-input.md",
        "img": "ch09-1792461331044-62c9491c.jpg",
        "title": "The Touch That Leaves a Mark",
        "story": "In the silent vaults of the shadow archive, metal drawers slide open unprompted, spilling incandescent blue light into the dark. On the manuscript table below, an inked coffee cup has left an indelible fingerprint—a permanent record of human touch left behind in haste alongside an illuminated letter declaring that the archive never forgets.",
        "engineering": "Every mouse click, pointer hover, scroll gesture, and keystroke is an external mark stamped into the system's event queue. Chapter 9 covers Native GUI's input pipeline: intercepting OS messages, projecting screen coordinates into widget hit tests, managing keyboard focus, handling IME composition, and dispatching typed `UiEvent`s cleanly to event listeners."
    },
    10: {
        "file": "book/part-2-building-applications/ch-10-menus-and-shortcuts.md",
        "img": "ch10-1792461354036-d3b24801.jpg",
        "title": "The Threshold of Forgetting",
        "story": "Standing at a fateful crossroads divided by an ivy-clad pillar, a traveler in a yellow coat gazes back toward the warm sunset glow of home, while to her right stretches an endless, misty gallery of identical closed doors. Each door along the foggy corridor represents a branching path, a choice, or a shortcut into the unknown—some accessible only for a single fleeting moment.",
        "engineering": "Menus and keyboard shortcuts represent the branching decision tree of an application. Chapter 10 explores constructing native menu bars, pop-up context menus, and global accelerators. Just like the doors along the corridor, menu actions must be enabled, disabled, validated, and bound to platform-native conventions (`Command` on macOS, `Ctrl` on Windows and Linux)."
    },
    11: {
        "file": "book/part-2-building-applications/ch-11-dialogs-and-modals.md",
        "img": "ch11-1792461381081-113b4a0a.jpg",
        "title": "The Threshold of Shadows",
        "story": "Before passing through the stone archway into the starlit night, a traveler in a wide-brimmed hat halts on the threshold, pocket watch dangling from gloved fingers under the carriage lamp. Time stands suspended while the open ledger on the flagstones displays a constellation map stamped with an urgent red seal, demanding confirmation before the journey can proceed.",
        "engineering": "Modal dialogs, file pickers, and confirmation alerts freeze normal event dispatching. When a modal opens, time stops for the main interface: the user must make an explicit decision or select a file before the application can resume. Chapter 11 covers native message boxes, file choosers, color pickers, and reentrancy-safe modal loops across Win32, GTK, and Cocoa."
    },
    12: {
        "file": "book/part-2-building-applications/ch-12-themes-styling-artprov.md",
        "img": "ch12-1792461415900-9734a7e8.jpg",
        "title": "The Broken Accord",
        "story": "Pressed between the pages of an open volume on a study desk, purple petals preserve the memory of an unspoken pact. A carved runestone illustration declares \"THE ACCORD IS BROKEN\", flanked by dark feathers and an ornate skeleton key. Handwritten margin notes whisper of testimony and memory, signaling that the old aesthetic order has yielded to new forms.",
        "engineering": "Desktop themes cannot be treated as arbitrary CSS overlays; they represent a covenant between the application and the host operating system. Chapter 12 details Native GUI's styling engine: respecting OS light/dark modes, high-contrast accessibility themes, platform-native color palettes, and stock iconography providers (`ArtProvider`) that harmonize with the user's desktop environment."
    },
    13: {
        "file": "book/part-2-building-applications/ch-13-data-widgets.md",
        "img": "ch13-1792461527709-1dcb8437.jpg",
        "title": "The Council of Records",
        "story": "Cloaked figures gather in solemn assembly around an immense oak conference table beneath gothic lancet windows. At the head sits a leader with a bell talisman, while an officer gestures toward an open ledger of covenants. Maps with wax seals cover the board, and in the foreground, a single pristine white rose is cataloged under a glass bell jar labeled \"NULL & VOID\".",
        "engineering": "Tabular and hierarchical data—lists, trees, and data grids—are the backbone of enterprise desktop software. Chapter 13 covers Native GUI's high-performance data widgets: virtualized row rendering to handle millions of records with sub-millisecond scrolling, tree expansion models, column resizing, and declarative data adapters that avoid storing duplicate copies of business data in the UI layer."
    },
    14: {
        "file": "book/part-2-building-applications/ch-14-canvas-and-painting.md",
        "img": "ch14-1792461544879-f0a6ccb2.jpg",
        "title": "The Conspirators' Canvas",
        "story": "In a stone tower chamber lit by black candles, conspirators spread hand-drawn battle lines across the table under a crescent moon. One unmasks their true face while another inks new coordinates into an open ledger with a feather quill. An hourglass lies on its side and red wax seals bind the terms, drafting a visual realm that defies conventional rules.",
        "engineering": "When standard native controls are insufficient, developers require an immediate canvas to draw custom 2D vector shapes, charts, and hardware-accelerated graphics. Chapter 14 introduces Native GUI's custom painting surface: bridging directly to Direct2D on Windows, Cairo on GTK, and Core Graphics/Metal on macOS for smooth, pixel-perfect 60 FPS drawing."
    },
    15: {
        "file": "book/part-2-building-applications/ch-15-background-work.md",
        "img": "ch15-1792461565022-733f0247.jpg",
        "title": "What the Lanterns Refused to Reveal",
        "story": "By the still waters of a nocturnal lake, a woman watches glowing sky lanterns drift silently into the heavens, each carrying an ethereal silhouette toward distant shores. Her fingers clutch an open pocket watch inscribed \"XV - NOT YET\" upon a stone pavilion—waiting patiently for the distant signals to return before she can take the next step.",
        "engineering": "Long-running computations, file I/O, and network requests must never freeze the UI thread. The floating lanterns represent asynchronous background tasks (spawned onto worker threads or tokio runtimes), while the woman with her watch is the main event loop, staying completely responsive while waiting for worker channels to yield results back to the GUI."
    },
    16: {
        "file": "book/part-2-building-applications/ch-16-persistence-settings.md",
        "img": "ch16-1792461630135-bb5c73b5.jpg",
        "title": "The Veiled Reckoning",
        "story": "In an immense vaulted library where loose manuscripts flutter down an iron spiral staircase, a scholar holds her lantern before an antique mirror. But the reflection looking back is not her present self; it is a stern matriarch pointing an accusing finger across time. The Latin inscription below reminds all who enter: \"The veil is torn. The reckoning comes.\"",
        "engineering": "When an application closes, its state must survive until the next launch. Chapter 16 details persistent settings architectures: window geometry caching, user preferences, schema migration, and cross-platform config storage (Registry on Windows, `NSUserDefaults` on macOS, XDG specifications on Linux) to ensure the application faithfully restores its state across sessions."
    },
    17: {
        "file": "book/part-3-backends/ch-17-backend-contract.md",
        "img": "ch17-1792464091029-1e92fd38.jpg",
        "title": "What She Left on the Platform",
        "story": "As the midnight steam locomotive #17 rolls into the snow-dusted depot under a cracked station clock, a traveler prepares to board the heavy iron engine. In her hand is a satchel packed with essentials, while discarded drafts and crumpled notes scatter across the platform behind her. On the boards, her shadow waves a fond farewell to the familiar terminal.",
        "engineering": "Chapter 17 marks the architectural turning point of the book: transitioning from high-level application code down to the iron machinery of the `Backend` trait contract. Application logic stays cleanly on the platform, while the low-level trait implementations bridge into the platform's native windowing subsystem with strict, unsafe-isolated guarantees."
    },
    18: {
        "file": "book/part-3-backends/ch-18-mock-backend.md",
        "img": "ch18-1792464104997-2f076b6f.jpg",
        "title": "The Faceless Ally",
        "story": "Around a stone chamber table illuminated by a wrought-iron chandelier, battle-hardened commanders and mystics seat a mysterious ally. Clad in a dark cowl, the figure possesses no flesh or features—only hollow darkness and two piercing white points of light. It speaks no words and draws no blade, yet mirrors every command and seal with dispassionate, infallible fidelity.",
        "engineering": "The Mock backend is the headless phantom of Native GUI. It implements every single method of the `Backend` trait without touching an OS window server or graphics card. This enables lightning-fast automated headless testing, event playback, CI verification on servers without displays, and deterministic assertion of widget trees."
    },
    19: {
        "file": "book/part-3-backends/ch-19-win32-backend.md",
        "img": "ch19-1792464117812-350f8ebf.jpg",
        "title": "The Reckoning of the Bridge",
        "story": "A cloaked traveler traverses a stone bridge spanning a foggy abyss, approaching an ancient arch carved with Roman numeral \"XIX\". From the mist, spectral figures of past trials reach out with gavels and legal scrolls, while broken hourglasses litter the crossing. In the darkness below the arches, watchful eyes gleam, testing the traveler's footing on every mossy paving stone.",
        "engineering": "The Win32 API is one of computing's oldest, most resilient bridges—carrying decades of legacy backward compatibility. Chapter 19 explores building real Windows controls: managing `HWND` handles, writing subclassed `WndProc` message procedures, handling `WM_COMMAND` and `WM_NOTIFY`, and taming the subtleties of Microsoft's C FFI from safe, idiomatic Rust."
    },
    20: {
        "file": "book/part-3-backends/ch-20-gtk-backend.md",
        "img": "ch20-1792464131127-6ad15c55.jpg",
        "title": "The Truth Underfoot",
        "story": "In a rain-washed garret listening to the storm beat against church steeples outside, a woman in a cloche hat levers up a weathered attic floorboard. Beneath the dust lies a concealed treasure trove: a rusted metal strongbox, tied bundles of correspondence, an antique doll, and keys. The inscription at the foot of the page observes: \"...the truth had been underfoot all along.\"",
        "engineering": "For Linux desktop applications, the GTK4 toolkit is the bedrock beneath the floorboards. Chapter 20 covers wiring Native GUI into GTK4: navigating GObject inheritance hierarchies, signal connections, GLib main event contexts, Wayland versus X11 display boundaries, and integrating GNOME's modern Libadwaita styling."
    },
    21: {
        "file": "book/part-3-backends/ch-21-cocoa-backend.md",
        "img": "ch21-1792464142478-39ab186c.jpg",
        "title": "The High Tribunal",
        "story": "Clasping a confidential dossier marked \"CASE 21\" to her chest, an investigator ascends the cracked marble steps of a neoclassical hall of justice. Above the pillared pediment, phantom jurists raise hands in the sunset clouds, weighing their verdicts on floating scales of justice. At the foot of the stairs, a judge's gavel and a white lily rest in quiet testimony.",
        "engineering": "macOS is a platform defined by strict aesthetic conventions, demanding typography, and unwavering human interface guidelines. Chapter 21 examines the Cocoa backend: bridging into AppKit using `objc2`, interfacing with `NSApplication`, `NSWindow`, and `NSView`, respecting the macOS main-thread run loop, and ensuring full compliance with Apple's notarization requirements."
    },
    22: {
        "file": "book/part-3-backends/ch-22-parity-and-capabilities.md",
        "img": "ch22-1792464153171-286d6c51.jpg",
        "title": "The Ledger of Discrepancies",
        "story": "By the glow of a carriage lantern, a scholar pores over an open ledger where dozens of contractual entries have been systematically struck through with bold X marks. He lifts an official sealed decree, comparing each clause against reality. In the background, a veiled observer with a pocket watch waits by the rainy window, while the scales in the margin weigh coins against a beating heart.",
        "engineering": "Not every operating system implements every widget natively. Windows has native status bars, macOS uses top-level menu bars, and Linux features header bars. Chapter 22 introduces Native GUI's Capability Matrix: querying runtime platform capabilities, graceful feature degradation, and maintaining a strict contract where unsupported features fail fast and visibly rather than silently misbehaving."
    },
    23: {
        "file": "book/part-3-backends/ch-23-porting-a-widget.md",
        "img": "ch23-1792464163434-bd8480e0.jpg",
        "title": "Reconstructing the Fallen",
        "story": "In the crumbling tiers of an ancient amphitheater bathed in twin-moon twilight, a cloaked woman raises a green lantern over the shattered marble torso of a classical monument. Below on the stone steps, a weary adventurer sits beside an antique revolver, a broken hourglass leaking violet sand, and scattered maps, preparing to reconstruct the fractured stone piece by piece.",
        "engineering": "When a new control is added to Native GUI—such as a DatePicker, Slider, or ProgressBar—it must be implemented across all backends. Chapter 23 provides a step-by-step masterclass in porting a widget: defining the `WidgetKind` variant and spec, writing the Mock backend implementation, creating the Win32 `HWND` control, building the GTK4 widget, and wiring the macOS Cocoa view."
    },
    24: {
        "file": "book/part-4-quality/ch-24-test-matrix.md",
        "img": "ch24-1792464183773-b68a4197.jpg",
        "title": "The Last Witness",
        "story": "Rain lashes violently across a rooftop terrace as jagged lightning fractures the midnight sky over a soot-stained industrial city. A detective grips a waterlogged telegram: \"IT ENDS TONIGHT. - STOP - YOU WERE WARNED\". At his feet on the wet flagstones lie a briefcase of dossiers, a shattered pocket watch, and a spent brass casing. He finally understands what was meant by \"the last witness.\"",
        "engineering": "Software stability is proven only under the relentless storm of automated testing. Chapter 24 details Native GUI's multi-layered Test Matrix: Level 0 unit tests, Level 1 backend contract tests, Level 2 cross-platform integration tests, Level 3 headless visual assertions, and Level 4 end-to-end stress tests—guaranteeing zero regressions across all OS targets."
    },
    25: {
        "file": "book/part-4-quality/ch-25-screenshots-visual-qa.md",
        "img": "ch25-1792464196550-8c92993c.jpg",
        "title": "The Frozen Vow",
        "story": "At the crest of a frost-bound ridge, an ancient stone arch carved with glowing golden runes frames a wintry valley. A red-haired traveler rests her hand upon the icy pillar as three hooded figures with lanterns approach through the mist. Beside her on a fallen runestone, an ominous warning glows in violet: \"What was sworn shall be unmade.\"",
        "engineering": "Unit tests cannot detect that a button is clipped by two pixels or rendered with the wrong font color. Chapter 25 covers automated visual QA and screenshot regression testing: capturing serialized framebuffers across Windows, Linux, and macOS, comparing them against golden baseline snapshots, and flagging visual drift before code merges."
    },
    26: {
        "file": "book/part-4-quality/ch-26-performance.md",
        "img": "ch26-1792464206453-fb2313ea.jpg",
        "title": "The Silent Chime",
        "story": "High on a timber overlook above a fog-covered graveyard, an ancient stone belfry holds an enormous bronze church bell. A jagged hole breaks through its side, and icicles hang from its lip. A solitary traveler rests a hand against the cold metal, waiting for the dawn when its resonant chime will ring out across the valley without friction or dissonance.",
        "engineering": "A GUI that drops frames or consumes gigabytes of memory is a broken bell—it stutters and jars the user. Chapter 26 presents the performance architecture of Native GUI: sub-millisecond event dispatching, zero-allocation layout algorithms, cache-friendly flat tree storage, and empirical benchmarks comparing memory footprint and startup times against Electron and Tauri."
    },
    27: {
        "file": "book/part-4-quality/ch-27-pitfalls-field-guide.md",
        "img": "ch27-1792464223787-7347eac9.jpg",
        "title": "The Court of Unintended Consequences",
        "story": "A lone figure ascends cracked marble steps toward an eerie nocturnal courtroom, carrying a broadsheet stamped \"VERDICT\" in crimson wax. Above the colonnade, massive unbalanced scales hang precarious in the dark, while through arched windows the glowing eyes of twenty-seven silent witnesses observe. Scattered on the steps lie a bloodstained glove, a pocket watch, and warning broadsheets.",
        "engineering": "Writing cross-platform GUI code is fraught with treacherous pitfalls: reentrancy deadlocks during modal loops, coordinate origin differences (top-left on Windows vs bottom-left on Cocoa), DPI scaling rounding errors, and thread-affinity violations. Chapter 27 is an adversarial field guide cataloging the most dangerous bugs and how to prevent them."
    },
    28: {
        "file": "book/part-4-quality/ch-28-advanced-controls.md",
        "img": "ch28-1792464233577-dce27ba6.jpg",
        "title": "The Frontier of Understanding",
        "story": "By an open window looking out on rain-slicked cobbles and flickering gas lamps, a woman with braided silver hair writes in her journal: \"I finally understand why you left.\" On the wooden desk, bundles of tied letters, burnt correspondence, and a portrait marked \"RETURN TO SENDER\" bear testimony to a long, hard-won journey from raw experience to mature clarity.",
        "engineering": "Real-world desktop applications require more than simple buttons and labels. Chapter 28 explores Native GUI's advanced controls: date pickers, virtualized tree views, splitters, tabbed containers, and rich text editors—examining how to wrap platform-specific native controls while exposing a consistent, ergonomic Rust API."
    },
    29: {
        "file": "book/part-5-case-studies/ch-29-file-manager.md",
        "img": "ch29-1792464250107-9a05bf93.jpg",
        "title": "The Exchange of Domains",
        "story": "In a stone-walled tower room adorned with castle tapestries, two figures sit opposite each other across a broad wooden table. A woman in an emerald cloak embroidered with ravens studies a treaty, while a scarred gentleman offers a glass vial of glowing purple elixir. Between them lies a map partitioned into colored domains, charting the careful custody and transfer of precious artifacts.",
        "engineering": "A file manager is the canonical dual-pane desktop application. Chapter 29 breaks down the architecture of building a complete native file manager: dual directory panes, async filesystem scanning, tree navigation, file metadata inspection, drag-and-drop operations, and clipboard file handling—all using native controls."
    },
    30: {
        "file": "book/part-5-case-studies/ch-30-paint-app.md",
        "img": "ch30-1792464270257-68f8159f.jpg",
        "title": "The Stroke of Light",
        "story": "Beneath a blood-red lunar eclipse framed by a gothic window, a cloaked guardian drags the tip of a broadsword across cracked stone flagstones. From the blade's point bursts a brilliant golden vector of light, parting a swirling river of deep cosmic blue paint. Spectral smoke figures shield their eyes in awe as pure artistic color erupts through the dark stone.",
        "engineering": "Building a paint application tests every aspect of a GUI toolkit's rendering and input capabilities. Chapter 30 walks through implementing a native raster and vector paint tool: capturing pointer motion at high polling rates, drawing smooth antialiased strokes on a hardware-accelerated canvas, managing undo/redo stacks, and exporting finished canvases to PNG."
    },
    31: {
        "file": "book/part-5-case-studies/ch-31-photo-gallery.md",
        "img": "ch31-1792464280802-fbd74611.jpg",
        "title": "The Gallery of Truth",
        "story": "In the pouring rain outside a classical civic hall, an impassioned confrontation erupts across the wet cobbles. A sister in a dark habit holding a document faces a furious magistrate who clutches a legal tome marked \"31\". Scattered between them across the stones lie photographic portraits and case files, their stark monochrome images capturing incontrovertible proof that defies denial.",
        "engineering": "Photo galleries require handling massive collections of images without running out of RAM or dropping below 60 FPS. Chapter 31 explores building a photo gallery in Native GUI: background thread thumbnail generation, LRU image caching, virtualized grid layouts, metadata parsing (EXIF), and smooth responsive resizing."
    },
    32: {
        "file": "book/part-5-case-studies/ch-32-wysiwyg-builder.md",
        "img": "ch32-1792464294291-3aca3906.jpg",
        "title": "The Well of Echoes",
        "story": "Leaning over the stone parapet of an ancient cistern under a crescent moon, a surveyor lowers a lantern into the void. Plumes of luminous white vapor spiral upward, shaping themselves into ethereal human forms whispering that \"the echo remembers.\" On the wall behind him, his shadow stretches out in synchronized gesture, mirroring every stroke of the open technical sketchbook at his feet.",
        "engineering": "A WYSIWYG (What You See Is What You Get) builder is a visual tool that inspects and mutates live UI trees. Chapter 32 breaks down the design of a visual UI designer: rendering live widget previews, hit-testing components for drag-and-drop rearrangement, property inspector panels, and bidirectional synchronization between visual trees and emitted Rust source code."
    },
    33: {
        "file": "book/part-5-case-studies/ch-33-migrating-from-webviews.md",
        "img": "ch33-1792464314974-f4680d62.jpg",
        "title": "The Looming Shadows",
        "story": "At a candle-lit circular table, three mortal leaders—a matriarch in feathered mantle, a battle-weary soldier, and a young scout—pour over open grimoires and treaties. Looming directly behind their chairs are two massive, horned shadow beasts with hollow eyes, resting heavy skeletal claws upon the chair backs in a silent reminder of the monstrous pacts of the past.",
        "engineering": "Developers migrating from Electron or heavy webview frameworks often feel trapped by the enormous memory footprints, multi-process bloat, and translation overhead of embedded browsers. Chapter 33 is a battle-tested roadmap for breaking free from webview monstrosities: replacing HTML/CSS with native widgets, translating JavaScript state stores to idiomatic Rust models, and achieving orders-of-magnitude faster performance."
    },
    34: {
        "file": "book/part-6-contributing-and-future/ch-34-working-in-the-repo.md",
        "img": "ch34-1792464323997-e464e59d.jpg",
        "title": "The Assembly by the Lake",
        "story": "Beside a tranquil lake where a classical rotunda temple stands half-submerged in the evening tide, a fellowship of cloaked architects gathers in council. Spread out before them on the shoreline is an intricate map of branching river channels. Nearby on a pillar marked \"34\", an hourglass, a seal, and an iron key mark where collective bargains are struck beneath indifferent stars.",
        "engineering": "Contributing to a massive native GUI monorepo requires rigorous workflow discipline. Chapter 34 guides contributors through the Native GUI repository: workspace crate layout, automated hygiene checks (`check_all.py`), running the comprehensive test matrix, maintaining documentation invariants, and collaborating with autonomous subagents during concurrent dispatch cycles."
    },
    35: {
        "file": "book/part-6-contributing-and-future/ch-35-road-ahead.md",
        "img": "ch35-1792464338682-da4b914f.jpg",
        "title": "The Unclaimed Throne",
        "story": "In the crumbling hall of an ancient sanctuary beneath shattered stained-glass portraits of departed kings, a cloaked seeker reaches out toward a thorn-encircled silver crown resting upon a velvet throne. Beside the dais lie a broken sword and an ancient treaty scroll, while an inscription in the margin solemnly warns: \"It remembers every head it failed.\"",
        "engineering": "The desktop GUI landscape is littered with fallen giants—MFC, Motif, Swing, WPF, and abandoned custom toolkits. Chapter 35 maps out the future of Native GUI toward v1.0 and beyond: multi-window support, mobile and tablet targets, internationalization, and solidifying a truly native, lightweight, and modern standard for cross-platform desktop development in Rust."
    },
    36: {
        "file": "book/part-2-building-applications/ch-36-packaging-and-shipping.md",
        "img": "ch36-1792464351107-cacea21e.jpg",
        "title": "The Packaged Legacy",
        "story": "In a cozy, wood-paneled attic lit by the warm glow of an oil lamp, an author reviews an open manuscript while neatly bound packages tied with string rest in orderly stacks on either side. Through the skylight, the moon illuminates a distant hill, while upon the desk, keys, letters, and wax seals signify that the work has been bundled, sealed, and prepared for shipment into the wide world.",
        "engineering": "Writing software is only half the battle; getting it into users' hands safely is the other half. Chapter 36 covers packaging and shipping Native GUI applications: building Windows MSIX and standalone installers, creating signed and notarized macOS `.app` bundles and DMGs, packaging Linux Flatpaks and AppImages, and setting up reproducible CI release workflows."
    },
    37: {
        "file": "book/part-2-building-applications/ch-37-accessibility.md",
        "img": "ch37-1792464368952-5ef78a56.jpg",
        "title": "The Chorus of Voices",
        "story": "Standing upon the stone flagstones of a ruined classical amphitheater at sunset, a traveler in a green cloak cups her ear to catch the melodic strains of a ghostly choir. Translucent hooded spirits sing with open oval mouths, their musical notes floating upward into the twilight. Deprived of clear vision in the fading dusk, she navigates the space guided entirely by the clear voices of the choir.",
        "engineering": "Accessibility is not an optional afterthought; it is fundamental to the native contract. When assistive technologies (screen readers, voice control) inspect an application, they rely on semantic trees rather than raw pixels. Chapter 37 explores Native GUI's accessibility architecture: mapping widgets to Microsoft UI Automation on Windows, NSAccessibility on macOS, and AT-SPI on Linux."
    },
    38: {
        "file": "book/part-4-quality/ch-38-debugging-and-diagnostics.md",
        "img": "ch38-1792464386502-488ad6e8.jpg",
        "title": "The Inquest",
        "story": "Around an ancient council table in a vaulted stone chamber, three investigators conduct an intense inquest. A wounded officer with an eye patch points an accusatory finger at an empty chair, while a sorceress stamps official document #338. On the table, a bleeding mask, an overturned chalice spilling wine into a hangman's miniature noose, and a green candle declare: \"No one leaves until the debt is named.\"",
        "engineering": "When native crashes, memory leaks, or layout glitches occur, developers cannot rely on web browser developer consoles. Chapter 38 covers native debugging and diagnostics: using WinDbg, LLDB, and Valgrind, enabling Native GUI's internal debug logging, tracing window message cascades, and pinpointing memory and layout anomalies down to the exact line of code."
    },
    39: {
        "file": "book/part-3-backends/ch-39-error-handling.md",
        "img": "ch39-1792464395628-479ee707.jpg",
        "title": "The Broken Seal",
        "story": "Deep within a vaulted stone crypt beneath a circular constellation rose window, a hooded seeker touches a cracked floor medallion pulsing with luminous violet energy. In the alcove shadows behind her, the dark silhouette of a magistrate in a powdered judicial wig watches with glowing eyes. On the stones lie an overturned chalice, an iron key, and scattered pages recording past judgments.",
        "engineering": "Native GUI rejects panicking or silent failure when interacting with host platform APIs. Chapter 39 details the comprehensive `GuiError` taxonomy: fail-closed semantics, strongly typed error variants (`WindowCreationFailed`, `BackendNotAvailable`, `WidgetNotFound`), and ensuring that all OS-level error codes (such as Win32 `GetLastError()` or POSIX errors) are cleanly mapped into idiomatic Rust `Result`s."
    },
    40: {
        "file": "book/part-4-quality/ch-40-security-considerations.md",
        "img": "ch40-1792464426731-0fa0f3a4.jpg",
        "title": "The Fortress of Secrets",
        "story": "In a secluded attic room under the evening sky, an intelligence operative writes in an encrypted journal, holding a confidential dispatch securely against her chest. On the wall behind her, a map of Europe is crisscrossed with red yarn linking critical nodes. Beside a cracked window looking out over the city rooftops, a suitcase of classified papers and a ticking pocket watch stand vigilant against intrusion.",
        "engineering": "Desktop applications interact directly with sensitive user resources—files, clipboards, processes, and network sockets. Chapter 40 examines security in Native GUI: process sandboxing (Windows AppContainer, macOS Sandbox), preventing clipboard injection attacks, sanitizing file dialog paths, defending against DLL hijacking, and eliminating memory vulnerabilities through Rust's type system."
    },
    41: {
        "file": "book/part-3-backends/ch-41-wasm-and-tui.md",
        "img": "ch41-1792464477455-2d6ed7ce.jpg",
        "title": "The Roots of the World Tree",
        "story": "Around a council table in a stone chamber, delegates study an open codex illustrating the vast roots and canopy of the World Tree. Through an arched window under a crescent moon, the ancient tree itself glows with emerald light from within its hollow trunk. On the wooden board lie an hourglass, burned candles, keys, and maps, while the margin inscription observes: \"They agreed but the tree remembers. No one leaves with both hands empty.\"",
        "engineering": "Although Native GUI is built for desktop operating systems, its architecture extends far beyond traditional desktop windows. Chapter 41 explores taking the Native GUI contract to WebAssembly via the browser DOM (`native-gui-web`) and terminal emulators via ANSI text surfaces (`native-gui-tui`), demonstrating how the same widget tree and event semantics can flourish across entirely different environments."
    }
}

def process_chapter(ch_num, data):
    file_path = data["file"]
    if not os.path.exists(file_path):
        print(f"ERROR: {file_path} does not exist!")
        return False
    
    with open(file_path, "r", encoding="utf-8") as f:
        content = f.read()

    # The block we want to insert
    img_tag = f"![Chapter {ch_num} Illustration](../media/{data['img']})"
    quote_block = (
        f"{img_tag}\n\n"
        f"> **{data['title']}**  \n"
        f"> *{data['story']}*\n"
        f">\n"
        f"> **The Engineering Reality**  \n"
        f"> {data['engineering']}"
    )

    # Check if illustration is already present
    pattern = re.compile(
        r'(!\[Chapter \d+ Illustration\]\(\.\./media/[^\)]+\)\s*\n\s*> \*\*[^\n]+\*\*[\s\S]*?> [^\n]+(?:\n\n|\n(?=[A-Z#])))',
        re.MULTILINE
    )

    if pattern.search(content):
        # Replace existing block
        new_content = pattern.sub(quote_block, content, count=1)
    else:
        # Insert after the main chapter header (# Chapter N ...)
        header_match = re.search(r'^(# Chapter \d+ [^\n]+)\n+', content, re.MULTILINE)
        if not header_match:
            print(f"ERROR: Could not find '# Chapter {ch_num}' header in {file_path}")
            return False
        header_end = header_match.end()
        new_content = content[:header_end] + quote_block + "\n\n" + content[header_end:].lstrip("\n")

    with open(file_path, "w", encoding="utf-8", newline="\n") as f:
        f.write(new_content)

    print(f"Updated Chapter {ch_num:02d}: {file_path}")
    return True

def main():
    print(f"Processing {len(CHAPTER_DATA)} chapters...")
    success = 0
    for ch_num in sorted(CHAPTER_DATA.keys()):
        if process_chapter(ch_num, CHAPTER_DATA[ch_num]):
            success += 1
    print(f"Successfully processed {success}/{len(CHAPTER_DATA)} chapters.")

if __name__ == "__main__":
    main()

