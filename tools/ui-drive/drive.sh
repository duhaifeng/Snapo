#!/bin/zsh
# Drive and photograph the REAL running Snapwise window (macOS). For checking behaviour the way a person would.
#   tools/ui-drive/drive.sh start              build helper, start app/target/debug/snapwise, print pid
#   tools/ui-drive/drive.sh shot [file]        save a PNG of the app window (default /tmp/snapwise-win.png)
#   tools/ui-drive/drive.sh screen [file]      save a PNG of the whole main display
#   tools/ui-drive/drive.sh click|dblclick|rclick|move X Y      window-relative POINTS (egui coordinates)
#   tools/ui-drive/drive.sh drag X1 Y1 X2 Y2   env STEPS (default 24) and STEP_US (default 0) shape the motion; real users drag fast
#   tools/ui-drive/drive.sh key CODE [cmd] [shift] [alt] [ctrl]
#       modifiers are the WORDS cmd, shift, alt, ctrl (z=6, return=36, esc=53, s=1). `key 6 1` does not hold command.
#   tools/ui-drive/drive.sh type "text"        type unicode text into the focused app
#   tools/ui-drive/drive.sh scroll DY          wheel (pixels)
#   tools/ui-drive/drive.sh geom               print "x y w h" of the chosen window in screen points
#   tools/ui-drive/drive.sh front              bring the app to the front
#   tools/ui-drive/drive.sh --title <text> ... pick THIS app's window whose name contains <text>
#       Window 1 is often the capture panel, because it stays above the document. Use --title to choose.
#       Example: drive.sh --title "2026-11-25" click 400 300
#   tools/ui-drive/drive.sh --abs ...          X and Y are screen points, not relative to a window
#       Example: drive.sh --abs click 120 80
#       --title and --abs can be combined. shot and geom still describe the titled window; --abs only changes click, drag and move.
# The pid is read from SW_PID, else the first process named snapwise. Needs Accessibility (and Screen Recording for shot/screen).
# Keystrokes go to the FRONT app: run `front` first or they land in the editor you are using.
# This driver only addresses Snapwise. Do not point it at another application's windows.
set -e
HERE=${0:A:h}
BIN=$HERE/mouse
[ -x $BIN ] || swiftc -O $HERE/mouse.swift -o $BIN
TITLE=""
ABS=0
while [[ $# -gt 0 && $1 == --* ]]; do
  case $1 in
    --title) TITLE=$2; shift 2 ;;
    --abs) ABS=1; shift ;;
    *) break ;;
  esac
done
pid() { echo ${SW_PID:-$(pgrep -x snapwise | head -1)}; }
geom() {
  local script
  if [[ -n $TITLE ]]; then
    script="tell application \"System Events\" to tell (first process whose unix id is $(pid))
      repeat with w in windows
        if name of w contains \"$TITLE\" then
          return {position of w, size of w}
        end if
      end repeat
      return {position of window 1, size of window 1}
    end tell"
  else
    script="tell application \"System Events\" to tell (first process whose unix id is $(pid)) to get {position of window 1, size of window 1}"
  fi
  osascript -e "$script" | tr -d ','
}
read_geom() {
  if [[ $ABS == 1 ]]; then
    OX=0; OY=0; W=0; H=0
  else
    set -- $(geom); OX=$1; OY=$2; W=$3; H=$4
  fi
}
pt() { python3 -c "print($1+$2)"; }
case $1 in
  start) cd $HERE/../../app && cargo build -q && (./target/debug/snapwise & echo $! ) ;;
  front) osascript -e "tell application \"System Events\" to set frontmost of (first process whose unix id is $(pid)) to true" ;;
  geom) geom ;;
  shot)
    file=${2:-/tmp/snapwise-win.png}
    set -- $(geom); OX=$1; OY=$2; W=$3; H=$4
    /usr/sbin/screencapture -x -R$OX,$OY,$W,$H $file
    ;;
  screen) /usr/sbin/screencapture -x ${2:-/tmp/snapwise-screen.png} ;;
  click|dblclick|rclick|move) read_geom; $BIN $1 $(pt $OX $2) $(pt $OY $3) ;;
  drag) read_geom; $BIN drag $(pt $OX $2) $(pt $OY $3) $(pt $OX $4) $(pt $OY $5) ;;
  *) $BIN "$@" ;;
esac
