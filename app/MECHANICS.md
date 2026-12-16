# Snapwise mechanics sheet

Snapwise is an original screen-capture and marking app. The installed program at
`/Applications/Snagit.app` was studied statically in Deep mode: its main program
`/Applications/Snagit.app/Contents/MacOS/Snagit` (SHA-256
`abbd8a5364e67c038b404f3a83d7637be4217f27c1fac5d162ef396d1392d5a9`) was opened
with `core_target_open`, its strings searched with `native_strings_find`, the
references followed, and every function below read with
`native_function_pseudocode`. Nothing from the original's name, logos, icons or
wording was copied. Ghidra is not installed, so the lifter is the built-in
register-level decompiler; where a number was left as a pointer into `__const`,
the constant itself was read with `native_data_show`.

## 1. Region capture — real rules

| Rule | Original function / address | What the code actually does |
|---|---|---|
| Drag builds the rectangle | `-[SelectingRegionCropState handleMouseDraggedEvent:]` **0x100607f34**; `-[InitialSelectionCropState handleMouseDraggedEvent:]` **0x1004e6fa8** | Calls `drawSelectionWithEvent:` (selector at 0x1006fa8d4), gets `cropPointWithEvent:` (0x1006f7e68) and stores it with `setCropEndPoint:` (0x10070f271). Evidence: `ev_345cc8c425ecde7e90d028e3ce9995827c1b32ce61e266a173ad64e07ca874df`, `ev_22d155b70ddc4b3e426d5a118bc19253cf3b6eb15504140cd7187218612b549e`, `ev_beca0d41481b26d602e9838aed7ef813e6611a71e026937903948659be87f72a`, `ev_b10cda763c6c18b78dde1c8ccbb40c58863172c55800f979482d97b39211b820`, `ev_aa66bddeb8242a3b25afcdd777ff8196ec865b7d96390e1ba2d694f94a2a10ee`. |
| Mouse-up commits the crop | `-[SelectingRegionCropState handleMouseUpEvent:]` **0x100607ff8** | Calls `updateCropEndPointWithEvent:` (0x10071ea56), `cropToCurrentSelection` (0x1006f7ecb), makes a new state with `cropStateWithDelegate:` and calls `transitionToCropState:withEvent:`. Evidence: `ev_82b663826dd5909937311905a3eb6672e6403ab60fbb034f09657681923c570e`, `ev_8c520e21a867427784ac72aed0b19cb7a91d58f70d138230eb4e6c3d53054523`, `ev_d7f24fd6546406cd71b58ff8f13bd9e9112b8cabd7f9dc046c26bfa1c28b475c`, `ev_4df5ace334597b96dd5ba866afcb73e00c9560a8db805179f8de2df8d0395b97`. |
| Resizing is a separate state | `-[ResizingRegionCropState handleMouseDraggedEvent:]` **0x100588660** → `resizeCanvasWithEvent:` (0x10070b729) | A different drag handler only resizes the canvas; it does not start a new selection. Evidence: `ev_f7ee97141758e7f88b37908c9aa7b2df0d7ad6b1babab1c3a218c9bea16d8fd8`, `ev_2b312e457aca0e050abaaa0745c76aead0837d4387013295bea6d43697ef9c7c`. |
| Idle does nothing | `-[IdleCropState handleMouseDraggedEvent:]` **0x10060835c**, `-[CropState handleMouseDraggedEvent:]` **0x10062d918** | Both only increment a counter and return. Evidence: `ev_6b231a2de11a866570b39f29c2d23080df076c711c2e282d63f79035744c46f0`, `ev_fdc6589bc68f2ef6cda830cc8b680137512a1cbe0ede4d42acd9927007254196`. |

Snapwise follows drag → release → review. After a mark is drawn, eight handles
resize that mark; dragging the image edge resizes the canvas. A new drag with a
drawing tool starts another mark. **Estimated:** a minimum drag of 3 px is used
to ignore accidental clicks. The original's drag
handlers reach only thin Objective-C message sends
(`sub_1006589a0` **0x1006589a0**, `sub_100655a60` **0x100655a60**,
`sub_10066e1c0` **0x10066e1c0**), and no minimum-size constant appears in the
recovered code, so the original's true minimum remains unknown.

## 2. Arrows — real values and path rules

* The arrow body and the arrow head are built separately:
  `+[ArrowTailStyle tailPathForGraphic:withTailPoint:]` **0x1003d9d8c** returns
  `bodyPath`; `+[ArrowTailStyle tailHeadPathForGraphic:withTailPoint:]`
  **0x1003d9e5c** returns `firstHeadPath`. Both call the builder
  `sub_1003d9fc8` **0x1003d9fc8**, which makes an `initWithPoints:` path from the
  graphic's `centerPoint`, then applies `tailWidth`, `tailHeadStyle` and a
  `defaultScaleForUpgradingHeadStyle:`. Evidence:
  `ev_8e19f1a0f9007250572356a97e8a4f88e5cb99f02165aba00d3c2f18ad1ee69a`,
  `ev_8a69af991cdb4165dd4cf669836431f95fb71e7b7877ceabe1231061fb5341bd`,
  `ev_a90fe4213b691a6373cad20bdb9d1a06d5a11c834aba576690069175b1cc3d36`,
  `ev_a5f543abceba9e14132b9ccb79539cd3990a0e8116c455eac8bbc8aed2710b72`,
  `ev_d31b395e43fdf5db97f6a704201244a3862ed1ad23bf99cd5c76a8f868a42a6d`.

* **Real default control point: (0.9, 1.0).**
  `+[BasicTextArrowBodyStyle defaultControlPoint]` **0x100555a2c** loads the
  constant at **0x100728018**, read as `0.9`, and returns `y = 1.0`. The earlier
  `(0, 1)` note was wrong. Evidence:
  `ev_5a2beaba2769bee54dd7fab64f3cd18521971bb648df25595028bbf1cce315eb`,
  `ev_4d1d637a29d91578ac123d4275184019d2b0c001e648420c73ebabba7ac59303`.

* **Real constraint rule:** `+[BasicTextArrowBodyStyle constrainControlPoint:]`
  **0x100555a4c** compares the incoming x against `0.6` (constant at
  **0x10074a290**) and `0.95` (constant at **0x10074a298**), clamps x into
  `[0.6, 0.95]` and keeps `y = 1.0`. The earlier `[0, 1]` estimate was wrong.
  Evidence: `ev_a5193155bdf49c9448407e177301fb06de79e6a15323cfeb83f58e6b1ce3f2d2`,
  `ev_63a6b4dc751b8563697b0788c4ff02a092874e8fd4bbd67e6a71d65bfb5e7c8a`,
  `ev_196638b9b18f57872d82552206ae4d52a32f4b328050937028c0b4f946be57b3`.

Snapwise now draws the shaft as a quadratic Bézier body and a separate filled
head. **Our interpretation:** the normalized point is mapped onto the arrow's
bounding box as `(min_x + width*x, min_y + height*y)`. The constants and clamp
are sourced; that mapping is an original choice, not a claim about the
original's internal coordinates.

## 3. Rounded rectangles — real formula

`+[ResizableKnobControl controlPointForCornerRadiusRatio:in:]`
**0x100190cc0** computes `min(width, height) * 0.5` and multiplies it by the
ratio to get the corner control point. Its inverse
`+[ResizableKnobControl cornerRadiusRatioFor:in:]` **0x100190dc0** returns `0`
when either width or height is zero, otherwise
`controlPoint / (min(width, height) * 0.5)`. The ratio comes from the theme
files: `0.25` in BasicTheme2021 (`QuickStyles`, `ToolMode=Shape`,
`CornerRadiusRatio`). Evidence:
`ev_e2bb2a0fc854812e6784f3fcc6938961d48d7f1de7bfffb4abca9dde8de4d5f7`,
`ev_d2f2da8888f4007acc86307724567a2aebdcc515a72c9db3208c3b7de4744b97`,
`ev_07654bf55c6b99ded55e1901b53bfc904f73fc7dc0ccf9cdbde1a4e7d1a3038a`.

Snapwise uses `corner_inset = min(width, height) * 0.5 * 0.25` for its rounded
rectangle outline, in both the live preview and the saved PNG.

## 4. Label sizing — real formula

`+[StepGraphic fontSizeForAreaSize:withString:usingFont:]`
**0x1005b420c** measures the text, takes the larger of the measured width and
height, divides it by `area_width * 0.75` and `area_height * 0.75`, takes the
larger of those two ratios and returns `floor(base_size / ratio)`. Zero area
or zero text height returns `0`. The `0.75` fill factor appears twice in the
function as an immediate constant. Evidence:
`ev_880e9800f70ad416a97b9ce23183043d44ed1dec5b15a39ed9e3280644f702b1`.

Snapwise applies the same structure with a 240 × 48 px label area and a base
size of 24 px (the BasicTheme2021 text size). The base size is theme-dependent
(16 in Starter, 36 in Industrial); the `0.75` fill factor and `floor` are
sourced from the function.

## 5. Saving and quality — real rule

* `-[SaveDialogController saveQualityPercent]` **0x1005aaf84** multiplies the
  stored fraction by `100.0` (the double constant `0x4059000000000000`);
  `-[SaveDialogController setSaveQualityPercent:]`
  **0x1005ab004** divides the percent by `100.0` (the float constant
  `0x42c80000`). `-[ImageDocument saveQuality]` **0x1005f0c90** reads the stored
  fraction through `objectForKeyedSubscript:`. Evidence:
  `ev_861bb5e6fdff7567f2d69c367a0411f9da9d83e9f28b612c7d8c18ce31306c53`,
  `ev_b07306377a51ab91042d35146d166ab39dfac94eea1b6c4578d26978d0e199b7`,
  `ev_0b0e33f94ae1b4a9b9748de4a34e41cd6c0bf316e1d0679a0cbaee2e743d0ca6`.
* `-[EditorAppDelegate exportImageDocAsPNGForTesting]` **0x100159c94** tail-calls
  `sub_10015d62c` **0x10015d62c**, which resolves `UTType.png`, calls
  `dataOfType:error:` and writes the returned Data with
  `Data.write(to:options:)`, passing options `0`. No metadata policy is present
  in that path. Evidence:
  `ev_e98578be43bc1a600404d6cb6835ab2379f52f6f7fb45111049e2b7fac6e13c3`,
  `ev_7bd74c8a3de0c85a42ce11ce2784fbdb292c93b88e01734d6b0ae6aab08323c2`.

Snapwise exposes a percent slider and stores `fraction = percent / 100`, using
the same conversion. It writes a plain PNG with no added metadata. **Our
choice:** because PNG is lossless, the fraction picks a deflate effort level
(`Best ≥ 0.9`, `Default ≥ 0.5`, otherwise `Fast`); it never discards pixels.
The original's exact PNG compression settings were not recovered, so this
mapping is not claimed to match its bytes.

## 6. Theme numbers (unchanged)

Read from `/Applications/Snagit.app/Contents/Resources/BasicTheme2021.snagtheme`
and cross-checked against `Starter.snagtheme`, `ThemeTemplate.snagtheme` and
`IndustrialTheme2021.snagtheme`.

| Value | BasicTheme2021 | Cross-check | Used in Snapwise |
|---|---|---|---|
| Arrow stroke width | 10 px (`QuickStyles`, `ToolMode=Arrow`, `StrokeWidth`) | 10 in Starter and ThemeTemplate; 4 in Industrial | 10 px default |
| Arrow head end width | 2.94 (`ArrowEndWidth`) | 3 in Starter/ThemeTemplate | triangle head sized from stroke |
| Rectangle outline width | 5 px (`ToolMode=Shape`, `StrokeWidth`) | 5 in Starter and ThemeTemplate | 5 px default |
| Rectangle corner ratio | 0.25 (`CornerRadiusRatio`) | 0.25 in Starter/ThemeTemplate | rounded outline via the formula above |
| Label font size | 24 pt (`ToolMode=Text`, `FontSize`) | 16 in Starter/ThemeTemplate, 36 in Industrial | 24 px base for the fit formula |
| Label outline width | 4 px (`TextOutlineWidth`) | 0 in Starter/ThemeTemplate | small dark backing plate instead |
| Opacity | 100% (`Opacity`) | 100% in all checked themes | opaque marks |

Colours and palettes differ between themes, so Snapwise uses its own original
palette instead of copying any theme's colours.

## 7. What is still unknown

* The original's minimum crop size and its zero-size behaviour: no constant was
  recovered from the register-level pseudo-C. Snapwise's 4 px minimum and the
  warning shown for a smaller drag are explicit estimates.
* The original's exact PNG compression level and metadata policy: the export
  path passes options `0` and no metadata calls were found; the quality-to-PNG
  mapping above is an original choice, not a recovered value.
* No runtime comparison of gesture, stroke widths or PNG bytes was made. Static
  evidence is not a claim of pixel-for-pixel parity. Screen capture on macOS
  uses `/usr/sbin/screencapture` (`-x -t png`, and `-R`, `-l`, `-C` where a
  region, window id or cursor is requested). A blank or denied capture stays
  off the canvas and the window explains Screen Recording permission. There is
  no generated stand-in picture.

## 8. What the editor does on screen

Marks stay as vectors while editing. The texture is the base picture only, and
it is uploaded again only when the pixels change (`image_gen`) or when zoom
crosses 200% (nearest above that, linear below). Flattening runs for export,
copy and save, not for every frame. The window asks to repaint on its own while
a screenshot is being taken, while the capture overlay is open, or while a
scroll or video job is running. Other frames repaint because egui saw input.

Wheel zoom with the command key, and a pinch (`zoom_delta`), scale around the
pointer. Panning is clamped so the picture cannot leave the canvas entirely.
Shift constrains a new stroke toward a square, a circle or 45 degrees. Alt
mirrors the drag around the press point. Releasing a drawing tool returns to
Move unless that tool was locked with a double-click.

Stitching compares rows by mean absolute difference. A mean above 28 means the
frames do not overlap, including a repeated header that is not a true overlap
of the new content. That threshold is covered by `stitch_drops_a_known_overlap`
and `unrelated_frames_are_not_forced_to_overlap`.

Every pseudo-C quote above came from the built-in clean-room lifter on the
original's main program. Where the lifter left a floating-point constant behind
a pointer, the constant was read directly from the binary's `__const` section.
