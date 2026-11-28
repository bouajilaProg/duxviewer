#!/usr/bin/env python3
"""
Generate synchronized, high-fidelity voice-over using native Google Gemini 2.5 Flash TTS.
Aligns each narration segment to the demo video timestamps and muxes audio into MP4 and WebM.
"""
import base64
import json
import os
import pathlib
import subprocess
import time
import urllib.request
import urllib.error

ROOT = pathlib.Path(__file__).resolve().parent.parent

# Read Gemini API Key
KEY_PATH = pathlib.Path("/home/bouajila/.t3/userdata/secrets/files/4ed09aca5ea83d5df143168d6f99c808")
API_KEY = KEY_PATH.read_text().strip()

SEGMENTS = [
    {
        "id": 1,
        "start_ms": 200,
        "text": "DuxViewer. A fast, offline document viewer built in Rust and GPUI."
    },
    {
        "id": 2,
        "start_ms": 3400,
        "text": "Fluid GPU zoom on a continuous 144 Hertz canvas."
    },
    {
        "id": 3,
        "start_ms": 6700,
        "text": "Fast multi-page PDF scrolling and direct page jumping."
    },
    {
        "id": 4,
        "start_ms": 9800,
        "text": "Interactive search highlights matches directly on the canvas."
    },
    {
        "id": 5,
        "start_ms": 13700,
        "text": "Folder navigation moves instantly between documents."
    },
    {
        "id": 6,
        "start_ms": 17700,
        "text": "Spreadsheet grid with virtual rows, formulas, and range copying."
    },
    {
        "id": 7,
        "start_ms": 21200,
        "text": "Word typography renders tables and bi-directional layout."
    },
    {
        "id": 8,
        "start_ms": 24700,
        "text": "Stream large CSV datasets with auto-detected delimiters."
    }
]

def synthesize_text(text, voice_name="Puck", max_retries=4):
    url = f"https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash-preview-tts:generateContent?key={API_KEY}"
    payload = {
        "contents": [{"parts": [{"text": text}]}],
        "generationConfig": {
            "responseModalities": ["AUDIO"],
            "speechConfig": {
                "voiceConfig": {
                    "prebuiltVoiceConfig": {
                        "voiceName": voice_name
                    }
                }
            }
        }
    }
    req = urllib.request.Request(
        url,
        data=json.dumps(payload).encode("utf-8"),
        headers={"Content-Type": "application/json"}
    )
    for attempt in range(max_retries):
        try:
            with urllib.request.urlopen(req) as resp:
                res = json.loads(resp.read().decode())
                candidates = res.get("candidates", [])
                if candidates and "content" in candidates[0]:
                    parts = candidates[0]["content"].get("parts", [])
                    for p in parts:
                        if "inlineData" in p:
                            return base64.b64decode(p["inlineData"]["data"])
                print(f"Warning: retry {attempt+1} for text '{text}': {res}")
        except urllib.error.HTTPError as e:
            print(f"Attempt {attempt+1} HTTP error {e.code}: {e.read().decode()[:120]}")
        except Exception as e:
            print(f"Attempt {attempt+1} error: {e}")
        time.sleep(1.5)
    raise RuntimeError(f"Failed to synthesize: {text}")

def main():
    tmp_dir = pathlib.Path("/tmp/dux_tts")
    tmp_dir.mkdir(parents=True, exist_ok=True)

    print("Generating speech segments via Google Gemini 2.5 Flash TTS...")
    wav_inputs = []
    delays = []

    for seg in SEGMENTS:
        sid = seg["id"]
        text = seg["text"]
        start_ms = seg["start_ms"]
        print(f"[{sid}/8] Synthesizing: {text}")
        audio_data = synthesize_text(text, voice_name="Puck")
        raw_path = tmp_dir / f"seg_{sid}.raw"
        raw_path.write_bytes(audio_data)

        # Convert raw PCM s16le (24kHz mono) to standardized wav
        wav_path = tmp_dir / f"seg_{sid}.wav"
        subprocess.run([
            "ffmpeg", "-y",
            "-f", "s16le", "-ar", "24000", "-ac", "1",
            "-i", str(raw_path),
            str(wav_path)
        ], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True)

        wav_inputs.append(str(wav_path))
        delays.append(start_ms)
        time.sleep(0.8)

    print("Mixing voice-over track with timeline alignment...")
    filter_parts = []
    for i, delay in enumerate(delays):
        filter_parts.append(f"[{i}]adelay={delay}|{delay}[a{i}]")
    inputs_merge = "".join(f"[a{i}]" for i in range(len(delays)))
    filter_graph = f"{';'.join(filter_parts)};{inputs_merge}amix=inputs={len(delays)}:normalize=0[aout]"

    ffmpeg_mix_cmd = ["ffmpeg", "-y"]
    for w in wav_inputs:
        ffmpeg_mix_cmd.extend(["-i", w])
    ffmpeg_mix_cmd.extend([
        "-filter_complex", filter_graph,
        "-map", "[aout]",
        "-t", "26.6",
        str(ROOT / "assets" / "voiceover.wav")
    ])
    subprocess.run(ffmpeg_mix_cmd, check=True)
    print(f"Generated master voiceover: {ROOT / 'assets' / 'voiceover.wav'}")

    # Convert master voiceover to mp3
    subprocess.run([
        "ffmpeg", "-y",
        "-i", str(ROOT / "assets" / "voiceover.wav"),
        "-b:a", "192k",
        str(ROOT / "assets" / "voiceover.mp3")
    ], check=True)

    # Mux into final MP4 video
    demo_video = ROOT / "assets" / "demo.mp4"
    temp_muxed_mp4 = ROOT / "assets" / "demo_voiced.mp4"
    print("Muxing audio track into MP4 video...")
    subprocess.run([
        "ffmpeg", "-y",
        "-i", str(demo_video),
        "-i", str(ROOT / "assets" / "voiceover.mp3"),
        "-c:v", "copy",
        "-c:a", "aac",
        "-b:a", "192k",
        "-shortest",
        str(temp_muxed_mp4)
    ], check=True)
    os.replace(temp_muxed_mp4, demo_video)
    print(f"Updated {demo_video} with audio track ({demo_video.stat().st_size:,} bytes)")

    # Mux into final WebM video
    demo_webm = ROOT / "assets" / "demo.webm"
    temp_muxed_webm = ROOT / "assets" / "demo_voiced.webm"
    print("Muxing audio track into WebM video...")
    subprocess.run([
        "ffmpeg", "-y",
        "-i", str(demo_webm),
        "-i", str(ROOT / "assets" / "voiceover.wav"),
        "-c:v", "copy",
        "-c:a", "libopus",
        "-b:a", "128k",
        "-shortest",
        str(temp_muxed_webm)
    ], check=True)
    os.replace(temp_muxed_webm, demo_webm)
    print(f"Updated {demo_webm} with audio track ({demo_webm.stat().st_size:,} bytes)")

if __name__ == "__main__":
    main()
