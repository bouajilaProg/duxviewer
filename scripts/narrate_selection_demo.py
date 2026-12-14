#!/usr/bin/env python3
"""Generate the selection demo voice track with the existing Puck voice."""
import argparse
import base64
import json
from pathlib import Path
import subprocess
import urllib.request

LINES = [
    'Markdown, plain text, PDF, and Word. Select what you need. Here, copy the code with its indentation.',
    'Next, a plain-text log. Select the detail line and copy it. The leading spaces come along.',
    'In the PDF, drag across a sentence. Copy the selected text straight into your notes.',
    'The same in Word. Select a sentence and copy it. Four formats, one reading flow. DuxViewer.',
]

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--key-file', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    key = args.key_file.read_text().strip()
    for i, line in enumerate(LINES):
        if (args.output / f'voice-{i}.wav').exists():
            continue
        payload = {'contents': [{'parts': [{'text': 'Speak briskly and clearly in a natural, matter-of-fact product demo voice. No music or sound effects. Say only: ' + line}]}], 'generationConfig': {'responseModalities': ['AUDIO'], 'speechConfig': {'voiceConfig': {'prebuiltVoiceConfig': {'voiceName': 'Puck'}}}}}
        request = urllib.request.Request('https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash-preview-tts:generateContent', data=json.dumps(payload).encode(), headers={'Content-Type': 'application/json', 'x-goog-api-key': key})
        with urllib.request.urlopen(request, timeout=90) as response:
            result = json.load(response)
        parts = result['candidates'][0]['content']['parts']
        raw = args.output / f'voice-{i}.pcm'
        raw.write_bytes(base64.b64decode(next(p['inlineData']['data'] for p in parts if 'inlineData' in p)))
        duration = raw.stat().st_size / 48000
        tempo = max(1.0, duration / 8.4)
        subprocess.run(['ffmpeg', '-v', 'error', '-y', '-f', 's16le', '-ar', '24000', '-ac', '1', '-i', str(raw), '-af', f'atempo={tempo},apad,atrim=duration=9', str(args.output / f'voice-{i}.wav')], check=True)
        print(f'Voice segment {i+1} ready', flush=True)
    inputs = [item for i in range(4) for item in ['-i', str(args.output / f'voice-{i}.wav')]]
    subprocess.run(['ffmpeg', '-v', 'error', '-y', *inputs, '-filter_complex', '[0:a][1:a][2:a][3:a]concat=n=4:v=0:a=1,apad,atrim=duration=38[a]', '-map', '[a]', str(args.output / 'narration.wav')], check=True)

if __name__ == '__main__':
    main()
