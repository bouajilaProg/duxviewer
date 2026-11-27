#!/usr/bin/env python3
"""
Automated recording script for DuxViewer demo video with harder/richer samples and subtitles.
Captures Wayland window output via grim, burns stylized ASS subtitles, and encodes
to MP4, WebM, and animated GIF.
"""
import json
import os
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
    subprocess.run(["ydotool", "key", f"{code}:1", f"{code}:0"], stdout=subprocess.DEVNULL)
    time.sleep(0.06)

def key_combo(mod_code, code):
    subprocess.run(["ydotool", "key", f"{mod_code}:1", f"{code}:1", f"{code}:0", f"{mod_code}:0"], stdout=subprocess.DEVNULL)
    time.sleep(0.06)

def type_text(text):
    subprocess.run(["ydotool", "type", text], stdout=subprocess.DEVNULL)
    time.sleep(0.06)

def generate_subtitles(ass_path, srt_path):
    ass_content = """[Script Info]
Title: DuxViewer Demo Subtitles
ScriptType: v4.00+
WrapStyle: 0
PlayResX: 1280
PlayResY: 800

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: DuxSub,DejaVu Sans,24,&H00FFFFFF,&H000000FF,&H00000000,&HA0141414,-1,0,0,0,100,100,0,0,4,2,0,2,30,30,36,1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: 0,0:00:00.00,0:00:03.20,DuxSub,,0,0,0,,{\\c&H00D7FF&\\b1}DuxViewer{\\c&HFFFFFF&\\b0} · Fast, Offline Document Viewer in Rust & GPUI
Dialogue: 0,0:00:03.20,0:00:06.50,DuxSub,,0,0,0,,{\\c&H00D7FF&\\b1}GPU-Accelerated Zoom (Ctrl+= / -){\\c&HFFFFFF&\\b0} · Smooth 144Hz continuous canvas
Dialogue: 0,0:00:06.50,0:00:09.50,DuxSub,,0,0,0,,{\\c&H00D7FF&\\b1}Multi-Page PDF Engine{\\c&HFFFFFF&\\b0} · Continuous scrolling & direct page jumping
Dialogue: 0,0:00:09.50,0:00:13.50,DuxSub,,0,0,0,,{\\c&H00D7FF&\\b1}Interactive Find (Ctrl+F){\\c&HFFFFFF&\\b0} · Yellow highlight rectangles on rendered canvas
Dialogue: 0,0:00:13.50,0:00:17.50,DuxSub,,0,0,0,,{\\c&H00D7FF&\\b1}Folder Navigation (Alt+Right){\\c&HFFFFFF&\\b0} · Seamless switch to Excel spreadsheet
Dialogue: 0,0:00:17.50,0:00:21.00,DuxSub,,0,0,0,,{\\c&H00D7FF&\\b1}Spreadsheet Virtual Grid{\\c&HFFFFFF&\\b0} · 100+ rows, formula results & cell ranges
Dialogue: 0,0:00:21.00,0:00:24.50,DuxSub,,0,0,0,,{\\c&H00D7FF&\\b1}Word Typography & RTL{\\c&HFFFFFF&\\b0} · Rich tables & bi-directional Arabic text
Dialogue: 0,0:00:24.50,0:00:27.50,DuxSub,,0,0,0,,{\\c&H00D7FF&\\b1}CSV Virtual Streamer{\\c&HFFFFFF&\\b0} · 200+ transaction records & auto delimiters
Dialogue: 0,0:00:27.50,0:00:30.50,DuxSub,,0,0,0,,{\\c&H00D7FF&\\b1}Recent Files History (Ctrl+H){\\c&HFFFFFF&\\b0} · Instant reading position restore
"""
    with open(ass_path, "w", encoding="utf-8") as f:
        f.write(ass_content)

    srt_content = """1
00:00:00,000 --> 00:00:03,200
DuxViewer · Fast, Offline Document Viewer in Rust & GPUI

2
00:00:03,200 --> 00:00:06,500
GPU-Accelerated Zoom (Ctrl+= / -) · Smooth 144Hz continuous canvas

3
00:00:06,500 --> 00:00:09,500
Multi-Page PDF Engine · Continuous scrolling & direct page jumping

4
00:00:09,500 --> 00:00:13,500
Interactive Find (Ctrl+F) · Yellow highlight rectangles on rendered canvas

5
00:00:13,500 --> 00:00:17,500
Folder Navigation (Alt+Right) · Seamless switch to Excel spreadsheet

6
00:00:17,500 --> 00:00:21,000
Spreadsheet Virtual Grid · 100+ rows, formula results & cell ranges

7
00:00:21,000 --> 00:00:24,500
Word Typography & RTL · Rich tables & bi-directional Arabic text

8
00:00:24,500 --> 00:00:27,500
CSV Virtual Streamer · 200+ transaction records & auto delimiters

9
00:00:27,500 --> 00:00:30,500
Recent Files History (Ctrl+H) · Instant reading position restore
"""
    with open(srt_path, "w", encoding="utf-8") as f:
        f.write(srt_content)

def main():
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    os.chdir(root)

    print("Ensuring rich samples exist...")
    subprocess.run(["python3", "scripts/make-rich-samples.py"], check=True)

    samples_dir = os.path.join(root, "examples", "samples")
    start_doc = os.path.join(samples_dir, "annual_report.pdf")

    print("Launching DuxViewer with rich sample...")
    app_proc = subprocess.Popen(["target/debug/duxviewer", start_doc])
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

    raw_mp4 = "/tmp/dux_raw.mp4"
    ass_file = os.path.join(root, "assets", "demo.ass")
    srt_file = os.path.join(root, "assets", "demo.srt")
    final_mp4 = os.path.join(root, "assets", "demo.mp4")
    final_webm = os.path.join(root, "assets", "demo.webm")
    final_gif = os.path.join(root, "assets", "demo.gif")

    generate_subtitles(ass_file, srt_file)

    ffmpeg_cmd = [
        "ffmpeg", "-y",
        "-f", "image2pipe",
        "-vcodec", "ppm",
        "-r", "15",
        "-i", "-",
        "-c:v", "libx264",
        "-pix_fmt", "yuv420p",
        "-preset", "veryfast",
        "-crf", "20",
        raw_mp4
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
    subprocess.run(["hyprctl", "dispatch", "focuswindow", "class:dev.duxviewer.DuxViewer"], stdout=subprocess.DEVNULL)
    time.sleep(0.5)

    # 1. (0 - 3.2s) Show Annual Report cover & table
    time.sleep(2.7)

    # 2. (3.2 - 6.5s) Zoom in & Zoom out
    print("Action: Zoom in & out")
    key_combo(29, 13) # Ctrl+=
    time.sleep(0.7)
    key_combo(29, 13) # Ctrl+=
    time.sleep(0.8)
    key_combo(29, 12) # Ctrl+-
    time.sleep(0.6)
    key_combo(29, 12) # Ctrl+-
    time.sleep(0.7)

    # 3. (6.5 - 9.5s) Scroll to Page 2 & back
    print("Action: Page Down to Page 2")
    key_press(109) # Page Down
    time.sleep(1.4)
    print("Action: Page Up to Page 1")
    key_press(104) # Page Up
    time.sleep(1.0)

    # 4. (9.5 - 13.5s) Search for 'Duck'
    print("Action: Find 'Duck'")
    key_combo(29, 33) # Ctrl+F
    time.sleep(0.5)
    type_text("Duck")
    time.sleep(0.3)
    key_press(28) # Enter
    time.sleep(2.0)
    key_press(1) # Escape search
    time.sleep(0.7)

    # 5. (13.5 - 17.5s) Switch to Excel (quarterly_model.xlsx)
    print("Action: Next file -> Excel")
    # Natural order in examples/samples: annual_report.pdf, project_charter.docx, quarterly_model.xlsx, transactions.csv
    # From annual_report.pdf -> project_charter.docx -> quarterly_model.xlsx
    key_combo(56, 106) # Alt+Right
    time.sleep(1.0)
    key_combo(56, 106) # Alt+Right -> Excel
    time.sleep(1.5)

    # 6. (17.5 - 21.0s) Navigate Excel Grid & Cells
    print("Action: Navigate Excel Grid")
    key_press(108) # Arrow Down
    time.sleep(0.4)
    key_press(106) # Arrow Right
    time.sleep(0.4)
    key_press(108) # Arrow Down
    time.sleep(0.4)
    key_press(108) # Arrow Down
    time.sleep(0.8)

    # 7. (21.0 - 24.5s) Word Document
    print("Action: Prev file -> Word Document")
    key_combo(56, 105) # Alt+Left -> project_charter.docx
    time.sleep(1.6)
    key_press(109) # Page Down in Word
    time.sleep(1.0)
    key_press(104) # Page Up
    time.sleep(0.8)

    # 8. (24.5 - 27.5s) CSV Dataset
    print("Action: Switch to CSV Dataset")
    key_combo(56, 106) # Alt+Right
    time.sleep(0.4)
    key_combo(56, 106) # Alt+Right -> transactions.csv
    time.sleep(1.6)

    # 9. (27.5 - 30.5s) Recent files dropdown (Ctrl+H)
    print("Action: Open Recent Files dropdown")
    key_combo(29, 35) # Ctrl+H
    time.sleep(2.2)
    key_press(1) # Escape

    print("Finishing recording capture...")
    stop_recording.set()
    rec_thread.join(timeout=2.0)

    try:
        ffmpeg_proc.stdin.close()
        ffmpeg_proc.wait(timeout=5)
    except Exception:
        ffmpeg_proc.kill()

    app_proc.terminate()
    app_proc.wait()

    print(f"Burning subtitles from {ass_file}...")

    # Burn subtitles into final MP4
    subprocess.run([
        "ffmpeg", "-y",
        "-i", raw_mp4,
        "-vf", f"ass={ass_file}",
        "-c:v", "libx264",
        "-pix_fmt", "yuv420p",
        "-preset", "medium",
        "-crf", "22",
        final_mp4
    ], check=True)
    print(f"Generated subtitled MP4: {final_mp4} ({os.path.getsize(final_mp4):,} bytes)")

    # Burn subtitles into WebM
    subprocess.run([
        "ffmpeg", "-y",
        "-i", raw_mp4,
        "-vf", f"ass={ass_file}",
        "-c:v", "libvpx-vp9",
        "-b:v", "0",
        "-crf", "30",
        final_webm
    ], check=True)
    print(f"Generated subtitled WebM: {final_webm} ({os.path.getsize(final_webm):,} bytes)")

    # Burn subtitles into animated GIF
    print("Generating subtitled GIF...")
    subprocess.run([
        "ffmpeg", "-y",
        "-i", final_mp4,
        "-vf", "fps=12,scale=960:-1:flags=lanczos,split[s0][s1];[s0]palettegen=max_colors=128[p];[s1][p]paletteuse=dither=bayer",
        final_gif
    ], check=True)
    print(f"Generated subtitled GIF: {final_gif} ({os.path.getsize(final_gif):,} bytes)")

if __name__ == "__main__":
    main()
