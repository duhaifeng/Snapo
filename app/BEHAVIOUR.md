# Snapo behaviour

Checked with `cargo test --offline --bin snapo` (58 tests, no warnings) on this machine. A feature is "verified" only when a test or a run in this session exercised it. Anything else is listed as missing or not verifiable here.

| Feature | Verified by | Still missing |
|---|---|---|
| Click a toolbar tool, drag a shape, shape exists and stays selected | `drawing_selects_resizes_and_undoes` | — |
| Drag a corner handle and the shape gets wider | `drawing_selects_resizes_and_undoes`. In the real app an arrow showed a handle on each end and one on the shaft, not a box of eight | Callout tail, corner-radius handle |
| Delete removes it; undo brings it back; redo restores the wider size | `drawing_selects_resizes_and_undoes` | — |
| Type into a text object; Escape commits; a double click edits again | `typing_edits_the_text_object`, `pen_steps_text_fill_and_crop` | — |
| A colour swatch changes the selected object; hex and the eyedropper do too | `colour_change_updates_the_selected_object`, `shadow_quick_style_and_colour_picker` | — |
| Command-wheel zooms; Library tab keeps the document; menu zoom-in uses the same command | `zoom_and_library_keep_the_document`, `menu_commands_follow_the_same_path_as_shortcuts` | Pinch on a real trackpad |
| Undo stack on the model | `undo_restores_the_previous_marks` | — |
| Moving a mark moves every corner | `translate_moves_every_corner` | — |
| Arrow control point stays in the known range | `control_point_stays_inside_the_known_range` | On-screen bend handle |
| Corner inset uses half the short side | `corner_inset_uses_half_the_short_side` | — |
| Label font shrinks to fit a small box | `font_fit_shrinks_when_the_box_is_small`. Canvas and export share one vector raster (`hello_export_matches_the_canvas_raster`) | — |
| Flatten keeps the picture size | `flatten_keeps_the_picture_size` | — |
| Saved PNG starts with the PNG signature | `png_bytes_start_with_the_png_signature` | — |
| Flood fill stops at a different colour; the Tolerance slider is its own control and a wider value crosses a near colour | `flood_fill_stops_at_a_different_color`, `pen_steps_text_fill_and_crop` | — |
| Crop waits for Enter, then keeps the chosen pixels; thirds lines are drawn while the crop is pending | `pen_steps_text_fill_and_crop`, `crop_keeps_the_chosen_pixels` | — |
| Stitch drops a known overlap and leaves an unchanged frame alone | `stitch_drops_a_known_overlap`, `an_unchanged_frame_does_not_grow_the_picture`, sticky header, scrollbar, short-step, and `a_skipped_row_decoy_does_not_beat_the_true_shift` | A real panorama is 610×4331. Wide bands follow the source order. Joins still leave short slivers; that picture was not taken again this session |
| Unrelated frames are not forced to overlap | `unrelated_frames_are_not_forced_to_overlap` | Repeated header/footer on a real page |
| `--screenshot` writes the editor window | Run of `snapo --screenshot` in this session. The blank editor is 2330×1398 and the mean absolute difference against both reference pictures is 5.44 | The application name on the system menu is Snapo, not the original product name |
| `--script` replays JSON steps then screenshots | Ran `tests/scripts/three-marks.json` with `--screenshot shots/script.png`. The picture shows a rectangle, an arrow and a text note | — |
| Vector marks, texture uploaded only when pixels or the filter change | `ensure_tex` still keys off `image_gen`. Effect patches are cached per object | — |
| 5120×2880 headless bench, 300 frames | `snapo --bench` in release printed `avg_ms=3.95` `p95_ms=4.44` | — |
| Repaint while overlay, scroll or video is active | The recording window and the scroll toast both updated while the job ran | — |
| Capture hides the editor, then focuses it again | The real window was moved off the display, then a region of a bright document came back as 800×560 @2x. Compared with a screen crop of that same region, the mean absolute difference was 0.00 | The menu bar and Dock stay outside the dimmed area, because the system keeps a window inside the visible frame |
| Blank capture explains Screen Recording permission | `permission_hint` is shown from the overlay | Permission dialog itself is not verifiable here |
| Scrolling capture | Manual Snagit-style flow. Region is streamed at ~20 fps via ScreenCaptureKit on macOS (region-only fallback elsewhere); keyframes are kept while scrolling and stitched once on Done. Stitch keeps full width, ignores sticky chrome once, recovers from scroll-back, and records unrecovered fast-scroll gaps (`stitch_*`, `collector_*`, `a_scrolling_capture_waits_for_the_user_and_finishes_on_done`) | Live ScreenCaptureKit watch-and-stitch was not re-run against a real Cursor chat after this change. Extremely fast continuous scrolling can still leave a recorded gap |
| Video record bar, movie file, editor | Timeline trim, split, ripple, undo, countdown timing and a typed width are tested. A real take is written up under "Real app, video" | The cursor switch does not keep the pointer out of a video on this Mac. Microphone and system audio stay off. The countdown disc was not caught in a picture this session |
| Global hotkey while another app is in front | TextEdit was activated, then Cmd+Shift+S. The Capture panel opened and Snapo came forward. Escape hid the panel | — |
| File, Edit, View, Image, Tools, Window and Help call the same commands as the shortcuts | `menu_commands_follow_the_same_path_as_shortcuts` drives `perform`. In the real app, View → Zoom In changed the status from 72% to 79% | — |
| Align, distribute, bring forward/back, lock, group, ungroup, paste at an offset, on a multi-selection, from the right-click menu | `align_distribute_stack_lock_group_and_paste` | — |
| Shadow offset, blur, opacity and colour on the selected object, in the export; Quick Styles saved to disk | `shadow_quick_style_and_colour_picker` | — |
| Blur changes pixels inside the region and leaves the outside untouched. Pixelate, spotlight, magnify and highlight change the export the same way | `blur_changes_pixels_inside_the_region_only`, `pixelate_spotlight_magnify_and_highlight_change_the_export` | — |
| Pen smoothing, step renumber after delete | `pen_steps_text_fill_and_crop` | — |
| Several documents, a tab to switch, unsaved-changes prompt, sidecar JSON reloads editable marks | `documents_prompt_and_sidecar_roundtrip` | — |

## Real app, this session

The checks below were done by driving the running window, not by reading the code.

1. Capture. The editor left the screen. The dim overlay showed the desktop, including a bright document, with a crosshair. Dragging a 400×280 point region and pressing Enter opened a document that read 800×560 @2x. A screen crop of that same region, taken while our windows were out of the way, matched the saved picture with mean absolute difference 0.00. On this machine the helper reports one display, 2304×1296 points, and the overlay window covered that display's visible frame (2304×1178 at y=62). A second display was not connected, so selection on another screen was not seen.
2. Fast drag. A quick arrow went from the press point to the release point. No drag frame was logged above 16 ms. The harness test `fast_drag_starts_where_the_button_went_down` delivers the whole stroke in one frame.
3. Toast. After Cmd+Z the bar read "Undid the last change." About three seconds later the bar was gone. Shift+Cmd+Z put the word back.
4. Text. A click created an empty box. Typing produced "Hello", not "NoteHello". Escape left the block letters HELLO with no thick red frame. Copy Flattened produced an 800×560 picture of the same arrow, rectangle and HELLO, without the selection handles.
5. The drawing tool stayed. After the arrow, the bottom button still read "Select All (Arrow)". Escape then switched it to Move.
6. The selected arrow showed a handle on each end and one on the shaft. The text box showed the eight resize handles.
7. Recent. The synthetic blank and the earlier picture of our own capture panel were removed from the library. The person's 20:59 capture stayed. Library then listed that capture plus the documents made in this session, each with a readable thumbnail. A missing file is dropped by `library_drops_a_missing_picture_and_tests_avoid_the_user_folder`, and the tests use a temporary directory.
8. The Capture panel is its own always-on-top window, 300×462, and it can be closed. Capture still runs while the editor is off-screen.
9. Library, Assets, the More menu and the zoom menu all opened and showed their items. View → Zoom In changed 72% to 79%.

## Real app, icons and capture panel

The toolbar icons are a font, one weight and one box, with 11 px labels. They no longer look hand-drawn. Next to the studied editor, the toolbar is the same row of tools; the blue button says Export, and the quick-style tile is a red arrow with a small plus, which is plainer than the studied tile.

The capture panel is a borderless rounded strip at the top centre (this display put it at x=820, y=62, 664×170). Three modes, switches, dropdowns, a red Capture button, Presets, Open Editor and a gear. Image mode shows Selection, Effects and Share with a gear beside Selection. Video mode shows the same kind of rows, and Camera, Screen draw, Microphone and System audio stay off with a reason. Escape hides the panel. The shortcut under the button reads Shift Cmd S and sits close to the last switch; that is the tightest spot on the panel.

## Real app, the items that had not been run

1. Text. With the Text tool, typing produced the word Hello in mixed case inside a box on the checker. It was not block capitals.
2. Callout. A drag produced a pale rounded balloon with a thin outline, a tail, and the word Note inside.
3. The Capture panel hid when Escape was pressed, and the editor was the only window left.
4. Library delete-undo was not clicked in this session. The harness test `deleting_a_library_item_can_be_undone` moves a throwaway item to trash and restores it. The two pictures that were already in the library were left in place. Test captures made this session were removed afterwards.
5. Recent. After Hello was typed, the open document's thumbnail in the tray showed the new mark without a separate save.
6. Blur. The harness test `blur_on_noise_changes_only_the_inside` changes a noisy picture inside the region only. In the window, a blur rectangle was drawn across the balloon, and the smeared pixels were not separately readable in that shot.
7. Scrolling capture. Preview was opened on a tall page with a number every 200 points, and Scrolling was selected. The first attempts glued a second copy of the page under the first (the numbers jumped from 3200 back to 400) because the scroll helper failed and the next frame was still joined on. After the fix, the toast read "Scrolling needs the Python Quartz module, and it is not installed, so the panorama stops after the first picture." The document was 1100×640, one view of the numbers from 600 to 2000, with no second copy. A full-height panorama was not produced in that attempt. A later one, 610×4331, is written up under Real app, video.
8. Video. The record controls were their own window at the top right, titled Recording, showing 8.0s, Pause, Stop, and the sentence that microphone and system audio are not mixed in. Stopping saved a GIF. One take was 49 identical frames of a still area. A second take, while the pointer moved, was 76 frames, 800×600, 100 ms apart, and 73 frames differed from the first. ffmpeg is not on this Mac, so no MP4.
9. Hotkey. TextEdit was the front application. Cmd+Shift+S opened the Capture panel. Escape closed it.
10. Timing. The document window was listed within a second of launch. Opening the panel and the overlay was about a second, most of that the driver's own click. The headless 5120×2880 bench from the earlier release run is still avg 3.95 ms, p95 4.44 ms. A live drag on a 5K window was not timed in this session.

## This session

The capture panel measured 664×170. All-in-one, Image and Video were each photographed. The record control is a red disc labelled Capture, with three small key chips under it. Switches on the all-in-one page sit in a narrower column beside the labels. Video mode still packs two columns of menus into that height, and the gear beside Selection is tight against the menu. Camera, screen draw, microphone and system audio stay off, with a reason on the control.

The video checks are in the next section. The Paper theme was photographed at the default window size. A scrolling panorama was produced. The countdown disc was not caught in a picture this session.

## Real app, video

These numbers are from the running window and from the media helper on the file it wrote.

The chips under Capture are a command glyph, an upward arrow, and the letter S. They are not empty boxes. `every_icon_glyph_exists_in_the_bundled_font` checks the bundled icon font for every icon.

After Enter, a dark rounded bar sat under the selection. It showed Open editor, a red record button, the cursor switch on, camera, speaker and microphone switches off, width and height fields, a still-image button, reset and close. One selection read 420 × 380. A later one read 402 × 307. The page stayed visible inside a blue outline. Microphone and system audio stay off. This build does not open a microphone and does not ask the screen recorder for system audio. The tooltip text was not read off the screen.

On a later selection the width field showed 380. Clicking it and typing 360 replaced the number with 360 and drew a blue border on that field. The selection's right edge moved from about screen x 520 to screen x 502, with the left edge near 137, so the width followed the typed number. The height field stayed 320. Typing 360 and then 300, and recording that selection, wrote a file the helper read as 360×300, duration 7.005 seconds, avc1, about 58 fps, audio none. The rectangle the fields edit is the rectangle handed to the recorder. An earlier file from the same evening was still 380×320. That was before this path.

Half a second after Record, earlier in the evening, a large white 3 sat in a dark disc and the window also showed a dark square behind the circle. This session the same centre of the selection, photographed about half a second after Record, showed only the page colour. No disc and no digit were in that picture. The countdown window now asks to be transparent on every frame and paints an opaque dark circle. That later build was not caught on camera.

A recording of the tall banded Preview page wrote an mp4. The helper reported codec avc1, container mp4, 840×760, duration 9.028 seconds, about 58 fps, audio none. The on-screen timer read 00:09, and the only segment had the same duration, so the file matches the timer. A pause click did not create a second segment, so a pause was not excluded. Three frames were pulled at 0.4 s, 2.0 s and 4.0 s. The first shows the pointer on the green 1400 band; the later two do not, and each differs from the first by a mean of 1.07 per channel. The edge pixels are the page: the left and right edges average about (35, 30, 31), the top about (58, 119, 86), the bottom about (106, 112, 72). That is the dark page and the colour bands, not the blue outline and not the control bar. The page was not dimmed in the recording-bar picture.

Stopping opened the video editor on its own, titled take, with the frame in the preview and the clock at 00:00 / 00:09. Playing for about two seconds moved the clock to 00:03 / 00:09. Splitting at the playhead and deleting the later part left the clock at 00:04 / 00:04. Export MP4 of that cut is avc1, 840×760, duration 4.672 seconds, about half of 9.028. Export GIF wrote 38 frames at 479×434, 100 ms apart. Snapshot replaced the video with an image document named 2026-11-25_23-13-02 and the bar read "Saved the frame as a picture."

The library card and the Recent tray showed the frame with a 00:09 badge. Deleting the card left the bar reading "Deleted - Undo" and the card gone. Clicking that bar put the card back, badge included, and the bar read "Restored the picture." The other library pictures were not removed.

A take of a clock that changes colour and number every second: record, pause, resume, stop. The helper reported duration 7.75 seconds, 400×280, avc1, about 58 fps, audio none. The wall span was about 15 seconds, including the countdown and about 5 seconds between the pause click and the resume click. A frame at 4.05 s is the clock number 548 on blue. A frame at 4.45 s is 552 on green. After 548 blue the clock's next steps are 549 purple, 550 red, 551 orange, then 552 green, so those seconds are not in the file. The bar photographed around the pause click still showed the two pause bars, so the play triangle itself was not seen on that take. An earlier file from the same evening was 4.713 seconds of a similar wall span, and its frames did not differ. That was before this path.

In the editor of a 6.5 second take, Space moved the clock from 00:00 / 00:06 to 00:01 / 00:06. S left a gap in the thumbnail strip near one second. Delete changed the clock to 00:01 / 00:01 and the ruler ended at 1 s. The transport is one row: play, skip, the clock, speed chips with 1× filled blue, Snapshot, Export MP4 and Export GIF. The timeline shows second ticks, white handles at both ends, a one-line caption under the strip, and a 1× zoom chip. A frame from an earlier take shows the pointer. A later take with the cursor switch turned off, the knob on the left, still contains the pointer: a frame at 2 s shows the red arrow on the orange band. A one-second screen recording of a flat page, started without the cursor flag, also contains that arrow. On this Mac the video recorder includes the pointer either way, so the switch does not keep it out. Microphone and system audio stay off and those switches are not clickable. This build's screen recorder has no switch for system audio and does not open the microphone. The tooltip sentences were not read off the screen. A scrolling capture of a 900×4000 picture, one colour band every 200 pixels, wrote a panorama of 610×4331. Down the centre the wide bands run red, orange, yellow, green, cyan, blue, purple, pink, and that cycle repeats, with no whole band missing. Many joins keep a short sliver of the colour just passed, and thin mixed lines sit between bands. The first attempts failed because the viewer was showing the whole picture, so the wheel moved nothing, and because a 520 pixel step was taller than the view, so the stitch had no overlap. The step is now about 35 percent of the frame. The Paper theme was photographed at the default window size: light surfaces, the theme field reading Paper, the same toolbar, quick styles and tool properties as the dark editor. The theme field had been an empty bar. It now shows Plain, Ink or Paper. Library, the three capture tabs and the video editor were photographed on the dark theme as well.
