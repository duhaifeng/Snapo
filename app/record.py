#!/usr/bin/env python3
"""Record one screen rectangle until interrupted, then close the movie."""

import os
import signal
import subprocess
import sys
import time

import dbus
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib

GST = "/usr/bin/gst-launch-1.0"
FFMPEG = "/usr/bin/ffmpeg"


def fail(msg):
    print("error " + msg, flush=True)
    sys.exit(1)


def main():
    if len(sys.argv) != 7:
        fail("usage: record x y w h cursor out")
    x, y, w, h = (int(float(sys.argv[i])) for i in range(1, 5))
    cursor = sys.argv[5] == "1"
    out = sys.argv[6]
    w = max(8, w - (w % 2))
    h = max(8, h - (h % 2))
    if not os.path.isfile(FFMPEG) or not os.path.isfile(GST):
        fail("Video needs ffmpeg and gstreamer, which are not installed. Nothing was recorded.")

    DBusGMainLoop(set_as_default=True)
    bus = dbus.SessionBus()
    try:
        sc = dbus.Interface(
            bus.get_object("org.gnome.Mutter.ScreenCast", "/org/gnome/Mutter/ScreenCast"),
            "org.gnome.Mutter.ScreenCast",
        )
        session_path = sc.CreateSession(dbus.Dictionary({}, signature="sv"), timeout=8)
    except Exception as err:
        fail(f"screen recording is not available on this desktop ({err})")
    sess = dbus.Interface(
        bus.get_object("org.gnome.Mutter.ScreenCast", session_path),
        "org.gnome.Mutter.ScreenCast.Session",
    )
    props = dbus.Dictionary({"cursor-mode": dbus.UInt32(1 if cursor else 0)}, signature="sv")
    try:
        stream_path = sess.RecordArea(x, y, w, h, props, timeout=8)
    except Exception as err:
        try:
            sess.Stop(timeout=3)
        except Exception:
            pass
        fail(f"could not record that region ({err})")

    node = {}
    loop = GLib.MainLoop()

    def on_added(node_id):
        node["id"] = int(node_id)
        loop.quit()

    bus.add_signal_receiver(
        on_added,
        signal_name="PipeWireStreamAdded",
        dbus_interface="org.gnome.Mutter.ScreenCast.Stream",
        path=str(stream_path),
    )
    try:
        sess.Start(timeout=8)
    except Exception as err:
        try:
            sess.Stop(timeout=3)
        except Exception:
            pass
        fail(f"could not start the screen stream ({err})")
    GLib.timeout_add_seconds(5, loop.quit)
    loop.run()
    if "id" not in node:
        try:
            sess.Stop(timeout=3)
        except Exception:
            pass
        fail("the screen stream did not start")

    pw, ph = 0, 0
    size_png = out + ".size.png"
    for _ in range(4):
        if os.path.exists(size_png):
            os.remove(size_png)
        try:
            probe = subprocess.run(
                [
                    GST, "-q",
                    "pipewiresrc", f"path={node['id']}", "num-buffers=1",
                    "!", "videoconvert", "!", "pngenc",
                    "!", "filesink", f"location={size_png}",
                ],
                capture_output=True, text=True, timeout=4,
            )
        except subprocess.TimeoutExpired:
            continue
        if probe.returncode == 0 and os.path.isfile(size_png) and os.path.getsize(size_png) > 32:
            with open(size_png, "rb") as handle:
                header = handle.read(24)
            if header[12:16] == b"IHDR":
                pw = int.from_bytes(header[16:20], "big")
                ph = int.from_bytes(header[20:24], "big")
                break
        time.sleep(0.15)
    if os.path.exists(size_png):
        os.remove(size_png)
    pw -= pw % 2
    ph -= ph % 2
    if pw < 2 or ph < 2:
        try:
            sess.Stop(timeout=3)
        except Exception:
            pass
        fail("the recording region is empty")

    # Raw I420 is padded to a stride (2190 becomes 2192). ffmpeg then reads the
    # padding as pixels and the picture shears. y4menc writes a header plus
    # tightly packed frames, so the width in the file is the real width.
    gst = subprocess.Popen(
        [
            GST, "-q",
            "pipewiresrc", f"path={node['id']}",
            "do-timestamp=true", "always-copy=true", "keepalive-time=33",
            "!", "videoconvert", "!", "videoscale", "!", "videorate",
            "!", f"video/x-raw,format=I420,width={pw},height={ph},framerate=30/1",
            "!", "y4menc",
            "!", "fdsink", "fd=1", "sync=false",
        ],
        stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
    )
    ff = subprocess.Popen(
        [
            FFMPEG, "-y", "-loglevel", "error",
            "-i", "pipe:0",
            "-c:v", "libx264", "-pix_fmt", "yuv420p", "-preset", "veryfast",
            "-movflags", "+faststart", out,
        ],
        stdin=gst.stdout, stderr=subprocess.DEVNULL,
    )
    if gst.stdout is not None:
        gst.stdout.close()
    time.sleep(0.3)
    if gst.poll() is not None or ff.poll() is not None:
        try:
            sess.Stop(timeout=3)
        except Exception:
            pass
        fail("the video recorder stopped immediately")

    stopping = {"on": False}

    def handle(_sig, _frame):
        stopping["on"] = True

    signal.signal(signal.SIGINT, handle)
    signal.signal(signal.SIGTERM, handle)
    print("ready", flush=True)
    while not stopping["on"] and ff.poll() is None and gst.poll() is None:
        time.sleep(0.1)
    if gst.poll() is None:
        gst.send_signal(signal.SIGINT)
    try:
        gst.wait(timeout=5)
    except subprocess.TimeoutExpired:
        gst.kill()
        gst.wait()
    try:
        ff.wait(timeout=8)
    except subprocess.TimeoutExpired:
        ff.kill()
        ff.wait()
    try:
        sess.Stop(timeout=5)
    except Exception:
        pass
    if not os.path.isfile(out) or os.path.getsize(out) < 32:
        fail("the video file was not written")
    sys.exit(0)


if __name__ == "__main__":
    main()
