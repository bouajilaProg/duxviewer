#!/usr/bin/env python3
"""
Automated recording script for DuxViewer demo video.
Captures Wayland window output via grim and encodes with ffmpeg.
Simulates realistic interactions using ydotool.
"""
import json
import os
import signal
import subprocess
import sys
import threading
import time

def get_dux_geometry():
    clients = json.loads(subprocess.check_output(["hyprctl", "clients", "-j"]))
    dux = [c for c in clients if c.get("class") == "dev.duxviewer.DuxViewer"]
    if not dux:
        return None
    c = dux[0]
    return f"{c['at'][0]},{c['at'][1]} {c['size'][0]}x{c['size'][1]}", c['at'], c['size']

def key_press(code):
    # code down then up
    subprocess.run(["ydotool", "key", f"{code}:1", f"{code}:0"], stdout=subprocess.DEVNULL)
    time.sleep(0.05)

def key_combo(mod_code, code):
    subprocess.run(["ydotool", "key", f"{mod_code}:1", f"{code}:1", f"{code}:0", f"{mod_code}:0"], stdout=subprocess.DEVNULL)
    time.sleep(0.05)

def type_text(text):
    subprocess.run(["ydotool", "type", text], stdout=subprocess.DEVNULL)
    time.sleep(0.05)

def main():
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    os.chdir(root)

    print("Building duxviewer...")
    subprocess.run(["cargo", "build", "--locked"], check=True)

    fixtures = os.path.join(root, "tests", "fixtures")
    pdf_path = os.path.join(fixtures, "sample.pdf")

    # Start app with welcome screen or sample.pdf
    print("Launching DuxViewer...")
    app_proc = subprocess.Popen(["target/debug/duxviewer", pdf_path])
    time.sleep(1.8)

    # Position window
    subprocess.run(["hyprctl", "dispatch", "focuswindow", "class:dev.duxviewer.DuxViewer"], stdout=subprocess.DEVNULL)
    subprocess.run(["hyprctl", "dispatch", "togglefloating", "class:dev.duxviewer.DuxViewer"], stdout=subprocess.DEVNULL)
    subprocess.run(["hyprctl", "dispatch", "resizeactive", "exact", "1280", "800"], stdout=subprocess.DEVNULL)
    subprocess.run(["hyprctl", "dispatch", "centerwindow"], stdout=subprocess.DEVNULL)
    time.sleep(0.6)

    geom_info = get_dux_geometry()
    if not geom_info:
        print("Failed to find DuxViewer window!")
        app_proc.terminate()
        sys.exit(1)

    geom, at, size = geom_info
    print(f"Target window geometry: {geom}")

    mp4_out = os.path.join(root, "assets", "demo.mp4")
    os.makedirs(os.path.dirname(mp4_out), exist_ok=True)

    ffmpeg_cmd = [
        "ffmpeg", "-y",
        "-f", "image2pipe",
        "-vcodec", "ppm",
        "-r", "15",
        "-i", "-",
        "-c:v", "libx264",
        "-pix_fmt", "yuv420p",
        "-preset", "veryfast",
        "-crf", "22",
        mp4_out
    ]
    ffmpeg_proc = subprocess.Popen(ffmpeg_cmd, stdin=subprocess.PIPE, stderr=subprocess.DEVNULL)

    stop_recording = threading.Event()

    def record_loop():
        while not stop_recording.is_set():
            t0 = time.time()
            try:
                res = subprocess.run(["grim", "-g", geom, "-t", "ppm", "-"], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
                if res.returncode == 0:
                    ffmpeg_proc.stdin.write(res.stdout)
            except Exception:
                break
            elapsed = time.time() - t0
            if elapsed < 0.066:
                time.sleep(0.066 - elapsed)

    rec_thread = threading.Thread(target=record_loop, daemon=True)
    rec_thread.start()

    print("Recording started...")

    # Focus app window
    subprocess.run(["hyprctl", "dispatch", "focuswindow", "class:dev.duxviewer.DuxViewer"], stdout=subprocess.DEVNULL)
    time.sleep(0.8)

    # 1. Show PDF Page 1
    time.sleep(1.2)

    # 2. Zoom in with Ctrl+= (KEY_LEFTCTRL=29, KEY_EQUAL=13)
    print("Action: Zoom in")
    key_combo(29, 13)
    time.sleep(0.6)
    key_combo(29, 13)
    time.sleep(0.8)

    # 3. Zoom out with Ctrl+- (KEY_MINUS=12)
    print("Action: Zoom out")
    key_combo(29, 12)
    time.sleep(0.6)
    key_combo(29, 12)
    time.sleep(0.8)

    # 4. Scroll / Page Down (KEY_PAGEDOWN=109)
    print("Action: Page Down to Page 2")
    key_press(109)
    time.sleep(1.2)

    # Page Up (KEY_PAGEUP=104)
    print("Action: Page Up to Page 1")
    key_press(104)
    time.sleep(0.8)

    # 5. Search for "duck" in PDF (KEY_F=33, Ctrl+F)
    print("Action: Search for 'duck'")
    key_combo(29, 33)
    time.sleep(0.5)
    type_text("duck")
    time.sleep(0.3)
    key_press(28) # Enter to search
    time.sleep(1.8) # view highlight

    # Dismiss search (KEY_ESC=1)
    key_press(1)
    time.sleep(0.8)

    # 6. Next file in folder (Alt+Right: KEY_LEFTALT=56, KEY_RIGHT=106) -> sample.xlsx
    print("Action: Next file -> Excel")
    key_combo(56, 106)
    time.sleep(1.5)

    # Navigate grid cells with Arrow Down (108), Arrow Right (106)
    print("Action: Navigate spreadsheet cells")
    key_press(108)
    time.sleep(0.4)
    key_press(106)
    time.sleep(0.4)
    key_press(108)
    time.sleep(0.6)

    # Search in Excel for "42"
    print("Action: Search Excel for '42'")
    key_combo(29, 33)
    time.sleep(0.4)
    type_text("42")
    time.sleep(0.3)
    key_press(28)
    time.sleep(1.5)
    key_press(1) # Dismiss search
    time.sleep(0.6)

    # 7. Next file -> CSV (or previous to docx)
    print("Action: Prev file -> Word document")
    key_combo(56, 105) # Alt+Left
    time.sleep(0.8)
    key_combo(56, 105) # Alt+Left -> Word
    time.sleep(1.5)

    # Page Down in Word
    key_press(109)
    time.sleep(1.0)
    key_press(104)
    time.sleep(0.8)

    # 8. Prev file -> CSV
    print("Action: Prev file -> CSV")
    key_combo(56, 105) # Alt+Left -> CSV
    time.sleep(1.5)

    # 9. Recent files dropdown (Ctrl+H: KEY_H=35)
    print("Action: Recent files dropdown")
    key_combo(29, 35)
    time.sleep(2.0)
    key_press(1) # Escape
    time.sleep(0.8)

    print("Finishing recording...")
    stop_recording.set()
    rec_thread.join(timeout=2.0)

    try:
        ffmpeg_proc.stdin.close()
        ffmpeg_proc.wait(timeout=5)
    except Exception:
        ffmpeg_proc.kill()

    app_proc.terminate()
    app_proc.wait()

    print(f"Demo video saved to: {mp4_out}")
    if os.path.exists(mp4_out):
        print(f"File size: {os.path.getsize(mp4_out):,} bytes")

if __name__ == "__main__":
    main()
