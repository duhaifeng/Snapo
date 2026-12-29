# Double-modifier shortcuts

Date: 2026-12-24

## Goal

Configurable shortcuts keep the current combination keys, and also accept a double tap of one modifier: Shift, Alt, Ctrl, and on macOS also Cmd. A screenshot shortcut set to a double tap still starts a capture while another app is in front.

## Binding model

Each binding is one of:

- Combination: optional Ctrl/Cmd, Alt, Shift, plus one letter, digit, `=` or `-`. Same as today.
- Double tap: the same modifier pressed twice within 400 ms.

`settings.json` keeps the current chord object. A new optional `double` field (`"Shift"`, `"Alt"`, `"Ctrl"`, `"Cmd"`) marks a double tap. Old files without `double` still load as combination keys. Defaults stay unchanged; screenshot stays Alt+A.

Left and right keys of the same modifier count as the same tap. On Linux, Ctrl is stored as `Ctrl`. On macOS, Control is `Ctrl` and Command is `Cmd`.

Display uses two keycaps, for example `Shift` `Shift`. Combination labels stay as they are.

Assigning a binding that another action already uses is still rejected.

## Recording

Click Change, then:

- A letter or digit, with or without modifiers, saves a combination immediately, as today.
- The first clean modifier press waits.
- The same modifier pressed again within 400 ms saves a double tap.
- Escape cancels.
- A lone modifier is not a valid shortcut; the row stays in capture until a valid shortcut or Escape.
- If another key arrives after the first modifier, that press is a combination, not a double tap.

## Matching in the editor

The editor watches modifier presses while Snapo is handling keys. A double tap fires the matching action. A modifier used as part of a combination does not fire a double tap. After 400 ms the first tap expires.

While settings is recording a shortcut, editor actions do not fire.

## Global screenshot shortcut

- Combination screenshot shortcuts still register with the existing system hotkey.
- A double-tap screenshot shortcut unregisters that hotkey and listens for the two modifier presses globally.
- The settings panel still reports whether the global shortcut is actually live.
- Tests do not open a real global listener.
- If the platform cannot listen, the panel says the global shortcut is unavailable.

Linux listening uses the X11 keymap. Snapo already prefers XWayland when `DISPLAY` is set. macOS listening uses the session key state and needs Accessibility permission, same class of permission the app already asks for.

## Out of scope

- Double tap of letters or other non-modifier keys
- Sequences of different keys
- Changing default shortcuts
- Making every shortcut global

## Testing

- Load an old combination-only settings object
- Label and assign a double tap
- Reject a duplicate double tap
- Record Shift Shift in settings
- Double Shift switches a tool bound to it
- Shift then A does not fire a double-tap binding
- A second tap after 400 ms does not fire
- Combination shortcuts still work
