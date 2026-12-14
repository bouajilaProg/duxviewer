# DuxViewer — Settings Feature Backlog

**Epic:** Application settings and personalization

## 1. Settings UI — High priority

- Add a dedicated Settings menu between View and Help.
- Redesign the settings modal to match the existing design system.
- Add sidebar-based category navigation.
- Add Apply and Cancel buttons.
- Persist settings locally across application restarts.
- Add a reset-to-defaults option.
- Ensure the settings modal adapts to the active theme.

## 2. General — High priority

- Restore previously opened documents on startup.
- Remember the last viewed page for each document.
- Configure document opening behavior (current tab, new tab or new window).
- Configure whether to open a welcome screen on startup.
- Remember window size and position.

## 3. Reading — High priority

- Configure default zoom level.
- Configure default fitting mode (Fit width, Fit page or Actual size).
- Remember zoom level per document.
- Configure continuous or single-page scrolling.
- Configure scrolling speed.
- Configure default page layout.
- Configure spacing between pages.
- Automatically crop empty page margins.

## 4. Shortcuts — Medium priority

- Enable or disable arrow-key page navigation.
- Display all available keyboard shortcuts.
- Support customizable keyboard shortcuts.
- Detect conflicting keyboard shortcuts.
- Restore default keyboard shortcuts.

## 5. Privacy — Medium priority

- Enable or disable recent file history.
- Configure the maximum number of recent files.
- Clear recent file history.
- Clear saved document reading positions.
- Clear session history.
- Automatically clear history on exit.
- Add a private reading mode that does not save document history.

## Release roadmap

### Release 1 — Settings foundation

- [#15 Add a dedicated Settings dialog](https://github.com/bouajilaProg/duxviewer/issues/15)
- [#16 Persist preferences and configure arrow-key page navigation](https://github.com/bouajilaProg/duxviewer/issues/16)

### Release 2 — Startup and reading

- [#17 Restore sessions and configure startup behavior](https://github.com/bouajilaProg/duxviewer/issues/17)
- [#18 Add reading preferences and remember per-document state](https://github.com/bouajilaProg/duxviewer/issues/18)

### Release 3 — Shortcuts and privacy

- [#19 Add a keyboard shortcut editor](https://github.com/bouajilaProg/duxviewer/issues/19)
- [#20 Add history controls and private reading](https://github.com/bouajilaProg/duxviewer/issues/20)

## Could do

These ideas have no target release.

### Rendering and cache controls

- Configure page cache size.
- Configure memory usage limits.
- Enable or disable page pre-rendering.
- Configure the number of pages pre-rendered.
- Configure rendering quality.
- Configure hardware acceleration, if supported.
- Clear rendering cache.

### Diagnostics and settings management

- Configure logging level.
- Configure log retention.
- Open logs directory.
- Clear application logs.
- Export application settings.
- Import application settings.
- Reset all application settings.

**Total: 46 backlog items (32 planned, 14 could do).**

Themes should remain under View, and empty settings categories should stay hidden until their features are implemented.
