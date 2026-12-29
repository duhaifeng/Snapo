# Double-modifier shortcuts Implementation Plan

> **For agentic workers:** Implement task-by-task with TDD. Steps use checkbox syntax.

**Goal:** Let Snapo shortcuts keep combination keys and also accept a double tap of Shift, Alt, Ctrl, or Cmd.

**Architecture:** Extend `Chord` with an optional `double` field. A `TapWatch` turns modifier press edges into a completed double tap. The editor records and matches through that watch. A double-tap screenshot shortcut uses a global modifier listener; combination screenshot shortcuts keep `global-hotkey`.

**Tech Stack:** Rust, egui 0.37, existing `global-hotkey`, X11 keymap on Linux, session key state on macOS.

## Global Constraints

- Combination shortcuts keep current labels and matching.
- Double tap window is 400 ms.
- Defaults stay unchanged.
- Tests must not register a real global listener.
- Do not commit unless asked.

---

### Task 1: Chord model

**Files:**
- Modify: `app/src/shortcuts.rs`
- Test: `app/src/shortcuts.rs`

- [ ] Write failing tests for label, assign, duplicate, old JSON load, `to_global` rejection
- [ ] Run `cargo test --offline --bin snapo double_ -- --nocapture` and confirm fail
- [ ] Add `double` to `Chord`, constructors, label/parts, assign, load default
- [ ] Re-run tests and confirm pass

### Task 2: TapWatch

**Files:**
- Modify: `app/src/shortcuts.rs`

- [ ] Write failing tests: two Shift presses fire; Shift then another key does not; timeout does not; left then right Shift fires
- [ ] Implement `TapWatch`
- [ ] Re-run tests

### Task 3: Record and match in the editor

**Files:**
- Modify: `app/src/state.rs`, `app/src/state/capture.rs`, `app/src/ui/shell/settings.rs`, `app/src/i18n.rs`
- Test: `app/src/flows.rs`

- [ ] Write failing tests: record Shift Shift; double Shift selects the bound tool; Shift+A does not; Alt+A still starts the shot path
- [ ] Feed `TapWatch` from egui input, record double taps, match bindings
- [ ] Update the settings hint
- [ ] Re-run tests

### Task 4: Global screenshot double tap

**Files:**
- Modify: `app/src/menu_bar.rs`, `app/Cargo.toml`
- Create: `app/src/mod_listen.rs`

- [ ] Combination shot still uses `global-hotkey`
- [ ] Double-tap shot unregisters the combo hotkey and polls modifier state when Snapo is not focused
- [ ] Tests skip the real listener
- [ ] Panel note stays honest

### Task 5: Verify

- [ ] Run `cargo test --offline --bin snapo`
- [ ] Confirm existing shortcut tests still pass
